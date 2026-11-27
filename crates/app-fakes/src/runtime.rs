use app_core::{BackgroundRuntime, BoxFuture};

/// Runs the future directly on whatever polls it. Fakes complete instantly and need no
/// real reactor, so there is nothing to bridge to in `--fake` mode.
#[derive(Debug, Default, Clone, Copy)]
pub struct ImmediateRuntime;

impl BackgroundRuntime for ImmediateRuntime {
    fn run(&self, future: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        future
    }
}
