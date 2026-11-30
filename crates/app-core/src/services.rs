use std::sync::Arc;

use crate::{
    AudioDevices, BackgroundRuntime, Catalog, FilterState, ImageLoader, IntegrationsControl,
    Library, LyricsProvider, PlayHistory, Player, PlayerSettings, RadioSource, Session,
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
    /// The local play history. Written by `app_history`'s recorder, read by the history
    /// page.
    pub history: Arc<dyn PlayHistory>,
    /// The live settings the player applies. Usually the same object as `player` (an
    /// `EnginePlayer` implements both), but held separately so a view that only changes
    /// settings cannot reach the transport.
    pub player_settings: Arc<dyn PlayerSettings>,
    /// The machine's output devices, for the settings page's dropdown.
    pub devices: Arc<dyn AudioDevices>,
    /// The desktop integrations: their status, and the token/authorisation actions the
    /// settings page offers. `NoIntegrations` when none are running.
    pub integrations: Arc<dyn IntegrationsControl>,
    /// Radio **candidates** (TIDAL's radio/mix endpoints). The seeding and the ranking
    /// are `app-radio`'s, so this stays a one-method trait.
    pub radio: Arc<dyn RadioSource>,
    /// The live block list and "prefer clean" choice. The same object `catalog` is
    /// wrapped with (`FilteredCatalog`), so pushing a new filter here changes what every
    /// later catalog call returns — which is how the settings page applies a block
    /// without reloading anything else.
    pub filter: Arc<FilterState>,
}
