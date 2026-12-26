use super::shared::State;
use crate::source::retry::RetryPolicy;
use reqwest::blocking::Client;
use std::sync::Arc;
use std::time::Duration;

/// Fetches `urls` (the init segment first, then the media segments in play
/// order) and hands each complete segment to the reader, never running more
/// than `window` segments ahead of it. A segment whose request fails is
/// retried with `retry`'s backoff, refetching the same segment, before the
/// stream fails.
///
/// Same shape as `HttpSource`'s read-ahead thread — a condvar, a bounded
/// buffer, a `closed` flag checked on every wake — but a whole object per
/// request instead of `Range` chunks, because a DASH segment is only useful
/// to the demuxer complete and the server need not support `Range` at all.
pub(super) fn run(
    state: Arc<State>,
    client: Client,
    urls: Vec<String>,
    window: usize,
    retry: RetryPolicy,
) {
    for url in urls {
        {
            let mut shared = state.lock();
            loop {
                if shared.closed {
                    return;
                }
                if shared.ready.len() < window.max(1) {
                    break;
                }
                let (next, _) = state
                    .cv
                    .wait_timeout(shared, Duration::from_millis(200))
                    .unwrap_or_else(|e| e.into_inner());
                shared = next;
            }
        }

        match fetch_segment_with_retry(&state, &client, &url, retry) {
            Ok(bytes) => {
                let mut shared = state.lock();
                if shared.closed {
                    return;
                }
                shared.ready.push_back(bytes);
                state.cv.notify_all();
            }
            Err(message) => {
                let mut shared = state.lock();
                if shared.closed {
                    return;
                }
                shared.error = Some(format!("dash segment fetch failed: {message}"));
                state.cv.notify_all();
                return;
            }
        }
    }

    let mut shared = state.lock();
    shared.eof = true;
    state.cv.notify_all();
}

/// One GET for a whole segment, retried with `retry`'s backoff on a transport error, a
/// server error or a 404 (a CDN hiccup mid-track, or TIDAL's CDN answering a freshly
/// minted segment URL that way — seen in production) — always the same URL, so a
/// recovered fetch is the very segment that failed, never a different one.
fn fetch_segment_with_retry(
    state: &Arc<State>,
    client: &Client,
    url: &str,
    retry: RetryPolicy,
) -> Result<Vec<u8>, String> {
    let mut attempts = retry.attempts();
    loop {
        let error = match fetch_segment(client, url) {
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

fn fetch_segment(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    match client.get(url).send() {
        Ok(response) if response.status().is_success() => response
            .bytes()
            .map(|b| b.to_vec())
            .map_err(|e| e.without_url().to_string()),
        Ok(response) => Err(format!("unexpected status {}", response.status())),
        Err(e) => Err(e.without_url().to_string()),
    }
}

/// Sleeps up to `delay`, waking early if the source is dropped in the meantime —
/// returns whether it was. See `http::worker`'s function of the same name and purpose.
fn interruptible_sleep(state: &Arc<State>, delay: Duration) -> bool {
    let shared = state.lock();
    let (shared, _) = state
        .cv
        .wait_timeout_while(shared, delay, |s| !s.closed)
        .unwrap_or_else(|e| e.into_inner());
    shared.closed
}
