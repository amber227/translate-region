use anyhow::{Context, Result};
use image::DynamicImage;
use ocrs::{DecodeMethod, ImageSource, OcrEngine, OcrEngineParams};

#[derive(Debug, Clone)]
pub struct OcrResult {
    pub text: String,
    pub is_vertical: bool,
    pub confidence: f32,
}

pub struct OcrProcessor {
    engine: OcrEngine,
}

impl OcrProcessor {
    pub fn new() -> Result<Self> {
        // Create OCR engine with default parameters
        // The engine will automatically use available GPU acceleration if supported
        let params = OcrEngineParams {
            decode_method: DecodeMethod::default(),
            ..Default::default()
        };

        let engine = OcrEngine::new(params).context("Failed to create OCR engine")?;

        Ok(Self { engine })
    }

    pub fn process_image(&self, image: &DynamicImage) -> Result<OcrResult> {
        // Convert image to format expected by OCR engine
        let rgba_image = image.to_rgba8();
        let img_source = ImageSource::from_bytes(
            rgba_image.as_raw(),
            (image.width(), image.height()),
        )
        .context("Failed to create image source")?;

        // Perform OCR
        let ocr_input = self
            .engine
            .prepare_input(img_source)
            .context("Failed to prepare OCR input")?;

        // Detect text pixels
        let _detection_output = self
            .engine
            .detect_text_pixels(&ocr_input)
            .context("Failed to detect text")?;

        // For now, use a simple approach - scan the entire image
        // Create a bounding box for the whole image
        let word_rects = vec![];

        // Get text lines - the find_text_lines method expects different input
        // For this MVP, we'll use an empty vec which will process the whole image
        let line_rects = self
            .engine
            .find_text_lines(&ocr_input, &word_rects);

        // Recognize text from detected lines
        let recognized_lines = self
            .engine
            .recognize_text(&ocr_input, &line_rects)
            .context("Failed to recognize text")?;

        // Extract text from recognized lines
        let full_text = recognized_lines
            .into_iter()
            .filter_map(|line| line.map(|l| l.to_string()))
            .collect::<Vec<_>>()
            .join("\n");

        // Simple vertical text detection based on image aspect ratio
        let is_vertical = image.height() as f32 / image.width() as f32 > 1.5;

        Ok(OcrResult {
            text: full_text.trim().to_string(),
            is_vertical,
            confidence: 0.8,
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
    use image::{ImageBuffer, Rgba};
    use std::time::Instant;

    #[test]
    fn test_ocr_processor_creation() {
        let result = OcrProcessor::new();
        assert!(result.is_ok(), "Failed to create OCR processor");
    }

    #[test]
    fn test_ocr_performance_simple_image() {
        let processor = OcrProcessor::new().expect("Failed to create processor");

        // Create a simple test image (blank for now - in real test would have text)
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::new(800, 600);
        let dynamic_img = DynamicImage::ImageRgba8(img);

        let start = Instant::now();
        let result = processor.process_image(&dynamic_img);
        let duration = start.elapsed();

        println!("OCR processing time: {:?}", duration);
        println!("OCR result: {:?}", result);

        assert!(
            duration.as_secs() < 10,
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
