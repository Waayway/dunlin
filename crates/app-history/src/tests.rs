use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use app_core::{
    AlbumId, ArtistId, BoxFuture, CoreError, ImageId, Play, PlayContext, PlayHistory,
    PlaybackStatus, Player, PlayerState, Quality, RecentPlays, RepeatMode, ShuffleMode, TopPeriod,
    Track, TrackDuration, TrackId,
};

use crate::store::SqliteHistory;

fn store() -> SqliteHistory {
    SqliteHistory::in_memory().expect("an in-memory history opens")
}

fn play(track: &str, artist: &str, played_at: u64) -> Play {
    Play {
        track: TrackId::new(track),
        title: format!("Title {track}"),
        artist_id: ArtistId::new(artist),
        artist_name: format!("Artist {artist}"),
        album_id: AlbumId::new("al1"),
        album_title: "An Album".to_string(),
        cover: Some(ImageId::new("cover-1")),
        duration: TrackDuration::from_secs(200),
        quality: Quality::HiRes,
        played_at,
        listened_secs: 42,
        context: PlayContext::Album(AlbumId::new("al1")),
    }
}

fn recent(
    store: &SqliteHistory,
    filter: &str,
    limit: u32,
    offset: u32,
) -> Vec<app_core::RecordedPlay> {
    pollster::block_on(store.recent(RecentPlays {
        filter: filter.to_string(),
        limit,
        offset,
    }))
    .expect("the query runs")
}

fn record(store: &SqliteHistory, play: Play) {
    pollster::block_on(store.record(play)).expect("the insert runs");
}

#[test]
fn a_recorded_play_comes_back_whole() {
    let store = store();
    let original = play("t1", "ar1", 1_000);
    record(&store, original.clone());

    let rows = recent(&store, "", 10, 0);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].play, original);
    assert!(rows[0].id > 0);
}

#[test]
fn recent_plays_come_back_newest_first_and_page() {
    let store = store();
    for second in 1..=5 {
        record(&store, play(&format!("t{second}"), "ar1", 1_000 + second));
    }
    let first_page = recent(&store, "", 2, 0);
    assert_eq!(
        first_page
            .iter()
            .map(|row| row.play.track.to_string())
            .collect::<Vec<_>>(),
        vec!["t5", "t4"]
    );
    let second_page = recent(&store, "", 2, 2);
    assert_eq!(
        second_page
            .iter()
            .map(|row| row.play.track.to_string())
            .collect::<Vec<_>>(),
        vec!["t3", "t2"]
    );
    assert_eq!(recent(&store, "", 2, 4).len(), 1);
    assert!(recent(&store, "", 2, 99).is_empty());
}

#[test]
fn two_plays_in_the_same_second_keep_a_stable_order_across_pages() {
    let store = store();
    for track in ["t1", "t2", "t3", "t4"] {
        record(&store, play(track, "ar1", 7_000));
    }
    let all: Vec<String> = recent(&store, "", 10, 0)
        .iter()
        .map(|row| row.play.track.to_string())
        .collect();
    let paged: Vec<String> = [0, 2]
        .iter()
        .flat_map(|offset| recent(&store, "", 2, *offset))
        .map(|row| row.play.track.to_string())
        .collect();
    assert_eq!(all, paged);
}

#[test]
fn the_filter_matches_title_artist_and_album_case_insensitively() {
    let store = store();
    let mut odd = play("t2", "ar2", 2_000);
    odd.title = "Harbour Lights".to_string();
    odd.artist_name = "Nova Fenwick".to_string();
    odd.album_title = "Low Tide Radio".to_string();
    record(&store, play("t1", "ar1", 1_000));
    record(&store, odd);

    for filter in ["harbour", "HARBOUR", "fenwick", "low tide"] {
        let rows = recent(&store, filter, 10, 0);
        assert_eq!(rows.len(), 1, "{filter}");
        assert_eq!(rows[0].play.track, TrackId::new("t2"), "{filter}");
    }
    assert_eq!(recent(&store, "", 10, 0).len(), 2);
    assert!(recent(&store, "nothing matches this", 10, 0).is_empty());
}

