use std::time::Duration;

use thiserror::Error;

/// Why a scrobble submission did not succeed.
///
/// The distinction that matters to the queue is `is_permanent`: a permanently rejected
/// listen is dropped, everything else is retried with backoff.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ScrobbleError {
    /// No token, no API key, or no session yet: the user has not set this service up.
    #[error("{0} is not configured")]
    NotConfigured(&'static str),
    /// The stored credential is no longer valid; the user has to authorise again.
    #[error("the session is no longer valid: re-authorisation is needed")]
    NeedsReauth,
    /// The service asked us to slow down. `retry_after` is its own advice, when it gave any.
    #[error("rate limited by the service")]
    RateLimited { retry_after: Option<Duration> },
    /// A network error, a timeout, a 5xx: worth retrying later.
    #[error("temporarily unavailable: {0}")]
    Transient(String),
    /// The service will never accept this listen (malformed, unknown track): drop it.
    #[error("rejected: {0}")]
    Rejected(String),
}

impl ScrobbleError {
    /// Whether retrying this listen can never work, so the queue should drop it.
    pub fn is_permanent(&self) -> bool {
        matches!(self, ScrobbleError::Rejected(_))
    }

    /// Whether the credential needs the user's attention before anything can be sent.
    pub fn needs_attention(&self) -> bool {
        matches!(
            self,
            ScrobbleError::NeedsReauth | ScrobbleError::NotConfigured(_)
        )
    }

    /// The delay the service asked for, if any.
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            ScrobbleError::RateLimited { retry_after } => *retry_after,
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_rejection_is_permanent() {
        assert!(ScrobbleError::Rejected("bad".to_string()).is_permanent());
        assert!(!ScrobbleError::Transient("offline".to_string()).is_permanent());
        assert!(!ScrobbleError::NeedsReauth.is_permanent());
        assert!(!ScrobbleError::RateLimited { retry_after: None }.is_permanent());
    }

    #[test]
    fn credentials_problems_need_attention() {
        assert!(ScrobbleError::NeedsReauth.needs_attention());
        assert!(ScrobbleError::NotConfigured("last.fm").needs_attention());
        assert!(!ScrobbleError::Transient("offline".to_string()).needs_attention());
    }

    #[test]
    fn a_rate_limit_carries_the_services_own_advice() {
        let error = ScrobbleError::RateLimited {
            retry_after: Some(Duration::from_secs(30)),
        };
        assert_eq!(error.retry_after(), Some(Duration::from_secs(30)));
        assert_eq!(ScrobbleError::NeedsReauth.retry_after(), None);
    }
}
