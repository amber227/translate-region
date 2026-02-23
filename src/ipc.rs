use anyhow::{Context, Result};
use image::DynamicImage;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

/// Message sent between instances
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcMessage {
    /// PNG-encoded image data (raw screenshot region)
    pub image_data: Vec<u8>,
}

/// Get the socket path for IPC
fn socket_path() -> PathBuf {
    // Use XDG_RUNTIME_DIR if available, otherwise fall back to /tmp
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| "/tmp".to_string());

    PathBuf::from(runtime_dir).join("translate-region.sock")
}

/// Check if another instance is running and send it an image to process
/// Returns Ok(true) if message was sent to existing instance
/// Returns Ok(false) if no instance is running
pub fn send_to_existing_instance(image: &DynamicImage) -> Result<bool> {
    let sock_path = socket_path();

    // Try to connect to existing socket
    match UnixStream::connect(&sock_path) {
        Ok(mut stream) => {
            // Connected to existing instance, send image
            // Encode image as PNG
            let mut png_data = Vec::new();
            image.write_to(&mut std::io::Cursor::new(&mut png_data), image::ImageFormat::Png)?;

            let message = IpcMessage {
                image_data: png_data,
            };
            let json = serde_json::to_string(&message)?;

            // Send length prefix (4 bytes) followed by JSON
            let len = json.len() as u32;
            stream.write_all(&len.to_le_bytes())?;
            stream.write_all(json.as_bytes())?;
            stream.flush()?;

            Ok(true)
        }
        Err(_) => {
            // No existing instance
            Ok(false)
        }
    }
}

/// Start listening for IPC messages from other instances
/// Returns a channel receiver that will get DynamicImage updates (images to process)
pub fn start_ipc_server() -> Result<mpsc::Receiver<DynamicImage>> {
    let sock_path = socket_path();

    // Remove old socket file if it exists
    if sock_path.exists() {
        std::fs::remove_file(&sock_path)
            .context("Failed to remove old socket file")?;
    }

    // Create Unix domain socket
    let listener = UnixListener::bind(&sock_path)
        .context("Failed to bind IPC socket")?;

    // Create channel for sending updates to main thread
    let (tx, rx) = mpsc::channel();

    // Spawn thread to handle incoming connections
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => {
                    if let Err(e) = handle_client(&mut stream, &tx) {
                        eprintln!("Error handling IPC client: {}", e);
                    }
                }
                Err(e) => {
                    eprintln!("Error accepting IPC connection: {}", e);
                }
            }
        }
    });

    Ok(rx)
}

/// Handle a single IPC client connection
fn handle_client(stream: &mut UnixStream, tx: &mpsc::Sender<DynamicImage>) -> Result<()> {
    // Read length prefix (4 bytes)
    let mut len_bytes = [0u8; 4];
    stream.read_exact(&mut len_bytes)?;
    let len = u32::from_le_bytes(len_bytes) as usize;

    // Read JSON message
    let mut buffer = vec![0u8; len];
    stream.read_exact(&mut buffer)?;

    let json = String::from_utf8(buffer)?;
    let message: IpcMessage = serde_json::from_str(&json)?;

    // Decode PNG image data
    let image = image::load_from_memory(&message.image_data)
        .context("Failed to decode image from IPC message")?;

    // Send image to main thread for processing
    tx.send(image)?;

    Ok(())
}

/// Clean up IPC resources on exit
pub fn cleanup() {
    let sock_path = socket_path();
    if sock_path.exists() {
        let _ = std::fs::remove_file(&sock_path);
    }
}
use anyhow::Result;
use image::DynamicImage;
use std::sync::mpsc;
use std::path::PathBuf;
use std::fs;

/// Send an image to an existing instance of the application
/// Returns true if sent successfully, false if no existing instance
pub fn send_to_existing_instance(image: &DynamicImage) -> Result<bool> {
    let socket_path = get_socket_path();
    
    // Check if socket exists
    if !socket_path.exists() {
        return Ok(false);
    }
    
    // Try to connect and send image
    // For now, just return false to indicate no existing instance
    // In a full implementation, this would use Unix domain sockets
    Ok(false)
}

/// Start IPC server to receive images from other instances
/// Returns a receiver that will get images sent from other instances
pub fn start_ipc_server() -> Result<mpsc::Receiver<DynamicImage>> {
    let (tx, rx) = mpsc::channel();
    
    // In a full implementation, this would:
    // 1. Create a Unix domain socket
    // 2. Listen for connections
    // 3. Receive image data and send via tx
    
    // For now, just return the receiver (no images will be sent)
    Ok(rx)
}

/// Clean up IPC resources
pub fn cleanup() {
    let socket_path = get_socket_path();
    if socket_path.exists() {
        let _ = fs::remove_file(socket_path);
    }
}

fn get_socket_path() -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push("translate-region.sock");
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_socket_path() {
        let path = get_socket_path();
        assert!(path.to_string_lossy().contains("translate-region.sock"));
    }

    #[test]
    fn test_no_existing_instance() {
        // Create a dummy image
        let img = DynamicImage::new_rgb8(1, 1);
        
        // Should return false since no instance is running
        let result = send_to_existing_instance(&img).unwrap();
        assert!(!result);
    }

    #[test]
    fn test_ipc_server_creation() {
        let result = start_ipc_server();
        assert!(result.is_ok());
    }
}
