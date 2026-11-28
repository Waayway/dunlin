/// Which desktop integration something is about.
///
/// Here in `app-core` rather than in `integrations` because three crates have to agree on
/// the set: `integrations` runs them, `app-ui` draws a row per kind, and the `dunlin`
/// binary routes a settings change or a status update between the two. The UI matching on
/// this instead of on a display string is what keeps a renamed label from silently
/// breaking a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntegrationKind {
    /// MPRIS2 on the session bus: media keys and the desktop's now-playing widget.
    Mpris,
    ListenBrainz,
    Lastfm,
    /// Discord rich presence.
    Discord,
}

impl IntegrationKind {
    /// Every kind, in the order the settings page shows them.
    pub const ALL: [IntegrationKind; 4] = [
        IntegrationKind::Mpris,
        IntegrationKind::ListenBrainz,
        IntegrationKind::Lastfm,
        IntegrationKind::Discord,
    ];

    /// The service's own name, as it should appear on screen and in a log line.
    pub fn label(self) -> &'static str {
        match self {
            IntegrationKind::Mpris => "MPRIS",
            IntegrationKind::ListenBrainz => "ListenBrainz",
            IntegrationKind::Lastfm => "Last.fm",
            IntegrationKind::Discord => "Discord",
        }
    }

    /// Its position in [`IntegrationKind::ALL`], so a caller can keep one slot per kind
    /// in a fixed-size array instead of a map.
    pub fn index(self) -> usize {
        match self {
            IntegrationKind::Mpris => 0,
            IntegrationKind::ListenBrainz => 1,
            IntegrationKind::Lastfm => 2,
            IntegrationKind::Discord => 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_label_and_its_own_index() {
        let mut seen = Vec::new();
        for (position, kind) in IntegrationKind::ALL.iter().enumerate() {
            assert!(!kind.label().is_empty());
            assert_eq!(kind.index(), position);
            assert!(!seen.contains(&kind.label()), "duplicate label {kind:?}");
            seen.push(kind.label());
        }
    }
}
