/// What the Integrations settings page should say about OS media controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsMediaStatus {
    /// This OS already has its own media-controls path (Linux's MPRIS over D-Bus, run by
    /// `integrations`): nothing here replaces it, so the settings row keeps showing that
    /// integration's own status untouched.
    NotApplicable,
    /// Registered with the OS: media keys, headset buttons and the Now Playing widget
    /// are live.
    Registered,
    /// Registration failed; the reason is whatever the backend reported.
    Failed(String),
}
