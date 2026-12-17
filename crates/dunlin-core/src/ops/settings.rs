use crate::Core;
use crate::dto::BufferAhead;
use crate::error::FacadeError;

/// The settings that change what the backend returns. Deliberately a short list: the
/// facade exports the ones a *shell* needs to toggle, not the whole document (which
/// [`Core::settings`] hands over in one piece).
impl Core {
    /// Decision D4's toggle. Off out of the box.
    pub fn allow_ai_tracks(&self) -> bool {
        self.settings.current().allow_ai_tracks
    }

    /// Changing it re-filters home, radio and every playable list from the next call on:
    /// the new filter is pushed into `Services::filter`, which the catalog reads live, so
    /// nothing has to be reloaded for the change to take effect.
    pub async fn set_allow_ai_tracks(&self, allow: bool) -> Result<(), FacadeError> {
        self.settings.update(|settings| {
            settings.allow_ai_tracks = allow;
        });
        self.apply_filter();
        self.persist_settings()
    }

    /// D17/phase 22a. `Long` out of the box, on every platform — see
    /// `app_settings::migrate`'s v16 note for why an existing install is not an
    /// exception here.
    pub fn buffer_ahead(&self) -> BufferAhead {
        self.settings.current().buffer_ahead.into()
    }

    /// Takes effect from the next track resolved on: a track already spooling, or
    /// already not spooling, finishes exactly as it started (same as the desktop's
    /// `set_buffer_ahead` on `app_core::PlayerSettings`, which this just reaches).
    pub async fn set_buffer_ahead(&self, ahead: BufferAhead) -> Result<(), FacadeError> {
        let ahead: app_core::BufferAhead = ahead.into();
        self.settings.update(|settings| {
            settings.buffer_ahead = ahead;
        });
        self.services.player_settings.set_buffer_ahead(ahead);
        self.persist_settings()
    }

    /// Writes the settings through whatever store the host supplied. Separate from the
    /// setters because a shell that changes three things at once should write once.
    pub fn persist_settings(&self) -> Result<(), FacadeError> {
        self.settings.persist()?;
        Ok(())
    }
}
