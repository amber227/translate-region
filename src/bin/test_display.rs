use anyhow::Result;
use translate_region::display::{DisplayContent, DisplayWindow};

fn main() -> Result<()> {
    println!("Display Window Test");
    println!("===================");
    println!("A window will appear showing sample translation content");
    println!();

    let mut window = DisplayWindow::new()?;

    let content = DisplayContent {
        original_text: "これは日本語のテストです。\n這是中文測試。".to_string(),
        pronunciation: Some(
            "これはにほんごのテストです。\nzhè shì zhōng wén cè shì.".to_string(),
        ),
        translation: Some(
            "This is a Japanese test.\nThis is a Chinese test.".to_string(),
        ),
    };

    window.show(content, None, None, None)?;

    Ok(())
}
