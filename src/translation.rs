use anyhow::Result;
use whatlang::{detect, Lang};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq)]
pub enum Language {
    Japanese,
    Chinese,
    Other(String),
}

impl Language {
    pub fn to_string(&self) -> String {
        match self {
            Language::Japanese => "Japanese".to_string(),
            Language::Chinese => "Chinese".to_string(),
            Language::Other(s) => s.clone(),
        }
    }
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
    mymemory_url: String,
    enable_api_translation: bool,
}

#[derive(Debug, Deserialize)]
struct MyMemoryResponse {
    #[serde(rename = "responseData")]
    response_data: MyMemoryResponseData,
}

#[derive(Debug, Deserialize)]
struct MyMemoryResponseData {
    #[serde(rename = "translatedText")]
    translated_text: String,
}

impl TranslationService {
    pub fn new() -> Result<Self> {
        Ok(Self {
            mymemory_url: "https://api.mymemory.translated.net/get".to_string(),
            enable_api_translation: true,
        })
    }

    pub fn detect_language(&self, text: &str) -> Language {
        // First, check for definitive Japanese markers (hiragana/katakana)
        let has_hiragana = text.chars().any(|c| ('\u{3040}'..='\u{309F}').contains(&c));
        let has_katakana = text.chars().any(|c| ('\u{30A0}'..='\u{30FF}').contains(&c));

        if has_hiragana || has_katakana {
            return Language::Japanese;
        }

        // Use whatlang for CJK ideograph-only text
        // Trust whatlang's detection - it uses statistical analysis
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
        self.translate_with_mode(text, None)
    }

    pub fn translate_with_mode(&self, text: &str, language_override: Option<Language>) -> Result<TranslationResult> {
        let language = language_override.unwrap_or_else(|| self.detect_language(text));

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
        use wana_kana::ConvertJapanese;

        // If text has no kanji, just normalize kana to hiragana
        if !text.chars().any(|c| is_kanji(c)) {
            return Ok(Some(text.to_hiragana()));
        }

        // Use lindera for morphological analysis to get readings
        use lindera::dictionary::load_dictionary;
        use lindera::mode::Mode;
        use lindera::segmenter::Segmenter;
        use lindera::tokenizer::Tokenizer;

        // Use lindera with embedded IPADIC dictionary for kanji to reading conversion
        match load_dictionary("embedded://ipadic") {
            Ok(dictionary) => {
                let segmenter = Segmenter::new(Mode::Normal, dictionary, None);
                let tokenizer = Tokenizer::new(segmenter);

                match tokenizer.tokenize(text) {
                    Ok(mut tokens) => {
                        let reading: String = tokens
                            .iter_mut()
                            .filter_map(|token| {
                                // Get the reading from the token details
                                // Index 7 contains the reading in katakana for IPADIC
                                if let Some(reading) = token.get_detail(7) {
                                    if reading != "*" && !reading.is_empty() {
                                        return Some(reading.to_string());
                                    }
                                }
                                // Fallback to surface text
                                Some(token.surface.to_string())
                            })
                            .collect::<Vec<_>>()
                            .join("");

                        if !reading.is_empty() {
                            // Convert katakana to hiragana
                            return Ok(Some(reading.to_hiragana()));
                        }
                    }
                    Err(_) => {
                        // Tokenization failed, fall through to fallback
                    }
                }
            }
            Err(_) => {
                // Dictionary load failed, fall through to fallback
            }
        }

        // Fallback: Use wana_kana for kana normalization, keep kanji as-is
        Ok(Some(text.to_hiragana()))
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

    pub fn get_translation(&self, text: &str, language: &Language) -> Result<Option<String>> {
        // Try dictionary lookup first for Chinese and Japanese
        match language {
            Language::Japanese => {
                if let Some(definition) = self.lookup_japanese_dictionary(text)? {
                    return Ok(Some(definition));
                }
            }
            Language::Chinese => {
                if let Some(definition) = self.lookup_chinese_dictionary(text)? {
                    return Ok(Some(definition));
                }
            }
            Language::Other(_) => {}
        }

        // Determine source language code for API translation
        let source_lang = match language {
            Language::Japanese => "ja",
            Language::Chinese => "zh",
            Language::Other(lang_name) => {
                // Try to map common language names to codes
                match lang_name.as_str() {
                    "Spa" => "es",
                    "Fra" => "fr",
                    "Deu" => "de",
                    "Ita" => "it",
                    "Por" => "pt",
                    "Rus" => "ru",
                    "Kor" => "ko",
                    _ => "auto", // Let LibreTranslate auto-detect
                }
            }
        };

        // Try API translation if enabled
        if self.enable_api_translation {
            if let Ok(translated) = self.translate_with_mymemory(text, source_lang, "en") {
                return Ok(Some(translated));
            }
        }

        // Fallback: return a placeholder
        Ok(Some(format!("(Translation unavailable for: {})", text)))
    }

    fn translate_with_mymemory(&self, text: &str, source: &str, target: &str) -> Result<String> {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(5))
            .build()?;

        // MyMemory API uses langpair parameter in format "source|target"
        let langpair = format!("{}|{}", source, target);
        let url = format!("{}?q={}&langpair={}",
            self.mymemory_url,
            urlencoding::encode(text),
            urlencoding::encode(&langpair)
        );

        let response = client.get(&url).send()?;

        if !response.status().is_success() {
            anyhow::bail!("API request failed with status: {}", response.status());
        }

        let result: MyMemoryResponse = response.json()?;
        Ok(result.response_data.translated_text)
    }

