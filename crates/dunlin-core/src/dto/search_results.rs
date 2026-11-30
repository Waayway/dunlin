use super::{Album, Artist, Track};

/// Search results, in sections so a screen can render them in a fixed order.
///
/// `tracks` still contains AI-tagged tracks while AI tracks are off — deliberately, and
/// it is the one list that does (decision D4: an exact-title search must find them).
/// [`Core::play`](crate::Core::play) is where they are refused.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchResults {
    pub query: String,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}
