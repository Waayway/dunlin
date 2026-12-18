/// How much the network side of playback has had to wait, since the player started —
/// 1:1 with [`app_core::NetworkStats`], restated so it crosses FFI unchanged. The
/// counterpart to a host's own audio-sink underrun count (D17/phase 22a); see
/// `docs/audio-buffering.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetworkStats {
    pub stalls: u64,
    pub waited_ms: u64,
}

impl From<app_core::NetworkStats> for NetworkStats {
    fn from(stats: app_core::NetworkStats) -> Self {
        Self {
            stalls: stats.stalls,
            waited_ms: stats.waited_ms,
        }
    }
}
