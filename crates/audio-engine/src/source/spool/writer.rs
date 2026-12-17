use super::state::State;
use crate::source::AudioSource;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::Arc;
use std::time::Duration;

const CHUNK: usize = 64 * 1024;

/// Reads `inner` sequentially and writes everything it yields into `file`, as fast as
/// the network gives it — bounded only by the track's own size, never an in-memory
/// window, which is the whole point of spooling to disk rather than buffering in RAM.
///
/// `inner` already retries a dropped connection itself (`source::retry`), so an error
/// out of its own `read` here means that budget ran out too; this loop does not retry
/// on top of it. A seek request reopens `inner` at the new offset and keeps going
/// rather than ending the thread — see `SpoolSource::seek`.
pub(super) fn run(state: Arc<State>, mut inner: Box<dyn AudioSource>, mut file: File) {
    let mut buf = vec![0u8; CHUNK];
    let mut write_pos = 0u64;
    loop {
        {
            let mut shared = state.lock();
            loop {
                if shared.closed {
                    return;
                }
                if let Some(target) = shared.pending_seek.take() {
                    drop(shared);
                    if !reposition(&state, &mut inner, &mut write_pos, target) {
                        return;
                    }
                    shared = state.lock();
                    continue;
                }
                if shared.eof {
                    // Nothing to do until a seek asks for more or the source closes.
                    let (next, _) = state
                        .cv
                        .wait_timeout(shared, Duration::from_millis(200))
                        .unwrap_or_else(|e| e.into_inner());
                    shared = next;
                    continue;
                }
                break;
            }
        }

        match inner.read(&mut buf) {
            Ok(0) => {
                let mut shared = state.lock();
                shared.eof = true;
                state.cv.notify_all();
            }
            Ok(n) => {
                if !write_chunk(&mut file, write_pos, &buf[..n]) {
                    let mut shared = state.lock();
                    shared.error = Some("could not write to the spool file".to_string());
                    state.cv.notify_all();
                    return;
                }
                write_pos += n as u64;
                let mut shared = state.lock();
                if shared.closed {
                    return;
                }
                shared.valid_end = write_pos;
                state.cv.notify_all();
            }
            Err(e) => {
                let mut shared = state.lock();
                shared.error = Some(e.to_string());
                state.cv.notify_all();
                return;
            }
        }
    }
}

/// Repositions `inner` at `target` and resets the valid span to start there — returns
/// `false` (having already recorded the error) if the wrapped source refuses the seek.
fn reposition(
    state: &Arc<State>,
    inner: &mut Box<dyn AudioSource>,
    write_pos: &mut u64,
    target: u64,
) -> bool {
    match inner.seek(SeekFrom::Start(target)) {
        Ok(_) => {
            *write_pos = target;
            let mut shared = state.lock();
            shared.valid_start = target;
            shared.valid_end = target;
            shared.eof = false;
            shared.error = None;
            state.cv.notify_all();
            true
        }
        Err(e) => {
            let mut shared = state.lock();
            shared.error = Some(e.to_string());
            state.cv.notify_all();
            false
        }
    }
}

fn write_chunk(file: &mut File, pos: u64, bytes: &[u8]) -> bool {
    file.seek(SeekFrom::Start(pos)).is_ok() && file.write_all(bytes).is_ok()
}
