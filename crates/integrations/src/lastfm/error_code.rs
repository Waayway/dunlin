use crate::scrobble::ScrobbleError;

/// Maps a Last.fm error code to what the queue should do about it.
///
/// The codes are the documented ones: 4/9 mean the user has to authorise again, 10 and 26
/// mean our API key is wrong or suspended (nothing the user can fix, so it reads as "not
/// configured"), 8/11/16 are the service's own trouble and worth retrying, 29 is the rate
/// limit, and the rest are our fault and will never succeed.
pub fn classify_error_code(code: u32, message: &str) -> ScrobbleError {
    match code {
        4 | 9 => ScrobbleError::NeedsReauth,
        10 | 26 => ScrobbleError::NotConfigured("Last.fm"),
        8 | 11 | 16 => ScrobbleError::Transient(format!("Last.fm error {code}: {message}")),
        29 => ScrobbleError::RateLimited { retry_after: None },
        _ => ScrobbleError::Rejected(format!("Last.fm error {code}: {message}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_session_needs_reauthorisation() {
        assert_eq!(
            classify_error_code(9, "Invalid session key"),
            ScrobbleError::NeedsReauth
        );
        assert_eq!(
            classify_error_code(4, "Authentication failed"),
            ScrobbleError::NeedsReauth
        );
    }

    #[test]
    fn a_bad_or_suspended_api_key_reads_as_not_configured() {
        assert_eq!(
            classify_error_code(10, "Invalid API key"),
            ScrobbleError::NotConfigured("Last.fm")
        );
        assert_eq!(
            classify_error_code(26, "Suspended API key"),
            ScrobbleError::NotConfigured("Last.fm")
        );
    }

    #[test]
    fn the_service_being_offline_keeps_the_queue() {
        let offline = classify_error_code(11, "Service Offline");
        assert!(matches!(offline, ScrobbleError::Transient(_)));
        assert!(!offline.is_permanent());

        let temporary = classify_error_code(16, "There was a temporary error");
        assert!(!temporary.is_permanent());
    }

    #[test]
    fn the_rate_limit_is_a_rate_limit() {
        assert_eq!(
            classify_error_code(29, "Rate limit exceeded"),
            ScrobbleError::RateLimited { retry_after: None }
        );
    }

    #[test]
    fn anything_else_is_permanently_rejected() {
        for code in [2, 3, 5, 6, 7, 13] {
            let error = classify_error_code(code, "nope");
            assert!(error.is_permanent(), "code {code} should be permanent");
        }
    }

    #[test]
    fn the_message_is_kept_for_the_log() {
        let error = classify_error_code(6, "Invalid parameters");
        assert!(error.to_string().contains("Invalid parameters"));
    }
}
