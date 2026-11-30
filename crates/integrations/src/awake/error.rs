use thiserror::Error;

#[derive(Debug, Error)]
pub enum AwakeError {
    /// No system bus to ask (a container, a build host, a session without logind).
    #[error("no system bus is available, so no idle inhibitor was taken")]
    NoSystemBus,
    /// logind refused, or answered with something other than a file descriptor.
    #[error("the login manager refused the inhibitor: {0}")]
    Refused(String),
    #[error("the keep-awake thread could not start: {0}")]
    Thread(String),
}