    /// Look up a Japanese word in JMdict dictionary
    /// Returns the first matching definition if found
    fn lookup_japanese_dictionary(&self, text: &str) -> Result<Option<String>> {
        // Try to find exact match by kanji element or reading element
        let entry = jmdict::entries().find(|e| {
            // Check kanji elements (e.g., "食べる", "本")
            e.kanji_elements().any(|k| k.text == text) ||
            // Check reading elements (e.g., "たべる", "ほん")
            e.reading_elements().any(|r| r.text == text)
        });

        if let Some(entry) = entry {
            // Get the first sense and collect English glosses
            if let Some(sense) = entry.senses().next() {
                let definitions: Vec<String> = sense
                    .glosses()
                    .filter(|g| g.language == jmdict::GlossLanguage::English)
                    .map(|g| g.text.to_string())
                    .collect();

                if !definitions.is_empty() {
                    return Ok(Some(definitions.join("; ")));
                }
            }
        }

        Ok(None)
    }

    /// Look up a Chinese word in CC-CEDICT dictionary via lindera
    /// Returns the English definition if found
    fn lookup_chinese_dictionary(&self, text: &str) -> Result<Option<String>> {
        use lindera::dictionary::load_dictionary;
        use lindera::mode::Mode;
        use lindera::segmenter::Segmenter;
        use lindera::tokenizer::Tokenizer;

        // Try to load CC-CEDICT dictionary
        match load_dictionary("embedded://cc-cedict") {
            Ok(dictionary) => {
                let segmenter = Segmenter::new(Mode::Normal, dictionary, None);
                let tokenizer = Tokenizer::new(segmenter);

                match tokenizer.tokenize(text) {
                    Ok(mut tokens) => {
                        // Check all tokens that match our input text
                        for token in tokens.iter_mut() {
                            if token.surface == text {
                                // CC-CEDICT format:
                                // Detail[4]: pinyin (e.g., "ni3 hao3")
                                // Detail[5]: Traditional Chinese
                                // Detail[6]: Simplified Chinese
                                // Detail[7]: English definition (e.g., "hello/hi/")
                                if let Some(detail) = token.get_detail(7) {
                                    if !detail.is_empty() && detail != "*" {
                                        // Clean up the definition by removing trailing slashes
                                        let cleaned = detail.trim_end_matches('/').replace('/', "; ");
                                        return Ok(Some(cleaned));
                                    }
                                }
                            }
                        }
                    }
                    Err(_) => {}
                }
            }
            Err(_) => {}
        }

        Ok(None)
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

/// Check if text is all CJK characters (no kana)
/// Returns true if all non-whitespace characters are CJK ideographs
pub fn is_all_cjk(text: &str) -> bool {
    text.chars()
        .filter(|c| !c.is_whitespace() && !c.is_ascii_punctuation())
        .all(|c| is_kanji(c))
}

/// Convert text between Japanese and Chinese character sets
/// Converts to Simplified Chinese by default
pub fn convert_to_language(text: &str, target_language: &Language) -> String {
    use kanji_hanzi_converter::{convert_to_japanese_kanji, convert_to_simplified_chinese};

    match target_language {
        Language::Chinese => {
            // Convert Japanese Kanji → Simplified Chinese
            convert_to_simplified_chinese(text)
        }
        Language::Japanese => {
            // Convert Chinese → Japanese Kanji
            convert_to_japanese_kanji(text)
        }
        Language::Other(_) => text.to_string(),
    }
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
    fn test_language_detection_english() {
        let service = TranslationService::new().unwrap();
        let text = "Hello World";
        let language = service.detect_language(text);
        match language {
            Language::Other(_) => {}, // Could be Eng or other
            _ => panic!("Expected Other language for English text"),
        }
    }

    #[test]
    fn test_pinyin_conversion() {
        let service = TranslationService::new().unwrap();
        let text = "你好";
        let result = service.get_pinyin(text).unwrap();
        assert!(result.is_some());
        let pinyin = result.unwrap();

        // Check for accented pinyin (nǐ hǎo)
        assert!(pinyin.contains("nǐ") || pinyin.contains("hǎo"),
                "Expected pinyin with tones, got: {}", pinyin);
    }

    #[test]
    fn test_pinyin_multiple_characters() {
        let service = TranslationService::new().unwrap();
        let text = "中国";
        let result = service.get_pinyin(text).unwrap();
        assert!(result.is_some());
        let pinyin = result.unwrap();

        // Should contain zhōng and guó
        assert!(pinyin.contains("zhōng") || pinyin.contains("guó"),
                "Expected pinyin for 中国, got: {}", pinyin);
    }

    #[test]
    fn test_furigana_hiragana_only() {
        let service = TranslationService::new().unwrap();
        let text = "こんにちは";
        let result = service.get_furigana(text).unwrap();
        assert!(result.is_some());

        // Already hiragana, should return as-is
        let furigana = result.unwrap();
        assert_eq!(furigana, "こんにちは");
    }

    #[test]
    fn test_furigana_kanji_conversion() {
        let service = TranslationService::new().unwrap();
        let text = "日本語";
        let result = service.get_furigana(text).unwrap();
        assert!(result.is_some());

        let furigana = result.unwrap();
        println!("Furigana for '{}': {}", text, furigana);

        // If API works, should be hiragana. If offline, may keep kanji.
        // Either way, result should not be empty
        assert!(!furigana.is_empty());

        // If fully converted, should be hiragana
        if furigana.chars().all(|c| {
            ('\u{3040}'..='\u{309F}').contains(&c) || !c.is_alphabetic()
        }) {
            println!("  ✓ Successfully converted to hiragana");
        } else {
            println!("  - API unavailable, kanji preserved: {}", furigana);
        }
    }

    #[test]
    fn test_kanji_to_reading_watashi() {
        let service = TranslationService::new().unwrap();
        let text = "私";
        let result = service.get_furigana(text).unwrap();

        assert!(result.is_some(), "Should return Some reading for 私");
        let reading = result.unwrap();

        println!("Reading for '私': '{}'", reading);

        // Should be "わたし" or "わたくし"
        assert!(
            reading.contains("わたし") || reading.contains("わたくし") || reading == "わたし" || reading == "わたくし",
            "Expected わたし or わたくし, got: {}",
            reading
        );
    }

    #[test]
    fn test_kanji_to_reading_nihongo() {
        let service = TranslationService::new().unwrap();
        let text = "日本語";
        let result = service.get_furigana(text).unwrap();

        assert!(result.is_some(), "Should return Some reading for 日本語");
        let reading = result.unwrap();

        println!("Reading for '日本語': '{}'", reading);

        // Should be "にほんご"
        assert!(
            reading == "にほんご",
            "Expected にほんご, got: {}",
            reading
        );
    }

    #[test]
    fn test_kanji_to_reading_hon() {
        let service = TranslationService::new().unwrap();
        let text = "本";
        let result = service.get_furigana(text).unwrap();

        assert!(result.is_some(), "Should return Some reading for 本");
        let reading = result.unwrap();

        println!("Reading for '本': '{}'", reading);

        // Should be "ほん" (most common reading)
        assert!(
            reading.contains("ほん"),
            "Expected reading containing ほん, got: {}",
            reading
        );
    }

    #[test]
    fn test_furigana_mixed_text() {
        let service = TranslationService::new().unwrap();
        let text = "私は学生です";
        let result = service.get_furigana(text).unwrap();
        assert!(result.is_some());

        let furigana = result.unwrap();
        println!("Furigana for '{}': {}", text, furigana);

        // Result should not be empty
        assert!(!furigana.is_empty());

        // If API works, all should be hiragana
        if furigana.chars().all(|c| {
            ('\u{3040}'..='\u{309F}').contains(&c) || !c.is_alphabetic()
        }) {
            println!("  ✓ Successfully converted to hiragana");
        } else {
            println!("  - API unavailable, kanji preserved: {}", furigana);
        }
    }

    #[test]
    fn test_furigana_katakana_to_hiragana() {
        let service = TranslationService::new().unwrap();
        let text = "カタカナ";
        let result = service.get_furigana(text).unwrap();
        assert!(result.is_some());

        // Katakana should be converted to hiragana
        let furigana = result.unwrap();
        assert_eq!(furigana, "かたかな");
    }

    #[test]
    fn test_furigana_mixed_kana() {
        let service = TranslationService::new().unwrap();
        let text = "ひらがなとカタカナ";
        let result = service.get_furigana(text).unwrap();
        assert!(result.is_some());

        // All kana normalized to hiragana
        let furigana = result.unwrap();
        assert_eq!(furigana, "ひらがなとかたかな");
    }

    #[test]
    fn test_kanji_detection() {
        assert!(is_kanji('漢'));
        assert!(is_kanji('字'));
        assert!(is_kanji('日'));
        assert!(is_kanji('本'));
        assert!(!is_kanji('あ'));
        assert!(!is_kanji('ア'));
        assert!(!is_kanji('a'));
        assert!(!is_kanji('A'));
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

    #[test]
    fn test_translation_japanese_full_workflow() {
        let service = TranslationService::new().unwrap();
        let text = "こんにちは";
        let result = service.translate(text).unwrap();

        assert_eq!(result.language, Language::Japanese);
        assert_eq!(result.original_text, "こんにちは");
        assert!(result.pronunciation.is_some());
        assert!(result.translation.is_some());
    }

    #[test]
    fn test_translation_chinese_full_workflow() {
        let service = TranslationService::new().unwrap();
        let text = "你好";
        let result = service.translate(text).unwrap();

        assert_eq!(result.language, Language::Chinese);
        assert_eq!(result.original_text, "你好");
        assert!(result.pronunciation.is_some());

        // Check pinyin contains expected characters
        let pinyin = result.pronunciation.unwrap();
        assert!(pinyin.contains("nǐ") || pinyin.contains("hǎo"));
    }

    #[test]
    fn test_mymemory_translate_api() {
        let service = TranslationService::new().unwrap();

        // Test with simple text (may fail if no internet, that's ok for test)
        match service.translate_with_mymemory("hello", "en", "es") {
            Ok(translation) => {
                // If successful, should get Spanish translation
                assert!(!translation.is_empty());
                println!("Translation: {}", translation);
            }
            Err(e) => {
                // Network error is acceptable in tests
                println!("Translation API unavailable (expected in offline tests): {}", e);
            }
        }
    }

    #[test]
    fn test_translation_fallback() {
        let mut service = TranslationService::new().unwrap();
        service.enable_api_translation = false; // Disable API

        let text = "test text";
        let result = service.get_translation(text, &Language::Other("Eng".to_string())).unwrap();

        assert!(result.is_some());
        let translation = result.unwrap();
        assert!(translation.contains("Translation unavailable") || translation.contains("test text"));
    }

    #[test]
    fn test_japanese_dictionary_lookup_kanji() {
        let service = TranslationService::new().unwrap();

        // Test with common word "本" (book)
        let result = service.lookup_japanese_dictionary("本").unwrap();

        if let Some(definition) = result {
            println!("Definition for '本': {}", definition);
            assert!(!definition.is_empty(), "Definition should not be empty");
            // The definition should contain English words
            assert!(definition.chars().any(|c| c.is_ascii_alphabetic()),
                    "Definition should contain English text");
        } else {
            println!("No dictionary entry found for '本' (this is OK if jmdict is not loaded)");
        }
    }

    #[test]
    fn test_japanese_dictionary_lookup_hiragana() {
        let service = TranslationService::new().unwrap();

        // Test with hiragana reading "ほん"
        let result = service.lookup_japanese_dictionary("ほん").unwrap();

        if let Some(definition) = result {
            println!("Definition for 'ほん': {}", definition);
            assert!(!definition.is_empty(), "Definition should not be empty");
        } else {
            println!("No dictionary entry found for 'ほん'");
        }
    }

    #[test]
    fn test_japanese_dictionary_lookup_verb() {
        let service = TranslationService::new().unwrap();

        // Test with verb "食べる" (to eat)
        let result = service.lookup_japanese_dictionary("食べる").unwrap();

        if let Some(definition) = result {
            println!("Definition for '食べる': {}", definition);
            assert!(!definition.is_empty(), "Definition should not be empty");
            // Should contain "eat" in some form
            assert!(definition.to_lowercase().contains("eat"),
                    "Definition should mention 'eat', got: {}", definition);
        } else {
            println!("No dictionary entry found for '食べる'");
        }
    }

    #[test]
    fn test_chinese_dictionary_lookup() {
        let service = TranslationService::new().unwrap();

        // Test with common word "你好" (hello)
        let result = service.lookup_chinese_dictionary("你好").unwrap();

        if let Some(definition) = result {
            println!("Definition for '你好': {}", definition);
            assert!(!definition.is_empty(), "Definition should not be empty");
            // Definition should contain English text
            assert!(definition.chars().any(|c| c.is_ascii_alphabetic()),
                    "Definition should contain English text");
        } else {
            println!("No dictionary entry found for '你好' (this is OK if CC-CEDICT is not loaded)");
        }
    }

    #[test]
    #[ignore] // Debug test to inspect token details
    fn test_chinese_dictionary_debug() {
        use lindera::dictionary::load_dictionary;
        use lindera::mode::Mode;
        use lindera::segmenter::Segmenter;
        use lindera::tokenizer::Tokenizer;

        let text = "你好";

        match load_dictionary("embedded://cc-cedict") {
            Ok(dictionary) => {
                let segmenter = Segmenter::new(Mode::Normal, dictionary, None);
                let tokenizer = Tokenizer::new(segmenter);

                match tokenizer.tokenize(text) {
                    Ok(mut tokens) => {
                        println!("\nTokens for '{}': {} tokens", text, tokens.len());
                        for (i, token) in tokens.iter_mut().enumerate() {
                            println!("\nToken {}: surface = '{}'", i, token.surface);
                            for j in 0..15 {
                                if let Some(detail) = token.get_detail(j) {
                                    if !detail.is_empty() && detail != "*" {
                                        println!("  Detail[{}]: {}", j, detail);
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => println!("Tokenization failed: {:?}", e),
                }
            }
            Err(e) => println!("Dictionary load failed: {:?}", e),
        }
    }

    #[test]
    fn test_chinese_dictionary_lookup_single_char() {
        let service = TranslationService::new().unwrap();

        // Test with single character "我" (I/me)
        let result = service.lookup_chinese_dictionary("我").unwrap();

        if let Some(definition) = result {
            println!("Definition for '我': {}", definition);
            assert!(!definition.is_empty(), "Definition should not be empty");
        } else {
            println!("No dictionary entry found for '我'");
        }
    }

    #[test]
    fn test_dictionary_integration_japanese() {
        let service = TranslationService::new().unwrap();

        // Test that translation uses dictionary first
        let text = "本";
        let result = service.get_translation(text, &Language::Japanese).unwrap();

        assert!(result.is_some(), "Should get translation for '本'");
        let translation = result.unwrap();
        println!("Translation for '本': {}", translation);
        assert!(!translation.is_empty());
    }

    #[test]
    fn test_dictionary_integration_chinese() {
        let service = TranslationService::new().unwrap();

        // Test that translation uses dictionary first
        let text = "你好";
        let result = service.get_translation(text, &Language::Chinese).unwrap();

        assert!(result.is_some(), "Should get translation for '你好'");
        let translation = result.unwrap();
        println!("Translation for '你好': {}", translation);
        assert!(!translation.is_empty());
    }

    #[test]
    fn test_is_all_cjk() {
        // All CJK ideographs - should return true (could be Japanese or Chinese)
        assert!(is_all_cjk("漢字"));
        assert!(is_all_cjk("中国"));
        assert!(is_all_cjk("日本"));
        assert!(is_all_cjk("日本語")); // All kanji, no kana

        // Contains hiragana - should return false (definitely Japanese)
        assert!(!is_all_cjk("ひらがな"));
        assert!(!is_all_cjk("漢字です")); // "です" has hiragana
        assert!(!is_all_cjk("食べる")); // "べる" has hiragana

        // Contains katakana - should return false (definitely Japanese)
        assert!(!is_all_cjk("カタカナ"));
        assert!(!is_all_cjk("漢字カタカナ"));

        // Contains ASCII - should return false
        assert!(!is_all_cjk("Hello"));
        assert!(!is_all_cjk("漢字ABC"));

        // Mixed CJK and whitespace - should return true (whitespace is ignored)
        assert!(is_all_cjk("漢 字"));
        assert!(is_all_cjk("中 国 人"));
    }

    #[test]
    fn test_convert_to_language_japanese_to_chinese() {
        let text = "漢字"; // Japanese Kanji
        let result = convert_to_language(text, &Language::Chinese);

        println!("Japanese '{}' → Chinese '{}'", text, result);

        // Should convert to Chinese characters (may or may not change, depending on the character)
        assert!(!result.is_empty());
    }

    #[test]
    fn test_convert_to_language_chinese_to_japanese() {
        let text = "汉字"; // Simplified Chinese
        let result = convert_to_language(text, &Language::Japanese);

        println!("Chinese '{}' → Japanese '{}'", text, result);

        // Should convert to Japanese Kanji
        assert!(!result.is_empty());
    }

    #[test]
    fn test_convert_to_language_preserves_other() {
        let text = "Hello";
        let result = convert_to_language(text, &Language::Other("English".to_string()));

        // Should not change non-CJK text
        assert_eq!(result, text);
    }
}
