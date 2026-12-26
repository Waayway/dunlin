use super::*;
use crate::decoder::Decoder;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The committed DASH set: a real `ffmpeg -f dash` FLAC encode of a 2s 440 Hz
/// stereo tone, cut into four ~0.5s fragmented-MP4 segments. See
/// `tests/fixtures/dash/stream.mpd` for the manifest ffmpeg wrote alongside
/// them (that MPD's `SegmentTimeline` is where the durations below come from).
const INIT: &[u8] = include_bytes!("../../../tests/fixtures/dash/init.mp4");
const SEG1: &[u8] = include_bytes!("../../../tests/fixtures/dash/seg-1.m4s");
const SEG2: &[u8] = include_bytes!("../../../tests/fixtures/dash/seg-2.m4s");
const SEG3: &[u8] = include_bytes!("../../../tests/fixtures/dash/seg-3.m4s");
const SEG4: &[u8] = include_bytes!("../../../tests/fixtures/dash/seg-4.m4s");

/// `<S t="0" d="22528" r="2" /><S d="20752" />` at `timescale="44100"`.
pub(crate) const SEGMENT_TICKS: [u64; 4] = [22_528, 22_528, 22_528, 20_752];
pub(crate) const TIMESCALE: u64 = 44_100;
/// Frames symphonia actually decodes out of the four segments concatenated.
pub(crate) const TOTAL_FRAMES: usize = 88_200;

pub(crate) fn segment_durations() -> Vec<Duration> {
    SEGMENT_TICKS
        .iter()
        .map(|ticks| Duration::from_secs_f64(*ticks as f64 / TIMESCALE as f64))
        .collect()
}

/// A tiny HTTP server for the fixture set, on a loopback port of the OS's
/// choosing. Non-blocking accept plus a stop flag, so it shuts down with the
/// test instead of leaking a thread parked in `accept`.
pub(crate) struct DashServer {
    base: String,
    stop: Arc<AtomicBool>,
    requests: Arc<Mutex<Vec<String>>>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl DashServer {
    /// Serves the whole fixture set.
    pub(crate) fn start() -> Self {
        Self::start_without(&[])
    }

    /// Serves the fixture set with `missing` paths answered `404`, standing in
    /// for a segment the CDN does not have.
    pub(crate) fn start_without(missing: &[&str]) -> Self {
        Self::start_inner(missing, Duration::ZERO, None)
    }

    /// Serves the whole fixture set, sleeping `delay` before answering every request —
    /// a stand-in for a weak connection slow enough that the fetch thread cannot keep
    /// the reader's buffer full.
    pub(crate) fn start_slow(delay: Duration) -> Self {
        Self::start_inner(&[], delay, None)
    }

    /// Serves the whole fixture set, but drops the connection (no response at all) the
    /// first `drops` times `flaky_path` is requested, before serving it normally — a
    /// stand-in for a cell hand-over mid-segment, which `DashSource` must resume from,
    /// never restarting the track over it.
    pub(crate) fn start_drops_then_recovers(flaky_path: &'static str, drops: usize) -> Self {
        Self::start_inner(&[], Duration::ZERO, Some((flaky_path, drops)))
    }

    fn start_inner(
        missing: &[&str],
        delay: Duration,
        flaky: Option<(&'static str, usize)>,
    ) -> Self {
        let mut files: HashMap<String, &'static [u8]> = HashMap::new();
        files.insert("/init.mp4".to_string(), INIT);
        files.insert("/seg-1.m4s".to_string(), SEG1);
        files.insert("/seg-2.m4s".to_string(), SEG2);
        files.insert("/seg-3.m4s".to_string(), SEG3);
        files.insert("/seg-4.m4s".to_string(), SEG4);
        for path in missing {
            files.remove(*path);
        }
        let (flaky_path, remaining_drops) = match flaky {
            Some((path, drops)) => (Some(path), AtomicUsize::new(drops)),
            None => (None, AtomicUsize::new(0)),
        };

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("local addr"));
        listener.set_nonblocking(true).expect("non-blocking");

        let stop = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let join = {
            let stop = Arc::clone(&stop);
            let requests = Arc::clone(&requests);
            std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let path = read_path(&stream);
                            requests
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push(path.clone());
                            let should_drop = flaky_path == Some(path.as_str())
                                && remaining_drops
                                    .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                                        n.checked_sub(1)
                                    })
                                    .is_ok();
                            if should_drop {
                                drop(stream);
                                continue;
                            }
                            if !delay.is_zero() {
                                std::thread::sleep(delay);
                            }
                            match files.get(&path) {
                                Some(body) => respond(&mut stream, "200 OK", body),
                                None => respond(&mut stream, "404 Not Found", b"missing"),
                            }
                        }
                        Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => return,
                    }
                }
            })
        };

        Self {
            base,
            stop,
            requests,
            join: Some(join),
        }
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub(crate) fn requests(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The fixture set as a `DashStream`, with the timeline the MPD carries.
    pub(crate) fn stream(&self) -> DashStream {
        DashStream {
            init_url: self.url("/init.mp4"),
            segments: DashSegments::Template {
                template: self.url("/seg-$Number$.m4s"),
                start_number: 1,
                count: 4,
            },
            segment_durations: segment_durations(),
            total_duration: Some(Duration::from_secs(2)),
            sample_rate: Some(44_100),
        }
    }
}

