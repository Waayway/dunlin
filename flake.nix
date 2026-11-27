{
  description = "Tidal desktop client development shell (Rust + gpui)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      rust-overlay,
      ...
    }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };
      rust = pkgs.rust-bin.stable.latest.default.override {
        extensions = [
          "rust-src"
          "rust-analyzer"
          "clippy"
          "rustfmt"
        ];
      };
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        packages =
          [
            rust
            pkgs.just
            pkgs.pkg-config
            pkgs.clang
            pkgs.mold
            pkgs.cmake
            # headless visual checks: virtual display, software Vulkan, screenshots
            pkgs.xvfb-run
            pkgs.xorg-server
            pkgs.xwd
            pkgs.xdotool
            pkgs.imagemagick
            pkgs.mesa
            pkgs.vulkan-tools
          ]
          ++ (with pkgs; [
            openssl
            fontconfig
            freetype
            alsa-lib
            libxkbcommon
            wayland
            vulkan-loader
            libx11
            libxcb
            xcbutil
            libxcb-keysyms
            libxcb-image
            libxcb-wm
          ]);
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [
          pkgs.vulkan-loader
          pkgs.wayland
          pkgs.libxkbcommon
        ];
        # Mesa's software Vulkan driver, so gpui can open a window without a GPU.
        VK_ICD_FILENAMES = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.x86_64.json";
      };
    };
}
