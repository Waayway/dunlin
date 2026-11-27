use app_core::CoreError;
use tidlers::TidalError;
use tidlers::requests::RequestClientError;

use crate::error::classify_tidal_error;

/// Playback-specific error classification, layered on top of the shared
/// `classify_tidal_error`. The playback-info endpoint overloads plain HTTP 401 for two
/// unrelated things — confirmed straight from `tidlers`' own test fixtures
/// (`requests.rs`): `subStatus: 1001` ("Invalid token", a real auth failure) and
/// `subStatus: 4005` ("Asset is not ready for playback", not an auth problem at all, just
/// a track that cannot be streamed right now). `classify_tidal_error`/`is_auth_error`
/// treat every 401 the same (both get `ClientHandle`'s forced-refresh-and-retry, which is
/// harmless but pointless for the 4005 case), so this function re-classifies the 4005
/// shape to a track-unavailable `CoreError` with the real `userMessage` instead of the
/// misleading "tidal rejected the access token".
///
/// Geo-blocking and subscription-tier gating are mapped best-effort from the HTTP status
/// (403) and the `userMessage` wording: TIDAL's exact `subStatus` codes for those two
/// cases were not found in any fixture available to this repo (no live account/network on
/// this host — see the common research notes), so this part is inferred from general
/// TIDAL API behavior, not verified against a real response.
pub(crate) fn classify_playback_error(err: TidalError) -> CoreError {
    if let TidalError::RequestClient(RequestClientError::StatusCode {
        status,
        body_snippet,
        ..
    }) = &err
    {
        let detail = ErrorBody::parse(body_snippet);
        match status.as_u16() {
            401 if detail.sub_status == Some(4005) => {
                return CoreError::Unavailable(
                    detail.message("this track is not available for playback right now"),
                );
            }
            403 => {
                return CoreError::GeoBlocked(
                    detail.message("this track is not available in your region"),
                );
            }
            _ if detail.mentions_subscription() => {
                return CoreError::SubscriptionRequired(
                    detail.message("this track requires a different subscription"),
                );
            }
            _ => {}
        }
    }
    classify_tidal_error(err)
}

struct ErrorBody {
    sub_status: Option<u64>,
    user_message: Option<String>,
}

impl ErrorBody {
    fn parse(body_snippet: &str) -> Self {
        let value: Option<serde_json::Value> = serde_json::from_str(body_snippet).ok();
        Self {
            sub_status: value
                .as_ref()
                .and_then(|v| v.get("subStatus"))
                .and_then(serde_json::Value::as_u64),
            user_message: value
                .as_ref()
                .and_then(|v| v.get("userMessage"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
        }
    }

    fn mentions_subscription(&self) -> bool {
        self.user_message
            .as_deref()
            .is_some_and(|message| message.to_lowercase().contains("subscription"))
    }

    fn message(&self, fallback: &str) -> String {
        self.user_message
            .clone()
            .unwrap_or_else(|| fallback.to_string())
    }
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;

    use super::*;

    fn status_error(status: u16, body: &str) -> TidalError {
        TidalError::RequestClient(RequestClientError::StatusCode {
            status: StatusCode::from_u16(status).unwrap(),
            url: "https://api.tidal.com/v1/tracks/1/playbackinfopostpaywall".to_string(),
            body_snippet: body.to_string(),
        })
    }

    #[test]
    fn asset_not_ready_401_sub_status_4005_is_unavailable_not_unauthorized() {
        let err = status_error(
            401,
            r#"{"status":401,"subStatus":4005,"userMessage":"Asset is not ready for playback"}"#,
        );
        match classify_playback_error(err) {
            CoreError::Unavailable(message) => {
                assert_eq!(message, "Asset is not ready for playback");
            }
            other => panic!("expected Unavailable, got {other:?}"),
        }
    }

    #[test]
    fn a_real_invalid_token_401_still_classifies_as_unauthorized() {
        let err = status_error(
            401,
            r#"{"status":401,"subStatus":1001,"userMessage":"Invalid token"}"#,
        );
        assert!(matches!(
            classify_playback_error(err),
            CoreError::Unauthorized(_)
        ));
    }

    #[test]
    fn forbidden_maps_to_geo_blocked() {
        let err = status_error(403, r#"{"status":403,"userMessage":"Not in your region"}"#);
        match classify_playback_error(err) {
            CoreError::GeoBlocked(message) => assert_eq!(message, "Not in your region"),
            other => panic!("expected GeoBlocked, got {other:?}"),
        }
    }

    #[test]
    fn a_subscription_worded_message_maps_to_subscription_required() {
        let err = status_error(
            402,
            r#"{"status":402,"userMessage":"This content requires a HiFi Plus subscription"}"#,
        );
        assert!(matches!(
            classify_playback_error(err),
            CoreError::SubscriptionRequired(_)
        ));
    }

    #[test]
    fn not_found_passes_through_to_the_shared_classifier() {
        assert!(matches!(
            classify_playback_error(TidalError::NotFound),
            CoreError::NotFound(_)
        ));
    }

    #[test]
    fn a_non_json_body_falls_back_to_a_generic_message() {
        let err = status_error(403, "not json");
        match classify_playback_error(err) {
            CoreError::GeoBlocked(message) => {
                assert_eq!(message, "this track is not available in your region");
            }
            other => panic!("expected GeoBlocked, got {other:?}"),
        }
    }
}
