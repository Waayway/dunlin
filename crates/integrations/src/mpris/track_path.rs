use app_core::TrackId;

/// The MPRIS "no track" path, which `mpris:trackid` must carry when nothing is loaded.
pub const NO_TRACK_PATH: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";

const PREFIX: &str = "/org/mpris/MediaPlayer2/dunlin/track/";

/// A D-Bus object path for a track, for `mpris:trackid`.
///
/// Object path elements may only contain `[A-Za-z0-9_]`, while a TIDAL track id is an
/// opaque string, so anything else becomes `_`. The mapping only has to be stable and
/// unique enough for a client to notice "the track changed".
pub fn track_path(id: &TrackId) -> String {
    let mut path = String::with_capacity(PREFIX.len() + id.as_str().len());
    path.push_str(PREFIX);
    let mut wrote_any = false;
    for byte in id.as_str().bytes() {
        let keep = byte.is_ascii_alphanumeric() || byte == b'_';
        path.push(if keep { char::from(byte) } else { '_' });
        wrote_any = true;
    }
    if !wrote_any {
        path.push_str("unknown");
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_ids_pass_through() {
        assert_eq!(
            track_path(&TrackId::new("123456")),
            "/org/mpris/MediaPlayer2/dunlin/track/123456"
        );
    }

    #[test]
    fn characters_an_object_path_forbids_become_underscores() {
        assert_eq!(
            track_path(&TrackId::new("amber-static.01/x")),
            "/org/mpris/MediaPlayer2/dunlin/track/amber_static_01_x"
        );
    }

    #[test]
    fn an_empty_id_still_yields_a_valid_path() {
        assert_eq!(
            track_path(&TrackId::new("")),
            "/org/mpris/MediaPlayer2/dunlin/track/unknown"
        );
    }

    #[test]
    fn different_ids_yield_different_paths() {
        assert_ne!(
            track_path(&TrackId::new("1")),
            track_path(&TrackId::new("2"))
        );
    }
}
