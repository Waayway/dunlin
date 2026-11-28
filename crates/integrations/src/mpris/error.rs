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
}
