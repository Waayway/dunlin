mod config;
mod seeker;
mod shared;
mod stream;
mod worker;

pub use config::DashSourceConfig;
pub use stream::{DashSegments, DashStream};

use super::stall::StallCounters;
use super::{AudioSource, TimeSeekSource};
use crate::error::AudioError;
use seeker::DashSeeker;
use shared::State;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A DASH representation presented as one continuous byte stream: the init
/// segment followed by the media segments in order, fetched a few segments
/// ahead on a background thread.
///
/// symphonia's `isomp4` reader consumes the resulting `moof`/`mdat` sequence
/// natively (proven in phase 2a, `docs/research/audio-engine-notes.md`), so
/// there is no DASH-specific demuxing here at all — only fetching. A segment
/// whose request fails is retried with `config.retry`'s backoff, refetching the
/// same segment (there is no byte offset to resume mid-segment with), before
/// the stream fails.
///
/// Byte offsets are meaningless for this stream (segment lengths are unknown
/// until fetched), so it reports itself non-seekable and offers
/// [`AudioSource::time_seek`] instead: the engine restarts it at a segment
/// boundary and discards decoded frames up to the time asked for.
pub struct DashSource {
    state: Arc<State>,
    seeker: Arc<DashSeeker>,
    /// How long a blocked `read` may wait before giving up on its own — always longer
    /// than the fetch thread's own retry budget; see `http::HttpSource`'s field of the
    /// same name and purpose.
    read_timeout: Duration,
    join: Option<JoinHandle<()>>,
    stall: Option<Arc<StallCounters>>,
}

impl DashSource {
    pub fn open(stream: DashStream) -> Result<Self, AudioError> {
        Self::with_config(stream, DashSourceConfig::default())
    }

    pub fn with_config(stream: DashStream, config: DashSourceConfig) -> Result<Self, AudioError> {
        Self::with_stalls(stream, config, None)
    }

    /// As [`DashSource::with_config`], additionally reporting into `stall` every time a
    /// read blocks waiting for a segment — see [`StallCounters`].
    pub fn with_stalls(
        stream: DashStream,
        config: DashSourceConfig,
        stall: Option<Arc<StallCounters>>,
    ) -> Result<Self, AudioError> {
        Self::open_from(Arc::new(DashSeeker::new(stream, config, stall)), 0)
    }

    /// Opens the stream starting at media segment `first_segment` (the init
    /// segment always comes first, whatever the start is — it carries the
    /// `moov`/`dfLa` the decoder needs).
    fn open_from(seeker: Arc<DashSeeker>, first_segment: usize) -> Result<Self, AudioError> {
        let stall = seeker.stall();
        let config = seeker.config();
        // Same root store as every other HTTPS call in the app — see `app_http`.
        let client = app_http::blocking_client_builder()
            .map_err(|e| AudioError::Http(e.to_string()))?
            .timeout(config.timeout)
            .build()
            .map_err(|e| AudioError::Http(e.to_string()))?;

        let mut urls = vec![seeker.stream().init_url.clone()];
        let media = seeker.stream().segments.urls();
        urls.extend(media.into_iter().skip(first_segment));

        let state = Arc::new(State::new());
        let join = {
            let state = Arc::clone(&state);
            let window = config.prefetch_segments;
            let retry = config.retry;
            std::thread::spawn(move || worker::run(state, client, urls, window, retry))
        };

        Ok(Self {
            state,
            seeker,
            read_timeout: config.retry.max_wait(config.timeout),
            join: Some(join),
            stall,
        })
    }

    fn report_stall(&self, wait_started: Option<Instant>) {
        if let (Some(start), Some(stall)) = (wait_started, &self.stall) {
            stall.record_stall(start.elapsed());
        }
    }
}

impl Read for DashSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let deadline = Instant::now() + self.read_timeout;
        let mut shared = self.state.lock();
        let mut wait_started: Option<Instant> = None;
        loop {
            if let Some(front) = shared.ready.front() {
                let from = shared.front_offset;
                let n = buf.len().min(front.len() - from);
                buf[..n].copy_from_slice(&front[from..from + n]);
                let segment_len = front.len();
                shared.front_offset += n;
                shared.delivered += n as u64;
                if shared.front_offset == segment_len {
                    shared.ready.pop_front();
                    shared.front_offset = 0;
                }
                self.state.cv.notify_all();
                self.report_stall(wait_started);
                return Ok(n);
            }
            // Only once the queue is drained: a segment already fetched is
            // worth delivering even if a later one failed.
            if let Some(message) = shared.error.take() {
                self.report_stall(wait_started);
                return Err(io::Error::other(message));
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
                    "timed out waiting for a dash segment",
                ));
            }
            let (next, _) = self
                .state
                .cv
                .wait_timeout(shared, remaining.min(Duration::from_millis(200)))
                .unwrap_or_else(|e| e.into_inner());
            shared = next;
        }
    }
}

impl Seek for DashSource {
    /// Only the no-op ("where am I?") seek symphonia's `MediaSourceStream`
    /// asks of every source succeeds; there is nothing to jump to.
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let delivered = self.state.lock().delivered;
        let is_noop = match pos {
            SeekFrom::Start(n) => n == delivered,
            SeekFrom::Current(n) => n == 0,
            SeekFrom::End(_) => false,
        };
        if is_noop {
            return Ok(delivered);
        }
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "a dash stream cannot be seeked by byte offset; seek by time instead",
        ))
    }
}

impl AudioSource for DashSource {
    fn byte_len(&self) -> Option<u64> {
        None
    }

    fn is_seekable(&self) -> bool {
        false
    }

    fn time_seek(&self) -> Option<Arc<dyn TimeSeekSource>> {
        if self.seeker.stream().segment_durations.is_empty() {
            return None;
        }
        Some(Arc::clone(&self.seeker) as Arc<dyn TimeSeekSource>)
    }
}

impl Drop for DashSource {
    fn drop(&mut self) {
        {
            let mut shared = self.state.lock();
            shared.closed = true;
            self.state.cv.notify_all();
        }
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
