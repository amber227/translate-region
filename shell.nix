{ pkgs ? import <nixpkgs> {} }:

pkgs.mkShell {
  buildInputs = with pkgs; [
    # Rust toolchain
    rustc
    cargo
    rust-analyzer
    rustfmt
    clippy

    # Build dependencies
    pkg-config

    # System libraries
    xorg.libX11
    xorg.libXcursor
    xorg.libXi
    xorg.libXrandr
    xorg.libxcb
    libxkbcommon

    # Wayland libraries
    wayland
    wayland-protocols

    # Graphics libraries
    mesa
    vulkan-loader

    # Other dependencies
    dbus
    fontconfig
    freetype
   ];

  LD_LIBRARY_PATH = with pkgs; lib.makeLibraryPath [
    xorg.libX11
    xorg.libXcursor
    xorg.libXi
    xorg.libXrandr
    xorg.libxcb
    libxkbcommon
    wayland
    mesa
    vulkan-loader
    dbus
    fontconfig
    freetype
  ];

  shellHook = ''
    echo "NixOS development environment for translate-region"
    echo "Run 'cargo build' to build the project"
    echo "Run 'cargo test' to run tests"
    echo "Run 'cargo run --bin test-screenshot' to test screenshot functionality"
    echo "Run 'cargo run --bin test-display' to test display window"
  '';
}
