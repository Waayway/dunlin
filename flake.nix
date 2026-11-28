{
  description = "Dunlin: native desktop client for TIDAL (Rust + gpui), unofficial";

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

      # Libraries the gpui window loads at run time (dlopen, so they are not found by rpath).
      runtimeLibs = with pkgs; [
        vulkan-loader
        wayland
        libxkbcommon
        libx11
        libxcb
        fontconfig
        freetype
        alsa-lib
      ];

      rustPlatform = pkgs.makeRustPlatform {
        cargo = pkgs.rust-bin.stable.latest.minimal;
        rustc = pkgs.rust-bin.stable.latest.minimal;
      };

      dunlin = rustPlatform.buildRustPackage {
        pname = "dunlin";
        version = "0.0.0";
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [
            ./Cargo.toml
            ./Cargo.lock
            ./crates
          ];
        };
        cargoLock.lockFile = ./Cargo.lock;
        cargoBuildFlags = [
          "-p"
          "dunlin"
        ];
        doCheck = false;
        # aws-lc-sys (rustls) builds its bundled copy; nixpkgs would otherwise ask for a system AWS-LC.
        preBuild = "unset AWS_LC_SYS_USE_SYSTEM";
        nativeBuildInputs = with pkgs; [
          pkg-config
          clang
          cmake
          makeWrapper
        ];
        buildInputs =
          runtimeLibs
          ++ (with pkgs; [
            openssl
            dbus
            sqlite
            xcbutil
            libxcb-keysyms
            libxcb-image
            libxcb-wm
          ]);
        # /run/opengl-driver/lib holds the GPU's Vulkan driver on NixOS.
        postFixup = ''
          wrapProgram $out/bin/dunlin \
            --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath runtimeLibs}:/run/opengl-driver/lib
        '';
        meta = {
          description = "Unofficial native TIDAL desktop client";
          mainProgram = "dunlin";
        };
      };
    in
    {
      packages.${system} = {
        default = dunlin;
        inherit dunlin;
      };
      apps.${system}.default = {
        type = "app";
        program = "${dunlin}/bin/dunlin";
      };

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
            dbus
            sqlite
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
