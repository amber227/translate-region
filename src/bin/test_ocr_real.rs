use anyhow::{Context, Result};
use image::{DynamicImage, RgbaImage, Rgba};
use imageproc::drawing::draw_text_mut;
use ab_glyph::{Font, FontVec, PxScale};
use translate_region::ocr::OcrProcessor;
use std::fs;
use std::path::Path;

fn download_font_if_needed() -> Result<Vec<u8>> {
    // Try multiple font paths in order of preference
    let font_paths = [
        "/tmp/NotoSansCJKjp-Regular.otf",
        "/tmp/NotoSansCJK.ttf.ttc",
        "/tmp/NotoSansCJK.otf",
    ];

    for font_path in &font_paths {
        if Path::new(font_path).exists() {
            println!("Using existing font at {}", font_path);
            let data = fs::read(font_path)?;
            println!("Font file size: {} bytes", data.len());
            return Ok(data);
        }
    }

    println!("Noto Sans CJK font not found.");
    println!("\nThe TTC format may have issues. Try downloading the OTF format instead:");
    println!("\nOption 1 (Recommended - OTF format, Japanese subset):");
    println!("  wget -O /tmp/NotoSansCJKjp-Regular.otf \\");
    println!("    'https://github.com/googlefonts/noto-cjk/raw/main/Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf'");
    println!("\nOption 2 (TTC format - all CJK variants):");
    println!("  wget -O /tmp/NotoSansCJK.ttf.ttc \\");
    println!("    'https://github.com/googlefonts/noto-cjk/raw/main/Sans/Variable/OTC/NotoSansCJK-VF.ttf.ttc'");
    println!();

    anyhow::bail!("Font not found. Please download it first using one of the commands above.")
}

fn render_text(text: &str, font_data: &[u8]) -> Result<DynamicImage> {
    let width = 800;
    let height = 200;

    // Create white background
    let mut img = RgbaImage::from_pixel(width, height, Rgba([255u8, 255u8, 255u8, 255u8]));

    // Try to load font - Noto CJK is a TTC (TrueType Collection)
    // ab_glyph can handle TTC files
    let font = FontVec::try_from_vec(font_data.to_vec())
        .context("Failed to load font from TTC file")?;

    // Verify font has glyphs for our text
    let missing_glyphs: Vec<char> = text.chars()
        .filter(|&c| font.glyph_id(c) == ab_glyph::GlyphId(0) && c != ' ')
        .collect();

    if !missing_glyphs.is_empty() {
        println!("  Warning: Font missing glyphs for: {:?}", missing_glyphs);
    }

    let scale = PxScale::from(64.0);
    let text_color = Rgba([0u8, 0u8, 0u8, 255u8]);

    println!("  Rendering with font scale: {}, color: {:?}", scale.x, text_color);
    draw_text_mut(&mut img, text_color, 20, 60, scale, &font, text);

    // Verify something was drawn by checking if any pixels changed from white
    let mut pixels_changed = 0;
    for pixel in img.pixels() {
        if pixel[0] != 255 || pixel[1] != 255 || pixel[2] != 255 {
            pixels_changed += 1;
        }
    }

    println!("  Pixels changed from white: {}", pixels_changed);
    if pixels_changed == 0 {
        println!("  ⚠ Warning: No pixels were drawn! Text rendering may have failed.");
    }

    Ok(DynamicImage::ImageRgba8(img))
}

fn test_text(processor: &OcrProcessor, text: &str, font_data: &[u8]) -> Result<()> {
    println!("\n========================================");
    println!("Testing: {}", text);
    println!("========================================");

    // Render text to image
    let img = render_text(text, font_data)?;

    // Save test image
    let filename = format!("/tmp/ocr_test_{}.png",
        text.chars().take(5).collect::<String>().replace(" ", "_"));
    img.save(&filename)?;
    println!("Saved test image to: {}", filename);

    // Run OCR
    println!("Running OCR...");
    let start = std::time::Instant::now();
    let result = processor.process_image(&img, None)?;
    let duration = start.elapsed();

    println!("OCR completed in {:?}", duration);
    println!("Detected text: '{}'", result.text);
    println!("Expected text: '{}'", text);
    println!("Vertical: {}", result.is_vertical);
    println!("Confidence: {:.2}", result.confidence);

    // Check if any of the expected characters were detected
    let found_chars: Vec<char> = text.chars()
        .filter(|c| !c.is_whitespace() && result.text.contains(*c))
        .collect();

    println!("Matched characters: {:?}", found_chars);

    if !found_chars.is_empty() {
        println!("✓ OCR SUCCESS - Found {} characters", found_chars.len());
    } else if !result.text.is_empty() {
        println!("⚠ OCR detected something but didn't match expected text");
    } else {
        println!("✗ OCR detected no text");
    }

    Ok(())
}

fn main() -> Result<()> {
    println!("OCR Real Text Test");
    println!("==================\n");

    // Try to load font
    let font_data = match download_font_if_needed() {
        Ok(data) => data,
        Err(e) => {
            eprintln!("Error: {}", e);
            eprintln!("\nAlternatively, you can test with images you create manually.");
            eprintln!("Just place test images in /tmp/ and modify this test to load them.");
            return Ok(());
        }
    };

    println!("Font loaded successfully ({} bytes)\n", font_data.len());

    // Initialize OCR
    println!("Initializing OCR processor...");
    let processor = OcrProcessor::new()?;
    println!("OCR processor ready\n");

    // Test cases
    let test_cases = vec![
        ("Hello World", "English"),
        ("Hola Mundo", "Spanish"),
        ("Gracias", "Spanish"),
        ("你好", "Chinese"),
        ("这是中文", "Chinese"),
        ("こんにちは", "Japanese Hiragana"),
        ("ありがとう", "Japanese Hiragana"),
        ("日本語", "Japanese Kanji"),
    ];

    for (text, lang) in test_cases {
        println!("\nLanguage: {}", lang);
        match test_text(&processor, text, &font_data) {
            Ok(_) => {},
            Err(e) => {
                println!("Error testing '{}': {}", text, e);
            }
        }
    }

    println!("\n========================================");
    println!("Testing complete!");
    println!("========================================");
    println!("\nCheck /tmp/ocr_test_*.png files to see the rendered text images");

    Ok(())
}
