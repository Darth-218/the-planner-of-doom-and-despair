{ pkgs ? import <nixpkgs> { } }:
let
  rust = pkgs.rust_1_95.packages.stable;
  xorg = pkgs.xorg;

  runtimeLibs = with pkgs; [
    libGL
    libxkbcommon
    wayland
    vulkan-loader
    xorg.libX11
    xorg.libXcursor
    xorg.libXrandr
    xorg.libXi
    xorg.libXext
    xorg.libXrender
    xorg.libxcb
    fontconfig
    freetype
    gtk3
    glib
    gdk-pixbuf
    atk
    pango
    cairo
    openssl
  ];
in
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    rust.rustc
    rust.cargo
    rust.clippy
    rust.rustfmt
    pkg-config
    cmake
  ];

  buildInputs = runtimeLibs ++ (with pkgs; [
    wayland-protocols
    xorg.libX11
    xorg.libXcursor
    xorg.libXrandr
    xorg.libXi
    xorg.libXext
    xorg.libXrender
    xorg.libxcb
    openssl
    gtk3
    glib
    pango
    cairo
    gdk-pixbuf
    atk
    vulkan-loader
    libGL
    mesa
    stdenv.cc.cc.lib
  ]);

  env = {
    RUST_SRC_PATH = "${rust.rustc}/lib/rustlib/src/rust/library";
    LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
  };

  shellHook = ''
    export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath runtimeLibs}:$LD_LIBRARY_PATH"
  '';
}
