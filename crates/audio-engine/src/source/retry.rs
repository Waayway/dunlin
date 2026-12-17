use std::time::Duration;

/// A dropped connection's resume policy (phase 22a): 0.5 s, 1 s, 2 s, 4 s, then every
/// 5 s, until `budget` of *total waiting* has been spent on one failed chunk/segment —
/// after that the fetch gives up and the track fails. A retry never restarts the track;
/// it resumes at the same byte offset or segment it was already fetching.
///
/// Every number is a field rather than a constant so a test can shrink the whole
/// schedule by three orders of magnitude and stay fast, instead of needing a fake clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    pub steps: [Duration; 4],
    pub steady: Duration,
    pub budget: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            steps: [
                Duration::from_millis(500),
                Duration::from_secs(1),
                Duration::from_secs(2),
                Duration::from_secs(4),
            ],
            steady: Duration::from_secs(5),
            budget: Duration::from_secs(90),
        }
    }
}

impl RetryPolicy {
    /// Walks this policy's schedule, stopping once `budget` has been spent.
    pub fn attempts(&self) -> RetryAttempts {
        RetryAttempts {
            policy: *self,
            step: 0,
            elapsed: Duration::ZERO,
        }
    }

    /// How long a reader waiting on a source using this policy may block before giving
    /// up on its own — long enough that the fetch thread is always the one to report a
    /// terminal failure, never an independent, shorter reader-side timeout racing it.
    pub fn max_wait(&self, request_timeout: Duration) -> Duration {
        self.budget + request_timeout + Duration::from_secs(5)
    }
}

/// One failed fetch's remaining delays, in order. `None` once the budget is spent — the
/// caller's signal to report the last error rather than trying again.
pub struct RetryAttempts {
    policy: RetryPolicy,
    step: usize,
    elapsed: Duration,
}

impl Iterator for RetryAttempts {
    type Item = Duration;

    fn next(&mut self) -> Option<Duration> {
        let delay = self
            .policy
            .steps
            .get(self.step)
            .copied()
            .unwrap_or(self.policy.steady);
        // Checked before committing to the delay: the budget is a ceiling on the total
        // time spent waiting, never one it is allowed to cross.
        if self.elapsed + delay > self.policy.budget {
            return None;
        }
        self.step += 1;
        self.elapsed += delay;
        Some(delay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_schedule_is_the_briefs_numbers() {
        let policy = RetryPolicy::default();
        let delays: Vec<Duration> = policy.attempts().take(6).collect();
        assert_eq!(
            delays,
            vec![
                Duration::from_millis(500),
                Duration::from_secs(1),
                Duration::from_secs(2),
                Duration::from_secs(4),
                Duration::from_secs(5),
                Duration::from_secs(5),
            ]
        );
    }

    #[test]
    fn attempts_stop_once_the_budget_is_spent() {
        let policy = RetryPolicy {
            steps: [
                Duration::from_millis(10),
                Duration::from_millis(10),
                Duration::from_millis(10),
                Duration::from_millis(10),
            ],
            steady: Duration::from_millis(10),
            budget: Duration::from_millis(35),
        };
        // 10+10+10 = 30 (< 35, allowed), the next would make 40 (> 35, stops).
        assert_eq!(policy.attempts().count(), 3);
    }

    #[test]
    fn max_wait_covers_the_budget_plus_one_more_request_and_a_margin() {
        let policy = RetryPolicy {
            budget: Duration::from_secs(90),
            ..RetryPolicy::default()
        };
        assert_eq!(
            policy.max_wait(Duration::from_secs(10)),
            Duration::from_secs(90 + 10 + 5)
        );
    }
}
