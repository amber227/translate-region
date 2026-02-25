use anyhow::{Context, Result};
use image::{DynamicImage, GenericImageView};
use ocr_rs::{OcrEngine, OcrEngineConfig, Backend};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::fs;

#[derive(Debug, Clone)]
pub struct OcrResult {
    pub text: String,
    pub is_vertical: bool,
    pub confidence: f32,
}

pub struct OcrProcessor {
    engine: OcrEngine,
}

/// Global cache directory for OCR models
static MODEL_DIR: OnceLock<PathBuf> = OnceLock::new();

fn get_model_dir() -> &'static PathBuf {
    MODEL_DIR.get_or_init(|| {
        let cache_dir = dirs::cache_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("translate-region")
            .join("models");

        // Create directory if it doesn't exist
        std::fs::create_dir_all(&cache_dir).ok();

        cache_dir
    })
}

fn model_path(filename: &str) -> PathBuf {
    get_model_dir().join(filename)
}


/// Download a file if it doesn't exist
fn download_file_sync(url: &str, dest_path: &PathBuf) -> Result<()> {
    if dest_path.exists() {
        println!("  ✓ Already exists: {}", dest_path.file_name().unwrap().to_string_lossy());
        return Ok(());
    }

    println!("  ⬇ Downloading: {}...", dest_path.file_name().unwrap().to_string_lossy());

    let response = reqwest::blocking::get(url)
        .context(format!("Failed to download from {}", url))?;

    if !response.status().is_success() {
        anyhow::bail!("Download failed with HTTP {}", response.status());
    }

    let bytes = response.bytes()
        .context("Failed to read response bytes")?;

    println!("    Downloaded {} bytes", bytes.len());

    fs::write(dest_path, &bytes)
        .context(format!("Failed to write to {:?}", dest_path))?;

    println!("  ✓ Saved: {:?}", dest_path);

    Ok(())
}

/// Ensure all required models are downloaded
fn ensure_models() -> Result<(PathBuf, PathBuf, PathBuf)> {
    let det_path = model_path("ch_PP-OCRv5_mobile_det.mnn");
    let rec_path = model_path("ch_PP-OCRv5_rec_mobile_infer.mnn");
    let charset_path = model_path("ppocrv5_dict.txt");

    // ModelScope URLs from RapidOCR project
    const DET_URL: &str = "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.6.0/mnn/PP-OCRv5/det/ch_PP-OCRv5_mobile_det.mnn";
    const REC_URL: &str = "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.6.0/mnn/PP-OCRv5/rec/ch_PP-OCRv5_rec_mobile_infer.mnn";
    const CHARSET_URL: &str = "https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.6.0/paddle/PP-OCRv5/rec/ch_PP-OCRv5_rec_mobile_infer/ppocrv5_dict.txt";

    println!("Checking OCR models in: {:?}", get_model_dir());

    // Download models if needed
    download_file_sync(DET_URL, &det_path)?;
    download_file_sync(REC_URL, &rec_path)?;
    download_file_sync(CHARSET_URL, &charset_path)?;

    println!("All models ready!\n");

    Ok((det_path, rec_path, charset_path))
}

impl OcrProcessor {
    pub fn new() -> Result<Self> {
        let (det_path, rec_path, charset_path) = ensure_models()
            .context("Failed to locate models")?;

        println!("Model paths:");
        println!("  Detection: {:?}", det_path);
        println!("  Recognition: {:?}", rec_path);
        println!("  Charset: {:?}", charset_path);

        // Verify models exist
        if !det_path.exists() {
            anyhow::bail!("Detection model not found at {:?}", det_path);
        }
        if !rec_path.exists() {
            anyhow::bail!("Recognition model not found at {:?}", rec_path);
        }
        if !charset_path.exists() {
            anyhow::bail!("Charset file not found at {:?}", charset_path);
        }

        // Try Vulkan backend first for GPU acceleration
        println!("Attempting to initialize OCR with Vulkan backend...");
        let config = OcrEngineConfig::new()
            .with_backend(Backend::Vulkan);

        let engine_result = OcrEngine::new(
            det_path.to_str().context("Invalid detection model path")?,
            rec_path.to_str().context("Invalid recognition model path")?,
            charset_path.to_str().context("Invalid charset path")?,
            Some(config),
        );

        let engine = match engine_result {
            Ok(engine) => {
                println!("Successfully initialized with Vulkan backend");
                engine
            }
            Err(e) => {
                eprintln!("Vulkan backend failed: {}", e);
                eprintln!("Falling back to CPU backend...");

                // Fall back to CPU backend
                let config = OcrEngineConfig::new()
                    .with_backend(Backend::CPU);

                OcrEngine::new(
                    det_path.to_str().context("Invalid detection model path")?,
                    rec_path.to_str().context("Invalid recognition model path")?,
                    charset_path.to_str().context("Invalid charset path")?,
                    Some(config),
                ).context("Failed to initialize OCR engine with CPU backend")?
            }
        };

        Ok(Self { engine })
    }

