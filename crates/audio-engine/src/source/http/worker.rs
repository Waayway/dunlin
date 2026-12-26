use super::shared::State;
use crate::source::retry::{RetryAttempts, RetryPolicy};
use reqwest::blocking::Client;
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

/// Background read-ahead loop for a `Range`-capable server: fetches
/// fixed-size chunks so a single slow/stalled request only ever blocks for
/// `chunk_timeout`, never the whole track. A failed chunk is retried with
/// `retry`'s backoff, resuming at the same offset, before the stream fails.
pub(super) fn run_seekable(
    state: Arc<State>,
    client: Client,
    url: String,
    chunk_size: usize,
    len: Option<u64>,
    retry: RetryPolicy,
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

        let fetched =
            fetch_range_chunk_with_retry(&state, &client, &url, my_pos, chunk_size, retry);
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

/// One Range GET for `[pos, pos + chunk_size)`, retried with `retry`'s backoff on a
/// transport error (e.g. the connection dropped mid-chunk) — always the same range, so
/// a retry resumes exactly where the dropped one stopped rather than re-fetching
/// anything already delivered.
fn fetch_range_chunk_with_retry(
    state: &Arc<State>,
    client: &Client,
    url: &str,
    pos: u64,
    chunk_size: usize,
    retry: RetryPolicy,
) -> Result<Vec<u8>, String> {
    let mut attempts = retry.attempts();
    loop {
        let error = match fetch_range_chunk(client, url, pos, chunk_size) {
            Ok(bytes) => return Ok(bytes),
            Err(message) => message,
        };
        let Some(delay) = attempts.next() else {
            return Err(error);
        };
        if interruptible_sleep(state, delay) {
            return Err("the source was dropped while retrying".to_string());
        }
    }
}

/// One Range GET, no retry — [`fetch_range_chunk_with_retry`] is what gives this its
/// resume behaviour.
fn fetch_range_chunk(
    client: &Client,
    url: &str,
    pos: u64,
    chunk_size: usize,
) -> Result<Vec<u8>, String> {
    let range = format!("bytes={}-{}", pos, pos + chunk_size as u64 - 1);
    match client.get(url).header(reqwest::header::RANGE, range).send() {
        Ok(response) if response.status().as_u16() == 416 => Ok(Vec::new()),
        Ok(response) if response.status().is_success() => response
            .bytes()
            .map(|b| b.to_vec())
            .map_err(|e| e.without_url().to_string()),
        Ok(response) => Err(format!("unexpected status {}", response.status())),
        Err(e) => Err(e.without_url().to_string()),
    }
}

/// Background loop for a server that ignores `Range`: one long-lived GET is
/// consumed in chunks. A dropped connection is retried with `retry`'s backoff by
/// reopening the stream and discarding bytes already delivered, resuming the read
/// exactly at `my_pos`.
pub(super) fn run_sequential(
    state: Arc<State>,
    client: Client,
    url: String,
    chunk_size: usize,
    mut reader: Box<dyn Read + Send>,
    retry: RetryPolicy,
) {
    let mut my_pos = 0u64;
    let mut attempts = retry.attempts();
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
                // A read that actually delivered bytes resets the budget: the 90s
                // allowance is for one dropped connection recovering, not a lifetime
                // cap on how many times a long track may ever stall.
                attempts = retry.attempts();
            }
            Err(_) => match reconnect_with_retry(&state, &client, &url, my_pos, &mut attempts) {
                Ok(fresh) => reader = fresh,
                Err(message) => {
                    let mut shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
                    if shared.closed {
                        return;
                    }
                    shared.error = Some(message);
                    state.cv.notify_all();
                    return;
                }
            },
        }
    }
}

/// Reopens the sequential GET and discards the first `skip` bytes, so the caller's next
/// read continues exactly where the dropped connection left off.
fn reconnect_at(client: &Client, url: &str, skip: u64) -> Result<Box<dyn Read + Send>, String> {
    let response = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.without_url().to_string())?;
    let mut fresh: Box<dyn Read + Send> = Box::new(response);
    skip_bytes(&mut fresh, skip)
        .map_err(|_| "reconnect failed while resyncing offset".to_string())?;
    Ok(fresh)
}

/// Reconnects with `retry`'s backoff: the first attempt is immediate (a read error is
/// often fixed by reconnecting right away), and only a *failed reconnect* costs a sleep
/// before the next one — same budget as every other fetch in this module, via `attempts`.
fn reconnect_with_retry(
    state: &Arc<State>,
    client: &Client,
    url: &str,
    pos: u64,
    attempts: &mut RetryAttempts,
) -> Result<Box<dyn Read + Send>, String> {
    loop {
        let error = match reconnect_at(client, url, pos) {
            Ok(fresh) => return Ok(fresh),
            Err(message) => message,
        };
        let Some(delay) = attempts.next() else {
            return Err(error);
        };
        if interruptible_sleep(state, delay) {
            return Err("the source was dropped while retrying".to_string());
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

/// Sleeps up to `delay`, waking early if the source is dropped in the meantime —
/// returns whether it was. Backed by the same condvar the public `read()`/`seek()` use,
/// so a drop during a long backoff delay does not block the join for the whole delay.
fn interruptible_sleep(state: &Arc<State>, delay: Duration) -> bool {
    let shared = state.mutex.lock().unwrap_or_else(|e| e.into_inner());
    let (shared, _) = state
        .cv
        .wait_timeout_while(shared, delay, |s| !s.closed)
        .unwrap_or_else(|e| e.into_inner());
    shared.closed
}
