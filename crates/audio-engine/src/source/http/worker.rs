use super::shared::State;
use reqwest::blocking::Client;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

/// Background read-ahead loop for a `Range`-capable server: fetches
/// fixed-size chunks so a single slow/stalled request only ever blocks for
/// `chunk_timeout`, never the whole track.
pub(super) fn run_seekable(
    state: Arc<State>,
    client: Client,
    url: String,
    chunk_size: usize,
    len: Option<u64>,
) {
    loop {
        let my_pos;
        let my_epoch;
        {
            let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if shared.closed {
                    return;
                }
                if let Some(l) = len
                    && shared.fetch_pos >= l
                {
                    shared.eof = true;
                    shared.start_pos = shared.start_pos.max(shared.fetch_pos.min(l));
                    state.cv.notify_all();
                    let epoch_at_eof = shared.epoch;
                    shared = state
                        .cv
                        .wait_while(shared, |s| !s.closed && s.epoch == epoch_at_eof)
                        .unwrap_or_else(|e| e.into_inner());
                    continue;
                }
                if shared.buffer.len() < shared.capacity {
                    break;
                }
                let (next, _) = state
                    .cv
                    .wait_timeout(shared, Duration::from_millis(200))
                    .unwrap_or_else(|e| e.into_inner());
                shared = next;
            }
            my_pos = shared.fetch_pos;
            my_epoch = shared.epoch;
        }

        let fetched = fetch_range_chunk(&client, &url, my_pos, chunk_size);
        let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
        if shared.closed || shared.epoch != my_epoch {
            continue;
        }
        match fetched {
            Ok(bytes) if bytes.is_empty() => {
                shared.eof = true;
                state.cv.notify_all();
            }
            Ok(bytes) => {
                shared.fetch_pos += bytes.len() as u64;
                shared.buffer.extend(bytes);
                state.cv.notify_all();
            }
            Err(message) => {
                shared.error = Some(message);
                state.cv.notify_all();
                return;
            }
        }
    }
}

/// One Range GET for `[pos, pos + chunk_size)`, retried once on a transport
/// error (e.g. the connection dropped mid-chunk).
fn fetch_range_chunk(
    client: &Client,
    url: &str,
    pos: u64,
    chunk_size: usize,
) -> Result<Vec<u8>, String> {
    let mut last_err = String::new();
    for _attempt in 0..2 {
        let range = format!("bytes={}-{}", pos, pos + chunk_size as u64 - 1);
        match client.get(url).header(reqwest::header::RANGE, range).send() {
            Ok(response) if response.status().as_u16() == 416 => return Ok(Vec::new()),
            Ok(response) if response.status().is_success() => match response.bytes() {
                Ok(bytes) => return Ok(bytes.to_vec()),
                Err(e) => last_err = e.to_string(),
            },
            Ok(response) => last_err = format!("unexpected status {}", response.status()),
            Err(e) => last_err = e.to_string(),
        }
    }
    Err(last_err)
}

/// Background loop for a server that ignores `Range`: one long-lived GET is
/// consumed in chunks. A dropped connection is retried once by reopening
/// from byte 0 and discarding bytes already delivered.
pub(super) fn run_sequential(
    state: Arc<State>,
    client: Client,
    url: String,
    chunk_size: usize,
    mut reader: Box<dyn Read + Send>,
) {
    let mut my_pos = 0u64;
    let mut retried = false;
    let mut buf = vec![0u8; chunk_size];
    loop {
        {
            let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if shared.closed {
                    return;
                }
                if shared.buffer.len() < shared.capacity {
                    break;
                }
                let (next, _) = state
                    .cv
                    .wait_timeout(shared, Duration::from_millis(200))
                    .unwrap_or_else(|e| e.into_inner());
                shared = next;
            }
        }

        match reader.read(&mut buf) {
            Ok(0) => {
                let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
                shared.eof = true;
                state.cv.notify_all();
                return;
            }
            Ok(n) => {
                my_pos += n as u64;
                let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
                if shared.closed {
                    return;
                }
                shared.buffer.extend(&buf[..n]);
                shared.fetch_pos = my_pos;
                state.cv.notify_all();
                retried = false;
            }
            Err(e) => {
                if retried {
                    let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
                    shared.error = Some(e.to_string());
                    state.cv.notify_all();
                    return;
                }
                retried = true;
                match client.get(&url).send().and_then(|r| r.error_for_status()) {
                    Ok(response) => {
                        let mut fresh: Box<dyn Read + Send> = Box::new(response);
                        if skip_bytes(&mut fresh, my_pos).is_err() {
                            let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
                            shared.error = Some("reconnect failed while resyncing offset".into());
                            state.cv.notify_all();
                            return;
                        }
                        reader = fresh;
                    }
                    Err(e) => {
                        let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
                        shared.error = Some(e.to_string());
                        state.cv.notify_all();
                        return;
                    }
                }
            }
        }
    }
}

fn skip_bytes(reader: &mut Box<dyn Read + Send>, mut n: u64) -> std::io::Result<()> {
    let mut sink = [0u8; 8192];
    while n > 0 {
        let take = n.min(sink.len() as u64) as usize;
        reader.read_exact(&mut sink[..take])?;
        n -= take as u64;
    }
    Ok(())
}
