/// User preference for stream quality, resolved against what TIDAL actually offers for
/// a track by a `StreamResolver`. Not persisted yet (a settings page is a later slice).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum QualityPreference {
    /// Max available per track, auto fallback to Lossless (the owner's default).
    #[default]
    Max,
    Lossless,
    High,
    Low,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_max() {
        assert_eq!(QualityPreference::default(), QualityPreference::Max);
    }
}