#[test]
fn a_filter_containing_sql_wildcards_is_a_literal_search() {
    let store = store();
    let mut odd = play("t2", "ar2", 2_000);
    odd.title = "100% Cotton".to_string();
    record(&store, play("t1", "ar1", 1_000));
    record(&store, odd);

    // Unescaped, `%` would match every row; `_` would match any single character.
    let rows = recent(&store, "100%", 10, 0);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].play.track, TrackId::new("t2"));
    assert!(recent(&store, "_itle t1", 10, 0).is_empty());
}

#[test]
fn most_played_tracks_count_plays_in_the_period_only() {
    let store = store();
    for _ in 0..3 {
        record(&store, play("t1", "ar1", 5_000));
    }
    for _ in 0..5 {
        // Older than the window below: must not be counted at all.
        record(&store, play("t2", "ar1", 100));
    }
    record(&store, play("t3", "ar2", 6_000));

    let top =
        pollster::block_on(store.top_tracks(TopPeriod::since(1_000), 10)).expect("the query runs");
    assert_eq!(
        top.iter()
            .map(|entry| (entry.track.to_string(), entry.plays))
            .collect::<Vec<_>>(),
        vec![("t1".to_string(), 3), ("t3".to_string(), 1)]
    );
    assert_eq!(top[0].title, "Title t1");
    assert_eq!(top[0].cover, Some(ImageId::new("cover-1")));
}

#[test]
fn a_month_window_counts_that_month_and_neither_neighbour() {
    let store = store();
    let november = app_core::ActivityMonth::new(2026, 11);
    let first_second = november.start_unix();
    let last_second = november.end_unix() - 1;

    // Two plays inside November, one in the last second of October and one in the first
    // second of December: the boundaries are what a monthly page gets wrong.
    record(&store, play("t-in-1", "ar1", first_second));
    record(&store, play("t-in-2", "ar1", last_second));
    record(&store, play("t-october", "ar2", first_second - 1));
    record(&store, play("t-december", "ar3", november.end_unix()));

    let top = pollster::block_on(store.top_tracks(november.period(), 10)).expect("the query runs");
    let mut ids: Vec<String> = top.iter().map(|entry| entry.track.to_string()).collect();
    ids.sort();
    assert_eq!(ids, vec!["t-in-1".to_string(), "t-in-2".to_string()]);

    let artists =
        pollster::block_on(store.top_artists(november.period(), 10)).expect("the query runs");
    assert_eq!(
        artists
            .iter()
            .map(|entry| (entry.artist.to_string(), entry.plays))
            .collect::<Vec<_>>(),
        vec![("ar1".to_string(), 2)],
        "only November's artist, with both of its plays"
    );

    let october =
        pollster::block_on(store.top_tracks(november.previous().period(), 10)).expect("runs");
    assert_eq!(
        october
            .iter()
            .map(|e| e.track.to_string())
            .collect::<Vec<_>>(),
        vec!["t-october".to_string()],
        "stepping back a month shows the month before, not a widening window"
    );
}

#[test]
fn most_played_artists_count_every_play_of_their_tracks() {
    let store = store();
    record(&store, play("t1", "ar1", 5_000));
    record(&store, play("t2", "ar1", 5_001));
    record(&store, play("t3", "ar1", 5_002));
    record(&store, play("t4", "ar2", 5_003));

    let top =
        pollster::block_on(store.top_artists(TopPeriod::since(0), 10)).expect("the query runs");
    assert_eq!(
        top.iter()
            .map(|entry| (entry.artist.to_string(), entry.plays))
            .collect::<Vec<_>>(),
        vec![("ar1".to_string(), 3), ("ar2".to_string(), 1)]
    );
    assert_eq!(top[0].name, "Artist ar1");
}

