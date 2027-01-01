{
  pkgs ? import <nixpkgs> { },
}:
let
  rust = pkgs.rust_1_95.packages.stable;
  xorg = pkgs.xorg;
  mingwPthreads = pkgs.pkgsCross.mingwW64.windows.mcfgthreads;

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
    pkg-config
    cmake
    rustup
    pkgsCross.mingwW64.stdenv.cc.bintools
    pkgsCross.mingwW64.stdenv.cc
  ];

  buildInputs =
    runtimeLibs
    ++ (with pkgs; [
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
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
    export MINGW_PTHREAD_COMPAT_DIR="''${XDG_CACHE_HOME:-$HOME/.cache}/weekly-planner/mingw-pthread"
    mkdir -p "$MINGW_PTHREAD_COMPAT_DIR"
    ln -sfn "${mingwPthreads}/lib/libmcfgthread.a" "$MINGW_PTHREAD_COMPAT_DIR/libpthread.a"
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-L native=$MINGW_PTHREAD_COMPAT_DIR"
  '';
}
