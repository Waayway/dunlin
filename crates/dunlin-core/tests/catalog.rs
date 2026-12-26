//! The catalogue reads, and the one rule that makes search different from every other
//! list: decision D4.

mod support;

use dunlin_core::dto::{HomeItem, PlaySource};
use dunlin_core::{Core, FacadeError};
use support::{AI_TRACK_TITLE, ALBUM, ALBUM_TITLE, SEED, run};

#[test]
fn home_comes_back_with_shelves_that_have_something_in_them() {
    let core = Core::fake(SEED);
    let feed = run(core.home()).expect("the fake catalog has a home feed");
    assert!(!feed.shelves.is_empty());
    for shelf in &feed.shelves {
        assert!(!shelf.id.is_empty(), "a list UI needs a stable key");
        assert!(
            !shelf.items.is_empty(),
            "an empty shelf is dropped, not shown"
        );
        for item in &shelf.items {
            if let HomeItem::Album { album } = item {
                assert!(!album.title.is_empty());
            }
        }
    }
}

#[test]
fn an_album_page_carries_its_tracks_in_order() {
    let core = Core::fake(SEED);
    let detail = run(core.album(ALBUM.to_string())).expect("a fixture album");
    assert_eq!(detail.album.title, ALBUM_TITLE);
    assert_eq!(detail.tracks.len(), 5);
    let numbers: Vec<u32> = detail
        .tracks
        .iter()
        .map(|track| track.track_number)
        .collect();
    assert_eq!(numbers, vec![1, 2, 3, 4, 5]);
    assert!(detail.tracks.iter().all(|track| track.duration_ms > 0));
}

#[test]
fn an_unknown_id_is_a_typed_not_found_rather_than_a_panic() {
    let core = Core::fake(SEED);
    assert!(matches!(
        run(core.album("album-does-not-exist".to_string())),
        Err(FacadeError::NotFound { .. })
    ));
}

#[test]
fn an_artist_page_carries_top_tracks_and_a_discography() {
    let core = Core::fake(SEED);
    let album = run(core.album(ALBUM.to_string())).expect("a fixture album");
    let detail = run(core.artist(album.album.artist_id.clone())).expect("its artist");
    assert_eq!(detail.artist.name, album.album.artist_name);
    assert!(!detail.top_tracks.is_empty());
    assert!(!detail.albums.is_empty());
}

#[test]
fn the_library_holds_the_four_lists_a_collection_screen_shows() {
    let core = Core::fake(SEED);
    let library = run(core.library()).expect("the fake library");
    assert!(!library.favorite_tracks.is_empty());
    assert!(!library.albums.is_empty());
    assert!(!library.artists.is_empty());
    assert!(!library.playlists.is_empty());
}

#[test]
fn a_playlist_page_resolves_its_tracks() {
    let core = Core::fake(SEED);
    let library = run(core.library()).expect("the fake library");
    let id = library.playlists[0].id.clone();
    let detail = run(core.playlist(id.clone())).expect("a fixture playlist");
    assert_eq!(detail.playlist.id, id);
    assert!(!detail.tracks.is_empty());
}

/// D-21: the track menu's "Add to playlist".
#[test]
fn adding_tracks_to_a_playlist_grows_its_track_count() {
    let core = Core::fake(SEED);
    let library = run(core.library()).expect("the fake library");
    let playlist = library.playlists[0].clone();
    let track_id = run(core.album(ALBUM.to_string()))
        .expect("a fixture album")
        .tracks[0]
        .id
        .clone();

    run(core.add_tracks_to_playlist(playlist.id.clone(), vec![track_id])).expect("added");

    let after = run(core.library()).expect("the fake library");
    let updated = after
        .playlists
        .iter()
        .find(|p| p.id == playlist.id)
        .expect("the same playlist");
    assert_eq!(updated.track_count, playlist.track_count + 1);
}

#[test]
fn favoriting_a_track_shows_up_in_the_library() {
    let core = Core::fake(SEED);
    let before = run(core.library()).expect("the fake library");
    let candidate = run(core.album(ALBUM.to_string()))
        .expect("a fixture album")
        .tracks[0]
        .id
        .clone();
    let was_favorite = before
        .favorite_tracks
        .iter()
        .any(|track| track.id == candidate);

    run(core.set_favorite(candidate.clone(), !was_favorite)).expect("toggled");
    let after = run(core.library()).expect("the fake library");
    assert_eq!(
        after.favorite_tracks.iter().any(|t| t.id == candidate),
        !was_favorite
    );
}

#[test]
fn lyrics_come_back_synced_where_the_fixture_has_them_and_empty_where_it_does_not() {
    let core = Core::fake(SEED);
    let tracks = run(core.album(ALBUM.to_string()))
        .expect("a fixture album")
        .tracks;
    let with_lyrics: Vec<_> = tracks
        .iter()
        .map(|track| run(core.lyrics(track.id.clone())).expect("lyrics never fail"))
        .collect();
    assert!(
        with_lyrics
            .iter()
            .any(|lyrics| lyrics.synced && !lyrics.lines.is_empty()),
        "the fixture album has at least one synced lyric"
    );
    assert!(
        with_lyrics.iter().any(|lyrics| lyrics.lines.is_empty()),
        "and at least one track with none, which is not an error"
    );
    for lyrics in &with_lyrics {
        if lyrics.synced {
            assert!(lyrics.lines.iter().all(|line| line.at_ms.is_some()));
        }
    }
}

/// Decision D4, the whole of it, in one test: with AI tracks off an exact-title search
/// still finds the AI-tagged track, and playing it is refused with a typed error that
/// names it.
#[test]
fn an_exact_title_search_finds_an_ai_track_that_will_not_play() {
    let core = Core::fake(SEED);
    assert!(!core.allow_ai_tracks(), "off out of the box (D4)");

    let results = run(core.search(AI_TRACK_TITLE.to_string())).expect("search works offline");
    let found = results
        .tracks
        .iter()
        .find(|track| track.title == AI_TRACK_TITLE)
        .expect("search must not hide an AI track: that is the point of D4");
    assert!(found.ai, "and it must be badged as one");

    let refused = run(core.play(PlaySource::SingleTrack {
        id: found.id.clone(),
    }));
    assert_eq!(
        refused,
        Err(FacadeError::AiTrackBlocked {
            title: AI_TRACK_TITLE.to_string()
        }),
        "an AI track is refused by the backend, with a message that names it"
    );
}
