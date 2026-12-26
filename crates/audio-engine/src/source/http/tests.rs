use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex as StdMutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn read_request(stream: &TcpStream) -> (String, Option<(u64, Option<u64>)>) {
    let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
    let mut request_line = String::new();
    reader
        .read_line(&mut request_line)
        .expect("read request line");
    let mut range = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        if line == "\r\n" || line.is_empty() {
            break;
        }
        // Header names are case-insensitive on the wire; `http`/`hyper` send
        // `range` in lowercase, not the `Range` of the RFC's example text.
        if let Some(value) = line
            .to_ascii_lowercase()
            .strip_prefix("range: bytes=")
            .map(str::trim)
            .map(str::to_string)
        {
            let mut parts = value.splitn(2, '-');
            let start: u64 = parts.next().unwrap_or("0").parse().unwrap_or(0);
            let end: Option<u64> = parts.next().and_then(|s| s.parse().ok());
            range = Some((start, end));
        }
    }
    (request_line, range)
}

fn write_full(stream: &mut TcpStream, status: &str, headers: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 {status}\r\n{headers}Connection: close\r\n\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn bind() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/track", listener.local_addr().unwrap());
    (listener, url)
}

type SeenRanges = Vec<Option<(u64, Option<u64>)>>;

/// A server that honours `Range` precisely, serving `file`.
fn spawn_range_server(
    file: &'static [u8],
    connections: usize,
) -> (String, std::thread::JoinHandle<SeenRanges>) {
    let (listener, url) = bind();
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for _ in 0..connections {
            let (mut stream, _) = listener.accept().expect("accept");
            let (_, range) = read_request(&stream);
            seen.push(range);
            let (start, end) = range.unwrap_or((0, Some(file.len() as u64 - 1)));
            let end = end
                .unwrap_or(file.len() as u64 - 1)
                .min(file.len() as u64 - 1);
            let start = start.min(file.len() as u64);
            let slice =
                &file[start as usize..=(end as usize).max(start as usize).min(file.len() - 1)];
            let headers = format!(
                "Content-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\n",
                start,
                end,
                file.len(),
                slice.len()
            );
            write_full(&mut stream, "206 Partial Content", &headers, slice);
        }
        seen
    });
    (url, handle)
}

/// A server that drops the connection after a short, partial write once,
/// then serves the retried request in full.
fn spawn_flaky_range_server(file: &'static [u8]) -> String {
    let (listener, url) = bind();
    std::thread::spawn(move || {
        // Probe request: bytes=0-, answered in full.
        let (mut stream, _) = listener.accept().expect("accept probe");
        let _ = read_request(&stream);
        let headers = format!(
            "Content-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\n",
            file.len() - 1,
            file.len(),
            file.len()
        );
        write_full(&mut stream, "206 Partial Content", &headers, file);

        // First chunk request: promise the full body, then drop after a few bytes.
        let (mut stream, _) = listener.accept().expect("accept first chunk");
        let (_, range) = read_request(&stream);
        let start = range.map(|(s, _)| s).unwrap_or(0) as usize;
        let remaining = &file[start..];
        let headers = format!(
            "Content-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\n",
            start,
            file.len() - 1,
            file.len(),
            remaining.len()
        );
        let head = format!("HTTP/1.1 206 Partial Content\r\n{headers}Connection: close\r\n\r\n");
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&remaining[..remaining.len().min(4)]);
        let _ = stream.flush();
        drop(stream); // connection dies mid-body

        // Retried chunk request: serve it in full this time.
        let (mut stream, _) = listener.accept().expect("accept retry");
        let (_, range) = read_request(&stream);
        let start = range.map(|(s, _)| s).unwrap_or(0) as usize;
        let remaining = &file[start..];
        let headers = format!(
            "Content-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\n",
            start,
            file.len() - 1,
            file.len(),
            remaining.len()
        );
        write_full(&mut stream, "206 Partial Content", &headers, remaining);
    });
    url
}

/// A server that ignores `Range` entirely and always returns the whole body.
fn spawn_no_range_server(file: &'static [u8]) -> (String, std::sync::Arc<AtomicUsize>) {
    let (listener, url) = bind();
    let count = std::sync::Arc::new(AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&count);
    std::thread::spawn(move || {
        for _ in 0..1 {
            let (mut stream, _) = listener.accept().expect("accept");
            let _ = read_request(&stream);
            counted.fetch_add(1, Ordering::SeqCst);
            let headers = format!("Content-Length: {}\r\n", file.len());
            write_full(&mut stream, "200 OK", &headers, file);
        }
    });
    (url, count)
}

