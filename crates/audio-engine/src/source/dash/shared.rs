use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

/// State shared between the public `DashSource` handle and its background
/// fetch thread.
///
/// Segment granularity rather than `HttpSource`'s byte granularity: a segment
/// is only useful to the demuxer complete (it is a `moof`+`mdat` pair), so the
/// queue holds whole segments and `front_offset` tracks how much of the
/// frontmost one the reader has already taken. `ready.len()` is the prefetch
/// window, which is what bounds memory.
pub(super) struct Shared {
    pub ready: VecDeque<Vec<u8>>,
    pub front_offset: usize,
    pub delivered: u64,
    pub eof: bool,
    pub error: Option<String>,
    pub closed: bool,
}

impl Shared {
    fn new() -> Self {
        Self {
            ready: VecDeque::new(),
            front_offset: 0,
            delivered: 0,
            eof: false,
            error: None,
            closed: false,
        }
    }
}

pub(super) struct State {
    pub mutex: Mutex<Shared>,
    pub cv: Condvar,
}

impl State {
    pub fn new() -> Self {
        Self {
            mutex: Mutex::new(Shared::new()),
            cv: Condvar::new(),
        }
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.mutex.lock().unwrap_or_else(|e| e.into_inner())
    }
}
