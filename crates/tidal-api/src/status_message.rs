/// How much of TIDAL's own response body a failure message keeps: enough to tell
/// "subscription required" from "rate limited" at a glance, short enough to fit in one
/// toast line next to a track title.
const BODY_CHARS: usize = 120;

/// A readable one-line description of a failed HTTP call: the status, and the start of
/// the response body. Nothing else.
///
/// `tidlers`' own `StatusCode` error prints the request URL as well, and for a favorite
/// write that URL is `/v1/users/<user id>/favorites/tracks?countryCode=<cc>` — a user id
/// and a query string, neither of which may end up in a log file, a bug report or a
/// toast. The status and the body are the parts that say what went wrong; the call site
/// already knows which endpoint it called.
pub(crate) fn status_failure_text(status: u16, reason: Option<&str>, body: &str) -> String {
    let head = match reason {
        Some(reason) => format!("HTTP {status} {reason}"),
        None => format!("HTTP {status}"),
    };
    let body = truncate(&collapse_whitespace(body), BODY_CHARS);
    if body.is_empty() {
        head
    } else {
        format!("{head}: {body}")
    }
}

/// Folds every run of whitespace (a JSON body can arrive pretty-printed) into one space
/// so the message stays a single log/toast line.
fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Truncates on a character boundary (TIDAL's `userMessage` is localized, so the body is
/// not necessarily ASCII) and marks that something was cut.
fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let kept: String = text.chars().take(max_chars).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_and_the_body_are_both_kept() {
        assert_eq!(
            status_failure_text(403, Some("Forbidden"), r#"{"userMessage":"no"}"#),
            r#"HTTP 403 Forbidden: {"userMessage":"no"}"#
        );
    }

    #[test]
    fn an_unknown_status_has_no_reason_phrase() {
        assert_eq!(status_failure_text(499, None, "oops"), "HTTP 499: oops");
    }

    #[test]
    fn an_empty_body_leaves_just_the_status() {
        assert_eq!(
            status_failure_text(429, Some("Too Many Requests"), "  \n "),
            "HTTP 429 Too Many Requests"
        );
    }

    #[test]
    fn a_long_body_is_cut_to_the_first_120_characters() {
        let body = "x".repeat(400);
        let text = status_failure_text(500, Some("Internal Server Error"), &body);
        assert_eq!(
            text,
            format!("HTTP 500 Internal Server Error: {}…", "x".repeat(120))
        );
    }

    #[test]
    fn a_pretty_printed_body_becomes_one_line() {
        assert_eq!(
            status_failure_text(400, Some("Bad Request"), "{\n  \"status\": 400\n}"),
            "HTTP 400 Bad Request: { \"status\": 400 }"
        );
    }

    #[test]
    fn a_multibyte_body_is_cut_on_a_character_boundary() {
        let body = "é".repeat(200);
        let text = status_failure_text(403, None, &body);
        assert_eq!(text, format!("HTTP 403: {}…", "é".repeat(120)));
    }
}
