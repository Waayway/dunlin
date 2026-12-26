use app_core::PlayContext;

use crate::Core;
use crate::dto::LoginStatus;
use crate::error::FacadeError;

/// The login flow. Not part of the Android `Backend` interface yet — see the phase 8c
/// report's "Kotlin adjustments needed" — but the facade has to own it: a shell that
/// cannot sign in cannot do anything else either.
impl Core {
    pub fn login_status(&self) -> LoginStatus {
        self.services.session.state().into()
    }

    /// Starts the PKCE browser login. Opening the `url` the state then carries is the
    /// shell's job (an `Intent` on Android, the system browser on a desktop).
    pub async fn start_login(&self) -> Result<(), FacadeError> {
        self.services.session.start_login().await?;
        Ok(())
    }

    /// Starts the device-code login: show the code, poll until it completes.
    pub async fn start_device_login(&self) -> Result<(), FacadeError> {
        self.services.session.start_device_login().await?;
        Ok(())
    }

    /// Finishes a browser login from the URL it redirected to.
    pub async fn finish_login(&self, redirect_url: String) -> Result<(), FacadeError> {
        self.services.session.finish_login(redirect_url).await?;
        Ok(())
    }

    /// Polls a device-code login once. The interval is the caller's business.
    pub async fn poll_device_login(&self) -> Result<(), FacadeError> {
        self.services.session.poll_device_login().await?;
        Ok(())
    }

    pub async fn logout(&self) -> Result<(), FacadeError> {
        self.services.session.logout().await?;
        // Privacy/hygiene (D17/phase 22b): nothing cached is tied to an account on
        // disk, but signing out is still the moment nothing kept for one user should
        // outlive it on a shared machine — the persistent cache and the buffer-ahead
        // spool (F-26) both.
        let _ = self.services.player_settings.clear_audio_cache();
        let _ = self.services.player_settings.clear_spool();
        // D26: nothing should keep playing, or keep showing as "now playing", for an
        // account that is no longer signed in.
        let _ = self
            .services
            .player
            .load_queue(Vec::new(), 0, PlayContext::default(), String::new())
            .await;
        // `load_queue` itself now keeps the user queue across a new context (owner
        // decision, phase 34); sign-out is one of the two things that still empty it
        // outright.
        let _ = self.services.player.clear_user_queue().await;
        Ok(())
    }

    /// Restores a session saved by a previous run, if there is one.
    pub async fn restore_session(&self) -> Result<(), FacadeError> {
        self.services.session.restore().await?;
        Ok(())
    }
}
