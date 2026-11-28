use crate::scrobble::{Listen, ListenInfo};

/// Form parameters for `track.updateNowPlaying`, without `api_key`, `sk` or `api_sig`
/// (the client adds those).
pub fn now_playing_params(info: &ListenInfo) -> Vec<(String, String)> {
    let mut params = vec![
        ("method".to_string(), "track.updateNowPlaying".to_string()),
        ("artist".to_string(), info.artist.clone()),
        ("track".to_string(), info.title.clone()),
    ];
    if !info.album.is_empty() {
        params.push(("album".to_string(), info.album.clone()));
    }
    if info.duration_secs > 0 {
        params.push(("duration".to_string(), info.duration_secs.to_string()));
    }
    if info.track_number > 0 {
        params.push(("trackNumber".to_string(), info.track_number.to_string()));
    }
    params
}

/// Form parameters for `track.scrobble`. A batch is indexed: `artist[0]`, `artist[1]` ...
/// up to 50, which is the documented maximum.
pub fn scrobble_params(listens: &[Listen]) -> Vec<(String, String)> {
    let mut params = vec![("method".to_string(), "track.scrobble".to_string())];
    for (index, listen) in listens.iter().enumerate() {
        let info = &listen.info;
        params.push((format!("artist[{index}]"), info.artist.clone()));
        params.push((format!("track[{index}]"), info.title.clone()));
        params.push((format!("timestamp[{index}]"), listen.started_at.to_string()));
        if !info.album.is_empty() {
            params.push((format!("album[{index}]"), info.album.clone()));
        }
        if info.duration_secs > 0 {
            params.push((format!("duration[{index}]"), info.duration_secs.to_string()));
        }
        if info.track_number > 0 {
            params.push((
                format!("trackNumber[{index}]"),
                info.track_number.to_string(),
            ));
        }
    }
    params
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> ListenInfo {
        ListenInfo::from_track(&app_fakes::build_tracks().swap_remove(0))
    }

    fn value<'a>(params: &'a [(String, String)], name: &str) -> Option<&'a str> {
        params
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn now_playing_carries_the_method_artist_and_track() {
        let info = info();
        let params = now_playing_params(&info);
        assert_eq!(value(&params, "method"), Some("track.updateNowPlaying"));
        assert_eq!(value(&params, "artist"), Some(info.artist.as_str()));
        assert_eq!(value(&params, "track"), Some(info.title.as_str()));
        assert_eq!(value(&params, "album"), Some(info.album.as_str()));
        assert_eq!(
            value(&params, "duration"),
            Some(info.duration_secs.to_string().as_str())
        );
    }

    #[test]
    fn empty_optional_fields_are_left_out() {
        let mut info = info();
        info.album = String::new();
        info.duration_secs = 0;
        info.track_number = 0;
        let params = now_playing_params(&info);
        assert_eq!(value(&params, "album"), None);
        assert_eq!(value(&params, "duration"), None);
        assert_eq!(value(&params, "trackNumber"), None);
    }

    #[test]
    fn a_single_scrobble_is_indexed_from_zero() {
        let params = scrobble_params(&[Listen::new(info(), 1_700_000_000)]);
        assert_eq!(value(&params, "method"), Some("track.scrobble"));
        assert_eq!(value(&params, "timestamp[0]"), Some("1700000000"));
        assert!(value(&params, "artist[0]").is_some());
        assert_eq!(value(&params, "artist[1]"), None);
    }

    #[test]
    fn a_batch_indexes_every_listen() {
        let listens: Vec<Listen> = (0..3)
            .map(|index| Listen::new(info(), 1_700_000_000 + index))
            .collect();
        let params = scrobble_params(&listens);
        for index in 0..3u64 {
            assert_eq!(
                value(&params, &format!("timestamp[{index}]")),
                Some((1_700_000_000 + index).to_string().as_str())
            );
        }
        assert_eq!(value(&params, "timestamp[3]"), None);
    }

    #[test]
    fn an_empty_batch_is_just_the_method() {
        assert_eq!(scrobble_params(&[]).len(), 1);
    }
}
