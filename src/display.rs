use anyhow::Result;
use eframe::egui;

#[derive(Debug, Clone)]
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

    pub fn show(&mut self, content: DisplayContent) -> Result<()> {
        self.content = content.clone();

        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([400.0, 200.0])
                .with_min_inner_size([300.0, 150.0])
                .with_always_on_top()
                .with_decorations(true)
                .with_resizable(true),
            ..Default::default()
        };

        eframe::run_native(
            "Translation Result",
            options,
            Box::new(|_cc| Ok(Box::new(TranslationApp::new(content)))),
        )
        .map_err(|e| anyhow::anyhow!("Failed to run display window: {}", e))
    }
}

struct TranslationApp {
    content: DisplayContent,
}

impl TranslationApp {
    fn new(content: DisplayContent) -> Self {
        Self { content }
    }
}

impl eframe::App for TranslationApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(10.0);

                // Original text section
                ui.heading("Original Text:");
                ui.add_space(5.0);
                ui.label(&self.content.original_text);
                ui.add_space(15.0);

                // Pronunciation section (if available)
                if let Some(pronunciation) = &self.content.pronunciation {
                    ui.heading("Pronunciation:");
                    ui.add_space(5.0);
                    ui.label(pronunciation);
                    ui.add_space(15.0);
                }

                // Translation section (if available)
                if let Some(translation) = &self.content.translation {
                    ui.heading("Translation:");
                    ui.add_space(5.0);
                    ui.label(translation);
                    ui.add_space(10.0);
                }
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
