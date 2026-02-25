use anyhow::{Context, Result};
use image::{DynamicImage, ImageBuffer, Rgba};
use screenshots::Screen;
use std::process::Command;
use std::sync::{Arc, Mutex};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Default)]
struct SelectionState {
    start_pos: Option<(f64, f64)>,
    current_pos: Option<(f64, f64)>,
    selection_complete: bool,
    selected_region: Option<Region>,
}

struct ScreenshotApp {
    window: Option<Window>,
    state: Arc<Mutex<SelectionState>>,
}

impl ApplicationHandler for ScreenshotApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            println!("Creating selection window...");

            // Get primary monitor size
            let monitors: Vec<_> = event_loop.available_monitors().collect();
            println!("Available monitors: {}", monitors.len());

            let (width, height) = if let Some(monitor) = monitors.first() {
                let size = monitor.size();
                println!("Primary monitor size: {}x{}", size.width, size.height);
                (size.width, size.height)
            } else {
                println!("No monitors found, using default size");
                (1920, 1080)
            };

            let window_attributes = Window::default_attributes()
                .with_title("translate-region-screenshot")
                .with_decorations(false)
                .with_inner_size(winit::dpi::PhysicalSize::new(width, height))
                .with_position(winit::dpi::PhysicalPosition::new(0, 0))
                .with_resizable(false)
                .with_visible(true);

            match event_loop.create_window(window_attributes) {
                Ok(window) => {
                    println!("Window created successfully");
                    println!("Window size: {:?}", window.inner_size());
                    println!("Window position: {:?}", window.outer_position());
                    println!("Window is visible: {:?}", window.is_visible());

                    // Try to bring window to front
                    window.focus_window();
                    window.set_cursor_visible(true);
                    window.request_redraw();

                    self.window = Some(window);
                }
                Err(e) => {
                    eprintln!("ERROR: Failed to create window: {}", e);
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                println!("Window close requested");
                event_loop.exit();
            }
            WindowEvent::Focused(focused) => {
                println!("Window focus changed: {}", focused);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left {
                    let mut app_state = self.state.lock().unwrap();
                    match state {
                        ElementState::Pressed => {
                            if let Some(pos) = app_state.current_pos {
                                app_state.start_pos = Some(pos);
                                println!("✓ Selection started at: ({:.0}, {:.0})", pos.0, pos.1);
                            } else {
                                println!("Mouse pressed but no cursor position yet");
                            }
                        }
                        ElementState::Released => {
                            if let (Some(start), Some(end)) =
                                (app_state.start_pos, app_state.current_pos)
                            {
                                let x = start.0.min(end.0) as u32;
                                let y = start.1.min(end.1) as u32;
                                let width = (start.0 - end.0).abs() as u32;
                                let height = (start.1 - end.1).abs() as u32;

                                println!(
                                    "✓ Selection completed: ({}, {}) {}x{}",
                                    x, y, width, height
                                );

                                app_state.selected_region = Some(Region {
                                    x,
                                    y,
                                    width,
                                    height,
                                });
                                app_state.selection_complete = true;
                                event_loop.exit();
                            } else {
                                println!("Mouse released but no valid selection");
                            }
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let mut app_state = self.state.lock().unwrap();
                app_state.current_pos = Some((position.x, position.y));

                if app_state.start_pos.is_some() {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    println!("✗ Selection cancelled by keyboard");
                    event_loop.exit();
                }
            }
            WindowEvent::RedrawRequested => {
                // In a full implementation, we would render the selection rectangle here
            }
            _ => {}
        }
    }
}

pub fn select_region() -> Result<Region> {
    // Try slurp first (Wayland-native region selector)
    match select_region_with_slurp() {
        Ok(region) => return Ok(region),
        Err(e) => {
            // Check if user cancelled (exit code 1 from slurp)
            if e.to_string().contains("Selection cancelled") {
                anyhow::bail!("Selection cancelled by user");
            }
            // Otherwise, fall back to built-in selection
            println!("slurp not available, falling back to built-in selection...");
        }
    }

    // Fallback to winit-based selection
    let state = Arc::new(Mutex::new(SelectionState::default()));

    let event_loop = EventLoop::new().context("Failed to create event loop")?;

    let mut app = ScreenshotApp {
        window: None,
        state: state.clone(),
    };

    let _ = event_loop.run_app(&mut app);

    let final_state = state.lock().unwrap();
    final_state
        .selected_region
        .context("No region was selected")
}

fn select_region_with_slurp() -> Result<Region> {
    // Run slurp to get region selection
    let output = Command::new("slurp")
        .arg("-f")
        .arg("%x,%y %wx%h")
        .arg("-b")
        .arg("00000000")
        .output()
        .context("Failed to run slurp")?;

    if !output.status.success() {
        // Exit code 1 typically means user cancelled (pressed Escape)
        if output.status.code() == Some(1) {
            anyhow::bail!("Selection cancelled by user");
        }
        anyhow::bail!("slurp exited with error");
    }

    let output_str = String::from_utf8(output.stdout)
        .context("Invalid UTF-8 from slurp")?
        .trim()
        .to_string();

    // Parse slurp output: "x,y wxh"
    let parts: Vec<&str> = output_str.split_whitespace().collect();
    if parts.len() != 2 {
        anyhow::bail!("Unexpected slurp output format: {}", output_str);
    }

    let pos_parts: Vec<&str> = parts[0].split(',').collect();
    if pos_parts.len() != 2 {
        anyhow::bail!("Invalid position in slurp output");
    }

    let size_parts: Vec<&str> = parts[1].split('x').collect();
    if size_parts.len() != 2 {
        anyhow::bail!("Invalid size in slurp output");
    }

    let x = pos_parts[0].parse::<u32>()
        .context("Failed to parse x coordinate")?;
    let y = pos_parts[1].parse::<u32>()
        .context("Failed to parse y coordinate")?;
    let width = size_parts[0].parse::<u32>()
        .context("Failed to parse width")?;
    let height = size_parts[1].parse::<u32>()
        .context("Failed to parse height")?;

    println!("slurp selected region: ({}, {}) {}x{}", x, y, width, height);

    Ok(Region {
        x,
        y,
        width,
        height,
    })
}

pub fn capture_region(region: Region) -> Result<DynamicImage> {
    use std::time::Instant;

    let start = Instant::now();

    // Try grim first (Wayland-native, much faster and supports region capture)
    if let Ok(image) = capture_region_with_grim(&region) {
        eprintln!("  [Timing] TOTAL capture_region() with grim: {:?}", start.elapsed());
        return Ok(image);
    }

    eprintln!("  [Info] grim not available, falling back to screenshots crate");

    let screens = Screen::all().context("Failed to get screens")?;
    eprintln!("  [Timing] Screen::all(): {:?}", start.elapsed());

    // For simplicity, use the primary screen
    let screen = screens
        .into_iter()
        .next()
        .context("No screen found")?;
    eprintln!("  [Timing] Get primary screen: {:?}", start.elapsed());

    let capture_start = Instant::now();
    let screenshot = screen.capture().context("Failed to capture screenshot")?;
    eprintln!("  [Timing] screen.capture() (full screen): {:?}", capture_start.elapsed());
    eprintln!("  [Timing] Screenshot size: {}x{}", screenshot.width(), screenshot.height());

    let convert_start = Instant::now();
    // Convert to DynamicImage
    let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(
        screenshot.width(),
        screenshot.height(),
        screenshot.to_vec(),
    )
    .context("Failed to create image buffer")?;
    eprintln!("  [Timing] Convert to ImageBuffer: {:?}", convert_start.elapsed());

    let full_image = DynamicImage::ImageRgba8(img);

    let crop_start = Instant::now();
    // Crop to selected region
    let cropped = full_image.crop_imm(
        region.x,
        region.y,
        region.width.max(1),
        region.height.max(1),
    );
    eprintln!("  [Timing] Crop to region: {:?}", crop_start.elapsed());

    eprintln!("  [Timing] TOTAL capture_region() with screenshots crate: {:?}", start.elapsed());

    Ok(cropped)
}

fn capture_region_with_grim(region: &Region) -> Result<DynamicImage> {
    use std::io::Cursor;

    // Use grim to capture directly to a specific region (much faster!)
    let geometry = format!("{},{} {}x{}", region.x, region.y, region.width, region.height);

    let output = Command::new("grim")
        .arg("-g")
        .arg(&geometry)
        .arg("-t")
        .arg("png")
        .arg("-")  // Output to stdout
        .output()
        .context("Failed to run grim")?;

    if !output.status.success() {
        anyhow::bail!("grim exited with error");
    }

    // Load PNG from stdout
    let img = image::load(Cursor::new(output.stdout), image::ImageFormat::Png)
        .context("Failed to load image from grim output")?;

    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_region_creation() {
        let region = Region {
            x: 10,
            y: 20,
            width: 100,
            height: 200,
        };

        assert_eq!(region.x, 10);
        assert_eq!(region.y, 20);
        assert_eq!(region.width, 100);
        assert_eq!(region.height, 200);
    }
}
