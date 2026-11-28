//! A loopback HTTP server for the committed DASH fixture set, so this crate's
//! tests can drive a real `DashSource` (fetch thread, segment boundaries, time
//! seeking) without a network or a TIDAL account.
//!
//! The fixtures themselves live with the crate that owns the format
//! (`audio-engine`); see `docs/research/audio-engine-notes.md` for the ffmpeg
//! command that produced them and the timeline they carry.

use app_core::{DashSegments, DashStream};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

const INIT: &[u8] = include_bytes!("../../audio-engine/tests/fixtures/dash/init.mp4");
const SEG1: &[u8] = include_bytes!("../../audio-engine/tests/fixtures/dash/seg-1.m4s");
const SEG2: &[u8] = include_bytes!("../../audio-engine/tests/fixtures/dash/seg-2.m4s");
const SEG3: &[u8] = include_bytes!("../../audio-engine/tests/fixtures/dash/seg-3.m4s");
const SEG4: &[u8] = include_bytes!("../../audio-engine/tests/fixtures/dash/seg-4.m4s");

/// `<S t="0" d="22528" r="2"/><S d="20752"/>` at `timescale="44100"`.
const SEGMENT_TICKS: [u64; 4] = [22_528, 22_528, 22_528, 20_752];
const TIMESCALE: f64 = 44_100.0;

pub(crate) struct DashFixtureServer {
    base: String,
    stop: Arc<AtomicBool>,
    /// How many requests this server has answered — how a test tells whether a
    /// particular track's fetch thread is still running (give each track its own
    /// server and the counts are per track).
    requests: Arc<AtomicUsize>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl DashFixtureServer {
    pub(crate) fn start() -> Self {
        let mut files: HashMap<String, &'static [u8]> = HashMap::new();
        files.insert("/init.mp4".to_string(), INIT);
        files.insert("/seg-1.m4s".to_string(), SEG1);
        files.insert("/seg-2.m4s".to_string(), SEG2);
        files.insert("/seg-3.m4s".to_string(), SEG3);
        files.insert("/seg-4.m4s".to_string(), SEG4);

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("local addr"));
        listener.set_nonblocking(true).expect("non-blocking");

        let stop = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(AtomicUsize::new(0));
        let join = {
            let stop = Arc::clone(&stop);
            let requests = Arc::clone(&requests);
            std::thread::spawn(move || {
                while !stop.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let path = read_path(&stream);
                            requests.fetch_add(1, Ordering::SeqCst);
                            match files.get(&path) {
                                Some(body) => respond(&mut stream, "200 OK", body),
                                None => respond(&mut stream, "404 Not Found", b"missing"),
                            }
                        }
                        Err(ref e) if e.kind() == ErrorKind::WouldBlock => {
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

    pub(crate) fn request_count(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }

    /// The fixture set as the resolver would describe it: 4 segments, ~2s of
    /// 44.1 kHz stereo FLAC in fragmented MP4.
    pub(crate) fn stream(&self) -> DashStream {
        DashStream {
            init_url: format!("{}/init.mp4", self.base),
            segments: DashSegments::Template {
                template: format!("{}/seg-$Number$.m4s", self.base),
                start_number: 1,
                count: 4,
            },
            segment_durations: SEGMENT_TICKS
                .iter()
                .map(|ticks| Duration::from_secs_f64(*ticks as f64 / TIMESCALE))
                .collect(),
            total_duration: Some(Duration::from_secs(2)),
            sample_rate: Some(44_100),
        }
    }
}

impl Drop for DashFixtureServer {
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
