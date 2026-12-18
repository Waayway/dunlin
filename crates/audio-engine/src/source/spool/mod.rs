mod buffer_ahead;
mod disk;
mod name;
mod startup;
mod state;
mod writer;

pub use buffer_ahead::BufferAhead;
pub use startup::wipe_spool_dir;

use super::{AudioSource, TimeSeekSource};
use state::State;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Always longer than any inner source's own retry budget plus its request timeout
/// (`source::retry::RetryPolicy::max_wait`, at most a little over 95s today), so the
/// inner source's own worker is always the one to report a terminal failure or EOF —
/// this is only the last-resort safety net for a thread that is unexpectedly wedged.
const SPOOL_READ_TIMEOUT: Duration = Duration::from_secs(150);

/// Where spool files live and how far ahead the engine should keep them.
#[derive(Debug, Clone)]
pub struct SpoolConfig {
    pub dir: PathBuf,
    pub ahead: BufferAhead,
}

/// What lets a caller keep a spool file instead of it being deleted when the
/// `SpoolSource` wrapping it is dropped (phase 22b's local cache, built on top of this
/// phase 22a mechanism): `should_keep` is read only at drop time, so a caller can flip
/// it from `false` to `true` any time before then (e.g. once playback has credited
/// enough of the track) without this module needing to know why. `on_promote` runs
/// synchronously inside `drop` with the file's path, but only when the download reached
/// a real, error-free end-of-stream — this module's only way to tell a complete
/// download apart from a partial one, which is also why a seek-cancelled or
/// never-finished fetch is never offered to it. Deliberately not `audio_engine`-aware of
/// what a cache even is: that stays `playback`'s job (see `source_factory`'s promotion
/// wiring), so this crate still compiles and runs with nothing behind it.
pub struct Promotion {
    pub should_keep: Arc<AtomicBool>,
    pub on_promote: Box<dyn FnOnce(PathBuf) + Send>,
}

/// Wraps `inner` in a [`SpoolSource`] writing to a hashed file under `config.dir`, keyed
/// by `key` (the resolved stream URL — never the track's title), when `config.ahead` is
/// [`BufferAhead::Long`] and there is room for it; otherwise returns `inner` unchanged,
/// which is [`BufferAhead::Standard`]'s whole behaviour — byte-for-byte what the engine
/// did before this setting existed. `promotion` is `None` for every caller that does not
/// want to keep the file at all (every caller before phase 22b, and every one since
/// unless the local cache is enabled).
///
/// Never fails outright: a directory that cannot be created, a file that cannot be
/// opened, or too little free space all fall back to `inner` with a log line saying
/// why, because a buffering feature must never be the reason a track does not play.
pub fn spool_if_configured(
    inner: Box<dyn AudioSource>,
    config: &SpoolConfig,
    key: &str,
    promotion: Option<Promotion>,
) -> Box<dyn AudioSource> {
    let free = disk::free_space_bytes(&config.dir);
    if !should_spool(config.ahead, free) {
        if config.ahead == BufferAhead::Long {
            tracing::info!(
                ?free,
                minimum = disk::MIN_FREE_BYTES,
                "not enough free space to spool this track; using the in-memory read-ahead instead"
            );
        }
        return inner;
    }
    let path = name::spool_path(&config.dir, key);
    match open_spool_files(&config.dir, &path) {
        Ok((write_file, read_file)) => Box::new(SpoolSource::wrap(
            inner, path, write_file, read_file, promotion,
        )),
        Err(error) => {
            tracing::warn!(%error, "could not open a spool file; using the in-memory read-ahead instead");
            inner
        }
    }
}

/// The disk-space guard, pulled out of `spool_if_configured` so it can be tested with a
/// fake reading instead of an actually-full disk.
fn should_spool(ahead: BufferAhead, free: Option<u64>) -> bool {
    ahead == BufferAhead::Long && free.is_some_and(|free| free >= disk::MIN_FREE_BYTES)
}

fn open_spool_files(dir: &Path, path: &Path) -> io::Result<(File, File)> {
    std::fs::create_dir_all(dir)?;
    let write_file = File::create(path)?;
    let read_file = File::open(path)?;
    Ok((write_file, read_file))
}

