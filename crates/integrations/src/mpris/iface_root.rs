use mpris_server::RootInterface;
use mpris_server::zbus::{Result, fdo};

use crate::mpris::iface::MprisPlayer;

/// `org.mpris.MediaPlayer2`: identity and the two window methods.
///
/// Raise and Quit are forwarded to the injected `WindowControl`; everything about
/// fullscreen and track lists is declined, because the app has neither.
impl RootInterface for MprisPlayer {
    async fn raise(&self) -> fdo::Result<()> {
        self.window().raise();
        Ok(())
    }

    async fn quit(&self) -> fdo::Result<()> {
        self.window().quit();
        Ok(())
    }

    async fn can_quit(&self) -> fdo::Result<bool> {
        Ok(true)
    }

    async fn fullscreen(&self) -> fdo::Result<bool> {
        Ok(false)
    }

    async fn set_fullscreen(&self, _fullscreen: bool) -> Result<()> {
        tracing::debug!("ignoring a Fullscreen set: the app does not support it over MPRIS");
        Ok(())
    }

    async fn can_set_fullscreen(&self) -> fdo::Result<bool> {
        Ok(false)
    }

    async fn can_raise(&self) -> fdo::Result<bool> {
        Ok(true)
    }

    async fn has_track_list(&self) -> fdo::Result<bool> {
        Ok(false)
    }

    async fn identity(&self) -> fdo::Result<String> {
        Ok(self.config().identity.clone())
    }

    async fn desktop_entry(&self) -> fdo::Result<String> {
        Ok(self.config().desktop_entry.clone())
    }

    async fn supported_uri_schemes(&self) -> fdo::Result<Vec<String>> {
        // The app plays from a TIDAL queue only: OpenUri is not supported, so the list of
        // schemes is empty rather than misleading.
        Ok(Vec::new())
    }

    async fn supported_mime_types(&self) -> fdo::Result<Vec<String>> {
        Ok(Vec::new())
    }
}
