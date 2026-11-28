use std::sync::Arc;

use crate::{
    BackgroundRuntime, Catalog, ImageLoader, Library, LyricsProvider, PlayHistory, Player, Session,
    StreamResolver,
};

/// Every service the UI needs, as trait objects so `app-ui` never depends on a concrete
/// implementation — fakes in phase 0/1a, `tidal-api`/`audio-engine` for real.
#[derive(Clone)]
pub struct Services {
    pub catalog: Arc<dyn Catalog>,
    pub library: Arc<dyn Library>,
    pub player: Arc<dyn Player>,
    pub session: Arc<dyn Session>,
    pub background: Arc<dyn BackgroundRuntime>,
    pub resolver: Arc<dyn StreamResolver>,
    pub images: Arc<dyn ImageLoader>,
    pub lyrics: Arc<dyn LyricsProvider>,
    pub history: Arc<dyn PlayHistory>,
}
