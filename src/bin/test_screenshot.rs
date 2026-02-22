use anyhow::Result;
use translate_region::screenshot::{capture_region, select_region};

fn main() -> Result<()> {
    println!("Screenshot Selection Test");
    println!("==========================");
    println!("Instructions:");
    println!("1. A fullscreen window will appear");
    println!("2. Click and drag to select a region");
    println!("3. Release to capture the selection");
    println!("4. Press any key to cancel");
    println!();
    println!("Starting selection...");

    match select_region() {
        Ok(region) => {
            println!("Selected region:");
            println!("  Position: ({}, {})", region.x, region.y);
            println!("  Size: {}x{}", region.width, region.height);
            println!();

            println!("Capturing region...");
            match capture_region(region) {
                Ok(image) => {
                    let output_path = "/tmp/test_screenshot.png";
                    image.save(output_path)?;
                    println!("Screenshot saved to: {}", output_path);
                    println!("Image size: {}x{}", image.width(), image.height());
                }
                Err(e) => {
                    eprintln!("Failed to capture region: {}", e);
                }
            }
        }
        Err(e) => {
            println!("Selection cancelled or failed: {}", e);
        }
    }

    Ok(())
}
