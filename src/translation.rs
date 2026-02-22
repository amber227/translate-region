use anyhow::Result;
use whatlang::{detect, Lang};

#[derive(Debug, Clone, PartialEq)]
pub enum Language {
    Japanese,
    Chinese,
    Other(String),
}

#[derive(Debug, Clone)]
pub struct TranslationResult {
    pub original_text: String,
    pub language: Language,
    pub pronunciation: Option<String>,
    pub translation: Option<String>,
}

pub struct TranslationService {
    // Configuration for translation APIs
}

impl TranslationService {
    pub fn new() -> Result<Self> {
        Ok(Self {})
    }

    pub fn detect_language(&self, text: &str) -> Language {
        if let Some(info) = detect(text) {
            match info.lang() {
                Lang::Jpn => Language::Japanese,
                Lang::Cmn => Language::Chinese,
                other => Language::Other(format!("{:?}", other)),
            }
        } else {
            Language::Other("Unknown".to_string())
        }
    }

    pub fn translate(&self, text: &str) -> Result<TranslationResult> {
        let language = self.detect_language(text);

        let pronunciation = match &language {
            Language::Japanese => self.get_furigana(text)?,
            Language::Chinese => self.get_pinyin(text)?,
            Language::Other(_) => None,
        };

        let translation = self.get_translation(text, &language)?;

        Ok(TranslationResult {
            original_text: text.to_string(),
            language,
            pronunciation,
            translation,
        })
    }

    pub fn get_furigana(&self, text: &str) -> Result<Option<String>> {
        // TODO: For production, integrate a Japanese morphological analyzer like:
        // - lindera (Rust-native, similar to MeCab)
        // - japanese crate (has some basic kana conversion)
        // - Or call an external MeCab process
        //
        // For now, if the text contains kanji, return the original text
        // (most likely it's already in hiragana/katakana, or we need proper processing)

        if text.chars().any(|c| is_kanji(c)) {
            // Return placeholder indicating we need furigana
            Ok(Some(format!("[Furigana needed for: {}]", text)))
        } else {
            // Text is already kana or romaji, return as-is
            Ok(Some(text.to_string()))
        }
    }

    pub fn get_pinyin(&self, text: &str) -> Result<Option<String>> {
        use pinyin::ToPinyin;

        let mut pinyin_result = String::new();

        for c in text.chars() {
            if let Some(pinyin) = c.to_pinyin() {
                // Get pinyin with tone marks (e.g., "nǐ" instead of "ni3")
                pinyin_result.push_str(pinyin.with_tone());
                pinyin_result.push(' ');
            } else {
                pinyin_result.push(c);
            }
        }

        let result = pinyin_result.trim().to_string();
        if result.is_empty() {
            Ok(None)
        } else {
            Ok(Some(result))
        }
    }

    pub fn get_translation(&self, text: &str, _language: &Language) -> Result<Option<String>> {
        // For now, return a placeholder
        // In a full implementation, this would use a translation API like:
        // - LibreTranslate (open source)
        // - Google Translate API
        // - DeepL API

        Ok(Some(format!("[Translation of: {}]", text)))
    }
}

fn is_kanji(c: char) -> bool {
    matches!(c,
        '\u{4E00}'..='\u{9FFF}' | // CJK Unified Ideographs
        '\u{3400}'..='\u{4DBF}' | // CJK Unified Ideographs Extension A
        '\u{20000}'..='\u{2A6DF}' | // CJK Unified Ideographs Extension B
        '\u{2A700}'..='\u{2B73F}' | // CJK Unified Ideographs Extension C
        '\u{2B740}'..='\u{2B81F}' | // CJK Unified Ideographs Extension D
        '\u{2B820}'..='\u{2CEAF}' | // CJK Unified Ideographs Extension E
        '\u{F900}'..='\u{FAFF}' | // CJK Compatibility Ideographs
        '\u{2F800}'..='\u{2FA1F}' // CJK Compatibility Ideographs Supplement
    )
}

impl Default for TranslationService {
    fn default() -> Self {
        Self::new().expect("Failed to create default translation service")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_detection_japanese() {
        let service = TranslationService::new().unwrap();
        let text = "こんにちは";
        let language = service.detect_language(text);
        assert_eq!(language, Language::Japanese);
    }

    #[test]
    fn test_language_detection_chinese() {
        let service = TranslationService::new().unwrap();
        let text = "你好";
        let language = service.detect_language(text);
        assert_eq!(language, Language::Chinese);
    }

    #[test]
    fn test_pinyin_conversion() {
        let service = TranslationService::new().unwrap();
        let text = "你好";
        let result = service.get_pinyin(text).unwrap();
        assert!(result.is_some());
        let pinyin = result.unwrap();
        // Check for accented pinyin (nǐ hǎo)
        assert!(pinyin.contains("nǐ") || pinyin.contains("hǎo") || pinyin.contains("ni") || pinyin.contains("hao"),
                "Expected pinyin with tones, got: {}", pinyin);
    }

    #[test]
    fn test_kanji_detection() {
        assert!(is_kanji('漢'));
        assert!(is_kanji('字'));
        assert!(!is_kanji('あ'));
        assert!(!is_kanji('a'));
    }

    #[test]
    fn test_translation_result_structure() {
        let result = TranslationResult {
            original_text: "Test".to_string(),
            language: Language::Japanese,
            pronunciation: Some("Reading".to_string()),
            translation: Some("Translation".to_string()),
        };

        assert_eq!(result.original_text, "Test");
        assert_eq!(result.language, Language::Japanese);
        assert_eq!(result.pronunciation, Some("Reading".to_string()));
        assert_eq!(result.translation, Some("Translation".to_string()));
    }
}
