/// What measuring one track leaves behind: its EBU R128 integrated loudness and the
/// largest sample magnitude seen on the way.
///
/// The peak is kept next to the loudness because the two are only useful together: a
/// quiet track needs a positive gain to reach the target, and the peak is what says how
/// much of that gain fits before the output clips — exactly the job
/// [`crate::replaygain::ReplayGainInfo`]'s `track_peak` does for a tagged track.
///
/// Sample peak, not true peak: an inter-sample overshoot of a few tenths of a dB does
/// not change which side of "this track needs turning down" a gain lands on, and a 4×
/// oversampled true-peak meter would cost more CPU than the whole rest of the
/// measurement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessMeasurement {
    /// Integrated loudness in LUFS (always negative for real music).
    pub integrated_lufs: f32,
    /// `max |sample|` over the measured audio, `0.0` for silence. Not clamped to 1.0:
    /// a float stream may legitimately exceed full scale, and a gain decision wants to
    /// know that.
    pub peak: f32,
}
