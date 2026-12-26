use crate::CoreError;

/// A plain-language line for `CoreError`, shown wherever a failed load reaches the
/// screen (D20). The technical `Display` text ("network error: …", "not found: x")
/// never did — that stays in the log, via `error_chain`, at the one place each error
/// is turned into this.
pub fn user_message(error: &CoreError) -> String {
    match error {
        CoreError::NotFound(_) => "That couldn't be found.".to_string(),
        CoreError::Unauthorized(_) => "You're signed out. Sign in again to continue.".to_string(),
        CoreError::Network(_) => "No connection. Check your network.".to_string(),
        CoreError::Unavailable(_) => {
            "TIDAL is unavailable right now. Try again shortly.".to_string()
        }
        CoreError::GeoBlocked(_) => "Not available in your region.".to_string(),
        CoreError::SubscriptionRequired(_) => "Your TIDAL plan doesn't include this.".to_string(),
        CoreError::Other(_) => "Something went wrong. Try again.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_gets_a_plain_line_with_no_technical_detail() {
        let cases = [
            CoreError::NotFound("track-1".to_string()),
            CoreError::Unauthorized("no session".to_string()),
            CoreError::Network("timed out".to_string()),
            CoreError::Unavailable("503".to_string()),
            CoreError::GeoBlocked("DE".to_string()),
            CoreError::SubscriptionRequired("hi-res".to_string()),
            CoreError::Other("HTTP 418".to_string()),
        ];
        for error in cases {
            let message = user_message(&error);
            assert!(!message.is_empty());
            assert!(
                !message.contains("HTTP") && !message.contains("track-1"),
                "a detail leaked into the user-facing line: {message}"
            );
        }
    }

    #[test]
    fn a_network_error_names_the_network() {
        assert_eq!(
            user_message(&CoreError::Network("timed out".to_string())),
            "No connection. Check your network."
        );
    }
}
