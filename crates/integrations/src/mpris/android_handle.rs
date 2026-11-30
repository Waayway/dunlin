/// What `IntegrationsHandle` holds for MPRIS on Android: nothing.
///
/// A stub with the same `shutdown` as the real `server::MprisHandle`, so the handle's
/// start/stop/restart table reads the same on every platform and no `cfg` leaks into its
/// method bodies. It is never constructed: `starters::start_mpris` returns `None` there.
#[derive(Debug)]
pub struct MprisHandle;

impl MprisHandle {
    pub fn shutdown(&mut self) {}
}
