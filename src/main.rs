use anyhow::Result;
use image::DynamicImage;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use translate_region::{
    screenshot,
    ocr::OcrProcessor,
    translation::{TranslationService, Language},
    display::{DisplayWindow, DisplayContent, LanguageMode},
    ipc,
};

fn main() -> Result<()> {
    // Step 1: Select and capture screen region
    let region = screenshot::select_region()?;
    let image = screenshot::capture_region(region)?;

    // Step 2: Check if an existing instance is running BEFORE initializing OCR
    if ipc::send_to_existing_instance(&image)? {
        return Ok(());
    }

    // Set up cleanup handler
    let cleanup_guard = CleanupGuard;

    // Start IPC server to receive images from future instances
    let image_rx = ipc::start_ipc_server()?;

    // Step 3: Initialize OCR and translation (only happens once - in first instance!)
    let ocr = Arc::new(OcrProcessor::new()?);
    let translator = Arc::new(TranslationService::new()?);

    // Step 4: Set up language mode management
    let language_mode = Arc::new(Mutex::new(LanguageMode::AutoDetect));
    let (mode_tx, mode_rx) = mpsc::channel();

    // Set up re-translation request channel
    let (retranslate_tx, retranslate_rx) = mpsc::channel::<(LanguageMode, String)>();

    // Process the first image with auto-detect mode
    let content = process_image(&image, &ocr, &translator, LanguageMode::AutoDetect)?;

    // Step 5: Set up background processing for incoming images
    let (content_tx, content_rx) = mpsc::channel();

    // Clone Arc references for the processing thread
    let ocr_clone = Arc::clone(&ocr);
    let translator_clone = Arc::clone(&translator);
    let language_mode_clone = Arc::clone(&language_mode);
    let content_tx_clone = content_tx.clone();

    thread::spawn(move || {
        loop {
            // Check for re-translation requests (non-blocking)
            while let Ok((new_mode, text)) = retranslate_rx.try_recv() {
                *language_mode_clone.lock().unwrap() = new_mode;

                if let Ok(content) = process_text(&text, &translator_clone, new_mode) {
                    let _ = content_tx_clone.send(content);
                }
            }

            // Check for language mode updates (non-blocking)
            while let Ok(new_mode) = mode_rx.try_recv() {
                *language_mode_clone.lock().unwrap() = new_mode;
            }

            // Check for incoming images (blocking)
            if let Ok(incoming_image) = image_rx.try_recv() {
                let current_mode = *language_mode_clone.lock().unwrap();
                if let Ok(content) = process_image(&incoming_image, &ocr_clone, &translator_clone, current_mode) {
                    let _ = content_tx_clone.send(content);
                }
            }

            // Small sleep to avoid busy-waiting
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });

    // Step 6: Display results in floating window
    let mut window = DisplayWindow::new()?;
    window.show(content, Some(content_rx), Some(mode_tx), Some(retranslate_tx))?;

    // Clean up when window closes
    drop(cleanup_guard);

    Ok(())
}

/// Process an image: OCR → Translation → DisplayContent
fn process_image(
    image: &DynamicImage,
    ocr: &OcrProcessor,
    translator: &TranslationService,
    language_mode: LanguageMode,
) -> Result<DisplayContent> {
    // Get language-specific parameters
    let ocr_lang = if language_mode == LanguageMode::AutoDetect {
        None
    } else {
        Some(language_mode.tesseract_lang())
    };

    let translation_lang = match language_mode {
        LanguageMode::AutoDetect => None,
        LanguageMode::Japanese => Some(Language::Japanese),
        LanguageMode::Chinese => Some(Language::Chinese),
        LanguageMode::English => Some(Language::Other("English".to_string())),
        LanguageMode::Spanish => Some(Language::Other("Spanish".to_string())),
    };

    let ocr_result = ocr.process_image(image, ocr_lang)?;

    // Check if no text was recognized
    if ocr_result.text.trim().is_empty() {
        return Ok(DisplayContent {
            original_text: "No text recognized".to_string(),
            pronunciation: None,
            translation: None,
        });
    }

    // Copy OCR'd text to clipboard
    let _ = copy_to_clipboard(&ocr_result.text);

    let result = translator.translate_with_mode(&ocr_result.text, translation_lang)?;

    Ok(DisplayContent {
        original_text: result.original_text,
        pronunciation: result.pronunciation,
        translation: result.translation,
    })
}

/// Process text directly: Character Conversion → Translation → DisplayContent
/// Used when re-translating existing text with a different language mode
fn process_text(
    text: &str,
    translator: &TranslationService,
    language_mode: LanguageMode,
) -> Result<DisplayContent> {
    use translate_region::translation::{convert_to_language, is_all_cjk};

    let translation_lang = match language_mode {
        LanguageMode::AutoDetect => None,
        LanguageMode::Japanese => Some(Language::Japanese),
        LanguageMode::Chinese => Some(Language::Chinese),
        LanguageMode::English => Some(Language::Other("English".to_string())),
        LanguageMode::Spanish => Some(Language::Other("Spanish".to_string())),
    };

    // Convert characters if switching between Japanese and Chinese
    let converted_text = if is_all_cjk(text) {
        if let Some(ref lang) = translation_lang {
            convert_to_language(text, lang)
        } else {
            text.to_string()
        }
    } else {
        text.to_string()
    };

    let result = translator.translate_with_mode(&converted_text, translation_lang)?;

    Ok(DisplayContent {
        original_text: result.original_text,
        pronunciation: result.pronunciation,
        translation: result.translation,
    })
}

/// Guard to ensure IPC cleanup happens on exit
struct CleanupGuard;

impl Drop for CleanupGuard {
    fn drop(&mut self) {
        ipc::cleanup();
    }
}

/// Copy text to clipboard
fn copy_to_clipboard(text: &str) -> Result<()> {
    use arboard::Clipboard;

    let mut clipboard = Clipboard::new()
        .map_err(|e| anyhow::anyhow!("Failed to access clipboard: {}", e))?;

    clipboard.set_text(text)
        .map_err(|e| anyhow::anyhow!("Failed to set clipboard text: {}", e))?;

    Ok(())
}
