use anyhow::{Context, Result};
use image::{DynamicImage, ImageBuffer, Rgba};
use screenshots::Screen;
use std::sync::{Arc, Mutex};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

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
            let window_attributes = Window::default_attributes()
                .with_title("Select Region")
                .with_decorations(false)
                .with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));

            let window = event_loop
                .create_window(window_attributes)
                .expect("Failed to create window");

            self.window = Some(window);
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
                event_loop.exit();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left {
                    let mut app_state = self.state.lock().unwrap();
                    match state {
                        ElementState::Pressed => {
                            if let Some(pos) = app_state.current_pos {
                                app_state.start_pos = Some(pos);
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

                                app_state.selected_region = Some(Region {
                                    x,
                                    y,
                                    width,
                                    height,
                                });
                                app_state.selection_complete = true;
                                event_loop.exit();
                            }
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let mut app_state = self.state.lock().unwrap();
                app_state.current_pos = Some((position.x, position.y));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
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
    let state = Arc::new(Mutex::new(SelectionState {
        start_pos: None,
        current_pos: None,
        selection_complete: false,
        selected_region: None,
    }));

    let event_loop = EventLoop::new().context("Failed to create event loop")?;
    event_loop.set_control_flow(ControlFlow::Wait);

    let mut app = ScreenshotApp {
        window: None,
        state: state.clone(),
    };

    event_loop.run_app(&mut app)?;

    let final_state = state.lock().unwrap();
    final_state
        .selected_region
        .context("No region was selected")
}

pub fn capture_region(region: Region) -> Result<DynamicImage> {
    let screens = Screen::all().context("Failed to get screens")?;

    // For simplicity, use the primary screen
    let screen = screens
        .into_iter()
        .next()
        .context("No screen found")?;

    let screenshot = screen.capture().context("Failed to capture screenshot")?;

    // Convert to DynamicImage
    let img = ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(
        screenshot.width(),
        screenshot.height(),
        screenshot.to_vec(),
    )
    .context("Failed to create image buffer")?;

    let full_image = DynamicImage::ImageRgba8(img);

    // Crop to selected region
    let cropped = full_image.crop_imm(
        region.x,
        region.y,
        region.width.max(1),
        region.height.max(1),
    );

    Ok(cropped)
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
