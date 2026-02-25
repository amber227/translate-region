use translate_region::ocr::{OcrProcessor, OcrResult};
use image::{ImageBuffer, Rgb, RgbImage};
use imageproc::drawing::draw_text_mut;
use ab_glyph::{FontRef, PxScale};

/// Create a test image with text rendered on it
fn create_test_image(text: &str, width: u32, height: u32) -> image::DynamicImage {
    let mut img: RgbImage = ImageBuffer::new(width, height);

    // Fill with white background
    for pixel in img.pixels_mut() {
        *pixel = Rgb([255u8, 255u8, 255u8]);
    }

    // Load a font for rendering (using default font)
    let font_data = include_bytes!("../fonts/NotoSansCJK-Regular.ttc");
    let font = FontRef::try_from_slice(font_data)
        .expect("Failed to load font");

    let scale = PxScale::from(48.0);
    let color = Rgb([0u8, 0u8, 0u8]);

    // Draw text in the center
    draw_text_mut(&mut img, color, 10, 10, scale, &font, text);

    image::DynamicImage::ImageRgb8(img)
}

#[test]
#[ignore] // Requires model download and network access
fn test_ocr_processor_initialization() {
    let processor = OcrProcessor::new();
    assert!(processor.is_ok(), "Failed to initialize OCR processor: {:?}", processor.err());
}

#[test]
#[ignore] // Requires model download and network access
fn test_ocr_simple_text() {
    let processor = OcrProcessor::new()
        .expect("Failed to create OCR processor");

    let image = create_test_image("Hello World", 400, 200);
    let result = processor.process_image(&image, None);

    assert!(result.is_ok(), "OCR processing failed: {:?}", result.err());

    let ocr_result = result.unwrap();
    println!("Detected text: '{}'", ocr_result.text);
    println!("Confidence: {:.2}", ocr_result.confidence);

    // Check that we got some text
    assert!(!ocr_result.text.is_empty(), "OCR returned empty text");
}

#[test]
#[ignore] // Requires model download, font, and network access
fn test_ocr_japanese_text() {
    let processor = OcrProcessor::new()
        .expect("Failed to create OCR processor");

    let image = create_test_image("こんにちは", 400, 200);
    let result = processor.process_image(&image, Some("jpn"));

    assert!(result.is_ok(), "OCR processing failed: {:?}", result.err());

    let ocr_result = result.unwrap();
    println!("Detected Japanese text: '{}'", ocr_result.text);
    println!("Confidence: {:.2}", ocr_result.confidence);

    assert!(!ocr_result.text.is_empty(), "OCR returned empty text");
}

#[test]
#[ignore] // Requires model download, font, and network access
fn test_ocr_chinese_text() {
    let processor = OcrProcessor::new()
        .expect("Failed to create OCR processor");

    let image = create_test_image("你好世界", 400, 200);
    let result = processor.process_image(&image, Some("chi_sim"));

    assert!(result.is_ok(), "OCR processing failed: {:?}", result.err());

    let ocr_result = result.unwrap();
    println!("Detected Chinese text: '{}'", ocr_result.text);
    println!("Confidence: {:.2}", ocr_result.confidence);

    assert!(!ocr_result.text.is_empty(), "OCR returned empty text");
}

#[test]
fn test_ocr_result_structure() {
    let result = OcrResult {
        text: "Test text".to_string(),
        is_vertical: false,
        confidence: 0.95,
    };

    assert_eq!(result.text, "Test text");
    assert!(!result.is_vertical);
    assert!((result.confidence - 0.95).abs() < 0.01);
}

#[test]
#[ignore] // Requires model download and network access
fn test_ocr_vertical_detection() {
    let processor = OcrProcessor::new()
        .expect("Failed to create OCR processor");

    // Tall image should be detected as vertical
    let image = create_test_image("縦書き", 200, 600);
    let result = processor.process_image(&image, None);

    assert!(result.is_ok());
    let ocr_result = result.unwrap();

    // Aspect ratio > 1.5 should trigger vertical detection
    assert!(ocr_result.is_vertical, "Tall image should be detected as vertical");
}

#[test]
#[ignore] // Requires model download and network access
fn test_ocr_performance_benchmark() {
    use std::time::Instant;

    let processor = OcrProcessor::new()
        .expect("Failed to create OCR processor");

    let image = create_test_image("Performance Test", 800, 600);

    let start = Instant::now();
    let result = processor.process_image(&image, None);
    let duration = start.elapsed();

    assert!(result.is_ok(), "OCR failed: {:?}", result.err());

    println!("OCR processing time: {:?}", duration);
    println!("Result: {:?}", result.unwrap());

    // Should complete within reasonable time (5 seconds)
    assert!(duration.as_secs() < 5, "OCR took too long: {:?}", duration);
}
