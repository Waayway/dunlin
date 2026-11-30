use crate::TidalApiError;

/// Opens a URL in the system browser. A trait so tests can inject a fake instead of
/// actually launching a browser (there is none on the agent host).
pub trait BrowserOpener: Send + Sync {
    fn open(&self, url: &str) -> Result<(), TidalApiError>;
}

/// The real thing: hands the URL to the OS's default browser via the `open` crate.
pub struct SystemBrowserOpener;

impl BrowserOpener for SystemBrowserOpener {
    fn open(&self, url: &str) -> Result<(), TidalApiError> {
        open::that(url).map_err(|err| TidalApiError::Browser(err.to_string()))
    }
}

/// Opens nothing: for a host that shows the sign-in page itself.
///
/// On Android there is no `xdg-open` for [`SystemBrowserOpener`] to launch (it fails with
/// "No such file or directory"), and the PKCE flow stores the sign-in URL in the login state
/// only after `open` returned `Ok`. The Kotlin app reads that state (`AwaitingBrowser { url }`,
/// `AwaitingDeviceCode { url, .. }`) and opens the page in a Custom Tab, so the core has no
/// business launching a browser at all.
pub struct HostOpensBrowser;

impl BrowserOpener for HostOpensBrowser {
    fn open(&self, _url: &str) -> Result<(), TidalApiError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_opener_never_fails_and_opens_nothing() {
        assert!(
            HostOpensBrowser
                .open("https://login.tidal.com/authorize")
                .is_ok()
        );
    }
}
