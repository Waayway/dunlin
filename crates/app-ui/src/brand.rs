/// The app's name, spelled once. The sidebar and the login screen both used to say
/// "dunlin" in lower case while `integrations::MprisConfig` already reported "Dunlin" to
/// the desktop, so the same app had two names depending on where you looked.
pub const APP_NAME: &str = "Dunlin";

/// The app's identity to the operating system, spelled once:
///
/// * macOS — `CFBundleIdentifier` in `Dunlin.app/Contents/Info.plist`, which
///   `scripts/package-macos.sh` writes, and the id `cx.set_app_identity` reports.
/// * Windows — the AppUserModelID, which is what groups the taskbar button with the
///   jump list and the notifications.
/// * Linux — not this; the Wayland `app_id` / X11 `WM_CLASS` is the lower-case `dunlin`
///   in `WindowOptions::app_id`, matching the desktop-file naming convention.
///
/// Reverse domain of the owner, not of TIDAL: Dunlin is an unofficial client.
pub const BUNDLE_ID: &str = "com.vanwaaij.dunlin";

/// The Wayland `app_id` / X11 `WM_CLASS`, so compositor rules and taskbar grouping can
/// target the window.
pub const APP_ID: &str = "dunlin";

/// What the About section has to say, since this is an unofficial client.
pub const NOT_AFFILIATED: &str = "Dunlin is an unofficial third-party client. Not affiliated with, endorsed by or \
     connected to TIDAL.";

pub const LICENSE_LINE: &str = "Licensed under the Apache License, Version 2.0.";

pub const REPOSITORY_URL: &str = "https://github.com/thijsvanwaaij/dunlin";

/// The version `cargo` built this binary at.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_capitalised_the_same_way_mpris_reports_it() {
        assert_eq!(APP_NAME, "Dunlin");
    }

    /// A bundle identifier is reverse-DNS and all lower case; `CFBundleIdentifier` and
    /// the AppUserModelID both end up in places (Gatekeeper, the taskbar) where getting
    /// it wrong is only visible on the owner's machine, so it is checked here instead.
    #[test]
    fn the_bundle_id_is_reverse_dns_and_claims_no_tidal_domain() {
        assert_eq!(BUNDLE_ID, "com.vanwaaij.dunlin");
        assert_eq!(BUNDLE_ID.split('.').count(), 3);
        assert_eq!(BUNDLE_ID, BUNDLE_ID.to_lowercase());
        assert!(!BUNDLE_ID.contains("tidal"));
        assert_eq!(APP_ID, APP_NAME.to_lowercase());
    }

    #[test]
    fn the_about_text_says_it_is_unofficial_and_names_the_licence() {
        assert!(NOT_AFFILIATED.contains("unofficial"));
        assert!(NOT_AFFILIATED.contains("Not affiliated"));
        assert!(LICENSE_LINE.contains("Apache"));
        assert!(!VERSION.is_empty());
    }
}
