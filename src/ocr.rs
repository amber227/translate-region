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

    pub fn process_image(&self, image: &DynamicImage, language: Option<&str>) -> Result<OcrResult> {
        // Convert image to RGB format expected by Tesseract
        let rgb_image = image.to_rgb8();
        let (width, height) = rgb_image.dimensions();
        let raw_data = rgb_image.as_raw();

        // Simple vertical text detection based on image aspect ratio
        let is_vertical = height as f32 / width as f32 > 1.5;

        // Use provided language or default to multi-language
        let lang = language.unwrap_or("jpn+chi_sim+chi_tra+eng");

        // Try OCR with vertical text mode if detected
        let mut tess = Tesseract::new(None, Some(lang))
            .context("Failed to create Tesseract instance")?
            .set_frame(
                raw_data,
                width as i32,
                height as i32,
                3, // bytes per pixel (RGB)
                (width * 3) as i32, // bytes per line
            )
            .context("Failed to set image data")?
            .set_source_resolution(70); // Standard screen DPI

        // Set page segmentation mode for vertical text if needed
        if is_vertical {
            tess = tess.set_variable("tessedit_pageseg_mode", "6")?; // PSM 6: Assume a single uniform block of text
        }

        let mut tess = tess.recognize()
            .context("Failed to recognize text")?;

        // Get confidence (0-100 scale)
        let confidence = tess.mean_text_conf();

        // Get the text with position information if vertical
        let text = if is_vertical {
            let tsv = tess.get_tsv_text(0)
                .context("Failed to get TSV text")?;
            Self::reorder_vertical_text(&tsv)
        } else {
            tess.get_text()
                .context("Failed to get OCR text")?
        };

        Ok(OcrResult {
            text: Self::clean_ocr_text(&text, is_vertical),
            is_vertical,
            confidence: confidence as f32 / 100.0, // Convert to 0-1 scale
        })
    }

    /// Reorder vertical text from TSV output
    /// Vertical text in Japanese is read right-to-left, top-to-bottom
    fn reorder_vertical_text(tsv: &str) -> String {
        #[derive(Debug)]
        struct Word {
            text: String,
            x: i32,
            y: i32,
        }

        let mut words = Vec::new();

        // Parse TSV (skip header line)
        for line in tsv.lines().skip(1) {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 12 {
                continue;
            }

            // Get text from last column
            let text = fields[11].trim();
            if text.is_empty() {
                continue;
            }

            // Parse coordinates
            if let (Ok(x), Ok(y)) = (fields[6].parse::<i32>(), fields[7].parse::<i32>()) {
                words.push(Word {
                    text: text.to_string(),
                    x,
                    y,
                });
            }
        }

        if words.is_empty() {
            return String::new();
        }

        // First, sort all words by y-coordinate (top to bottom) to prepare for clustering
        words.sort_by_key(|w| w.y);

        // Group words into columns based on x-coordinate proximity
        // Characters in the same vertical column should have similar x values
        let mut columns: Vec<Vec<Word>> = Vec::new();
        let x_tolerance = 30; // pixels - characters within this distance are in the same column

        for word in words {
            // Find a column this word belongs to (similar x-coordinate)
            let column_idx = columns.iter().position(|col: &Vec<Word>| {
                if let Some(first) = col.first() {
                    (word.x - first.x).abs() < x_tolerance
                } else {
                    false
                }
            });

            if let Some(idx) = column_idx {
                columns[idx].push(word);
            } else {
                // Create a new column
                columns.push(vec![word]);
            }
        }

        // Sort columns by their average x-coordinate (right to left)
        columns.sort_by(|a, b| {
            let avg_x_a = a.iter().map(|w| w.x).sum::<i32>() / a.len() as i32;
            let avg_x_b = b.iter().map(|w| w.x).sum::<i32>() / b.len() as i32;
            avg_x_b.cmp(&avg_x_a) // Descending (right to left)
        });

        // Within each column, sort by y-coordinate (top to bottom)
        for column in &mut columns {
            column.sort_by_key(|w| w.y);
        }

        // Concatenate all columns
        columns
            .into_iter()
            .flat_map(|column| column.into_iter().map(|w| w.text))
            .collect::<Vec<_>>()
            .join("")
    }

    fn is_cjk_char(c: char) -> bool {
        matches!(c,
            '\u{4E00}'..='\u{9FFF}' | // CJK Unified Ideographs
            '\u{3400}'..='\u{4DBF}' | // CJK Unified Ideographs Extension A
            '\u{20000}'..='\u{2A6DF}' | // CJK Unified Ideographs Extension B
            '\u{2A700}'..='\u{2B73F}' | // CJK Unified Ideographs Extension C
            '\u{2B740}'..='\u{2B81F}' | // CJK Unified Ideographs Extension D
            '\u{2B820}'..='\u{2CEAF}' | // CJK Unified Ideographs Extension E
            '\u{F900}'..='\u{FAFF}' | // CJK Compatibility Ideographs
            '\u{2F800}'..='\u{2FA1F}' | // CJK Compatibility Ideographs Supplement
            '\u{3040}'..='\u{309F}' | // Hiragana
            '\u{30A0}'..='\u{30FF}' // Katakana
        )
    }

    /// Clean OCR text by removing unwanted spaces and newlines
    /// This assumes all text is part of a contiguous string
    fn clean_ocr_text(text: &str, _is_vertical: bool) -> String {
        let mut result = String::new();
        let chars: Vec<char> = text.chars().collect();

        for i in 0..chars.len() {
            let current = chars[i];

            // Skip whitespace (spaces, newlines, tabs) between CJK characters
            if current.is_whitespace() {
                let prev_is_cjk = i > 0 && Self::is_cjk_char(chars[i - 1]);
                let next_is_cjk = i < chars.len() - 1 && Self::is_cjk_char(chars[i + 1]);

                // Skip whitespace if both neighbors are CJK
                if prev_is_cjk && next_is_cjk {
                    continue;
                }

                // For non-CJK text, convert all whitespace to single space
                // Skip if previous char was already whitespace
                if i > 0 && !result.is_empty() && !result.chars().last().unwrap().is_whitespace() {
                    result.push(' ');
                }
                continue;
            }

            result.push(current);
        }

        result.trim().to_string()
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
        let result = processor.process_image(&dynamic_img, None);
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
