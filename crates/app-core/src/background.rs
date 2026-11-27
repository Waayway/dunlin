use crate::BoxFuture;

/// Runs a `'static` future to completion somewhere safe for blocking/network work (a
/// background thread with its own async runtime, say), without blocking the caller.
/// `app-ui` depends on this trait, not on any particular async runtime, to dispatch
/// `Session` actions.
pub trait BackgroundRuntime: Send + Sync {
    fn run(&self, future: BoxFuture<'static, ()>) -> BoxFuture<'static, ()>;
}
