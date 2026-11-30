/// What `IntegrationsHandle` holds for MPRIS where there is no D-Bus: nothing.
///
/// A stub with the same `shutdown` as the real `server::MprisHandle`, so the handle's
/// start/stop/restart table reads the same on every platform and no `cfg` leaks into its
/// method bodies. It is never constructed: `starters::start_mpris` returns `None` on
/// Android, macOS and Windows alike.
#[derive(Debug)]
pub struct MprisHandle;

impl MprisHandle {
    pub fn shutdown(&mut self) {}
}
