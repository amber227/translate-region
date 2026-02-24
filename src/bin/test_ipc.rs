use anyhow::Result;
use image::{DynamicImage, ImageBuffer, Rgba};
use translate_region::ipc;
use std::thread;
use std::time::Duration;

fn main() -> Result<()> {
    println!("IPC Single-Instance Test");
    println!("========================\n");

    // Create test images (simple 10x10 colored squares)
    let image1 = create_test_image(255, 0, 0); // Red
    let image2 = create_test_image(0, 255, 0); // Green

    // Test 1: Try to send to existing instance (should fail - no instance)
    println!("Test 1: Trying to send to non-existent instance...");
    match ipc::send_to_existing_instance(&image1) {
        Ok(false) => println!("✓ Correctly detected no existing instance\n"),
        Ok(true) => println!("✗ Unexpectedly found an existing instance\n"),
        Err(e) => println!("✗ Error: {}\n", e),
    }

    // Test 2: Start IPC server (simulate first instance)
    println!("Test 2: Starting IPC server (simulating first instance)...");
    let rx = ipc::start_ipc_server()?;
    println!("✓ IPC server started\n");

    // Give the server a moment to bind
    thread::sleep(Duration::from_millis(100));

    // Test 3: Try to send to existing instance (should succeed now)
    println!("Test 3: Sending first image to existing instance...");
    match ipc::send_to_existing_instance(&image1) {
        Ok(true) => {
            println!("✓ Successfully sent image to existing instance");

            // Check if message was received
            thread::sleep(Duration::from_millis(100));
            match rx.try_recv() {
                Ok(received) => {
                    println!("✓ Image received by server");
                    println!("  Image size: {}x{}\n", received.width(), received.height());
                }
                Err(_) => println!("✗ Image not received by server\n"),
            }
        }
        Ok(false) => println!("✗ Failed to detect existing instance\n"),
        Err(e) => println!("✗ Error sending image: {}\n", e),
    }

    // Test 4: Send second image
    println!("Test 4: Sending second image to existing instance...");
    match ipc::send_to_existing_instance(&image2) {
        Ok(true) => {
            println!("✓ Successfully sent second image");

            // Check if message was received
            thread::sleep(Duration::from_millis(100));
            match rx.try_recv() {
                Ok(received) => {
                    println!("✓ Second image received by server");
                    println!("  Image size: {}x{}\n", received.width(), received.height());
                }
                Err(_) => println!("✗ Second image not received by server\n"),
            }
        }
        Ok(false) => println!("✗ Failed to detect existing instance\n"),
        Err(e) => println!("✗ Error sending image: {}\n", e),
    }

    // Test 5: Cleanup
    println!("Test 5: Cleaning up...");
    ipc::cleanup();
    println!("✓ Cleanup complete\n");

    // Verify socket file is gone
    println!("Test 6: Verifying socket file removal...");
    match ipc::send_to_existing_instance(&image1) {
        Ok(false) => println!("✓ Socket file successfully removed\n"),
        Ok(true) => println!("✗ Socket file still exists\n"),
        Err(e) => println!("✗ Error: {}\n", e),
    }

    println!("All tests completed!");

    Ok(())
}

fn create_test_image(r: u8, g: u8, b: u8) -> DynamicImage {
    let img = ImageBuffer::from_fn(10, 10, |_, _| {
        Rgba([r, g, b, 255])
    });
    DynamicImage::ImageRgba8(img)
}