/// A byte source that spools another source to a temporary file as fast as the network
/// gives it, reading back from the file rather than from the network — see
/// `spool_if_configured`, the only way one is ever built. The decoder may start as soon
/// as the first bytes land; it never waits for the whole track.
///
/// Seeking inside `[valid_start, valid_end)` (the span already on disk) is a local file
/// read, free of the network entirely. Seeking outside it restarts the wrapped source's
/// own fetch at that offset (which carries its own dropped-connection resume, see
/// `source::retry`) — see `state::Shared`'s doc comment for why that abandons the old
/// span rather than tracking two.
pub struct SpoolSource {
    state: Arc<State>,
    file: File,
    path: PathBuf,
    len: Option<u64>,
    /// Whether the *wrapped* source can be repositioned at all — a seek outside the
    /// spooled span needs this; a seek inside it never does.
    seekable: bool,
    read_pos: u64,
    join: Option<JoinHandle<()>>,
    /// Captured from the inner source before it moves into the writer thread — see
    /// `AudioSource::time_seek`'s own doc comment for why this has to happen before the
    /// source is handed to a decoder. A DASH time-seek restarts the wrapped source
    /// directly (bypassing the spool for the rest of that track): see
    /// `docs/audio-buffering.md`'s "what is not spooled" section.
    inner_time_seek: Option<Arc<dyn TimeSeekSource>>,
    /// `Some` only when a caller might want this file kept rather than deleted — see
    /// [`Promotion`]. Read and taken at drop time, never before; behind a `Mutex` only
    /// because a boxed `FnOnce` is never `Sync` on its own and [`AudioSource`] requires
    /// it, not because this is ever locked from two threads at once.
    promotion: std::sync::Mutex<Option<Promotion>>,
}

impl SpoolSource {
    fn wrap(
        inner: Box<dyn AudioSource>,
        path: PathBuf,
        write_file: File,
        read_file: File,
        promotion: Option<Promotion>,
    ) -> Self {
        let len = inner.byte_len();
        let seekable = inner.is_seekable();
        let inner_time_seek = inner.time_seek();

        let state = Arc::new(State::new());
        let join = {
            let state = Arc::clone(&state);
            Some(std::thread::spawn(move || {
                writer::run(state, inner, write_file)
            }))
        };

        Self {
            state,
            file: read_file,
            path,
            len,
            seekable,
            read_pos: 0,
            join,
            inner_time_seek,
            promotion: std::sync::Mutex::new(promotion),
        }
    }

    fn report_timeout(&self) -> io::Error {
        io::Error::new(
            io::ErrorKind::TimedOut,
            "timed out waiting for the spool file",
        )
    }
}

impl Read for SpoolSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let deadline = Instant::now() + SPOOL_READ_TIMEOUT;
        let mut shared = self.state.lock();
        loop {
            if self.read_pos < shared.valid_end {
                let available = (shared.valid_end - self.read_pos) as usize;
                let n = buf.len().min(available);
                let read_pos = self.read_pos;
                drop(shared);
                self.file.seek(SeekFrom::Start(read_pos))?;
                self.file.read_exact(&mut buf[..n])?;
                self.read_pos += n as u64;
                return Ok(n);
            }
            if let Some(message) = shared.error.take() {
                return Err(io::Error::other(message));
            }
            if shared.eof {
                return Ok(0);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(self.report_timeout());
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

impl Seek for SpoolSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let mut shared = self.state.lock();
        let current = self.read_pos;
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

        // Inside (or exactly at the edge of) what is already on disk: a local read,
        // free of the network.
        if target >= shared.valid_start && target <= shared.valid_end {
            self.read_pos = target;
            return Ok(target);
        }
        if !self.seekable {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the wrapped source cannot be repositioned beyond what is already spooled",
            ));
        }
        shared.pending_seek = Some(target);
        shared.error = None;
        self.state.cv.notify_all();
        self.read_pos = target;
        Ok(target)
    }
}

impl AudioSource for SpoolSource {
    fn byte_len(&self) -> Option<u64> {
        self.len
    }

    /// Mirrors whether the total length is known, not just whether a local read is
    /// possible inside what is already spooled: a container format that needs to
    /// locate boxes/frames by absolute offset (symphonia's probe rejects a source that
    /// claims to be seekable with an unknown length as "corrupt") only gets to do that
    /// when `byte_len` can answer it, which for DASH (unknown total, time-seek only —
    /// see `time_seek` below) is never. `HttpSource` only ever has a `Some` length when
    /// it is itself seekable (`source::http::mod.rs`'s `len`/`seekable`), so this stays
    /// exactly as seekable as the wrapped source already was.
    fn is_seekable(&self) -> bool {
        self.len.is_some()
    }

    fn time_seek(&self) -> Option<Arc<dyn TimeSeekSource>> {
        self.inner_time_seek.clone()
    }
}

impl Drop for SpoolSource {
    fn drop(&mut self) {
        {
            let mut shared = self.state.lock();
            shared.closed = true;
            self.state.cv.notify_all();
        }
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
        // "Complete" here means the writer thread reached a real, error-free
        // end-of-stream — true for a DASH source too, which never has a `len` to
        // compare against (see `is_seekable`'s own doc comment), so this is the only
        // signal this module has for "nothing of the track is missing". A seek still in
        // flight, or a fetch the retry budget gave up on, leaves `eof` unset or `error`
        // set, which is exactly when a partial file must never be offered for keeping.
        let complete = {
            let shared = self.state.lock();
            shared.eof && shared.error.is_none()
        };
        let promotion = self
            .promotion
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if complete
            && let Some(promotion) = promotion
            && promotion.should_keep.load(Ordering::Relaxed)
        {
            (promotion.on_promote)(self.path.clone());
            return;
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests;
