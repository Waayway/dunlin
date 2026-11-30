use std::collections::HashSet;
use std::time::Duration;

use app_core::BoxFuture;

use crate::error::FetchError;

/// Fetches raw bytes for an image URL. The one network-facing trait in this crate, so
/// `ImageLoader`'s cache/dedup/concurrency logic can be tested with a fake that never
/// touches the network.
pub trait HttpFetch: Send + Sync {
    fn fetch(&self, url: String) -> BoxFuture<'_, Result<Vec<u8>, FetchError>>;
}

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(8);
/// A cover is never more than a few hundred KB; a few MB is a generous ceiling against
/// a misbehaving or malicious response.
const DEFAULT_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// The real `HttpFetch`: `reqwest` over rustls, a short timeout, one retry, a response
/// size limit, and only `https` URLs whose host is on an allow-list (configurable, not
/// hard-coded to `resources.tidal.com`, so it stays testable).
pub struct ReqwestFetch {
    client: reqwest::Client,
    allowed_hosts: HashSet<String>,
    max_bytes: u64,
}

impl ReqwestFetch {
    /// The default timeout and size limit, for the given allow-listed hosts.
    pub fn new(allowed_hosts: impl IntoIterator<Item = String>) -> Self {
        Self::with_limits(allowed_hosts, DEFAULT_TIMEOUT, DEFAULT_MAX_BYTES)
    }

    pub fn with_limits(
        allowed_hosts: impl IntoIterator<Item = String>,
        timeout: Duration,
        max_bytes: u64,
    ) -> Self {
        // `app_http` owns the root-store decision (bundled CAs on Android, the platform
        // store everywhere else), so a cover fetch cannot end up trusting a different set
        // of authorities from the rest of the app. A client that will not build at all
        // leaves `reqwest`'s default in place and says so: a missing cover is not a reason
        // to refuse to start, and `ImageLoader` already treats every fetch as fallible.
        let client = app_http::client_builder()
            .map_err(|err| err.to_string())
            .and_then(|builder| {
                builder
                    .timeout(timeout)
                    .build()
                    .map_err(|err| err.to_string())
            })
            .unwrap_or_else(|err| {
                tracing::warn!(error = %err, "the image client fell back to reqwest's defaults");
                reqwest::Client::default()
            });
        Self {
            client,
            allowed_hosts: allowed_hosts.into_iter().collect(),
            max_bytes,
        }
    }

    async fn fetch_once(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|err| FetchError::Request(err.to_string()))?;
        // reqwest does not treat a non-2xx status as an error on its own: an
        // unchecked 404 response body (an error page, not an image) would otherwise
        // be cached and handed to gpui's `img()` as if it were real image bytes.
        if !response.status().is_success() {
            return Err(FetchError::BadStatus(response.status().as_u16()));
        }
        if let Some(len) = response.content_length()
            && len > self.max_bytes
        {
            return Err(FetchError::TooLarge(len));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|err| FetchError::Request(err.to_string()))?;
        if bytes.len() as u64 > self.max_bytes {
            return Err(FetchError::TooLarge(bytes.len() as u64));
        }
        Ok(bytes.to_vec())
    }
}

impl HttpFetch for ReqwestFetch {
    fn fetch(&self, url: String) -> BoxFuture<'_, Result<Vec<u8>, FetchError>> {
        Box::pin(async move {
            let host = https_host(&url).inspect_err(|err| {
                tracing::warn!(url = %url, error = %err, "image fetch rejected");
            })?;
            if !self.allowed_hosts.contains(host) {
                let err = FetchError::DisallowedHost(host.to_string());
                tracing::warn!(url = %url, error = %err, "image fetch rejected");
                return Err(err);
            }
            let result = match self.fetch_once(&url).await {
                Ok(bytes) => Ok(bytes),
                Err(_) => self.fetch_once(&url).await,
            };
            if let Err(err) = &result {
                tracing::warn!(url = %url, error = %err, "image fetch failed");
            }
            result
        })
    }
}

/// Extracts the host from a `https://` URL without pulling in a full URL-parsing
/// dependency; TIDAL's image URLs are always a plain `scheme://host/path`.
fn https_host(url: &str) -> Result<&str, FetchError> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| FetchError::NotHttps(url.to_string()))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return Err(FetchError::NotHttps(url.to_string()));
    }
    Ok(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_the_host_from_a_plain_https_url() {
        assert_eq!(
            https_host("https://resources.tidal.com/images/a/320x320.jpg").unwrap(),
            "resources.tidal.com"
        );
    }

    #[test]
    fn rejects_non_https_urls() {
        assert!(matches!(
            https_host("http://resources.tidal.com/x.jpg"),
            Err(FetchError::NotHttps(_))
        ));
        assert!(matches!(
            https_host("ftp://resources.tidal.com/x.jpg"),
            Err(FetchError::NotHttps(_))
        ));
    }

    #[test]
    fn host_stops_at_the_first_path_separator() {
        assert_eq!(
            https_host("https://evil.example/https://resources.tidal.com/x.jpg").unwrap(),
            "evil.example"
        );
    }
}
