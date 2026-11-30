//! One job: turn "does this OS have MPRIS?" into a single `cfg` so the twelve modules
//! that need it do not each repeat a five-arm `target_os` predicate (and cannot drift).
//!
//! MPRIS is a D-Bus specification, so it exists on Linux and the BSDs and nowhere else:
//! macOS has `MPNowPlayingInfoCenter`, Windows has `SystemMediaTransportControls` and
//! Android has `MediaSessionService`. Before this, the D-Bus half was gated
//! `not(target_os = "android")`, which put `mpris-server` and `zbus` into the macOS and
//! Windows dependency graphs and would have had the app dial a session bus that is not
//! there.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(mpris)");

    // Set by cargo for the *target*, which is the whole point: a cross build must gate on
    // where the binary runs, not on where the compiler does.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if matches!(
        target_os.as_str(),
        "linux" | "freebsd" | "openbsd" | "netbsd" | "dragonfly"
    ) {
        println!("cargo::rustc-cfg=mpris");
    }
}
