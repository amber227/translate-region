use anyhow::{Context, Result};
use image::DynamicImage;
use tesseract::Tesseract;

#[derive(Debug, Clone)]
pub struct OcrResult {
    pub text: String,
    pub is_vertical: bool,
    pub confidence: f32,
}

pub struct OcrProcessor {
    // Tesseract is created per-use, no persistent state needed
}

impl OcrProcessor {
    pub fn new() -> Result<Self> {
        // Verify tesseract is available by creating a test instance
        Tesseract::new(None, Some("jpn+chi_sim+chi_tra+eng"))
            .context("Failed to initialize Tesseract. Make sure tesseract and language data (jpn, chi_sim, chi_tra, eng) are installed.")?;

        Ok(Self {})
    }

    pub fn process_image(&self, image: &DynamicImage) -> Result<OcrResult> {
        // Convert image to RGB format expected by Tesseract
        let rgb_image = image.to_rgb8();
        let (width, height) = rgb_image.dimensions();
        let raw_data = rgb_image.as_raw();

        // Create Tesseract instance with Japanese, Simplified Chinese, and Traditional Chinese
        let mut tess = Tesseract::new(None, Some("jpn+chi_sim+chi_tra+eng"))
            .context("Failed to create Tesseract instance")?
            .set_frame(
                raw_data,
                width as i32,
                height as i32,
                3, // bytes per pixel (RGB)
                (width * 3) as i32, // bytes per line
            )
            .context("Failed to set image data")?
            .set_source_resolution(70) // Standard screen DPI
            .recognize()
            .context("Failed to recognize text")?;

        // Get the text
        let text = tess.get_text()
            .context("Failed to get OCR text")?;

        // Get confidence (0-100 scale)
        let confidence = tess.mean_text_conf();

        // Simple vertical text detection based on image aspect ratio
        let is_vertical = height as f32 / width as f32 > 1.5;

        Ok(OcrResult {
            text: text.trim().to_string(),
            is_vertical,
            confidence: confidence as f32 / 100.0, // Convert to 0-1 scale
        })
    }
}

impl Default for OcrProcessor {
    fn default() -> Self {
        Self::new().expect("Failed to create default OCR processor")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};
    use std::time::Instant;

    #[test]
    fn test_ocr_processor_creation() {
        let result = OcrProcessor::new();
        assert!(result.is_ok(), "Failed to create OCR processor: {:?}", result.err());
    }

    #[test]
    fn test_ocr_performance_simple_image() {
        let processor = OcrProcessor::new().expect("Failed to create processor");

        // Create a simple test image
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(800, 600);
        let dynamic_img = DynamicImage::ImageRgb8(img);

        let start = Instant::now();
        let result = processor.process_image(&dynamic_img);
        let duration = start.elapsed();

        println!("OCR processing time: {:?}", duration);
        println!("OCR result: {:?}", result);

        assert!(
            duration.as_secs() < 5,
            "OCR took too long: {:?}",
            duration
        );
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
}
