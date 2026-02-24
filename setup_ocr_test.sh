#!/usr/bin/env bash
#
# Setup script for OCR real text testing
#

set -e

echo "========================================="
echo "OCR Real Text Test Setup"
echo "========================================="
echo

# Check if we're on NixOS
if [ -f /etc/NIXOS ]; then
    echo "✓ Detected NixOS"
    echo "  Make sure you run this from within nix-shell!"
    echo
fi

# Step 1: Download CJK font if needed
# Use OTF format which works better than TTC
FONT_PATH="/tmp/NotoSansCJKjp-Regular.otf"
if [ -f "$FONT_PATH" ]; then
    echo "✓ CJK font already exists at $FONT_PATH"
    FONT_SIZE=$(du -h "$FONT_PATH" | cut -f1)
    echo "  Size: $FONT_SIZE"
else
    echo "Downloading Noto Sans CJK Japanese font (OTF format)..."
    echo "  This works better than TTC for text rendering."
    wget -O "$FONT_PATH" \
        "https://github.com/googlefonts/noto-cjk/raw/main/Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf"

    if [ -f "$FONT_PATH" ]; then
        echo "✓ Font downloaded successfully"
        FONT_SIZE=$(du -h "$FONT_PATH" | cut -f1)
        echo "  Size: $FONT_SIZE"
    else
        echo "✗ Font download failed"
        exit 1
    fi
fi
echo

# Step 2: Create OCR cache directory
OCR_CACHE="$HOME/.cache/ocrs"
mkdir -p "$OCR_CACHE"
echo "✓ OCR cache directory ready at $OCR_CACHE"
echo "  (Models will be auto-downloaded on first run)"
echo

# Step 3: Build the test binary
echo "Building test-ocr-real binary..."
if cargo build --bin test-ocr-real 2>&1; then
    echo "✓ Build successful"
else
    echo "✗ Build failed"
    echo
    echo "If you see linking errors, make sure you're in nix-shell:"
    echo "  nix-shell"
    echo "  ./setup_ocr_test.sh"
    exit 1
fi
echo

# Done
echo "========================================="
echo "Setup complete!"
echo "========================================="
echo
echo "To run the OCR test:"
echo "  cargo run --bin test-ocr-real"
echo
echo "Test images will be saved to /tmp/ocr_test_*.png"
echo
