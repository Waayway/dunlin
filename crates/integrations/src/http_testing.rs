//! A tiny in-process HTTP server for client tests: no network, no TLS, no dependencies.
//!
//! It binds `127.0.0.1:0`, serves a fixed script of canned responses in order, and records
//! the raw requests so a test can assert on the method, the path, the headers and the body.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// One canned response.
#[derive(Debug, Clone)]
pub struct Canned {
    pub status: u16,
    pub reason: &'static str,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// Wait this long before answering, to provoke a client timeout.
    pub delay: Option<Duration>,
}

impl Canned {
    pub fn json(status: u16, reason: &'static str, body: &str) -> Self {
        Self {
            status,
            reason,
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: body.to_string(),
            delay: None,
        }
    }

    pub fn ok(body: &str) -> Self {
        Self::json(200, "OK", body)
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    pub fn after(mut self, delay: Duration) -> Self {
        self.delay = Some(delay);
        self
    }
}

/// A raw request, as the server read it.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub start_line: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Recorded {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn path(&self) -> &str {
        self.start_line
            .split_whitespace()
            .nth(1)
            .unwrap_or_default()
    }

    pub fn method(&self) -> &str {
        self.start_line
            .split_whitespace()
            .next()
            .unwrap_or_default()
    }
}

pub struct FakeServer {
    base_url: String,
    recorded: Arc<Mutex<Vec<Recorded>>>,
    thread: Option<JoinHandle<()>>,
}

impl FakeServer {
    /// Serves exactly `responses.len()` requests, then stops.
    pub fn start(responses: Vec<Canned>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port is free");
        let address = listener.local_addr().expect("the listener has an address");
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&recorded);
        let thread = thread::spawn(move || {
            for canned in responses {
                let Ok((stream, _)) = listener.accept() else {
                    return;
                };
                serve(stream, &canned, &sink);
            }
        });
        Self {
            base_url: format!("http://{address}"),
            recorded,
            thread: Some(thread),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn requests(&self) -> Vec<Recorded> {
        match self.recorded.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        // The thread ends on its own once its script is used up; a test that did not use
        // every response leaves it blocked in `accept`, which ends with the process.
        drop(self.thread.take());
    }
}

/// Reads the request, records it, *then* answers — in that order, so that a client which
/// has its response can rely on `requests()` already containing the request it made.
fn serve(mut stream: TcpStream, canned: &Canned, sink: &Arc<Mutex<Vec<Recorded>>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Some(request) = read_request(&mut stream) else {
        return;
    };
    if let Ok(mut guard) = sink.lock() {
        guard.push(request);
    }
    if let Some(delay) = canned.delay {
        thread::sleep(delay);
    }
    let mut response = format!("HTTP/1.1 {} {}\r\n", canned.status, canned.reason);
    for (name, value) in &canned.headers {
        response.push_str(&format!("{name}: {value}\r\n"));
    }
    response.push_str(&format!("Content-Length: {}\r\n", canned.body.len()));
    response.push_str("Connection: close\r\n\r\n");
    response.push_str(&canned.body);
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

fn read_request(stream: &mut TcpStream) -> Option<Recorded> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut start_line = String::new();
    reader.read_line(&mut start_line).ok()?;
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_string(), value.trim().to_string()));
        }
    }
    let length: usize = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; length];
    if length > 0 {
        reader.read_exact(&mut body).ok()?;
    }
    Some(Recorded {
        start_line: start_line.trim_end().to_string(),
        headers,
        body: String::from_utf8_lossy(&body).to_string(),
    })
}
