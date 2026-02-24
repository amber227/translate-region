#!/usr/bin/env bash
#
# Quick launcher for translate-region
#

set -e

# Check if we're on NixOS
if [ -f /etc/NIXOS ]; then
    # Check if we're in nix-shell
    if [ -z "$IN_NIX_SHELL" ]; then
        echo "Entering nix-shell..."
        exec nix-shell --run "$0"
    fi
fi

echo "========================================="
echo "Building translate-region..."
echo "========================================="
cargo build --release
echo ""

echo "========================================="
echo "Starting Translate Region"
echo "========================================="
echo ""
echo "Instructions:"
echo "1. Select a region with text using slurp"
echo "2. OCR will process the image (downloads models on first run)"
echo "3. Translation window will appear"
echo ""
echo "Controls in display window:"
echo "  + : Increase font size"
echo "  - : Decrease font size"
echo ""
echo "Close window to exit."
echo ""
echo "========================================="
echo ""

exec cargo run --release
