# OCR Testing Documentation

## Current Test Coverage

### Unit Tests (src/ocr.rs)

**Basic functionality tests:**
1. `test_ocr_processor_creation` - Verifies OCR engine initializes successfully
2. `test_ocr_performance_simple_image` - Ensures OCR completes in under 1 second
3. `test_ocr_result_structure` - Tests the OcrResult data structure

### Integration Tests (tests/ocr_integration_test.rs)

**Pattern-based tests** (no font rendering required):
1. `test_ocr_processor_creation` - Engine creation
2. `test_ocr_processes_without_crashing` - Processes images without errors
3. `test_ocr_performance_requirement` - Performance under 5 seconds
4. `test_ocr_detects_text_presence` - Compares patterned vs blank images

**Parameterized test cases defined** (requires font rendering):

| Language | Test Text | Expected Keywords |
|----------|-----------|------------------|
| English  | "Hello World" | hello, world |
| Spanish  | "Hola Mundo" | hola, mundo |
| Spanish  | "Gracias" | gracias |
| Chinese  | "你好" | 你, 好 |
| Chinese  | "这是中文" | 这, 是, 中, 文 |
| Japanese | "こんにちは" | こん, にち, は |
| Japanese | "ありがとう" | あり, がと |

## Running Tests

### Run all passing tests:
```bash
cargo test
```

### Run integration tests only:
```bash
cargo test --test ocr_integration_test
```

### See parameterized test documentation:
```bash
cargo test --test ocr_integration_test test_ocr_with_rendered_text -- --ignored --nocapture
```

## Why Font Rendering Tests Are Ignored

The parameterized tests for Chinese, Japanese, and Spanish require:

1. **Font files with CJK support** - Not available in minimal test environments
2. **Text rendering infrastructure** - Complex to set up reliably
3. **Consistent rendering** - Fonts may render differently across systems

## Alternative Testing Approaches

Since we can't easily render fonts in tests, here are alternatives:

### Approach 1: Manual Testing (Recommended)

Create actual screenshots with known text and test manually:

```bash
# 1. Create test images (manually or with external tools)
# 2. Place in tests/test_images/
# 3. Run manual test

cargo run --bin test-ocr-on-images
```

### Approach 2: Use Pre-rendered Images

```bash
# Store actual test images with known text
tests/test_images/
  ├── chinese_hello.png     (Contains: 你好)
  ├── japanese_hello.png    (Contains: こんにちは)
  ├── spanish_hello.png     (Contains: Hola)
  └── english_hello.png     (Contains: Hello)
```

Then test by loading these images.

### Approach 3: Integration Test with Real Usage

The best test is using the actual application workflow:

```bash
# 1. Take screenshot of known text
cargo run --bin test-screenshot

# 2. Run OCR on it
cargo run --bin test-ocr-file /tmp/test_screenshot.png

# 3. Manually verify output
```

## Test Image Requirements

For reliable OCR testing, images should:

- **High contrast** - Black text on white background
- **Large font** - At least 24-48pt for reliability
- **Clean background** - No noise or artifacts
- **Clear font** - Sans-serif fonts work best
- **Good resolution** - At least 150 DPI

## Performance Benchmarks

Current performance requirements:

| Test | Time Limit | Image Size |
|------|-----------|------------|
| Simple image | < 1 second | 800x600 |
| Pattern image | < 5 seconds | 600x300 |

On your AMD GPU, these should be much faster if GPU acceleration works.

## Future Improvements

To make these tests fully automated:

1. **Add font embedding**
   ```toml
   [dev-dependencies]
   include_dir = "0.7"  # Embed font files in binary
   ```

2. **Use imageproc + rusttype properly**
   - Embed Noto Sans CJK fonts in test binary
   - Render text programmatically
   - Run OCR on rendered images

3. **Create test harness binary**
   ```bash
   cargo run --bin generate-test-images
   cargo test --test ocr_with_real_text
   ```

4. **Add fuzzy matching**
   - Don't require exact text matches
   - Use edit distance or keyword matching
   - Account for OCR errors

## Example: Adding a Real Text Test

```rust
#[test]
fn test_ocr_real_chinese_image() {
    let processor = OcrProcessor::new().unwrap();

    // Load pre-made test image
    let img = image::open("tests/test_images/chinese_hello.png")
        .expect("Test image not found");

    let result = processor.process_image(&img).unwrap();

    // Check if OCR detected the expected characters
    assert!(
        result.text.contains("你") && result.text.contains("好"),
        "Expected to find 你好, got: {}",
        result.text
    );
}
```

## Current Status

✅ **Working:** Basic functionality and performance tests
⚠️ **Partial:** Pattern-based tests (no actual text)
❌ **Not implemented:** Automated text rendering tests
📋 **Documented:** Parameterized test cases for manual implementation

## Recommendations

For now, the best approach is:

1. Run the existing tests to verify OCR doesn't crash
2. Manually test with real screenshots containing known text
3. Verify OCR accuracy on your actual use cases (Japanese/Chinese text)
4. If needed, create a small collection of test images with known text
