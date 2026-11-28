mod browser_opener;
mod catalog;
mod client_handle;
mod error;
mod library;
mod lyrics;
mod mapping;
mod playback;
mod session;

pub use browser_opener::{BrowserOpener, SystemBrowserOpener};
pub use catalog::TidalCatalog;
pub use client_handle::ClientHandle;
pub use error::TidalApiError;
pub use library::TidalLibrary;
pub use lyrics::TidalLyrics;
pub use playback::{TidalPlayReporter, TidalStreamResolver};
pub use session::TidalSession;
