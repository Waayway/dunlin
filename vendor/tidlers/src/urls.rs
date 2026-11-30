pub const API_V1_LOCATION: &str = "https://api.tidal.com/v1";
pub const API_V2_LOCATION: &str = "https://api.tidal.com/v2";
pub const OPEN_API_V2_LOCATION: &str = "https://openapi.tidal.com/v2";
pub const WEB_API_V2_LOCATION: &str = "https://tidal.com/v2";
pub const OAUTH2_V1_LOCATION: &str = "https://auth.tidal.com/v1/oauth2";
pub const PKCE_URI_REDIRECT: &str = "https://tidal.com/android/login/auth";
pub const PKCE_AUTH_URL: &str = "https://login.tidal.com/authorize";
pub const EVENTS_LOCATION: &str = "https://ec.tidal.com/api";

/// Where requests go instead of TIDAL, once [`set_test_base_url`] has installed a prefix.
#[cfg(feature = "test-base-urls")]
static TEST_BASE_URL: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Sends every request this crate makes to `prefix` instead of to TIDAL, for a test that
/// wants a local server in TIDAL's place.
///
/// `prefix` replaces the *origin* of whichever constant above a request was built from and
/// its path is kept, so with `https://127.0.0.1:8443` installed, the device-authorization
/// endpoint `https://auth.tidal.com/v1/oauth2/device_authorization` is requested as
/// `https://127.0.0.1:8443/v1/oauth2/device_authorization`. A server can therefore still
/// tell the five API hosts apart by path, and nothing that reads the constants directly is
/// affected.
///
/// Not covered, because neither is a request base URL: [`PKCE_AUTH_URL`] (the authorize
/// URL handed to a browser) and [`PKCE_URI_REDIRECT`] (the redirect URI sent as a form
/// field).
///
/// **The first call wins**, as with
/// [`set_http_client`](crate::set_http_client) — a later call changes nothing and hands
/// `prefix` back as `Err`. Only compiled with the `test-base-urls` feature, which no
/// normal build enables.
#[cfg(feature = "test-base-urls")]
pub fn set_test_base_url(prefix: impl Into<String>) -> Result<(), String> {
    TEST_BASE_URL.set(prefix.into())
}

/// `base_url` with its origin replaced by the installed test prefix, or `base_url`
/// unchanged when there is none.
#[cfg(feature = "test-base-urls")]
pub(crate) fn redirect_to_test_base_url(base_url: &str) -> String {
    let Some(prefix) = TEST_BASE_URL.get() else {
        return base_url.to_string();
    };
    let after_scheme = match base_url.split_once("://") {
        Some((_, after)) => after,
        None => base_url,
    };
    let path = match after_scheme.find('/') {
        Some(slash) => &after_scheme[slash..],
        None => "",
    };
    format!("{}{}", prefix.trim_end_matches('/'), path)
}

#[cfg(all(test, feature = "test-base-urls"))]
mod tests {
    #[test]
    fn an_origin_is_replaced_and_the_path_is_kept() {
        super::TEST_BASE_URL
            .set("http://127.0.0.1:9/".to_string())
            .expect("nothing else in this test binary installs a prefix");
        assert_eq!(
            super::redirect_to_test_base_url(super::OAUTH2_V1_LOCATION),
            "http://127.0.0.1:9/v1/oauth2"
        );
        assert_eq!(
            super::redirect_to_test_base_url("https://api.tidal.com"),
            "http://127.0.0.1:9"
        );
    }
}
