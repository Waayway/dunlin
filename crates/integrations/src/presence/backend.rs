use crate::presence::activity::PresenceActivity;
use crate::presence::error::PresenceError;

/// The seam over Discord's IPC, so that the service's reconnect and clear logic can be
/// tested without Discord running.
///
/// Implementations are used from one thread only and may hold a socket, hence `&mut self`.
pub trait PresenceBackend: Send {
    /// Open (or re-open) the connection. Called again by the service after a failure.
    fn connect(&mut self) -> Result<(), PresenceError>;
    fn set_activity(&mut self, activity: &PresenceActivity) -> Result<(), PresenceError>;
    /// Remove the activity, leaving the connection open.
    fn clear_activity(&mut self) -> Result<(), PresenceError>;
    /// Close the connection; errors are not interesting here.
    fn close(&mut self);
}
