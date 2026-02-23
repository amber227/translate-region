use anyhow::Result;
use translate_region::{
    screenshot,
    ocr::OcrProcessor,
    translation::TranslationService,
    display::{DisplayWindow, DisplayContent},
};

fn main() -> Result<()> {
    println!("Translate Region - Starting...\n");

    // Step 1: Select and capture screen region
    println!("Select a region to translate...");
    let region = screenshot::select_region()?;
    println!("Region selected: {}x{} at ({}, {})",
             region.width, region.height, region.x, region.y);

    let image = screenshot::capture_region(&region)?;
    println!("Screenshot captured: {}x{}\n", image.width(), image.height());

    // Step 2: Perform OCR on the captured region
    println!("Initializing OCR...");
    let ocr = OcrProcessor::new()?;
    println!("OCR initialized. Processing image...");

    let ocr_result = ocr.process_image(&image)?;
    println!("OCR complete!");
    println!("  Detected text: '{}'", ocr_result.text);
    println!("  Vertical text: {}", ocr_result.is_vertical);
    println!("  Confidence: {:.2}\n", ocr_result.confidence);

    // Step 3: Translate and get pronunciation
    println!("Translating...");
    let translator = TranslationService::new();

    let language = translator.detect_language(&ocr_result.text)?;
    println!("  Language: {}", language);

    let pronunciation = translator.get_pronunciation(&ocr_result.text, &language)?;
    let translation = translator.translate(&ocr_result.text, &language)?;

    println!("  Pronunciation: {}", pronunciation.as_deref().unwrap_or("N/A"));
    println!("  Translation: {}\n", translation);

    // Step 4: Display results in floating window
    println!("Opening display window...");
    println!("(Press '+' to increase font size, '-' to decrease)");
    println!("(Close the window to exit)\n");

    let content = DisplayContent {
        original_text: ocr_result.text,
        pronunciation,
        translation: Some(translation),
    };

    let mut window = DisplayWindow::new()?;
    window.show(content)?;

    Ok(())
}
