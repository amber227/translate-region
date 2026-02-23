use anyhow::Result;
use image::DynamicImage;
use std::sync::{mpsc, Arc};
use std::thread;
use translate_region::{
    screenshot,
    ocr::OcrProcessor,
    translation::TranslationService,
    display::{DisplayWindow, DisplayContent},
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

    // Step 4: Process the first image
    let content = process_image(&image, &ocr, &translator)?;

    // Step 5: Set up background processing for incoming images
    let (content_tx, content_rx) = mpsc::channel();

    // Clone Arc references for the processing thread
    let ocr_clone = Arc::clone(&ocr);
    let translator_clone = Arc::clone(&translator);

    thread::spawn(move || {
        for incoming_image in image_rx {
            println!("\n[Background] Received image from another instance");
            match process_image(&incoming_image, &ocr_clone, &translator_clone) {
                Ok(content) => {
                    println!("[Background] Processing complete, updating window");
                    let _ = content_tx.send(content);
                }
                Err(e) => eprintln!("[Background] Error processing image: {}", e),
            }
        }
    });

    // Step 6: Display results in floating window
    println!("Opening display window...");
    println!("(Press '+' to increase font size, '-' to decrease)");
    println!("(Close the window to exit)\n");

    let mut window = DisplayWindow::new()?;
    window.show(content, Some(content_rx))?;

    // Clean up when window closes
    drop(cleanup_guard);

    Ok(())
}

/// Process an image: OCR → Translation → DisplayContent
fn process_image(
    image: &DynamicImage,
    ocr: &OcrProcessor,
    translator: &TranslationService,
) -> Result<DisplayContent> {
    println!("Processing image...");

    let ocr_result = ocr.process_image(image)?;
    println!("  Detected text: '{}'", ocr_result.text);
    println!("  Confidence: {:.2}", ocr_result.confidence);

    println!("Translating...");
    let result = translator.translate(&ocr_result.text)?;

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

/// Guard to ensure IPC cleanup happens on exit
struct CleanupGuard;

impl Drop for CleanupGuard {
    fn drop(&mut self) {
        ipc::cleanup();
    }
}
