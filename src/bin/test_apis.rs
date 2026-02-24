use translate_region::translation::TranslationService;

fn main() {
    let service = TranslationService::new().expect("Failed to create service");

    println!("=== Testing Japanese Furigana ===");
    let text = "日本語";
    println!("Detected language: {}", service.detect_language(text).to_string());
    match service.translate(text) {
        Ok(result) => {
            println!("Original: {}", result.original_text);
            println!("Final Language: {}", result.language.to_string());
            println!("Pronunciation: {:?}", result.pronunciation);
            println!("Translation: {:?}", result.translation);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
        }
    }

    println!("\n=== Testing Chinese Pinyin ===");
    let text = "你好";
    println!("Detected language: {}", service.detect_language(text).to_string());
    match service.translate(text) {
        Ok(result) => {
            println!("Original: {}", result.original_text);
            println!("Final Language: {}", result.language.to_string());
            println!("Pronunciation: {:?}", result.pronunciation);
            println!("Translation: {:?}", result.translation);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
        }
    }

    println!("\n=== Testing Japanese with Hiragana ===");
    let text = "こんにちは";
    println!("Detected language: {}", service.detect_language(text).to_string());
    match service.translate(text) {
        Ok(result) => {
            println!("Original: {}", result.original_text);
            println!("Final Language: {}", result.language.to_string());
            println!("Pronunciation: {:?}", result.pronunciation);
            println!("Translation: {:?}", result.translation);
        }
        Err(e) => {
            eprintln!("Error: {}", e);
        }
    }
}
