/// The catalog fields only some TIDAL payloads carry, kept together so [`crate::Track`]
/// does not grow a flat tail of maybe-absent columns — and so a track built from
/// somewhere that knows none of them (a history row, a queue snapshot, a test fixture)
/// says so in one line.
///
/// `Default` is "nothing known": popularity 0, no dates. Sorting treats an unknown value
/// as the lowest one (see `app-catalog`), so a list that knows none of these keeps the
/// order it arrived in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrackMeta {
    /// TIDAL's own 0-100 popularity score (`track.popularity`). 0 where unknown, which
    /// is also what TIDAL returns for a track nobody has played.
    pub popularity: u32,
    /// When this entry joined the list it came from, in Unix seconds: a favorite's
    /// `created` timestamp or a playlist entry's `dateAdded`. `None` anywhere the
    /// payload has no such date — an album's own track listing, for instance.
    pub added_at: Option<u64>,
    /// The release year of the album this track is on, where the payload embeds the
    /// album's `releaseDate`.
    pub release_year: Option<u16>,
    /// This entry's 0-based position in the playlist, as the catalog fetched it —
    /// `None` outside a playlist fetch. TIDAL's remove-item call is index-based, and
    /// that index is this field, never a row's position on screen: a block/clean
    /// filter can drop an earlier entry and the owner's chosen sort can move rows
    /// around, either of which would shift a screen-row index onto the wrong track.
    /// Carried through [`crate::CatalogFilter::tracks`] and any later sort unchanged,
    /// since both only reorder or drop whole `Track` values rather than rebuild them.
    pub playlist_position: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_knows_nothing() {
        let meta = TrackMeta::default();
        assert_eq!(meta.popularity, 0);
        assert_eq!(meta.added_at, None);
        assert_eq!(meta.release_year, None);
        assert_eq!(meta.playlist_position, None);
    }
}