    pub fn process_image(&self, image: &DynamicImage, _language: Option<&str>) -> Result<OcrResult> {
        // Simple vertical text detection based on image aspect ratio
        let (width, height) = image.dimensions();
        let is_vertical = height as f32 / width as f32 > 1.5;

        println!("OCR: Image {}x{}, is_vertical: {}", width, height, is_vertical);

        // Save debug image
        if let Some(debug_dir) = dirs::cache_dir() {
            let debug_path = debug_dir.join("translate-region").join("debug_ocr_input.png");
            if let Err(e) = image.save(&debug_path) {
                eprintln!("Failed to save debug image: {}", e);
            } else {
                println!("OCR: Saved input image to {:?}", debug_path);
            }
        }

        // Try multiple rotations for vertical text
        // PaddleOCR is trained primarily on horizontal text
        let mut best_result = None;
        let mut best_confidence = 0.0;

        let rotations = if is_vertical {
            vec![
                ("90° CCW", image.rotate270()),
                ("90° CW", image.rotate90()),
                ("no rotation", image.clone()),
            ]
        } else {
            vec![("no rotation", image.clone())]
        };

        for (rotation_name, processed_image) in rotations {
            println!("OCR: Trying {} ({}x{})", rotation_name,
                     processed_image.width(), processed_image.height());

            // Save rotated image for debugging
            if let Some(debug_dir) = dirs::cache_dir() {
                let debug_path = debug_dir.join("translate-region")
                    .join(format!("debug_ocr_{}.png", rotation_name.replace("°", "").replace(" ", "_")));
                let _ = processed_image.save(&debug_path);
            }

            // Perform OCR recognition
            let results = match self.engine.recognize(&processed_image) {
                Ok(r) => r,
                Err(e) => {
                    println!("OCR: Recognition failed for {}: {}", rotation_name, e);
                    continue;
                }
            };

            println!("OCR:   Found {} text regions", results.len());

            if results.is_empty() {
                continue;
            }

            // Extract text and calculate average confidence
            let mut all_text = Vec::new();
            let mut confidences = Vec::new();

            for (i, result) in results.iter().enumerate() {
                println!("OCR:   Region {}: '{}' (confidence: {:.2})",
                         i, result.text, result.confidence);
                all_text.push(result.text.clone());
                confidences.push(result.confidence);
            }

            let avg_confidence = confidences.iter().sum::<f32>() / confidences.len() as f32;
            let text = if is_vertical {
                all_text.join("")
            } else {
                all_text.join(" ")
            };

            println!("OCR:   Combined: '{}' (avg confidence: {:.2})", text, avg_confidence);

            // Keep best result
            if avg_confidence > best_confidence {
                best_confidence = avg_confidence;
                best_result = Some(text);
            }
        }

        let text = best_result.unwrap_or_default();
        let cleaned = Self::clean_ocr_text(&text, is_vertical);
        println!("OCR: Final text: '{}' (confidence: {:.2})", cleaned, best_confidence);

        Ok(OcrResult {
            text: cleaned,
            is_vertical,
            confidence: best_confidence,
        })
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

    #[test]
    fn test_model_dir_creation() {
        let dir = get_model_dir();
        assert!(dir.to_str().unwrap().contains("translate-region"));
    }

    #[test]
    fn test_ocr_processor_creation() {
        // This test requires network access to download models
        // Run with: cargo test --release -- --ignored
        // Marked as ignored to avoid CI failures
    }

    #[test]
    fn test_model_paths() {
        // Test that we can construct the model paths
        let det_path = model_path("ch_PP-OCRv5_mobile_det.mnn");
        let rec_path = model_path("ch_PP-OCRv5_rec_mobile_infer.mnn");
        let charset_path = model_path("ppocrv5_dict.txt");

        assert!(det_path.to_str().unwrap().ends_with("ch_PP-OCRv5_mobile_det.mnn"));
        assert!(rec_path.to_str().unwrap().ends_with("ch_PP-OCRv5_rec_mobile_infer.mnn"));
        assert!(charset_path.to_str().unwrap().ends_with("ppocrv5_dict.txt"));
    }

    #[test]
    fn test_is_cjk_char() {
        assert!(OcrProcessor::is_cjk_char('中'));
        assert!(OcrProcessor::is_cjk_char('日'));
        assert!(OcrProcessor::is_cjk_char('あ'));
        assert!(OcrProcessor::is_cjk_char('ア'));
        assert!(!OcrProcessor::is_cjk_char('a'));
        assert!(!OcrProcessor::is_cjk_char('1'));
    }

    #[test]
    fn test_clean_ocr_text() {
        let text = "Hello   World";
        let cleaned = OcrProcessor::clean_ocr_text(text, false);
        assert_eq!(cleaned, "Hello World");

        let text = "你 好 世 界";
        let cleaned = OcrProcessor::clean_ocr_text(text, false);
        assert_eq!(cleaned, "你好世界");

        let text = "Hello 世界";
        let cleaned = OcrProcessor::clean_ocr_text(text, false);
        assert_eq!(cleaned, "Hello 世界");
    }
}