/// A server that honours `Range`, like [`spawn_range_server`], but sleeps `delay` before
/// answering every request — a stand-in for a weak connection slow enough that the
/// reader's buffer runs dry and `HttpSource::read` has to wait.
fn spawn_slow_range_server(file: &'static [u8], delay: Duration) -> String {
    let (listener, url) = bind();
    std::thread::spawn(move || {
        loop {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let (_, range) = read_request(&stream);
            std::thread::sleep(delay);
            let (start, end) = range.unwrap_or((0, Some(file.len() as u64 - 1)));
            let end = end
                .unwrap_or(file.len() as u64 - 1)
                .min(file.len() as u64 - 1);
            let start = start.min(file.len() as u64);
            let slice =
                &file[start as usize..=(end as usize).max(start as usize).min(file.len() - 1)];
            let headers = format!(
                "Content-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\n",
                start,
                end,
                file.len(),
                slice.len()
            );
            write_full(&mut stream, "206 Partial Content", &headers, slice);
        }
    });
    url
}

/// A server that honours `Range`: answers the probe in full, drops the next `drops`
/// connections before a single byte of response (a stand-in for a cell hand-over), then
/// serves the chunk in full — resuming from whatever offset that request asked for, so
/// the test can tell a resume from a restart.
fn spawn_drops_then_recovers_server(file: &'static [u8], drops: usize) -> String {
    let (listener, url) = bind();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept probe");
        let _ = read_request(&stream);
        let headers = format!(
            "Content-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\n",
            file.len() - 1,
            file.len(),
            file.len()
        );
        write_full(&mut stream, "206 Partial Content", &headers, file);

        for _ in 0..drops {
            let (stream, _) = listener.accept().expect("accept a dropped chunk request");
            let _ = read_request(&stream);
            drop(stream);
        }

        let (mut stream, _) = listener
            .accept()
            .expect("accept the recovered chunk request");
        let (_, range) = read_request(&stream);
        let start = range.map(|(s, _)| s).unwrap_or(0) as usize;
        let remaining = &file[start..];
        let headers = format!(
            "Content-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\n",
            start,
            file.len() - 1,
            file.len(),
            remaining.len()
        );
        write_full(&mut stream, "206 Partial Content", &headers, remaining);
    });
    url
}

/// A server that answers the probe, then drops every single chunk request forever —
/// the connection that never comes back.
fn spawn_always_drops_server(file: &'static [u8]) -> String {
    let (listener, url) = bind();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept probe");
        let _ = read_request(&stream);
        let headers = format!(
            "Content-Range: bytes 0-{}/{}\r\nContent-Length: {}\r\n",
            file.len() - 1,
            file.len(),
            file.len()
        );
        write_full(&mut stream, "206 Partial Content", &headers, file);

        loop {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let _ = read_request(&stream);
            drop(stream);
        }
    });
    url
}

/// A fast retry policy for tests: the same four-step-then-steady shape as the default,
/// scaled down from seconds to single-digit milliseconds, with a small total budget.
fn quick_retry(budget: Duration) -> RetryPolicy {
    RetryPolicy {
        steps: [
            Duration::from_millis(2),
            Duration::from_millis(2),
            Duration::from_millis(2),
            Duration::from_millis(2),
        ],
        steady: Duration::from_millis(2),
        budget,
    }
}

#[test]
fn a_connection_dropped_a_few_times_recovers_without_restarting_the_track() {
    let file: &'static [u8] = Box::leak(pattern_bytes(4_000).into_boxed_slice());
    let url = spawn_drops_then_recovers_server(file, 3);
    let config = HttpSourceConfig {
        // One chunk covers the whole file, so there is exactly one offset to resume.
        chunk_size: file.len() + 1,
        retry: quick_retry(Duration::from_secs(1)),
        ..HttpSourceConfig::default()
    };
    let stall = Arc::new(StallCounters::default());

    let mut source = HttpSource::with_stalls(url, config, Some(Arc::clone(&stall))).expect("open");
    let mut out = Vec::new();
    source
        .read_to_end(&mut out)
        .expect("three dropped connections must still recover within the budget");
    assert_eq!(
        out, file,
        "a retry resumes the same bytes, never different ones"
    );

    let stats = stall.snapshot();
    assert!(
        stats.total_stalls >= 1,
        "the dropped connections should have made the reader wait"
    );
}

