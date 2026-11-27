use std::sync::mpsc::Receiver;

use crate::{BoxFuture, CoreError, LoginState};

/// The signed-in user's login state, and the operations that move it: PKCE login in the
/// browser (default), device-code login (fallback, capped at Lossless), logout, and
/// restoring a session saved from a previous run.
pub trait Session: Send + Sync {
    /// A snapshot of the current login state.
    fn state(&self) -> LoginState;
    /// A channel that receives a new snapshot after every state change.
    fn subscribe(&self) -> Receiver<LoginState>;
    /// Starts the PKCE browser login; moves to `AwaitingBrowser { url }`. Opening `url` in
    /// the system browser is the caller's job.
    fn start_login(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Starts the device-code login; moves to `AwaitingDeviceCode { url, user_code }`.
    fn start_device_login(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Finishes a PKCE login from the URL the browser redirected to (pasted back by the
    /// user, or caught by a loopback listener).
    fn finish_login(&self, redirect_url: String) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Polls once for device-code completion; the caller is responsible for the interval.
    fn poll_device_login(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Signs out and clears any stored session.
    fn logout(&self) -> BoxFuture<'_, Result<(), CoreError>>;
    /// Restores a session saved from a previous run, if any.
    fn restore(&self) -> BoxFuture<'_, Result<(), CoreError>>;
}
