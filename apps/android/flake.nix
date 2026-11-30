{
  description = "Dunlin Android app: JDK, Gradle and the Android SDK for apps/android";

  # Pinned to the same nixpkgs revision as the repository root flake, so the Android
  # shell and the Rust shell never disagree about the base system.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/177d0540942fb205af6993b1d5fa0b57799e09f8";

  outputs =
    { nixpkgs, ... }:
    let
      system = "x86_64-linux";

      # The Android SDK is unfree and its licences must be accepted in the nix config.
      # Accepting here (not interactively) is what makes `nix develop ./apps/android`
      # work unattended; it is the Android SDK licence only, nothing else is unfree.
      pkgs = import nixpkgs {
        inherit system;
        config = {
          allowUnfree = true;
          android_sdk.accept_license = true;
        };
      };

      buildToolsVersion = "36.0.0";

      android = pkgs.androidenv.composeAndroidPackages {
        cmdLineToolsVersion = "9.0";
        platformToolsVersion = "37.0.1";
        buildToolsVersions = [ buildToolsVersion ];
        platformVersions = [ "36" ];
        # No emulator and no system images: this host has no KVM and no GPU, and the
        # owner tests on a physical phone over ADB.
        includeEmulator = false;
        includeSystemImages = false;
        includeSources = false;
        includeNDK = false;
      };

      sdk = "${android.androidsdk}/libexec/android-sdk";
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        packages = [
          pkgs.jdk21
          pkgs.gradle_8
          android.androidsdk
          android.platform-tools # adb, for installing on the owner's phone
        ];

        ANDROID_HOME = sdk;
        ANDROID_SDK_ROOT = sdk;
        JAVA_HOME = "${pkgs.jdk21}";

        shellHook = ''
          # Keep every Gradle cache inside the worktree so it can be deleted in one step.
          export GRADLE_USER_HOME="$(git rev-parse --show-toplevel 2>/dev/null || pwd)/apps/android/.gradle-home"
          # AGP would otherwise download a prebuilt aapt2 from Maven, which does not run
          # on NixOS (no interpreter at /lib64/ld-linux). Point it at the patched one.
          export GRADLE_OPTS="-Dorg.gradle.project.android.aapt2FromMavenOverride=${sdk}/build-tools/${buildToolsVersion}/aapt2"
        '';
      };
    };
}