#[test]
fn the_most_played_limit_is_honoured() {
    let store = store();
    for index in 0..10 {
        record(
            &store,
            play(&format!("t{index}"), &format!("ar{index}"), 5_000),
        );
    }
    assert_eq!(
        pollster::block_on(store.top_tracks(TopPeriod::since(0), 3))
            .expect("the query runs")
            .len(),
        3
    );
    assert_eq!(
        pollster::block_on(store.top_artists(TopPeriod::since(0), 2))
            .expect("the query runs")
            .len(),
        2
    );
}

#[test]
fn deleting_one_entry_leaves_the_rest() {
    let store = store();
    record(&store, play("t1", "ar1", 1_000));
    record(&store, play("t2", "ar1", 2_000));
    let rows = recent(&store, "", 10, 0);
    pollster::block_on(store.delete(rows[0].id)).expect("the delete runs");

    let left = recent(&store, "", 10, 0);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].play.track, TrackId::new("t1"));
}

#[test]
fn deleting_an_unknown_id_is_a_no_op() {
    let store = store();
    record(&store, play("t1", "ar1", 1_000));
    pollster::block_on(store.delete(9_999)).expect("the delete runs");
    assert_eq!(recent(&store, "", 10, 0).len(), 1);
}

#[test]
fn clearing_empties_the_history() {
    let store = store();
    record(&store, play("t1", "ar1", 1_000));
    record(&store, play("t2", "ar1", 2_000));
    pollster::block_on(store.clear()).expect("the clear runs");
    assert!(recent(&store, "", 10, 0).is_empty());
    assert!(
        pollster::block_on(store.top_tracks(TopPeriod::since(0), 10))
            .expect("the query runs")
            .is_empty()
    );
}

#[test]
fn every_context_kind_survives_a_round_trip_through_the_table() {
    let store = store();
    let contexts = [
        PlayContext::Album(AlbumId::new("al9")),
        PlayContext::Playlist(app_core::PlaylistId::new("pl9")),
        PlayContext::Artist(ArtistId::new("ar9")),
        PlayContext::Mix(String::from("mix9")),
        PlayContext::Search,
        PlayContext::Favorites,
        PlayContext::None,
    ];
    for (index, context) in contexts.iter().enumerate() {
        let mut row = play(&format!("t{index}"), "ar1", 1_000 + index as u64);
        row.context = context.clone();
        record(&store, row);
    }
    let stored: Vec<PlayContext> = recent(&store, "", 10, 0)
        .into_iter()
        .rev()
        .map(|row| row.play.context)
        .collect();
    assert_eq!(stored, contexts.to_vec());
}

#[test]
fn a_play_with_no_cover_round_trips_as_none() {
    let store = store();
    let mut row = play("t1", "ar1", 1_000);
    row.cover = None;
    record(&store, row);
    assert_eq!(recent(&store, "", 10, 0)[0].play.cover, None);
}

#[test]
fn a_history_file_keeps_its_rows_across_opens() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("nested").join("history.sqlite3");
    {
        let store = SqliteHistory::open(&path).expect("it opens");
        record(&store, play("t1", "ar1", 1_000));
    }
    let reopened = SqliteHistory::open(&path).expect("it reopens");
    assert_eq!(recent(&reopened, "", 10, 0).len(), 1);
}

/// A `Player` that does nothing but hand out snapshots the test pushes into it.
///
/// `app_fakes::FakePlayer` would be the natural stand-in, but `app-fakes` depends on
/// this crate (it builds `--fake` mode's in-memory history), so depending back on it —
/// even as a dev-dependency — would be a cycle. The recorder only ever calls
/// `subscribe`, so this covers exactly the surface it uses.
struct SnapshotPlayer {
    senders: Mutex<Vec<Sender<PlayerState>>>,
    state: Mutex<PlayerState>,
}

