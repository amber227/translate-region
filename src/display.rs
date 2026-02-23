use anyhow::Result;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayContent {
    pub original_text: String,
    pub pronunciation: Option<String>,
    pub translation: Option<String>,
}

#[derive(Debug)]
pub struct DisplayWindow {
    content: DisplayContent,
}

impl DisplayWindow {
    pub fn new() -> Result<Self> {
        Ok(Self {
            content: DisplayContent {
                original_text: String::new(),
                pronunciation: None,
                translation: None,
            },
        })
    }

    pub fn show(&mut self, content: DisplayContent, update_rx: Option<mpsc::Receiver<DisplayContent>>) -> Result<()> {
        self.content = content.clone();

        // Initial window size - change this to set default size
        const INITIAL_WIDTH: f32 = 100.0;
        const INITIAL_HEIGHT: f32 = 100.0;

        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([INITIAL_WIDTH, INITIAL_HEIGHT])
                .with_min_inner_size([10.0, 10.0])
                .with_always_on_top()
                .with_decorations(true)
                .with_resizable(true)
                .with_window_level(egui::viewport::WindowLevel::AlwaysOnTop)
                .with_active(true),
            ..Default::default()
        };

        eframe::run_native(
            "translate-region",
            options,
            Box::new(move |cc| {
                setup_custom_fonts(&cc.egui_ctx);
                Ok(Box::new(TranslationApp::new(content, INITIAL_WIDTH, INITIAL_HEIGHT, update_rx)))
            }),
        )
        .map_err(|e| anyhow::anyhow!("Failed to run display window: {}", e))
    }
}

fn setup_custom_fonts(ctx: &egui::Context) {
    use font_kit::family_name::FamilyName;
    use font_kit::properties::Properties;
    use font_kit::source::SystemSource;
    use std::sync::Arc;

    let mut fonts = egui::FontDefinitions::default();

    // Try to load system CJK fonts
    let source = SystemSource::new();

    // Try multiple CJK font families that might be on the system
    let font_families = vec![
        "Noto Sans CJK JP",
        "Noto Sans CJK SC",
        "Noto Sans CJK TC",
        "Noto Sans CJK KR",
        "Source Han Sans",
        "Source Han Sans JP",
        "Source Han Sans SC",
        "WenQuanYi Micro Hei",
        "Droid Sans Fallback",
    ];

    for family_name in font_families {
        if let Ok(handle) = source.select_best_match(
            &[FamilyName::Title(family_name.to_string())],
            &Properties::new(),
        ) {
            if let Ok(font_data) = handle.load() {
                if let Some(font_bytes) = font_data.copy_font_data() {
                    fonts.font_data.insert(
                        family_name.to_owned(),
                        Arc::new(egui::FontData::from_owned((*font_bytes).clone())),
                    );

                    fonts
                        .families
                        .entry(egui::FontFamily::Proportional)
                        .or_default()
                        .insert(0, family_name.to_owned());

                    fonts
                        .families
                        .entry(egui::FontFamily::Monospace)
                        .or_default()
                        .push(family_name.to_owned());

                    eprintln!("Loaded font: {}", family_name);
                }
            }
        }
    }

    ctx.set_fonts(fonts);
}

struct TranslationApp {
    content: DisplayContent,
    font_size: f32,
    window_width: f32,
    window_height: f32,
    update_rx: Option<mpsc::Receiver<DisplayContent>>,
}

impl TranslationApp {
    fn new(content: DisplayContent, width: f32, height: f32, update_rx: Option<mpsc::Receiver<DisplayContent>>) -> Self {
        Self {
            content,
            font_size: 16.0,
            window_width: width,
            window_height: height,
            update_rx,
        }
    }
}

impl eframe::App for TranslationApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Check for IPC updates
        if let Some(ref rx) = self.update_rx {
            // Continuously repaint when IPC is active to catch updates immediately
            ctx.request_repaint();

            if let Ok(new_content) = rx.try_recv() {
                self.content = new_content;
            }
        }

        let mut size_changed = false;

        // Handle keyboard input for vim-style resizing and font size control
        ctx.input(|i| {
            // Vim-style window resizing (h/j/k/l)
            if i.key_pressed(egui::Key::H) {
                self.window_width = (self.window_width - 20.0).max(200.0);
                size_changed = true;
            }
            if i.key_pressed(egui::Key::L) {
                self.window_width = (self.window_width + 20.0).min(1200.0);
                size_changed = true;
            }
            if i.key_pressed(egui::Key::J) {
                self.window_height = (self.window_height - 20.0).max(200.0);
                size_changed = true;
            }
            if i.key_pressed(egui::Key::K) {
                self.window_height = (self.window_height + 20.0).min(1000.0);
                size_changed = true;
            }

            // Font size controls (+/-)
            if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                self.font_size = (self.font_size + 2.0).min(32.0);
            }
            if i.key_pressed(egui::Key::Minus) {
                self.font_size = (self.font_size - 2.0).max(8.0);
            }
        });

        // Apply window size changes only when needed
        if size_changed {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                self.window_width,
                self.window_height,
            )));
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(10.0);

                // Original text section
                ui.add_space(5.0);
                ui.label(
                    egui::RichText::new(&self.content.original_text)
                        .size(self.font_size + 2.0)
                );
                ui.add_space(7.0);

                // Pronunciation section (if available)
                if let Some(pronunciation) = &self.content.pronunciation {
                    ui.add_space(5.0);
                    ui.label(
                        egui::RichText::new(pronunciation)
                            .size(self.font_size)
                    );
                    ui.add_space(7.0);
                }

                // Translation section (if available)
                if let Some(translation) = &self.content.translation {
                    ui.add_space(5.0);
                    ui.label(
                        egui::RichText::new(translation)
                            .size(self.font_size - 2.0)
                    );
                    ui.add_space(10.0);
                }

                // // Show keyboard shortcuts hint at bottom
                // ui.add_space(10.0);
                // ui.separator();
                // ui.label(
                //     egui::RichText::new("Keys: h/j/k/l resize • +/- font size")
                //         .size(10.0)
                //         .weak()
                // );
            });
        });
    }
}

impl Default for DisplayWindow {
    fn default() -> Self {
        Self::new().expect("Failed to create default display window")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_display_content_creation() {
        let content = DisplayContent {
            original_text: "Test".to_string(),
            pronunciation: Some("Pronunciation".to_string()),
            translation: Some("Translation".to_string()),
        };

        assert_eq!(content.original_text, "Test");
        assert_eq!(content.pronunciation, Some("Pronunciation".to_string()));
        assert_eq!(content.translation, Some("Translation".to_string()));
    }

    #[test]
    fn test_display_window_creation() {
        let result = DisplayWindow::new();
        assert!(
            result.is_ok(),
            "Failed to create display window"
        );
    }
}
