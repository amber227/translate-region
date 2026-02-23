# Translate Region

A Rust application for screen region translation with OCR support for Japanese and Chinese text.

## Usage

```bash
# Enter nix-shell (NixOS)
nix-shell

# Build and run
cargo run --release
```

On first run, OCR models (~15-25 MB) will auto-download to `~/.cache/ocrs/`.

See **`USAGE.md`** for complete instructions and troubleshooting.

## Features

- Screenshot selection interface (slurp-like)
- OCR using neural network-based text recognition
- Language detection (Japanese/Chinese)
- Pronunciation support (Furigana for Japanese, Pinyin for Chinese)
- Translation display in floating window
- Wayland/Hyprland compatible

## Building on NixOS

Since you're on NixOS, you need to enter the Nix shell first to get all system dependencies:

```bash
nix-shell
```

Then build the project:

```bash
cargo build
```

## Building on Other Linux Distributions

Install the following development packages:

- pkg-config
- libxcb-dev
- libx11-dev
- libxkbcommon-dev
- wayland-dev
- mesa-dev (or libgl-dev)
- dbus-dev
- fontconfig-dev
- freetype-dev

Then run:

```bash
cargo build
```

## Testing Individual Components

### 1. Screenshot Selection

Test the slurp-like region selection interface:

```bash
cargo run --bin test-screenshot
```

This will:
1. Display a fullscreen window
2. Allow you to click and drag to select a region
3. Save the selected region to `/tmp/test_screenshot.png`

### 2. Display Window

Test the floating translation display window:

```bash
cargo run --bin test-display
```

This will show a resizable floating window with sample Japanese and Chinese text, pronunciation, and translation.

### 3. OCR Component

Run the OCR unit tests:

```bash
cargo test --lib ocr
```

**Test OCR with real rendered text:**

```bash
# Quick setup (downloads font and builds test)
./setup_ocr_test.sh

# Run the test
cargo run --bin test-ocr-real
```

This tests OCR on actual rendered text in English, Spanish, Chinese, and Japanese.
See `OCR_REAL_TEST.md` for detailed instructions.

### 4. Translation Component

Run the translation unit tests:

```bash
cargo test --lib translation
```

## Architecture

The project is structured into four main modules:

- `screenshot.rs` - Screen region selection and capture
- `ocr.rs` - Text recognition using OCRS neural network engine
- `translation.rs` - Language detection, pronunciation, and translation
- `display.rs` - Floating window UI using egui

## Current Status

**✅ Integration Complete!**

The application provides the complete workflow:
1. Screenshot region selection → 2. OCR processing → 3. Translation → 4. Display window

**Documentation:**
- `USAGE.md` - How to build and run
- `INTEGRATION_COMPLETE.md` - Architecture and data flow

**Quick start:** `./run.sh`

## Notes

- The OCR engine uses ONNX Runtime which will automatically use GPU acceleration if available (including AMD GPUs)
- Vertical text detection is supported for Japanese and Chinese
- Translation currently uses placeholder implementation - will need to integrate with a translation API or dictionary in production
- Japanese furigana generation currently uses placeholder - will need to integrate with MeCab or similar tokenizer for production
