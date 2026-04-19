use anyhow::Result;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::sync::mpsc;

/// Copy text to clipboard
fn copy_to_clipboard(text: &str) -> Result<()> {
    use arboard::Clipboard;

    let mut clipboard = Clipboard::new()
        .map_err(|e| anyhow::anyhow!("Failed to access clipboard: {}", e))?;

    clipboard.set_text(text)
        .map_err(|e| anyhow::anyhow!("Failed to set clipboard text: {}", e))?;

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageMode {
    AutoDetect,
    Japanese,
    Chinese,
    English,
    Spanish,
}

impl LanguageMode {
    pub fn to_string(&self) -> &str {
        match self {
            LanguageMode::AutoDetect => "Auto-detect",
            LanguageMode::Japanese => "Japanese",
            LanguageMode::Chinese => "Chinese",
            LanguageMode::English => "English",
            LanguageMode::Spanish => "Spanish",
        }
    }

    pub fn tesseract_lang(&self) -> &str {
        match self {
            LanguageMode::AutoDetect => "jpn+chi_sim+chi_tra+eng",
            LanguageMode::Japanese => "jpn",
            LanguageMode::Chinese => "chi_sim+chi_tra",
            LanguageMode::English => "eng",
            LanguageMode::Spanish => "spa",
        }
    }
}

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

    pub fn show(
        &mut self,
        content: DisplayContent,
        update_rx: Option<mpsc::Receiver<DisplayContent>>,
        mode_tx: Option<mpsc::Sender<LanguageMode>>,
        retranslate_tx: Option<mpsc::Sender<(LanguageMode, String)>>,
    ) -> Result<()> {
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
                Ok(Box::new(TranslationApp::new(content, INITIAL_WIDTH, INITIAL_HEIGHT, update_rx, mode_tx, retranslate_tx)))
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
    update_rx: Option<mpsc::Receiver<DisplayContent>>,
    mode_tx: Option<mpsc::Sender<LanguageMode>>,
    retranslate_tx: Option<mpsc::Sender<(LanguageMode, String)>>,
    history: Vec<DisplayContent>,
    current_index: usize,
    language_mode: LanguageMode,
    command_menu_open: bool,
    deck_menu_open: bool,
    deck_list: Vec<String>,
    selected_deck_index: usize,
    anki_error_message: Option<String>,
    last_used_deck: Option<String>,
}

impl TranslationApp {
    fn new(
        content: DisplayContent,
        _width: f32,
        _height: f32,
        update_rx: Option<mpsc::Receiver<DisplayContent>>,
        mode_tx: Option<mpsc::Sender<LanguageMode>>,
        retranslate_tx: Option<mpsc::Sender<(LanguageMode, String)>>,
    ) -> Self {
        Self {
            content: content.clone(),
            font_size: 16.0,
            update_rx,
            mode_tx,
            retranslate_tx,
            history: vec![content],
            current_index: 0,
            language_mode: LanguageMode::AutoDetect,
            command_menu_open: false,
            deck_menu_open: false,
            deck_list: Vec::new(),
            selected_deck_index: 0,
            anki_error_message: None,
            last_used_deck: None,
        }
    }

    /// Check if we should re-translate the current text when changing language mode
    /// Returns true if:
    /// - Text is all CJK characters (no kana)
    /// - Switching between Japanese and Chinese modes
    fn should_retranslate_on_mode_change(&self, new_mode: LanguageMode) -> bool {
        use crate::translation::is_all_cjk;

        // Only re-translate if switching between Japanese and Chinese
        let is_jp_cn_switch = matches!(
            (self.language_mode, new_mode),
            (LanguageMode::Japanese, LanguageMode::Chinese)
                | (LanguageMode::Chinese, LanguageMode::Japanese)
                | (LanguageMode::AutoDetect, LanguageMode::Japanese)
                | (LanguageMode::AutoDetect, LanguageMode::Chinese)
                | (LanguageMode::Japanese, LanguageMode::AutoDetect)
                | (LanguageMode::Chinese, LanguageMode::AutoDetect)
        );

        if !is_jp_cn_switch {
            return false;
        }

        // Check if text is all CJK (no kana, which would indicate it's definitely Japanese)
        is_all_cjk(&self.content.original_text)
    }

    /// Open the deck selector by fetching deck names from Anki
    fn open_deck_selector(&mut self) {
        use crate::anki;

        match anki::get_deck_names() {
            Ok(decks) => {
                if decks.is_empty() {
                    self.anki_error_message = Some("No Anki decks found. Please create a deck first.".to_string());
                } else {
                    self.deck_list = decks;
                    self.selected_deck_index = 0;
                    self.deck_menu_open = true;
                    self.anki_error_message = None;
                }
            }
            Err(e) => {
                self.anki_error_message = Some(format!("Failed to connect to Anki: {}. Is Anki running with anki-connect installed?", e));
            }
        }
    }

    /// Create a flashcard from the current content and add it to the specified deck
    fn create_flashcard(&mut self, deck_name: String) {
        use crate::anki;

        // Build the back of the card with pronunciation and translation
        let mut back = String::new();

        if let Some(ref pronunciation) = self.content.pronunciation {
            back.push_str(pronunciation);
        }

        if let Some(ref translation) = self.content.translation {
            if !back.is_empty() {
                back.push_str("\n\n");
            }
            back.push_str(translation);
        }

        // If back is empty, just use a placeholder
        if back.is_empty() {
            back = "(No translation available)".to_string();
        }

        match anki::add_note(
            &deck_name,
            &self.content.original_text,
            &back,
            vec!["translate-region".to_string()],
        ) {
            Ok(note_id) => {
                self.anki_error_message = Some(format!("✓ Flashcard created! (ID: {})", note_id));
                // Remember this deck for future quick card creation
                self.last_used_deck = Some(deck_name);
            }
            Err(e) => {
                self.anki_error_message = Some(format!("Failed to create flashcard: {}", e));
            }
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
                // Only add to history if text was actually recognized
                if new_content.original_text != "No text recognized" {
                    // Check if we're updating the same text (same original_text as last entry)
                    // If so, replace the last entry instead of adding a new one
                    let is_update_to_current = self.history.last()
                        .map(|last| last.original_text == new_content.original_text)
                        .unwrap_or(false);

                    if is_update_to_current && !self.history.is_empty() {
                        // Replace the last entry with the updated content
                        let last_idx = self.history.len() - 1;
                        self.history[last_idx] = new_content.clone();
                    } else {
                        // This is a new translation, add it to history
                        self.history.push(new_content.clone());
                        self.current_index = self.history.len() - 1;
                    }
                }
                self.content = new_content;
            }
        }

        // Handle keyboard input
        ctx.input(|i| {
            if self.deck_menu_open {
                // Deck selection menu is open
                if i.key_pressed(egui::Key::J) {
                    // j = go down in deck list
                    if self.selected_deck_index < self.deck_list.len().saturating_sub(1) {
                        self.selected_deck_index += 1;
                    }
                } else if i.key_pressed(egui::Key::K) {
                    // k = go up in deck list
                    if self.selected_deck_index > 0 {
                        self.selected_deck_index -= 1;
                    }
                } else if i.key_pressed(egui::Key::Enter) {
                    // Enter = select deck and create flashcard
                    if let Some(deck_name) = self.deck_list.get(self.selected_deck_index) {
                        self.create_flashcard(deck_name.clone());
                    }
                    self.deck_menu_open = false;
                } else if i.key_pressed(egui::Key::Escape) {
                    self.deck_menu_open = false;
                    self.anki_error_message = None;
                }
            } else if self.command_menu_open {
                // Command menu is open - handle menu selections
                let mut new_mode = None;

                if i.key_pressed(egui::Key::A) {
                    new_mode = Some(LanguageMode::AutoDetect);
                } else if i.key_pressed(egui::Key::J) {
                    new_mode = Some(LanguageMode::Japanese);
                } else if i.key_pressed(egui::Key::C) {
                    new_mode = Some(LanguageMode::Chinese);
                } else if i.key_pressed(egui::Key::E) {
                    new_mode = Some(LanguageMode::English);
                } else if i.key_pressed(egui::Key::S) {
                    new_mode = Some(LanguageMode::Spanish);
                } else if i.key_pressed(egui::Key::Escape) {
                    self.command_menu_open = false;
                }

                if let Some(mode) = new_mode {
                    self.command_menu_open = false;

                    // Check if we should re-translate the current text
                    let should_retranslate = self.should_retranslate_on_mode_change(mode);

                    if should_retranslate {
                        // Re-translate current text with new language mode
                        if let Some(ref tx) = self.retranslate_tx {
                            let _ = tx.send((mode, self.content.original_text.clone()));
                        }
                    } else {
                        // Just update the mode for future translations
                        if let Some(ref tx) = self.mode_tx {
                            let _ = tx.send(mode);
                        }
                    }

                    self.language_mode = mode;
                }
            } else {
                // Normal mode

                // Open command menu with 'l'
                if i.key_pressed(egui::Key::L) {
                    self.command_menu_open = true;
                }

                // Create flashcard with Shift+C (always show deck selector)
                if i.key_pressed(egui::Key::C) && i.modifiers.shift {
                    self.open_deck_selector();
                }
                // Create flashcard with 'c' (use last deck or fallback to selector)
                else if i.key_pressed(egui::Key::C) {
                    if let Some(ref deck_name) = self.last_used_deck.clone() {
                        // Use the last deck directly
                        self.create_flashcard(deck_name.clone());
                    } else {
                        // First time this session, show deck selector
                        self.open_deck_selector();
                    }
                }

                // Copy (yank) current text with 'y'
                if i.key_pressed(egui::Key::Y) {
                    let _ = copy_to_clipboard(&self.content.original_text);
                }

                // History navigation with j/k keys
                if i.key_pressed(egui::Key::J) {
                    // j = go backward in history (older)
                    if self.current_index > 0 {
                        self.current_index -= 1;
                        self.content = self.history[self.current_index].clone();
                    }
                }
                if i.key_pressed(egui::Key::K) {
                    // k = go forward in history (newer)
                    if self.current_index < self.history.len() - 1 {
                        self.current_index += 1;
                        self.content = self.history[self.current_index].clone();
                    }
                }

                // Font size controls (+/-)
                if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                    self.font_size = (self.font_size + 2.0).min(32.0);
                }
                if i.key_pressed(egui::Key::Minus) {
                    self.font_size = (self.font_size - 2.0).max(8.0);
                }
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                if self.deck_menu_open {
                    // Deck selection menu is open
                    ui.add_space(20.0);

                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Select Anki Deck:")
                                .size(self.font_size + 4.0)
                                .strong()
                        );
                    });

                    ui.add_space(20.0);

                    // Show deck list (clone to avoid borrow issues)
                    let deck_list = self.deck_list.clone();
                    let selected_idx = self.selected_deck_index;
                    let font_size = self.font_size;

                    let mut clicked_deck: Option<String> = None;

                    for (idx, deck_name) in deck_list.iter().enumerate() {
                        let is_selected = idx == selected_idx;

                        ui.horizontal(|ui| {
                            if is_selected {
                                ui.label(egui::RichText::new("►").size(font_size).strong());
                            } else {
                                ui.label(egui::RichText::new(" ").size(font_size));
                            }

                            let text = if is_selected {
                                egui::RichText::new(deck_name).size(font_size).strong()
                            } else {
                                egui::RichText::new(deck_name).size(font_size)
                            };

                            if ui.button(text).clicked() {
                                clicked_deck = Some(deck_name.clone());
                            }
                        });
                        ui.add_space(5.0);
                    }

                    // Handle deck selection after the loop
                    if let Some(deck_name) = clicked_deck {
                        self.create_flashcard(deck_name);
                        self.deck_menu_open = false;
                    }

                    ui.add_space(20.0);
                    ui.label(
                        egui::RichText::new("[j/k] Navigate  [Enter] Select  [ESC] Cancel")
                            .size(self.font_size - 2.0)
                            .weak()
                    );

                    // Show error message if any
                    if let Some(ref error) = self.anki_error_message {
                        ui.add_space(20.0);
                        ui.label(
                            egui::RichText::new(error)
                                .size(self.font_size - 1.0)
                                .color(egui::Color32::from_rgb(255, 100, 100))
                        );
                    }
                } else if self.command_menu_open {
                    // Command menu is open - show only the menu (Emacs Transient-style)
                    ui.add_space(20.0);

                    ui.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("Select Language Mode:")
                                .size(self.font_size + 4.0)
                                .strong()
                        );
                    });

                    ui.add_space(20.0);

                    // Show options with key bindings
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("[a]").size(self.font_size).monospace().strong());
                        ui.label(egui::RichText::new("Auto-detect").size(self.font_size));
                    });
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("[j]").size(self.font_size).monospace().strong());
                        ui.label(egui::RichText::new("Japanese").size(self.font_size));
                    });
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("[c]").size(self.font_size).monospace().strong());
                        ui.label(egui::RichText::new("Chinese").size(self.font_size));
                    });
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("[e]").size(self.font_size).monospace().strong());
                        ui.label(egui::RichText::new("English").size(self.font_size));
                    });
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("[s]").size(self.font_size).monospace().strong());
                        ui.label(egui::RichText::new("Spanish").size(self.font_size));
                    });

                    ui.add_space(20.0);
                    ui.label(
                        egui::RichText::new("[ESC] Cancel")
                            .size(self.font_size - 2.0)
                            .weak()
                    );
                } else {
                    // Normal mode - show translation content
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

                    // Show Anki status message if any
                    if let Some(ref message) = self.anki_error_message {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(5.0);

                        let color = if message.starts_with('✓') {
                            egui::Color32::from_rgb(100, 255, 100)
                        } else {
                            egui::Color32::from_rgb(255, 100, 100)
                        };

                        ui.label(
                            egui::RichText::new(message)
                                .size(self.font_size - 2.0)
                                .color(color)
                        );
                    }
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
