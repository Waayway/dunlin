/// The `Raise` and `Quit` methods of `org.mpris.MediaPlayer2` need to reach the window,
/// which lives in `app-ui`. The app passes an implementation in; this crate only calls it.
pub trait WindowControl: Send + Sync {
    /// Bring the app window to the front.
    fn raise(&self);
    /// Ask the app to quit.
    fn quit(&self);
}

/// A `WindowControl` that only logs. Used in tests and when the app runs without a
/// window, so that a desktop widget pressing "Raise" cannot take the process down.
#[derive(Debug, Default, Clone, Copy)]
pub struct IgnoreWindowControl;

impl WindowControl for IgnoreWindowControl {
    fn raise(&self) {
        tracing::debug!("ignoring a Raise request: no window control was provided");
    }

    fn quit(&self) {
        tracing::debug!("ignoring a Quit request: no window control was provided");
    }
}