impl SnapshotPlayer {
    fn new() -> Self {
        Self {
            senders: Mutex::new(Vec::new()),
            state: Mutex::new(PlayerState::default()),
        }
    }

    fn push(&self, state: PlayerState) {
        *self.lock_state() = state.clone();
        self.senders
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|sender| sender.send(state.clone()).is_ok());
    }

    fn lock_state(&self) -> MutexGuard<'_, PlayerState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// Every transport method the recorder never calls, as a one-line `Ok(())`.
macro_rules! ok {
    ($name:ident ( $( $ty:ty ),* )) => {
        fn $name(&self, $( _: $ty ),*) -> BoxFuture<'_, Result<(), CoreError>> {
            Box::pin(async { Ok(()) })
        }
    };
}

impl Player for SnapshotPlayer {
    ok!(load_queue(Vec<Track>, usize, PlayContext, String));
    ok!(restore_queue(Vec<Track>, usize, PlayContext, String, Vec<Track>, TrackDuration));
    ok!(play());
    ok!(pause());
    ok!(next());
    ok!(previous());
    ok!(seek(TrackDuration));
    ok!(set_volume(f32));
    ok!(set_speed(app_core::PlaybackSpeed));
    ok!(enqueue_next(Vec<Track>));
    ok!(enqueue_last(Vec<Track>));
    ok!(remove_from_queue(usize));
    ok!(jump_to(usize));
    ok!(clear_queue_after_current());
    ok!(set_shuffle(ShuffleMode));
    ok!(reshuffle());
    ok!(set_repeat(RepeatMode));
    ok!(move_in_queue(usize, usize));
    ok!(clear_user_queue());
    ok!(remove_from_user_queue(usize));
    ok!(move_in_user_queue(usize, usize));
    ok!(jump_to_user_queue(usize));

    fn state(&self) -> PlayerState {
        self.lock_state().clone()
    }

    fn subscribe(&self) -> Receiver<PlayerState> {
        let (sender, receiver) = channel();
        self.senders
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(sender);
        receiver
    }

    fn set_output_hint(&self, _output: Option<app_core::OutputInfo>) {}
}

fn a_track() -> Track {
    Track {
        meta: Default::default(),
        id: TrackId::new("t1"),
        title: "Low Tide".to_string(),
        artist_id: ArtistId::new("ar1"),
        artist_name: "Nova Fenwick".to_string(),
        album_id: AlbumId::new("al1"),
        album_title: "Low Tide Radio".to_string(),
        track_number: 1,
        disc_number: 1,
        duration: TrackDuration::from_secs(60),
        quality: Quality::Lossless,
        explicit: false,
        ai: false,
        cover: Some(ImageId::new("cover-1")),
    }
}

fn playing_at(second: u64) -> PlayerState {
    PlayerState {
        queue: vec![a_track()],
        queue_index: Some(0),
        status: PlaybackStatus::Playing,
        position: TrackDuration::from_secs(second),
        context: PlayContext::Album(AlbumId::new("al1")),
        ..PlayerState::default()
    }
}

#[test]
fn the_recorder_writes_a_row_once_a_track_counts_as_a_listen() {
    let player = Arc::new(SnapshotPlayer::new());
    let history = Arc::new(store());
    let mut handle =
        crate::recorder::start(player.clone(), history.clone() as Arc<dyn PlayHistory>)
            .expect("it starts");

    // A 60s track: half of it (30s) is the threshold. Walk the position one second at a
    // time, the way a real player's snapshots arrive.
    for second in 0..=29 {
        player.push(playing_at(second));
    }
    assert!(
        !wait_for_rows(&history, 1, Duration::from_millis(300)),
        "29 seconds is below the threshold"
    );
    player.push(playing_at(30));

    assert!(
        wait_for_rows(&history, 1, Duration::from_secs(5)),
        "the recorder never wrote the play"
    );
    let rows = recent(&history, "", 10, 0);
    assert_eq!(rows[0].play.track, TrackId::new("t1"));
    assert_eq!(rows[0].play.title, "Low Tide");
    assert_eq!(rows[0].play.artist_name, "Nova Fenwick");
    assert_eq!(rows[0].play.cover, Some(ImageId::new("cover-1")));
    assert_eq!(
        rows[0].play.context,
        PlayContext::Album(AlbumId::new("al1"))
    );

    // And only once, however long it keeps playing.
    for second in 31..=59 {
        player.push(playing_at(second));
    }
    assert!(!wait_for_rows(&history, 2, Duration::from_millis(300)));

    handle.shutdown();
    handle.shutdown();
}

