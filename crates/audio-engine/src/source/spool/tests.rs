use super::*;
use crate::source::MemorySource;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// A byte source, seekable like `HttpSource`, that counts how many times `seek` was
/// called (what proves a spooled seek inside the fetched span never touches the
/// wrapped source again) and — when `delay` is set — yields a few bytes at a time with
/// a short sleep between them, so a test can observe or interrupt it mid-flight instead
/// of racing a near-instant in-memory copy.
struct CountingSource {
    cursor: Cursor<Vec<u8>>,
    seeks: Arc<AtomicUsize>,
    delay: Duration,
}

impl CountingSource {
    fn new(bytes: Vec<u8>) -> (Self, Arc<AtomicUsize>) {
        Self::throttled(bytes, Duration::ZERO)
    }

    fn throttled(bytes: Vec<u8>, delay: Duration) -> (Self, Arc<AtomicUsize>) {
        let seeks = Arc::new(AtomicUsize::new(0));
        (
            Self {
                cursor: Cursor::new(bytes),
                seeks: Arc::clone(&seeks),
                delay,
            },
            seeks,
        )
    }
}

impl Read for CountingSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.delay.is_zero() {
            return self.cursor.read(buf);
        }
        std::thread::sleep(self.delay);
        let capped = buf.len().min(256);
        self.cursor.read(&mut buf[..capped])
    }
}

impl Seek for CountingSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.seeks.fetch_add(1, Ordering::SeqCst);
        self.cursor.seek(pos)
    }
}

impl AudioSource for CountingSource {
    fn byte_len(&self) -> Option<u64> {
        Some(self.cursor.get_ref().len() as u64)
    }

    fn is_seekable(&self) -> bool {
        true
    }
}

/// A byte source that sleeps a little before every read, so a test can read the first
/// bytes of a spool before the whole source has finished.
struct SlowSource {
    cursor: Cursor<Vec<u8>>,
    delay: Duration,
}

impl Read for SlowSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        std::thread::sleep(self.delay);
        // One small step at a time, so the writer thread's progress is observable.
        let capped = buf.len().min(64);
        self.cursor.read(&mut buf[..capped])
    }
}

impl Seek for SlowSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.cursor.seek(pos)
    }
}

impl AudioSource for SlowSource {
    fn byte_len(&self) -> Option<u64> {
        Some(self.cursor.get_ref().len() as u64)
    }

    fn is_seekable(&self) -> bool {
        true
    }
}

fn fixture_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("audio-engine-spool-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn pattern_bytes(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

fn config(dir: &Path) -> SpoolConfig {
    SpoolConfig {
        dir: dir.to_path_buf(),
        ahead: BufferAhead::Long,
    }
}

#[test]
fn bytes_round_trip_through_the_spool_file() {
    let dir = fixture_dir("round-trip");
    let bytes = pattern_bytes(200_000);
    let inner = Box::new(MemorySource::new(bytes.clone()));

    let mut source = spool_if_configured(inner, &config(&dir), "track-a", None);
    let mut out = Vec::new();
    source.read_to_end(&mut out).expect("read all");

    assert_eq!(out.len(), bytes.len());
    let checksum = |b: &[u8]| {
        b.iter()
            .fold(0u64, |acc, byte| acc.wrapping_add(*byte as u64))
    };
    assert_eq!(
        checksum(&out),
        checksum(&bytes),
        "checksum must match the source"
    );
    assert_eq!(out, bytes);
}

#[test]
fn the_first_bytes_are_readable_before_the_whole_track_has_arrived() {
    let dir = fixture_dir("early-read");
    // `SlowSource` hands over at most 64 bytes per 20ms read, so this fixture takes
    // 80+ seconds to deliver in full — the test itself never waits for that; it only
    // reads the first 64 bytes, so a generous bound here still proves "before the
    // whole track" rather than merely "it eventually returns" (which a 5s bound next
    // to a fixture quick enough to fully deliver inside 5s would not).
    let bytes = pattern_bytes(256 * 1024);
    let inner = Box::new(SlowSource {
        cursor: Cursor::new(bytes.clone()),
        delay: Duration::from_millis(20),
    });

    let started = Instant::now();
    let mut source = spool_if_configured(inner, &config(&dir), "track-b", None);
    let mut head = [0u8; 64];
    source.read_exact(&mut head).expect("read the first chunk");
    assert_eq!(&head, &bytes[..64]);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "should not have waited anywhere near the whole (slow) track to read the start"
    );
}

