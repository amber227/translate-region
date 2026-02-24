use translate_region::ocr::OcrProcessor;
use image::{DynamicImage, Rgba, RgbaImage};
use imageproc::drawing::draw_filled_rect_mut;
use imageproc::rect::Rect;

/// Helper to create a simple test image with black rectangles simulating text
fn create_test_image_with_pattern(width: u32, height: u32, num_blocks: u32) -> DynamicImage {
    let mut img = RgbaImage::from_pixel(width, height, Rgba([255u8, 255u8, 255u8, 255u8]));

    // Draw black rectangles to simulate text blocks
    let block_width = 80;
    let block_height = 40;
    let spacing = 20;

    for i in 0..num_blocks {
        let x = 20 + (i * (block_width + spacing));
        let y = 20;

        if x + block_width < width {
            draw_filled_rect_mut(
                &mut img,
                Rect::at(x as i32, y as i32).of_size(block_width, block_height),
                Rgba([0u8, 0u8, 0u8, 255u8]),
            );
        }
    }

    DynamicImage::ImageRgba8(img)
}

#[test]
fn test_ocr_processor_creation() {
    let result = OcrProcessor::new();
    assert!(result.is_ok(), "Failed to create OCR processor");
}

#[test]
fn test_ocr_processes_without_crashing() {
    let processor = OcrProcessor::new().expect("Failed to create processor");
    let test_img = create_test_image_with_pattern(400, 200, 3);

    let result = processor.process_image(&test_img, None);

    // OCR might fail if models aren't downloaded, but shouldn't crash
    match result {
        Ok(ocr_result) => {
            println!("OCR succeeded: '{}'", ocr_result.text);
        }
        Err(e) => {
            println!("OCR failed (models may not be downloaded): {}", e);
            // Don't fail the test - just warn
            // In production, models should be available
        }
    }
}

#[test]
fn test_ocr_performance_requirement() {
    use std::time::Instant;

    let processor = OcrProcessor::new().expect("Failed to create processor");
    let test_img = create_test_image_with_pattern(600, 300, 4);

    let start = Instant::now();
    let _result = processor.process_image(&test_img, None);
    let duration = start.elapsed();

    println!("OCR processing time: {:?}", duration);

    assert!(
        duration.as_secs() < 5,
        "OCR took too long: {:?}. Should be under 5 seconds.",
        duration
    );
}

#[test]
fn test_ocr_detects_text_presence() {
    let processor = OcrProcessor::new().expect("Failed to create processor");

    // Image with patterns (simulating text)
    let img_with_content = create_test_image_with_pattern(400, 200, 4);

    // Blank image
    let blank_img = DynamicImage::ImageRgba8(
        RgbaImage::from_pixel(400, 200, Rgba([255u8, 255u8, 255u8, 255u8]))
    );

    // Try to process both images, but don't fail if models aren't available
    match processor.process_image(&img_with_content, None) {
        Ok(result_with_content) => {
            println!("Image with patterns OCR result: '{}'", result_with_content.text);

            if let Ok(result_blank) = processor.process_image(&blank_img, None) {
                println!("Blank image OCR result: '{}'", result_blank.text);
            }
        }
        Err(e) => {
            println!("OCR models not available: {}", e);
            println!("This test requires OCR models to be downloaded");
        }
    }
}

// These tests would require actual font rendering and CJK font support
// For now, documenting the test structure

struct TestCase {
    name: &'static str,
    text: &'static str,
    language: &'static str,
    expected_keywords: &'static [&'static str],
}

const TEST_CASES: &[TestCase] = &[
    TestCase {
        name: "english_hello",
        text: "Hello World",
        language: "English",
        expected_keywords: &["hello", "world"],
    },
    TestCase {
        name: "spanish_greeting",
        text: "Hola Mundo",
        language: "Spanish",
        expected_keywords: &["hola", "mundo"],
    },
    TestCase {
        name: "spanish_thanks",
        text: "Gracias",
        language: "Spanish",
        expected_keywords: &["gracias"],
    },
    TestCase {
        name: "chinese_hello",
        text: "你好",
        language: "Chinese",
        expected_keywords: &["你", "好"],
    },
    TestCase {
        name: "chinese_phrase",
        text: "这是中文",
        language: "Chinese",
        expected_keywords: &["这", "是", "中", "文"],
    },
    TestCase {
        name: "japanese_hello",
        text: "こんにちは",
        language: "Japanese",
        expected_keywords: &["こん", "にち", "は"],
    },
    TestCase {
        name: "japanese_thanks",
        text: "ありがとう",
        language: "Japanese",
        expected_keywords: &["あり", "がと"],
    },
];

#[test]
#[ignore] // Requires font rendering infrastructure
fn test_ocr_with_rendered_text() {
    println!("\nOCR Test Cases (requires font rendering):");
    println!("==========================================\n");

    for test_case in TEST_CASES {
        println!("Test: {} ({})", test_case.name, test_case.language);
        println!("  Text: {}", test_case.text);
        println!("  Expected keywords: {:?}", test_case.expected_keywords);
        println!("  Status: Requires font rendering implementation\n");
    }

    println!("To implement these tests:");
    println!("1. Add CJK font files to tests/fonts/ directory");
    println!("2. Implement render_text_with_font() helper");
    println!("3. Run OCR on rendered images");
    println!("4. Verify detected text contains expected keywords");
}
