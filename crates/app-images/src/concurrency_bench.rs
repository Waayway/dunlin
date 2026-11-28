//! Not a correctness test: `#[ignore]`d benchmarks run with `--ignored` to produce the
//! real numbers behind `DEFAULT_MAX_CONCURRENT_FETCHES`. Both drive against a local
//! `TcpListener` with artificial latency standing in for a slow CDN, so the numbers are
//! about the loader's own concurrency handling and about connection reuse in general,
//! not about `reqwest` specifically.
#![cfg(test)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use app_core::BoxFuture;
use app_core::ImageLoader as _;
use futures::channel::oneshot;
use futures::stream::{self, StreamExt};

use crate::clock::Clock;
use crate::disk_cache::DiskCache;
use crate::error::FetchError;
use crate::http_fetch::HttpFetch;
use crate::loader::ImageLoader;

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> std::time::SystemTime {
        std::time::SystemTime::now()
    }
}

/// A local server standing in for a slow CDN: every new connection pays
/// `connect_overhead` once (simulating a TCP+TLS handshake), then every request/response
/// round trip over it pays `request_latency`. One request is a single marker byte; one
/// response is a 4-byte little-endian length followed by that many bytes of payload.
struct BenchServer {
    addr: std::net::SocketAddr,
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

const PAYLOAD_LEN: usize = 4_096;

impl BenchServer {
    fn start(connect_overhead: Duration, request_latency: Duration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = stop.clone();
        let handle = std::thread::spawn(move || {
            let mut workers = Vec::new();
            while !stop_for_thread.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        workers.push(std::thread::spawn(move || {
                            serve_connection(stream, connect_overhead, request_latency)
                        }));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(2)),
                }
            }
            for worker in workers {
                let _ = worker.join();
            }
        });
        Self {
            addr,
            stop,
            handle: Some(handle),
        }
    }

    fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

/// Serves every request on one accepted connection until the client stops sending
/// markers (or goes away), so the same server code backs both the "fresh connection
/// every time" and "one connection reused" benchmarks below.
fn serve_connection(mut stream: TcpStream, connect_overhead: Duration, request_latency: Duration) {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
    // Without this, Nagle's algorithm on this (small) write plus the peer's delayed-ACK
    // timer compound into a stall per response — tens of milliseconds that have nothing
    // to do with the artificial latency this benchmark is actually trying to measure.
    stream.set_nodelay(true).ok();
    std::thread::sleep(connect_overhead);
    let payload = vec![0xABu8; PAYLOAD_LEN];
    let mut marker = [0u8; 1];
    loop {
        if stream.read_exact(&mut marker).is_err() {
            return;
        }
        std::thread::sleep(request_latency);
        let len = (payload.len() as u32).to_le_bytes();
        if stream.write_all(&len).is_err() || stream.write_all(&payload).is_err() {
            return;
        }
    }
}

/// `TcpStream::connect` with Nagle's algorithm disabled — see `serve_connection`'s doc
/// comment on why this matters for every client socket too, not just the server's.
fn connect(addr: std::net::SocketAddr) -> std::io::Result<TcpStream> {
    let stream = TcpStream::connect(addr)?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

/// One request/response round trip over a connection already established to the server.
fn round_trip(stream: &mut TcpStream) -> Result<Vec<u8>, FetchError> {
    stream
        .write_all(&[0u8])
        .map_err(|e| FetchError::Request(e.to_string()))?;
    let mut len_bytes = [0u8; 4];
    stream
        .read_exact(&mut len_bytes)
        .map_err(|e| FetchError::Request(e.to_string()))?;
    let len = u32::from_le_bytes(len_bytes) as usize;
    let mut body = vec![0u8; len];
    stream
        .read_exact(&mut body)
        .map_err(|e| FetchError::Request(e.to_string()))?;
    Ok(body)
}

/// Opens (and pays the connect overhead for) a fresh TCP connection on every fetch —
/// the local-benchmark equivalent of a new `reqwest::Client`, and so a new TLS
/// handshake, on every single cover fetch. The blocking work runs on a spawned OS
/// thread, so this is genuinely concurrent under the loader's semaphore rather than
/// blocking whichever thread polls the returned future.
struct FreshConnectionFetch {
    addr: std::net::SocketAddr,
}

impl HttpFetch for FreshConnectionFetch {
    fn fetch(&self, _url: String) -> BoxFuture<'_, Result<Vec<u8>, FetchError>> {
        let addr = self.addr;
        let (tx, rx) = oneshot::channel();
        std::thread::spawn(move || {
            let result = connect(addr)
                .map_err(|e| FetchError::Request(e.to_string()))
                .and_then(|mut stream| round_trip(&mut stream));
            let _ = tx.send(result);
        });
        Box::pin(async move {
            rx.await
                .map_err(|_| FetchError::Request("thread died".into()))?
        })
    }
}