#[test]
fn seeking_inside_the_fetched_part_never_touches_the_wrapped_source_again() {
    let dir = fixture_dir("seek-inside");
    let bytes = pattern_bytes(50_000);
    let (inner, seeks) = CountingSource::new(bytes.clone());

    let mut source = spool_if_configured(Box::new(inner), &config(&dir), "track-c", None);
    let mut out = Vec::new();
    source
        .read_to_end(&mut out)
        .expect("read all so the whole span is on disk");
    assert_eq!(out, bytes);

    let seeks_before = seeks.load(Ordering::SeqCst);
    source.seek(SeekFrom::Start(1_000)).expect("seek inside");
    let mut buf = [0u8; 500];
    source.read_exact(&mut buf).expect("read after the seek");
    assert_eq!(&buf, &bytes[1_000..1_500]);
    assert_eq!(
        seeks.load(Ordering::SeqCst),
        seeks_before,
        "a seek inside the already-spooled span must be a local file read, not a new fetch"
    );
}

#[test]
fn seeking_beyond_the_fetched_part_resumes_the_wrapped_source_there() {
    let dir = fixture_dir("seek-beyond");
    let bytes = pattern_bytes(50_000);
    // Throttled: a plain in-memory copy would finish spooling the whole (small) fixture
    // in one `read` before the test ever gets to seek, making "beyond" unreachable.
    let (inner, seeks) = CountingSource::throttled(bytes.clone(), Duration::from_millis(2));

    let mut source = spool_if_configured(Box::new(inner), &config(&dir), "track-d", None);
    let mut head = vec![0u8; 100];
    source
        .read_exact(&mut head)
        .expect("read a little, well short of the end");

    let seeks_before = seeks.load(Ordering::SeqCst);
    source
        .seek(SeekFrom::Start(40_000))
        .expect("seek past what has been fetched so far");
    let mut tail = vec![0u8; 1_000];
    source
        .read_exact(&mut tail)
        .expect("read from the new offset");
    assert_eq!(
        &tail,
        &bytes[40_000..41_000],
        "must resume at the requested offset"
    );
    assert!(
        seeks.load(Ordering::SeqCst) > seeks_before,
        "a seek beyond the fetched span must restart the wrapped source's own fetch"
    );
}

#[test]
fn the_spool_file_disappears_when_the_source_is_dropped() {
    let dir = fixture_dir("drop-cleanup");
    let bytes = pattern_bytes(10_000);
    let inner = Box::new(MemorySource::new(bytes));

    let mut source = spool_if_configured(inner, &config(&dir), "track-e", None);
    let mut head = [0u8; 16];
    source.read_exact(&mut head).expect("read a little");

    let entries_before: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert!(
        !entries_before.is_empty(),
        "the spool file should have been created"
    );

    drop(source);

    let entries_after: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert!(
        entries_after.is_empty(),
        "dropping the source must remove its spool file: {entries_after:?}"
    );
}

#[test]
fn standard_buffer_ahead_returns_the_inner_source_unchanged_and_spools_nothing() {
    let dir = fixture_dir("standard");
    let bytes = pattern_bytes(1_000);
    let inner = Box::new(MemorySource::new(bytes));

    let config = SpoolConfig {
        dir: dir.clone(),
        ahead: BufferAhead::Standard,
    };
    let _source = spool_if_configured(inner, &config, "track-f", None);

    assert!(
        !dir.exists() || std::fs::read_dir(&dir).unwrap().next().is_none(),
        "Standard must not create a spool directory or file at all"
    );
}

#[test]
fn the_low_disk_guard_refuses_to_spool_regardless_of_the_setting() {
    assert!(!should_spool(BufferAhead::Long, Some(100)));
    assert!(!should_spool(BufferAhead::Long, None));
    assert!(should_spool(BufferAhead::Long, Some(disk::MIN_FREE_BYTES)));
    assert!(!should_spool(BufferAhead::Standard, Some(u64::MAX)));
}

