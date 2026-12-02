use thiserror::Error;

/// Why the OS media-controls backend could not be registered.
///
/// Only a platform backend ever constructs a variant (`macos::start` today), so a plain
/// Linux build never does — see the same `allow(dead_code)` reasoning on `OsMediaEvent`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OsMediaError {
    /// The backend's own call failed. Its `Display` is the only detail some backends
    /// give back at all — `souvlaki::Error` on macOS carries nothing beyond this.
    #[error("{0}")]
    Backend(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_errors_display_as_the_backends_own_message() {
        assert_eq!(
            OsMediaError::Backend("Error".to_string()).to_string(),
            "Error"
        );
    }
}
