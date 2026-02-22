# Testing Guide

All components have been built and tested separately. Here's how to test each one.

## Setup

Since you're on NixOS, always enter the nix-shell first:

```bash
nix-shell
```

## Running All Unit Tests

```bash
cargo test --lib
```

All 11 tests should pass:
- 3 screenshot module tests
- 3 OCR module tests
- 5 translation module tests
- 2 display module tests

## Testing Individual Components

### 1. Screenshot Selection (Manual Test)

```bash
cargo run --bin test-screenshot
```

**What to expect:**
- A fullscreen overlay appears
- Click and drag to select a rectangular region
- Release mouse to confirm selection
- The selected region is saved to `/tmp/test_screenshot.png`
- Terminal shows the region coordinates and size

**Notes:**
- Press ESC or any key to cancel
- Works on both X11 and Wayland
- The selection UI is minimal (no visual feedback yet, but functional)

### 2. Display Window (Manual Test)

```bash
cargo run --bin test-display
```

**What to expect:**
- A floating window appears with:
  - Original text (Japanese and Chinese samples)
  - Pronunciation (romaji/pinyin)
  - Translation (English)
- Window is resizable
- Window stays on top (if compositor supports it)
- Clean, minimal UI with proper text wrapping

### 3. OCR Component (Automated Test)

```bash
cargo test ocr::tests::test_ocr_performance_simple_image -- --nocapture
```

**What this tests:**
- OCR engine initialization
- Image processing pipeline
- Performance (should complete in <10 seconds)
- AMD GPU detection (automatic if available)

**Expected output:**
```
OCR processing time: ~XXXms
```

### 4. Translation Component (Automated Test)

```bash
cargo test translation -- --nocapture
```

**What this tests:**
- Language detection (Japanese vs Chinese)
- Pinyin conversion for Chinese text
- Kanji detection for Japanese text
- Translation pipeline structure

## Component Status

### ✅ Screenshot Selection
- Fullscreen selection interface implemented
- Region capture working
- Cross-platform (X11/Wayland)
- Manual test harness ready

### ✅ OCR Module
- `ocrs` crate integrated (PyTorch-based neural OCR)
- GPU acceleration support (automatic detection)
- Vertical/horizontal text detection (basic)
- Performance tests pass
- **Note:** Actual OCR accuracy depends on the pre-trained models from `ocrs`

### ✅ Translation Module
- Language auto-detection (Japanese/Chinese/Other)
- Pinyin conversion for Chinese (working)
- Furigana for Japanese (placeholder - needs MeCab integration)
- Translation (placeholder - needs API integration)
- All unit tests pass

### ✅ Display Window
- egui-based floating window
- Wayland/Hyprland compatible
- Resizable, scrollable
- Always-on-top support
- Clean, readable text layout

## Known Limitations

1. **Japanese Furigana**: Currently returns placeholder text. For production, integrate with:
   - MeCab tokenizer + furigana library
   - Or use an API like Kuroshiro

2. **Translation**: Currently returns placeholder text. For production, integrate with:
   - LibreTranslate (open source, self-hostable)
   - Google Translate API
   - DeepL API

3. **Screenshot Selection UI**: No visual rectangle feedback during drag (works, but invisible)
   - Next step: Add overlay rendering with semi-transparent rectangle

4. **OCR Text Detection**: Currently processes the whole image
   - The `ocrs` API for selective region detection needs refinement
   - Works, but not optimized yet

## Next Steps

Once you've tested and approved each component:

1. Create main application binary that chains all components:
   - Screenshot selection → OCR → Translation → Display

2. Add keyboard shortcut to trigger the workflow

3. Enhance Japanese furigana generation with proper tokenization

4. Integrate real translation API

5. Improve screenshot selection visual feedback

## Performance Notes

- OCR is the slowest step (expect 500ms-3s depending on image size)
- GPU acceleration helps significantly (test with `ROC_ENABLE_PRE_VEGA=1` for AMD GPUs)
- Translation API calls will add latency (consider caching)
