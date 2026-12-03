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
      # The Android ABIs the shared core is cross-compiled for (phase 8). `armeabi-v7a`
      # and `x86_64` are there so a 32-bit phone and the emulator stay buildable.
      androidTargets = [
        "aarch64-linux-android"
        "armv7-linux-androideabi"
        "x86_64-linux-android"
      ];

      # Matches `minSdk = 26` in apps/android/app/build.gradle.kts: the NDK ships one
      # clang wrapper per API level and the linker must agree with the Gradle build.
      androidApi = 26;

      # Cross `rust-std` for the macOS and Windows desktops, so `cargo check --target` can
      # type-check the OS-independent crates for them from this Linux host
      # (`scripts/check-desktop-targets.sh`). Checking only: there is no Apple SDK and no
      # MSVC here, so nothing links and `app-ui`/`dunlin` are out of reach either way. The
      # `dunlin` package below uses a separate `minimal` toolchain and is unaffected.
      # `windows-gnu` rather than `windows-msvc` because its standard library needs no
      # Microsoft import libraries to unpack.
      desktopTargets = [
        "aarch64-apple-darwin"
        "x86_64-apple-darwin"
        "x86_64-pc-windows-gnu"
      ];

      rust = pkgs.rust-bin.stable.latest.default.override {
        extensions = [
          "rust-src"
          "rust-analyzer"
          "clippy"
          "rustfmt"
        ];
        targets = androidTargets ++ desktopTargets;
      };

      # The Android SDK is unfree and its licences must be accepted in the nix config.
      # It gets its own `pkgs` instance so the desktop package below keeps building from
      # the plain, free-only nixpkgs — `nix build .#dunlin` never sees `allowUnfree`.
      # Same nixpkgs input as apps/android/flake.nix, so the two shells agree.
      pkgsAndroid = import nixpkgs {
        inherit system;
        config = {
          allowUnfree = true;
          android_sdk.accept_license = true;
        };
      };
      ndkVersion = "30.0.16248370";
      ndkRoot = "${pkgsAndroid.androidenv.androidPkgs.ndk-bundle}/libexec/android-sdk/ndk/${ndkVersion}";
      ndkBin = "${ndkRoot}/toolchains/llvm/prebuilt/linux-x86_64/bin";

      # cargo reads `CARGO_TARGET_<TARGET>_LINKER` and the `cc` crate reads
      # `CC_<target>`/`AR_<target>`, so a plain `cargo check --target <abi>` works in the
      # devShell without `cargo ndk` in front of it. `cargo ndk` is there too, for the
      # cdylib builds that phase 8c/8d need.
      ndkEnv = {
        ANDROID_NDK_HOME = ndkRoot;
        ANDROID_NDK_ROOT = ndkRoot;
        CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "${ndkBin}/aarch64-linux-android${toString androidApi}-clang";
        CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER = "${ndkBin}/armv7a-linux-androideabi${toString androidApi}-clang";
        CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER = "${ndkBin}/x86_64-linux-android${toString androidApi}-clang";
        CC_aarch64_linux_android = "${ndkBin}/aarch64-linux-android${toString androidApi}-clang";
        CC_armv7_linux_androideabi = "${ndkBin}/armv7a-linux-androideabi${toString androidApi}-clang";
        CC_x86_64_linux_android = "${ndkBin}/x86_64-linux-android${toString androidApi}-clang";
        AR_aarch64_linux_android = "${ndkBin}/llvm-ar";
        AR_armv7_linux_androideabi = "${ndkBin}/llvm-ar";
        AR_x86_64_linux_android = "${ndkBin}/llvm-ar";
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
            # `[patch.crates-io] tidlers = { path = "vendor/tidlers" }` resolves relative
            # to the manifest, so the vendored crate has to be inside the source or the
            # build cannot find it. `cargoLock.lockFile` needs no hash for it: a path
            # dependency appears in Cargo.lock with no `source` and no `checksum` (same as
            # a workspace member), and `importCargoLock` only fetches entries that have
            # one. See vendor/tidlers/VENDOR.md.
            ./vendor
            # `include_bytes!` in app-ui embeds the bundled Manrope files from outside the crate;
            # without this the Nix build cannot read them (cargo outside Nix can, which is how
            # the tests passed while the package build failed).
            ./assets/fonts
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

      devShells.${system}.default = pkgs.mkShell (
        ndkEnv
        // {
          packages = [
            rust
            pkgs.just
            pkgs.pkg-config
            pkgs.clang
            pkgs.mold
            pkgs.cmake
            pkgs.cargo-ndk
            # The Kotlin side of the UniFFI check (phase 8c): compile the generated
            # bindings and run the JVM smoke test against the host cdylib. The JDK has to
            # come from this same nixpkgs as the Rust toolchain, or it runs against an
            # older glibc than the library was linked with and JNA cannot load it.
            pkgs.kotlin
            pkgs.jdk17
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
        }
      );
    };
}
