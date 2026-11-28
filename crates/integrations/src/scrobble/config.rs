use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Settings shared by every scrobbling service: how much to keep, how hard to retry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScrobbleConfig {
    /// How many unsent listens to keep on disk. Beyond this the oldest are dropped, so a
    /// month offline cannot grow the file without bound.
    pub queue_capacity: usize,
    /// How often the worker retries the queue after a failure, before backoff doubles it.
    pub retry_base_secs: u64,
    /// The longest the worker ever waits between retries.
    pub retry_max_secs: u64,
    /// How many failed attempts a listen survives before it is dropped.
    pub max_attempts: u32,
    /// Where the offline queues live. Unset means the app data dir, which is what the
    /// app uses; tests and a portable install point it elsewhere.
    pub queue_dir: Option<PathBuf>,
}

impl Default for ScrobbleConfig {
    fn default() -> Self {
        Self {
            queue_capacity: 1_000,
            retry_base_secs: 30,
            retry_max_secs: 3_600,
            max_attempts: 20,
            queue_dir: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_keep_a_thousand_listens_and_retry_for_an_hour_at_most() {
        let config = ScrobbleConfig::default();
        assert_eq!(config.queue_capacity, 1_000);
        assert_eq!(config.retry_max_secs, 3_600);
    }

    #[test]
    fn deserializes_a_partial_table() {
        let config: ScrobbleConfig = serde_json::from_str(r#"{"queue_capacity": 10}"#).unwrap();
        assert_eq!(config.queue_capacity, 10);
        assert_eq!(config.max_attempts, ScrobbleConfig::default().max_attempts);
    }
}
