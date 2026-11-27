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