#[test]
fn a_connection_that_never_recovers_fails_the_track_after_the_budget() {
    let file: &'static [u8] = Box::leak(pattern_bytes(2_000).into_boxed_slice());
    let url = spawn_always_drops_server(file);
    let config = HttpSourceConfig {
        chunk_size: file.len() + 1,
        retry: quick_retry(Duration::from_millis(20)),
        ..HttpSourceConfig::default()
    };

    let started = Instant::now();
    let mut source = HttpSource::with_stalls(url, config, None).expect("the probe answers fine");
    let mut out = Vec::new();
    let result = source.read_to_end(&mut out);
    assert!(
        result.is_err(),
        "a connection that never recovers must fail the track once the budget is spent"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the budget is 20ms: this must not hang anywhere near the default read timeout"
    );
}

/// A server that ignores `Range` (answers `200 OK`): promises the whole body, sends a
/// few bytes of it, then dies — `drops` times — before finally serving the whole file.
/// The sequential path's own version of [`spawn_drops_then_recovers_server`]: the
/// reconnect it drives has no byte range to resume with, only `skip_bytes`.
fn spawn_no_range_drops_then_recovers_server(file: &'static [u8], drops: usize) -> String {
    let (listener, url) = bind();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept the initial connection");
        let _ = read_request(&stream);
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            file.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&file[..file.len().min(4)]);
        let _ = stream.flush();
        drop(stream);

        for _ in 0..drops {
            let (stream, _) = listener.accept().expect("accept a dropped reconnect");
            let _ = read_request(&stream);
            drop(stream);
        }

        let (mut stream, _) = listener.accept().expect("accept the recovered reconnect");
        let _ = read_request(&stream);
        let headers = format!("Content-Length: {}\r\n", file.len());
        write_full(&mut stream, "200 OK", &headers, file);
    });
    url
}

#[test]
fn the_sequential_path_resumes_after_a_few_dropped_reconnects_too() {
    let file: &'static [u8] = Box::leak(pattern_bytes(2_000).into_boxed_slice());
    let url = spawn_no_range_drops_then_recovers_server(file, 2);
    let config = HttpSourceConfig {
        retry: quick_retry(Duration::from_secs(1)),
        ..HttpSourceConfig::default()
    };

    let mut source = HttpSource::with_stalls(url, config, None).expect("open");
    assert!(
        !source.is_seekable(),
        "a server that ignores Range is non-seekable"
    );
    let mut out = Vec::new();
    source
        .read_to_end(&mut out)
        .expect("two dropped reconnects must still recover within the budget");
    assert_eq!(
        out, file,
        "the resync must land on the same bytes, not a shifted copy"
    );
}

/// A server that accepts the connection but never writes a response.
fn spawn_stalling_server() -> String {
    let (listener, url) = bind();
    let held: std::sync::Arc<StdMutex<Vec<TcpStream>>> =
        std::sync::Arc::new(StdMutex::new(Vec::new()));
    std::thread::spawn(move || {
        if let Ok((stream, _)) = listener.accept() {
            // Keep the connection open and never respond; held for the
            // process lifetime so the socket does not reset early.
            held.lock().expect("lock").push(stream);
        }
        std::thread::sleep(Duration::from_secs(5));
    });
    url
}

