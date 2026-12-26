mod shared;
mod worker;

use super::AudioSource;
use super::retry::RetryPolicy;
use super::stall::StallCounters;
use crate::error::AudioError;
use shared::State;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Tuning for [`HttpSource`]: how long a single HTTP request may block, how far ahead
/// the background fetch thread may run, and how it resumes a request that failed.
#[derive(Debug, Clone, Copy)]
pub struct HttpSourceConfig {
    /// One HTTP request's own timeout — short on purpose, so a genuinely dead
    /// connection is detected and retried quickly rather than held open.
    pub timeout: Duration,
    pub read_ahead_capacity: usize,
    pub chunk_size: usize,
    /// How a dropped connection is resumed: backoff between retries and the total
    /// budget before the track fails. See [`RetryPolicy`].
    pub retry: RetryPolicy,
}

impl Default for HttpSourceConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(10),
            read_ahead_capacity: 4 * 1024 * 1024,
            chunk_size: 256 * 1024,
            retry: RetryPolicy::default(),
        }
    }
}

/// An HTTP(S) byte source with background read-ahead. Uses ranged chunk
/// requests when the server supports `Range` (so a single stalled request
/// only ever blocks `config.timeout`, never the whole track); falls back to
/// one long-lived sequential GET, reported as non-seekable, otherwise. Either
/// path retries a dropped connection with `config.retry`'s backoff, resuming
/// at the byte it stopped at, before giving up and failing the track.
pub struct HttpSource {
    state: Arc<State>,
    len: Option<u64>,
    seekable: bool,
    /// How long a blocked `read` may wait before giving up on its own — always longer
    /// than the fetch thread's own retry budget, so the thread is the one that reports
    /// a terminal failure, never an independent, shorter race against it.
    read_timeout: Duration,
    join: Option<JoinHandle<()>>,
    stall: Option<Arc<StallCounters>>,
}

impl HttpSource {
    pub fn open(url: impl Into<String>) -> Result<Self, AudioError> {
        Self::with_config(url, HttpSourceConfig::default())
    }

    pub fn with_config(
        url: impl Into<String>,
        config: HttpSourceConfig,
    ) -> Result<Self, AudioError> {
        Self::with_stalls(url, config, None)
    }

    /// As [`HttpSource::with_config`], additionally reporting into `stall` every time a
    /// read blocks on the network — see [`StallCounters`]. `None` is a plain source with
    /// nothing to report into, which is what every test above this module uses.
    pub fn with_stalls(
        url: impl Into<String>,
        config: HttpSourceConfig,
        stall: Option<Arc<StallCounters>>,
    ) -> Result<Self, AudioError> {
        let url = url.into();
        // Through `app_http`, so a stream trusts the same certificate authorities as the
        // rest of the app (bundled CAs on Android, the platform store elsewhere).
        let client = app_http::blocking_client_builder()
            .map_err(|e| AudioError::Http(e.to_string()))?
            .timeout(config.timeout)
            .build()
            .map_err(|e| AudioError::Http(e.to_string()))?;

        let response = client
            .get(&url)
            .header(reqwest::header::RANGE, "bytes=0-")
            .send()
            .map_err(|e| AudioError::Http(e.without_url().to_string()))?;

        let seekable = response.status().as_u16() == 206;
        let len = if seekable {
            content_range_total(&response)
        } else {
            response.content_length()
        };

        let state = Arc::new(State::new(0, config.read_ahead_capacity));
        let retry = config.retry;
        let join = if seekable {
            let state = Arc::clone(&state);
            let client = client.clone();
            let chunk_size = config.chunk_size;
            Some(std::thread::spawn(move || {
                worker::run_seekable(state, client, url, chunk_size, len, retry)
            }))
        } else {
            let state = Arc::clone(&state);
            let chunk_size = config.chunk_size;
            let reader: Box<dyn Read + Send> = Box::new(response);
            Some(std::thread::spawn(move || {
                worker::run_sequential(state, client, url, chunk_size, reader, retry)
            }))
        };

        Ok(Self {
            state,
            len,
            seekable,
            read_timeout: retry.max_wait(config.timeout),
            join,
            stall,
        })
    }

    /// Reports one blocked read to `self.stall`, if there is one to report into and the
    /// read actually had to wait (`wait_started` is `None` otherwise).
    fn report_stall(&self, wait_started: Option<Instant>) {
        if let (Some(start), Some(stall)) = (wait_started, &self.stall) {
            stall.record_stall(start.elapsed());
        }
    }
}

fn content_range_total(response: &reqwest::blocking::Response) -> Option<u64> {
    let value = response
        .headers()
        .get(reqwest::header::CONTENT_RANGE)?
        .to_str()
        .ok()?;
    let total = value.rsplit('/').next()?;
    total.parse::<u64>().ok()
}

impl Read for HttpSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let deadline = Instant::now() + self.read_timeout;
        let mut shared = self.state.mutex.lock().unwrap_or_else(|e| e.into_inner());
        let mut wait_started: Option<Instant> = None;
        loop {
            if let Some(message) = shared.error.take() {
                self.report_stall(wait_started);
                return Err(io::Error::other(message));
            }
            if !shared.buffer.is_empty() {
                let n = buf.len().min(shared.buffer.len());
                for slot in buf.iter_mut().take(n) {
                    *slot = shared.buffer.pop_front().expect("checked len above");
                }
                shared.start_pos += n as u64;
                self.state.cv.notify_all();
                self.report_stall(wait_started);
                return Ok(n);
            }
            if shared.eof {
                self.report_stall(wait_started);
                return Ok(0);
            }
            wait_started.get_or_insert_with(Instant::now);
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                self.report_stall(wait_started);
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "timed out waiting for data",
                ));
            }
            let (next, timed_out) = self
                .state
                .cv
                .wait_timeout(shared, remaining.min(Duration::from_millis(200)))
                .unwrap_or_else(|e| e.into_inner());
            shared = next;
            let _ = timed_out;
        }
    }
}

impl Seek for HttpSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let mut shared = self.state.mutex.lock().unwrap_or_else(|e| e.into_inner());
        let current = shared.start_pos;
        let target: i64 = match pos {
            SeekFrom::Start(n) => n as i64,
            SeekFrom::Current(n) => current as i64 + n,
            SeekFrom::End(n) => {
                let len = self.len.ok_or_else(|| {
                    io::Error::new(io::ErrorKind::Unsupported, "stream length is unknown")
                })?;
                len as i64 + n
            }
        };
        if target < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "negative seek position",
            ));
        }
        let target = target as u64;
        if target == current {
            return Ok(current);
        }
        if !self.seekable {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "source does not support seeking",
            ));
        }
        shared.start_pos = target;
        shared.fetch_pos = target;
        shared.buffer.clear();
        shared.eof = false;
        shared.error = None;
        shared.epoch += 1;
        self.state.cv.notify_all();
        Ok(target)
    }
}

impl AudioSource for HttpSource {
    fn byte_len(&self) -> Option<u64> {
        self.len
    }

    fn is_seekable(&self) -> bool {
        self.seekable
    }
}

impl Drop for HttpSource {
    fn drop(&mut self) {
        {
            let mut shared = self.state.mutex.lock().unwrap_or_else(|e| e.into_inner());
            shared.closed = true;
            self.state.cv.notify_all();
        }
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests;
