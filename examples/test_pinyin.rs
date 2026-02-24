use translate_region::translation::TranslationService;

fn main() {
    let service = TranslationService::new().expect("Failed to create service");

    // Test Chinese text
    let chinese_text = "你好";
    let pinyin = service.get_pinyin(chinese_text).expect("Failed to get pinyin");

    println!("Chinese text: {}", chinese_text);
    println!("Pinyin: {:?}", pinyin);

    // Test another example
    let chinese_text2 = "這是中文測試";
    let pinyin2 = service.get_pinyin(chinese_text2).expect("Failed to get pinyin");

    println!("\nChinese text: {}", chinese_text2);
    println!("Pinyin: {:?}", pinyin2);
}
