use translate_region::ocr::OcrProcessor;

fn main() {
    println!("Testing OCR initialization with model download...\n");

    match OcrProcessor::new() {
        Ok(_) => println!("\n✓ OCR processor initialized successfully!"),
        Err(e) => {
            eprintln!("\n✗ Failed to initialize OCR processor:");
            eprintln!("{:?}", e);
            std::process::exit(1);
        }
    }
}
