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
    println!("Translate Region - Starting...\n");

    // Step 1: Select and capture screen region
    println!("Select a region to translate...");
    let region = screenshot::select_region()?;
    println!("Region selected: {}x{} at ({}, {})",
             region.width, region.height, region.x, region.y);

    let image = screenshot::capture_region(region)?;
    println!("Screenshot captured: {}x{}\n", image.width(), image.height());

    // Step 2: Check if an existing instance is running BEFORE initializing OCR
    if ipc::send_to_existing_instance(&image)? {
        println!("Sent image to existing instance for processing. Exiting.");
        return Ok(());
    }

    // No existing instance - we are the first one
    println!("Starting new instance...");

    // Set up cleanup handler
    let cleanup_guard = CleanupGuard;

    // Start IPC server to receive images from future instances
    let image_rx = ipc::start_ipc_server()?;

    // Step 3: Initialize OCR and translation (only happens once - in first instance!)
    println!("Initializing OCR...");
    let ocr = Arc::new(OcrProcessor::new()?);
    println!("OCR initialized.");

    println!("Initializing translator...");
    let translator = Arc::new(TranslationService::new()?);
    println!("Translator initialized.\n");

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
                println!("\n[Background] Re-translation requested for mode: {}", new_mode.to_string());

                // Update language mode
                *language_mode_clone.lock().unwrap() = new_mode;

                match process_text(&text, &translator_clone, new_mode) {
                    Ok(content) => {
                        println!("[Background] Re-translation complete, updating window");
                        let _ = content_tx_clone.send(content);
                    }
                    Err(e) => eprintln!("[Background] Error re-translating text: {}", e),
                }
            }

            // Check for language mode updates (non-blocking)
            while let Ok(new_mode) = mode_rx.try_recv() {
                *language_mode_clone.lock().unwrap() = new_mode;
                println!("[Background] Language mode updated to: {}", new_mode.to_string());
            }

            // Check for incoming images (blocking)
            if let Ok(incoming_image) = image_rx.try_recv() {
                println!("\n[Background] Received image from another instance");

                let current_mode = *language_mode_clone.lock().unwrap();
                match process_image(&incoming_image, &ocr_clone, &translator_clone, current_mode) {
                    Ok(content) => {
                        println!("[Background] Processing complete, updating window");
                        let _ = content_tx_clone.send(content);
                    }
                    Err(e) => eprintln!("[Background] Error processing image: {}", e),
                }
            }

            // Small sleep to avoid busy-waiting
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });

    // Step 6: Display results in floating window
    println!("Opening display window...");
    println!("(Press 'c' to change language mode, '+/-' for font size, 'j/k' for history)");
    println!("(Close the window to exit)\n");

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
    println!("Processing image with mode: {}...", language_mode.to_string());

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
    println!("  Detected text: '{}'", ocr_result.text);
    println!("  Confidence: {:.2}", ocr_result.confidence);

    // Check if no text was recognized
    if ocr_result.text.trim().is_empty() {
        println!("  No text recognized");
        return Ok(DisplayContent {
            original_text: "No text recognized".to_string(),
            pronunciation: None,
            translation: None,
        });
    }

    // Copy OCR'd text to clipboard
    if let Err(e) = copy_to_clipboard(&ocr_result.text) {
        eprintln!("  Warning: Failed to copy to clipboard: {}", e);
    } else {
        println!("  Copied to clipboard");
    }

    println!("Translating...");
    let result = translator.translate_with_mode(&ocr_result.text, translation_lang)?;

    let language_str = match &result.language {
        translate_region::translation::Language::Japanese => "Japanese",
        translate_region::translation::Language::Chinese => "Chinese",
        translate_region::translation::Language::Other(s) => s.as_str(),
    };

    println!("  Language: {}", language_str);
    println!("  Pronunciation: {}", result.pronunciation.as_deref().unwrap_or("N/A"));
    println!("  Translation: {}", result.translation.as_deref().unwrap_or("N/A"));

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

    println!("Re-translating text with mode: {}...", language_mode.to_string());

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

    println!("  Text: '{}' → '{}'", text, converted_text);

    let result = translator.translate_with_mode(&converted_text, translation_lang)?;

    let language_str = match &result.language {
        Language::Japanese => "Japanese",
        Language::Chinese => "Chinese",
        Language::Other(s) => s.as_str(),
    };

    println!("  Language: {}", language_str);
    println!("  Pronunciation: {}", result.pronunciation.as_deref().unwrap_or("N/A"));
    println!("  Translation: {}", result.translation.as_deref().unwrap_or("N/A"));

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