fn pattern_bytes(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn range_server_downloads_full_file_in_order() {
    let file: &'static [u8] = Box::leak(pattern_bytes(50_000).into_boxed_slice());
    let (url, handle) = spawn_range_server(file, 2);

    let mut source = HttpSource::open(url).expect("open");
    assert!(source.is_seekable());
    assert_eq!(source.byte_len(), Some(file.len() as u64));

    let mut out = Vec::new();
    source.read_to_end(&mut out).expect("read all");
    assert_eq!(out, file);

    drop(source);
    let seen = handle.join().expect("server thread");
    assert_eq!(seen.len(), 2);
}

#[test]
fn seek_jumps_without_rereading_whole_file() {
    let file: &'static [u8] = Box::leak(pattern_bytes(10_000).into_boxed_slice());
    let (url, _handle) = spawn_range_server(file, 2);

    let mut source = HttpSource::open(url).expect("open");
    source.seek(SeekFrom::Start(5_000)).expect("seek");
    let mut out = vec![0u8; 100];
    source.read_exact(&mut out).expect("read after seek");
    assert_eq!(out, file[5_000..5_100]);
}

#[test]
fn flaky_connection_is_retried_once_and_succeeds() {
    let file: &'static [u8] = Box::leak(pattern_bytes(30_000).into_boxed_slice());
    let url = spawn_flaky_range_server(file);

    let mut source = HttpSource::open(url).expect("open");
    let mut out = Vec::new();
    source
        .read_to_end(&mut out)
        .expect("read all despite one dropped connection");
    assert_eq!(out, file);
}

#[test]
fn server_ignoring_range_is_reported_non_seekable() {
    let file: &'static [u8] = Box::leak(pattern_bytes(20_000).into_boxed_slice());
    let (url, count) = spawn_no_range_server(file);

    let mut source = HttpSource::open(url).expect("open");
    assert!(!source.is_seekable());

    let mut out = Vec::new();
    source.read_to_end(&mut out).expect("read all");
    assert_eq!(out, file);
    assert_eq!(count.load(Ordering::SeqCst), 1);

    let err = source
        .seek(SeekFrom::Start(123))
        .expect_err("seek must fail");
    assert_eq!(err.kind(), io::ErrorKind::Unsupported);
}

#[test]
fn a_failed_stream_never_leaks_the_signed_url_into_its_error() {
    let file: &'static [u8] = Box::leak(pattern_bytes(2_000).into_boxed_slice());
    let url = spawn_always_drops_server(file);
    let config = HttpSourceConfig {
        chunk_size: file.len() + 1,
        retry: quick_retry(Duration::from_millis(20)),
        ..HttpSourceConfig::default()
    };

    let mut source =
        HttpSource::with_stalls(url.clone(), config, None).expect("the probe answers fine");
    let mut out = Vec::new();
    let err = source
        .read_to_end(&mut out)
        .expect_err("a connection that never recovers must fail the track");
    let text = err.to_string();
    assert!(
        !text.contains("http"),
        "error text must not leak the stream URL: {text}"
    );
    assert!(
        !text.contains(&url),
        "error text must not contain the exact URL: {text}"
    );
}

#[test]
fn a_slow_server_counts_a_stall_and_its_waited_time() {
    let file: &'static [u8] = Box::leak(pattern_bytes(20_000).into_boxed_slice());
    let url = spawn_slow_range_server(file, Duration::from_millis(150));
    let config = HttpSourceConfig {
        // A small chunk forces more than one round trip, so the reader is sure to
        // outrun a fetch thread throttled to one slow request at a time.
        chunk_size: 4 * 1024,
        ..HttpSourceConfig::default()
    };
    let stall = Arc::new(StallCounters::default());
    stall.track_started("t1");

    let mut source = HttpSource::with_stalls(url, config, Some(Arc::clone(&stall))).expect("open");
    let mut out = Vec::new();
    source
        .read_to_end(&mut out)
        .expect("read all despite the slow server");
    assert_eq!(out, file);

    let stats = stall.snapshot();
    assert!(
        stats.total_stalls >= 1,
        "a 150ms server should have stalled the reader at least once"
    );
    assert!(
        stats.total_waited_ms >= 100,
        "waited {} ms, expected at least one full 150ms round trip",
        stats.total_waited_ms
    );
    assert_eq!(
        stats.track_stalls, stats.total_stalls,
        "one track played so far"
    );
}

#[test]
fn with_no_counters_a_slow_server_is_still_read_in_full() {
    // `None` is what every test above this one uses, and it has to keep working:
    // nothing here may require a counter to be wired in.
    let file: &'static [u8] = Box::leak(pattern_bytes(2_000).into_boxed_slice());
    let url = spawn_slow_range_server(file, Duration::from_millis(20));
    let mut source = HttpSource::with_stalls(url, HttpSourceConfig::default(), None).expect("open");
    let mut out = Vec::new();
    source.read_to_end(&mut out).expect("read all");
    assert_eq!(out, file);
}

#[test]
fn stalled_server_times_out_instead_of_hanging() {
    let url = spawn_stalling_server();
    let config = HttpSourceConfig {
        timeout: Duration::from_millis(300),
        ..HttpSourceConfig::default()
    };

    let started = Instant::now();
    let result = HttpSource::with_config(url, config);
    assert!(
        result.is_err(),
        "expected a timeout error, got an open source instead"
    );
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "took too long to time out"
    );
}
