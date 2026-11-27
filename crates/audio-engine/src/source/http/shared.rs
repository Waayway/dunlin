use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};

/// State shared between the public `HttpSource` handle and its background
/// fetch thread. `epoch` is bumped on every seek so the fetch thread can
/// detect and discard results for a position it no longer cares about
/// without having to cancel an in-flight request.
pub(super) struct Shared {
    pub buffer: VecDeque<u8>,
    pub start_pos: u64,
    pub fetch_pos: u64,
    pub capacity: usize,
    pub epoch: u64,
    pub eof: bool,
    pub error: Option<String>,
    pub closed: bool,
}

impl Shared {
    pub fn new(start_pos: u64, capacity: usize) -> Self {
        Self {
            buffer: VecDeque::new(),
            start_pos,
            fetch_pos: start_pos,
            capacity,
            epoch: 0,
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
    pub fn new(start_pos: u64, capacity: usize) -> Self {
        Self {
            mutex: Mutex::new(Shared::new(start_pos, capacity)),
            cv: Condvar::new(),
        }
    }
}
