use std::fmt;

/// The key one track list's remembered sort is stored under
/// ([`crate::TrackListKind::list_id`] builds them, so the namespacing stays in one
/// place). A plain string because it is a settings-file map key, and because the next
/// kind of list to want a sort must not have to change a stored format.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TrackListId(String);

impl TrackListId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for TrackListId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_its_string_through() {
        let id = TrackListId::new("playlist:abc");
        assert_eq!(id.as_str(), "playlist:abc");
        assert_eq!(id.to_string(), "playlist:abc");
        assert_eq!(id.into_string(), "playlist:abc");
    }
}
