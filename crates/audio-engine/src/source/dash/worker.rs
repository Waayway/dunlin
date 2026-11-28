use super::shared::State;
use reqwest::blocking::Client;
use std::sync::Arc;
use std::time::Duration;

/// Fetches `urls` (the init segment first, then the media segments in play
/// order) and hands each complete segment to the reader, never running more
/// than `window` segments ahead of it.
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
    retries: u32,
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

        match fetch_segment(&client, &url, retries) {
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
                shared.error = Some(format!("dash segment {url}: {message}"));
                state.cv.notify_all();
                return;
            }
        }
    }

    let mut shared = state.lock();
    shared.eof = true;
    state.cv.notify_all();
}

/// One GET for a whole segment, retried `retries` times on a transport error
/// or a server error (a CDN hiccup mid-track should cost a retry, not the
/// track). A 404 is retried too: TIDAL's CDN has been seen to answer a freshly
/// minted segment URL that way, and one extra attempt is cheap next to a
/// failed track.
fn fetch_segment(client: &Client, url: &str, retries: u32) -> Result<Vec<u8>, String> {
    let mut last_err = String::new();
    for _attempt in 0..=retries {
        match client.get(url).send() {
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
