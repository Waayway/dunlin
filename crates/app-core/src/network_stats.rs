/// How much the network side of playback has had to wait, since the player started —
/// the counterpart to a host's own audio-sink underrun count (D17/phase 22a). `Player`
/// implementations with nothing to report (a fake, a state machine with no engine) keep
/// the default, all zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetworkStats {
    /// How many times a source's read had to wait for its buffer to refill.
    pub stalls: u64,
    /// The sum of every wait, in milliseconds.
    pub waited_ms: u64,
}
