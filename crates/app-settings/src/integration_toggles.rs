use serde::{Deserialize, Serialize};

/// The on/off half of the integrations' configuration — the half that belongs in the
/// settings file and on the settings page.
///
/// The defaults match `integrations::IntegrationsConfig`'s own (MPRIS on, the three
/// network/IPC ones off until the user has given them a token or an app id), and
/// `integrations::apply_toggles` is what maps these onto that config, with a test per
/// field. Keeping the four flags here rather than embedding `IntegrationsConfig` itself
/// is deliberate: `app-ui` reads this type, and `integrations` pulls in reqwest,
/// mpris-server and discord-rich-presence — none of which the UI crate should have in
/// its dependency tree to draw four toggles.
///
/// The tokens and auth flows are **not** here and must not be: a Last.fm session key and
/// a ListenBrainz token are secrets, and they live in `integrations`' `SecretStore`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationToggles {
    /// MPRIS, i.e. desktop media keys and the shell's "now playing" widget.
    pub mpris: bool,
    pub lastfm: bool,
    pub listenbrainz: bool,
    /// Discord rich presence.
    pub discord: bool,
}

impl Default for IntegrationToggles {
    fn default() -> Self {
        Self {
            mpris: true,
            lastfm: false,
            listenbrainz: false,
            discord: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_mpris_is_on_by_default() {
        let toggles = IntegrationToggles::default();
        assert!(toggles.mpris);
        assert!(!toggles.lastfm);
        assert!(!toggles.listenbrainz);
        assert!(!toggles.discord);
    }

    #[test]
    fn a_partial_table_keeps_the_other_defaults() {
        let toggles: IntegrationToggles = serde_json::from_str(r#"{"lastfm": true}"#).unwrap();
        assert!(toggles.lastfm);
        assert!(toggles.mpris);
    }
}
