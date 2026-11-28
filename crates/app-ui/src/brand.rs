/// The app's name, spelled once. The sidebar and the login screen both used to say
/// "dunlin" in lower case while `integrations::MprisConfig` already reported "Dunlin" to
/// the desktop, so the same app had two names depending on where you looked.
pub const APP_NAME: &str = "Dunlin";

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

    #[test]
    fn the_about_text_says_it_is_unofficial_and_names_the_licence() {
        assert!(NOT_AFFILIATED.contains("unofficial"));
        assert!(NOT_AFFILIATED.contains("Not affiliated"));
        assert!(LICENSE_LINE.contains("Apache"));
        assert!(!VERSION.is_empty());
    }
}