fn run_loader(fetch: Arc<dyn HttpFetch>, count: usize, concurrency: usize) -> Duration {
    let dir = tempfile::tempdir().unwrap();
    let cache = DiskCache::new(dir.path().to_path_buf(), u64::MAX, Arc::new(FixedClock)).unwrap();
    let loader = ImageLoader::new(fetch, cache, concurrency);
    let start = Instant::now();
    pollster::block_on(async {
        stream::iter((0..count).map(|i| format!("bench://image-{i}.jpg")))
            .map(|url| loader.ensure_cached(url))
            .buffer_unordered(concurrency)
            .collect::<Vec<_>>()
            .await
    });
    start.elapsed()
}

/// Requests per second the real `ImageLoader` achieves at concurrency 4/8/16 against a
/// CDN-like 50ms-per-request server — the number behind raising
/// `DEFAULT_MAX_CONCURRENT_FETCHES`. See the phase-5a report for the actual run's
/// output; this is deterministic enough (fixed artificial latency, no real network) to
/// reproduce closely on any host.
#[test]
#[ignore = "a benchmark, not a correctness check: run with `cargo test -p app-images --release -- --ignored --nocapture concurrency_scaling_benchmark`"]
fn concurrency_scaling_benchmark() {
    const COUNT: usize = 60;
    // In the same ballpark as a real cold TLS handshake (connect) plus a real cover
    // response (request) over a middling connection.
    const CONNECT_OVERHEAD: Duration = Duration::from_millis(20);
    const REQUEST_LATENCY: Duration = Duration::from_millis(30);

    println!(
        "\nconcurrency scaling: {COUNT} fetches, {CONNECT_OVERHEAD:?} connect + {REQUEST_LATENCY:?} request latency per fetch"
    );
    println!("{:>12}{:>12}{:>10}", "concurrency", "wall", "req/s");
    for concurrency in [4usize, 8, 16] {
        let server = BenchServer::start(CONNECT_OVERHEAD, REQUEST_LATENCY);
        let fetch: Arc<dyn HttpFetch> = Arc::new(FreshConnectionFetch { addr: server.addr });
        let elapsed = run_loader(fetch, COUNT, concurrency);
        println!(
            "{:>12}{:>12?}{:>10.1}",
            concurrency,
            elapsed,
            COUNT as f64 / elapsed.as_secs_f64()
        );
        server.stop();
    }
}

/// Isolates the cost of connection reuse on its own (no concurrency, no loader): `COUNT`
/// sequential round trips, first over a fresh connection each time, then over one
/// connection reused for all of them. The gap is exactly `COUNT - 1` avoided handshakes
/// — what one shared, keep-alive `reqwest::Client` saves over a hypothetical new client
/// per fetch.
#[test]
#[ignore = "a benchmark, not a correctness check: run with `cargo test -p app-images --release -- --ignored --nocapture connection_reuse_benchmark`"]
fn connection_reuse_benchmark() {
    const COUNT: usize = 20;
    const CONNECT_OVERHEAD: Duration = Duration::from_millis(20);
    const REQUEST_LATENCY: Duration = Duration::from_millis(10);

    let server = BenchServer::start(CONNECT_OVERHEAD, REQUEST_LATENCY);
    let start = Instant::now();
    for _ in 0..COUNT {
        let mut stream = connect(server.addr).unwrap();
        round_trip(&mut stream).unwrap();
    }
    let fresh_elapsed = start.elapsed();
    server.stop();

    let server = BenchServer::start(CONNECT_OVERHEAD, REQUEST_LATENCY);
    let mut stream = connect(server.addr).unwrap();
    let start = Instant::now();
    for _ in 0..COUNT {
        round_trip(&mut stream).unwrap();
    }
    let reused_elapsed = start.elapsed();
    server.stop();

    println!("\nconnection reuse over {COUNT} sequential requests:");
    println!(
        "  a fresh connection every time: {:?} total ({:?}/req)",
        fresh_elapsed,
        fresh_elapsed / COUNT as u32
    );
    println!(
        "  one connection reused:         {:?} total ({:?}/req)",
        reused_elapsed,
        reused_elapsed / COUNT as u32
    );
}
