check:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    scripts/check-core-deps.sh
    scripts/check-android-core.sh

run:
    cargo run -p dunlin -- --fake

shot path:
    scripts/shot.sh {{path}}

# Type-check the OS-independent crates for macOS and Windows from Linux. Not a build:
# read the script's own "NOT checked" list before believing anything.
check-desktop:
    scripts/check-desktop-targets.sh

# Render assets/icons/dunlin.svg into the PNG sizes, the .ico and the .iconset.
icons:
    scripts/render-icons.sh

# Package for the host desktop. macOS only for the first, Windows only for the second;
# both refuse to run on the wrong OS rather than producing something broken.
package-macos:
    scripts/package-macos.sh

# The one file to paste back after a build on another OS.
build-report:
    scripts/build-report.sh
