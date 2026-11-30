use super::{Album, Artist, Playlist};

/// One item on a home shelf. Tracks, mixes and videos are not modeled yet: the catalog
/// skips them.
#[derive(Debug, Clone, PartialEq)]
pub enum HomeItem {
    Album { album: Album },
    Playlist { playlist: Playlist },
    Artist { artist: Artist },
}

/// A titled row on Home.
///
/// `id` is derived from the position and the title, so a list UI has a stable key
/// without TIDAL having to supply one.
#[derive(Debug, Clone, PartialEq)]
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub items: Vec<HomeItem>,
    /// True for shelves Dunlin or TIDAL recommends rather than lists, which decision D4
    /// says the AI filter empties. TIDAL's home sections carry no such flag, so it is
    /// read off the title (`"Mixed for you"`, `"Recommended ..."`, `"Because you ..."`).
    pub is_recommendation: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HomeFeed {
    pub shelves: Vec<Shelf>,
}

/// The title fragments that mark a shelf as a recommendation.
const RECOMMENDATION_MARKERS: [&str; 5] =
    ["for you", "recommend", "because you", "suggested", "mixes"];

impl Shelf {
    pub(crate) fn is_recommendation_title(title: &str) -> bool {
        let title = title.to_lowercase();
        RECOMMENDATION_MARKERS
            .iter()
            .any(|marker| title.contains(marker))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recommendation_shelf_is_recognised_by_its_title() {
        assert!(Shelf::is_recommendation_title("Mixed for you"));
        assert!(Shelf::is_recommendation_title("Because you played Nova"));
        assert!(Shelf::is_recommendation_title("Your mixes"));
        assert!(!Shelf::is_recommendation_title("New Releases"));
        assert!(!Shelf::is_recommendation_title("All Albums"));
    }
}
