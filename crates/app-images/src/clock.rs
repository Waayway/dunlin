use std::time::SystemTime;

/// The current time, as seen by `DiskCache` when it stamps a file's last-used time for
/// LRU eviction. Injectable so eviction can be tested without sleeping for real.
pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}
