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
    clang
    llvmPackages.libclang

    # System libraries
    xorg.libX11
    xorg.libXcursor
    xorg.libXi
    xorg.libXrandr
    xorg.libxcb
    xorg.libXrender
    xorg.libXext
    xorg.libXfixes
    libxkbcommon

    # Wayland libraries
    wayland
    wayland-protocols
    libGL

    # EGL/OpenGL
    libglvnd
    egl-wayland

    # Graphics libraries
    mesa
    vulkan-loader
    vulkan-headers

    # Other dependencies
    dbus
    fontconfig
    freetype

    wget

    # Fonts for CJK support
    noto-fonts-cjk-sans
    noto-fonts-cjk-serif

    # Screenshot tools
    slurp  # Wayland region selector

    # Tesseract and leptonica (required for Rust bindings)
    leptonica
    tesseract
   ];

  LD_LIBRARY_PATH = with pkgs; lib.makeLibraryPath [
    xorg.libX11
    xorg.libXcursor
    xorg.libXi
    xorg.libXrandr
    xorg.libxcb
    xorg.libXrender
    xorg.libXext
    xorg.libXfixes
    libxkbcommon
    wayland
    libGL
    libglvnd
    egl-wayland
    mesa
    vulkan-loader
    dbus
    fontconfig
    freetype
  ];

  PKG_CONFIG_PATH = with pkgs; lib.makeSearchPath "lib/pkgconfig" [
    xorg.libxcb
    xorg.libX11
    libxkbcommon
    wayland
    wayland-protocols
    fontconfig
    freetype
    dbus
    leptonica
    tesseract
  ];

  FONTCONFIG_FILE = pkgs.makeFontsConf {
    fontDirectories = [ pkgs.noto-fonts-cjk-sans pkgs.noto-fonts-cjk-serif ];
  };

  LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";

  shellHook = ''
    echo "NixOS development environment for translate-region"
    echo "CJK fonts configured for Japanese and Chinese text"
    echo ""
    echo "Run 'cargo build' to build the project"
    echo "Run 'cargo test' to run tests"
    echo "Run 'cargo run --bin test-screenshot' to test screenshot functionality"
    echo "Run 'cargo run --bin test-display' to test display window"
  '';
}
