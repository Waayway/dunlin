use thiserror::Error;

/// Why the MPRIS server could not start, or could not keep running.
#[derive(Debug, Error)]
pub enum MprisError {
    /// No D-Bus session bus to talk to (a headless host, a CI runner, or a desktop
    /// session that does not export `DBUS_SESSION_BUS_ADDRESS`). Not an app error: the
    /// integration simply stays off.
    #[error("no D-Bus session bus is available")]
    NoSessionBus,
    /// The bus is there but refused us, e.g. another instance already owns the name.
    #[error("D-Bus error: {0}")]
    Bus(String),
    /// The OS refused a thread for the server.
    #[error("could not start the MPRIS thread: {0}")]
    Thread(String),
    /// This OS has no MPRIS at all (macOS, Windows, Android). Reported rather than hidden:
    /// the settings row then says why the media keys do nothing instead of claiming the
    /// integration is merely "off", which is what a user would try to switch on.
    #[error(
        "MPRIS is a D-Bus interface and this OS has none (on macOS the media keys are \
         handled by Dunlin's own OS media controls instead; Windows has none yet)"
    )]
    Unsupported,
}