#[test]
fn the_spool_directory_is_wiped_of_leftovers_but_a_fresh_one_still_spools() {
    let dir = fixture_dir("wipe-then-spool");
    std::fs::write(dir.join("leftover.spool"), b"stale").unwrap();

    wipe_spool_dir(&dir);
    assert!(!dir.join("leftover.spool").exists());

    let bytes = pattern_bytes(5_000);
    let inner = Box::new(MemorySource::new(bytes.clone()));
    let mut source = spool_if_configured(inner, &config(&dir), "track-g", None);
    let mut out = Vec::new();
    source.read_to_end(&mut out).expect("read all");
    assert_eq!(out, bytes);
}

/// A completed download, kept: the promotion callback fires with the file's path and
/// the file is not removed — the mechanism phase 22b's local cache is built on.
#[test]
fn a_fully_downloaded_file_is_handed_to_on_promote_instead_of_being_deleted_when_kept() {
    let dir = fixture_dir("promote-complete");
    let bytes = pattern_bytes(2_000);
    let inner = Box::new(MemorySource::new(bytes.clone()));
    let should_keep = Arc::new(AtomicBool::new(true));
    let promoted_path = Arc::new(std::sync::Mutex::new(None));
    let promoted_path_clone = Arc::clone(&promoted_path);

    let mut source = spool_if_configured(
        inner,
        &config(&dir),
        "track-h",
        Some(Promotion {
            should_keep: Arc::clone(&should_keep),
            on_promote: Box::new(move |path| {
                *promoted_path_clone.lock().unwrap() = Some(path);
            }),
        }),
    );
    let mut out = Vec::new();
    source.read_to_end(&mut out).expect("read the whole track");
    assert_eq!(out, bytes);

    drop(source);

    let promoted = promoted_path.lock().unwrap().clone();
    assert!(promoted.is_some(), "on_promote must have been called");
    assert!(
        promoted.unwrap().exists(),
        "the file must still exist at the path on_promote was given"
    );
}

/// `should_keep` only matters if the download actually finished: a track abandoned
/// partway through (skipped before the end) is never handed to `on_promote`, and its
/// partial file is removed exactly like an unmarked spool file always was.
#[test]
fn an_incomplete_download_is_deleted_even_when_should_keep_is_true() {
    let dir = fixture_dir("promote-incomplete");
    let bytes = pattern_bytes(50_000);
    let (inner, _seeks) = CountingSource::throttled(bytes, Duration::from_millis(5));
    let should_keep = Arc::new(AtomicBool::new(true));
    let on_promote_called = Arc::new(AtomicUsize::new(0));
    let on_promote_called_clone = Arc::clone(&on_promote_called);

    let mut source = spool_if_configured(
        Box::new(inner),
        &config(&dir),
        "track-i",
        Some(Promotion {
            should_keep,
            on_promote: Box::new(move |_path| {
                on_promote_called_clone.fetch_add(1, Ordering::SeqCst);
            }),
        }),
    );
    let mut head = [0u8; 16];
    source
        .read_exact(&mut head)
        .expect("read a little, well short of the end");

    drop(source);

    assert_eq!(
        on_promote_called.load(Ordering::SeqCst),
        0,
        "a partial download must never be promoted"
    );
    let entries: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert!(entries.is_empty(), "the partial file must be removed");
}

/// `should_keep` stays `false` by default (no caller asked for it): the file is removed
/// exactly as it always was, and the promotion callback is never invoked.
#[test]
fn a_complete_download_is_still_deleted_when_should_keep_is_false() {
    let dir = fixture_dir("promote-not-requested");
    let bytes = pattern_bytes(2_000);
    let inner = Box::new(MemorySource::new(bytes.clone()));
    let on_promote_called = Arc::new(AtomicUsize::new(0));
    let on_promote_called_clone = Arc::clone(&on_promote_called);

    let mut source = spool_if_configured(
        inner,
        &config(&dir),
        "track-j",
        Some(Promotion {
            should_keep: Arc::new(AtomicBool::new(false)),
            on_promote: Box::new(move |_path| {
                on_promote_called_clone.fetch_add(1, Ordering::SeqCst);
            }),
        }),
    );
    let mut out = Vec::new();
    source.read_to_end(&mut out).expect("read the whole track");

    drop(source);

    assert_eq!(on_promote_called.load(Ordering::SeqCst), 0);
    let entries: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
    assert!(entries.is_empty());
}