impl Drop for DashServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

fn read_path(stream: &TcpStream) -> String {
    let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
    let mut request_line = String::new();
    let _ = reader.read_line(&mut request_line);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
    }
    request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .to_string()
}

fn respond(stream: &mut TcpStream, status: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

/// A fast retry policy, scaled down from seconds to single-digit milliseconds with a
/// small total budget, for a test whose server never recovers — see `http::tests`'
/// `quick_retry` for the same shape. `pub(crate)` so `engine::tests::dash` (which drives
/// a `DashSource` through a real `Engine` rather than directly) can use it too.
pub(crate) fn quick_retry() -> crate::source::retry::RetryPolicy {
    crate::source::retry::RetryPolicy {
        steps: [
            Duration::from_millis(2),
            Duration::from_millis(2),
            Duration::from_millis(2),
            Duration::from_millis(2),
        ],
        steady: Duration::from_millis(2),
        budget: Duration::from_millis(30),
    }
}

/// [`DashSourceConfig::default`] with [`quick_retry`] in place of the real 90s budget.
pub(crate) fn quick_retry_config() -> DashSourceConfig {
    DashSourceConfig {
        retry: quick_retry(),
        ..DashSourceConfig::default()
    }
}

#[test]
fn concatenates_init_and_segments_into_the_whole_byte_stream() {
    let server = DashServer::start();
    let mut source = DashSource::open(server.stream()).expect("open");

    let mut out = Vec::new();
    source.read_to_end(&mut out).expect("read to end");

    let expected: Vec<u8> = [INIT, SEG1, SEG2, SEG3, SEG4].concat();
    assert_eq!(out.len(), expected.len());
    assert_eq!(out, expected, "bytes must arrive in play order");
    assert_eq!(source.byte_len(), None);
    assert!(!source.is_seekable(), "byte offsets are meaningless here");
}

#[test]
fn decodes_through_to_the_end_with_the_exact_sample_count() {
    let server = DashServer::start();
    let source = DashSource::open(server.stream()).expect("open");

    let mut decoder = Decoder::new(Box::new(source)).expect("symphonia opens the dash stream");
    let format = decoder.format();
    assert_eq!(format.sample_rate, 44_100);
    assert_eq!(format.channels, 2);

    let mut frames = 0usize;
    while let Some(buffer) = decoder.next_packet().expect("decode") {
        frames += buffer.frames();
    }
    assert_eq!(
        frames, TOTAL_FRAMES,
        "the four segments hold exactly 2s of 44.1 kHz audio"
    );
}

#[test]
fn the_prefetch_window_bounds_how_far_ahead_the_fetch_thread_runs() {
    let server = DashServer::start();
    let config = DashSourceConfig {
        prefetch_segments: 1,
        ..DashSourceConfig::default()
    };
    let mut source =
        DashSource::with_config(server.stream(), config).expect("open with a 1-segment window");

    // Read just the init segment's worth, then let the fetch thread settle.
    let mut head = vec![0u8; INIT.len()];
    source.read_exact(&mut head).expect("read the init segment");
    std::thread::sleep(Duration::from_millis(200));

    let requests = server.requests();
    assert!(
        requests.len() <= 3,
        "a 1-segment window should not have fetched the whole track: {requests:?}"
    );
    assert_eq!(requests.first().map(String::as_str), Some("/init.mp4"));
}

#[test]
fn a_slow_server_counts_a_stall_and_its_waited_time() {
    let server = DashServer::start_slow(Duration::from_millis(150));
    let stall = Arc::new(crate::source::stall::StallCounters::default());
    stall.track_started("t1");

    let mut source = DashSource::with_stalls(
        server.stream(),
        DashSourceConfig::default(),
        Some(Arc::clone(&stall)),
    )
    .expect("open");
    let mut out = Vec::new();
    source
        .read_to_end(&mut out)
        .expect("read all despite the slow server");
    assert_eq!(out.len(), [INIT, SEG1, SEG2, SEG3, SEG4].concat().len());

    let stats = stall.snapshot();
    assert!(
        stats.total_stalls >= 1,
        "a 150ms server should have stalled the reader"
    );
    assert!(
        stats.total_waited_ms >= 100,
        "waited {} ms, expected at least one full 150ms round trip",
        stats.total_waited_ms
    );
    assert_eq!(stats.track_stalls, stats.total_stalls);
}

#[test]
fn a_segment_dropped_a_few_times_recovers_without_restarting_the_track() {
    let server = DashServer::start_drops_then_recovers("/seg-2.m4s", 3);
    let mut source = DashSource::with_config(server.stream(), quick_retry_config()).expect("open");

    let mut out = Vec::new();
    source
        .read_to_end(&mut out)
        .expect("three dropped connections must still recover within the budget");
    assert_eq!(
        out,
        [INIT, SEG1, SEG2, SEG3, SEG4].concat(),
        "a retry refetches the same segment, never a different one"
    );
}

#[test]
fn a_segment_that_never_recovers_fails_the_track_after_the_budget() {
    // Never-recovering is the same server `a_missing_segment_surfaces_as_a_read_error`
    // already covers for correctness; this one pins down the timing: the budget (not
    // the default 10s request timeout or 90s production budget) is what bounds it.
    let server = DashServer::start_without(&["/seg-2.m4s"]);
    let mut source = DashSource::with_config(server.stream(), quick_retry_config()).expect("open");

    let started = Instant::now();
    let mut out = Vec::new();
    let result = source.read_to_end(&mut out);
    assert!(
        result.is_err(),
        "a segment that never recovers must fail the track once the budget is spent"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the budget is 30ms: this must not hang anywhere near the default read timeout"
    );
}

#[test]
fn restarting_at_a_time_starts_from_that_segments_boundary() {
    let server = DashServer::start();
    let source = DashSource::open(server.stream()).expect("open");
    let handle = source.time_seek().expect("a timeline means time seeking");

    // 1.2s sits inside segment 3 (0.511s each), which starts at ~1.022s.
    let restart = handle
        .restart_at(Duration::from_millis(1_200))
        .expect("restart");
    let expected_start = segment_durations()[0] + segment_durations()[1];
    assert_eq!(restart.start, expected_start);

    let mut bytes = Vec::new();
    let mut restarted = restart.source;
    restarted.read_to_end(&mut bytes).expect("read restarted");
    assert_eq!(
        bytes,
        [INIT, SEG3, SEG4].concat(),
        "the init segment leads, then the segments from the target on"
    );
}

#[test]
fn a_stream_with_no_timeline_offers_no_time_seeking() {
    let server = DashServer::start();
    let mut stream = server.stream();
    stream.segment_durations.clear();
    let source = DashSource::open(stream).expect("open");
    assert!(source.time_seek().is_none());
}

#[test]
fn a_missing_segment_surfaces_as_a_read_error_after_the_good_bytes() {
    let server = DashServer::start_without(&["/seg-2.m4s"]);
    let mut source = DashSource::with_config(server.stream(), quick_retry_config()).expect("open");

    let mut delivered = 0usize;
    let mut buf = vec![0u8; 4096];
    let error = loop {
        match source.read(&mut buf) {
            Ok(0) => panic!("expected an error, got a clean end of stream"),
            Ok(n) => delivered += n,
            Err(e) => break e,
        }
    };
    assert!(
        error.to_string().contains("404"),
        "the error should name the failure: {error}"
    );
    assert!(
        !error.to_string().contains("http"),
        "the error must not leak the signed segment URL: {error}"
    );
    assert_eq!(
        delivered,
        INIT.len() + SEG1.len(),
        "everything fetched before the failure is still delivered"
    );
}

#[test]
fn a_missing_init_segment_fails_the_open_of_the_decoder() {
    let server = DashServer::start_without(&["/init.mp4"]);
    let source = DashSource::with_config(server.stream(), quick_retry_config())
        .expect("the handle itself opens");
    assert!(
        Decoder::new(Box::new(source)).is_err(),
        "with no init segment there is nothing for symphonia to probe"
    );
}

#[test]
fn dropping_the_source_stops_the_fetch_thread() {
    let server = DashServer::start();
    let config = DashSourceConfig {
        prefetch_segments: 1,
        ..DashSourceConfig::default()
    };
    let mut source = DashSource::with_config(server.stream(), config).expect("open");
    let mut head = vec![0u8; 64];
    source.read_exact(&mut head).expect("read a little");

    let started = Instant::now();
    drop(source);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "drop should join the fetch thread promptly, took {:?}",
        started.elapsed()
    );

    let at_drop = server.requests().len();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        server.requests().len(),
        at_drop,
        "no segment may be fetched after the source is dropped"
    );
}

#[test]
fn a_byte_seek_is_unsupported_but_asking_where_we_are_is_fine() {
    let server = DashServer::start();
    let mut source = DashSource::open(server.stream()).expect("open");
    let mut head = vec![0u8; 32];
    source.read_exact(&mut head).expect("read a little");

    assert_eq!(source.stream_position().expect("stream_position"), 32);
    assert_eq!(
        source
            .seek(SeekFrom::Start(1_000))
            .expect_err("byte seek must fail")
            .kind(),
        io::ErrorKind::Unsupported
    );
}