#[test]
fn the_recorder_writes_nothing_for_a_track_that_is_skipped_early() {
    let player = Arc::new(SnapshotPlayer::new());
    let history = Arc::new(store());
    let mut handle =
        crate::recorder::start(player.clone(), history.clone() as Arc<dyn PlayHistory>)
            .expect("it starts");

    for second in 0..=10 {
        player.push(playing_at(second));
    }
    player.push(PlayerState::default());
    assert!(!wait_for_rows(&history, 1, Duration::from_millis(400)));
    handle.shutdown();
}

#[test]
fn dropping_the_handle_stops_the_thread() {
    let player = Arc::new(SnapshotPlayer::new());
    let history = Arc::new(store());
    let handle =
        crate::recorder::start(player, history as Arc<dyn PlayHistory>).expect("it starts");
    let started = Instant::now();
    drop(handle);
    // The thread's recv timeout bounds how long a clean stop can take.
    assert!(started.elapsed() < Duration::from_secs(2));
}

/// Polls until the history holds at least `wanted` rows; false if it never got there
/// within `within`.
fn wait_for_rows(history: &SqliteHistory, wanted: usize, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    loop {
        if recent(history, "", 100, 0).len() >= wanted {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The dir-taking constructor: Android hands over `filesDir` and gets the same database
/// name the desktop uses, in the directory it asked for and nowhere else. A fresh
/// `TempDir` per test, so a parallel run cannot open the same file twice.
#[test]
fn in_dir_puts_the_database_in_the_directory_it_was_given() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let history = SqliteHistory::in_dir(dir.path()).expect("the history opens");
    history
        .record_now(&play("track-1", "a1", 1_700_000_000))
        .expect("a row is written");
    let file = dir.path().join("history.sqlite3");
    assert!(file.is_file(), "no history.sqlite3 in the given directory");
    // Reopened from the same path: the row survived, so this really is one file on disk
    // and not an in-memory database with a tidy name.
    drop(history);
    let reopened = SqliteHistory::in_dir(dir.path()).expect("the history reopens");
    assert_eq!(recent(&reopened, "", 10, 0).len(), 1);
}

#[test]
fn two_directories_hold_two_independent_histories() {
    let one = tempfile::tempdir().expect("a temp dir");
    let two = tempfile::tempdir().expect("a temp dir");
    let first = SqliteHistory::in_dir(one.path()).expect("the first opens");
    let second = SqliteHistory::in_dir(two.path()).expect("the second opens");
    first
        .record_now(&play("track-1", "a1", 1_700_000_000))
        .expect("a row is written");
    assert_eq!(recent(&first, "", 10, 0).len(), 1);
    assert_eq!(recent(&second, "", 10, 0).len(), 0);
}

/// A missing parent is created (`open` does the `create_dir_all`), because on a phone the
/// directory handed over is real but a sub-directory of it may not be yet.
#[test]
fn in_dir_creates_a_directory_that_does_not_exist_yet() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let nested = dir.path().join("data").join("dunlin");
    SqliteHistory::in_dir(&nested).expect("the history opens");
    assert!(nested.join("history.sqlite3").is_file());
}
