mod curve;
mod tail;

pub(in crate::engine) use tail::Tail;

use std::time::Duration;

use curve::equal_power_gains;

/// The longest overlap the engine honours, matching `app_core::CrossfadeSecs::MAX_SECS`
/// (this crate stays free of a dependency on `app-core`, so the limit is restated rather
/// than shared — and enforced here too, because the engine's command takes a plain
/// `Duration` that any caller could overshoot).
pub(super) const MAX_CROSSFADE: Duration = Duration::from_secs(12);

/// An overlap in progress: the previous track fading out (the [`Tail`]) over the new one
/// fading in.
///
/// The incoming track is promoted to "the track playing" the moment the overlap starts,
/// so the worker's decode loop, position counter and `TrackStarted` event all belong to it
/// and the fade is measured in frames of **its** output. That is what keeps the fade-in
/// correct when the outgoing track turns out to be shorter than its own metadata claimed:
/// the tail simply runs dry and is dropped, and the incoming track goes on fading up to
/// unity on its own.
pub(super) struct Crossfade {
    tail: Option<Tail>,
    /// Reused between buffers so a long overlap allocates once, not once per packet.
    scratch: Vec<f32>,
    elapsed: u64,
    total: u64,
}

impl Crossfade {
    pub(super) fn new(total_frames: u64, tail: Tail) -> Self {
        Self {
            tail: Some(tail),
            scratch: Vec::new(),
            // A zero-frame overlap would divide by zero; it also means "no overlap", and
            // the first `mix` call then finishes immediately at full incoming gain.
            total: total_frames.max(1),
            elapsed: 0,
        }
    }

    /// Fades `samples` (the incoming track, at its own `incoming_scale` ReplayGain) in
    /// while mixing the outgoing track's remaining audio in on its way out, in place.
    /// Returns `true` once the overlap is over and the caller should drop this fade.
    ///
    /// Both tracks' ReplayGain scales are applied here, so the caller must not apply its
    /// own on top — only the master volume ramp, which belongs to the mixed output.
    pub(super) fn mix(&mut self, samples: &mut [f32], channels: u16, incoming_scale: f32) -> bool {
        let channels = channels.max(1) as usize;
        let frames = samples.len() / channels;
        // Taken out of `self` so the tail's own decode borrow cannot collide with the
        // mix's reads of `elapsed`/`total`.
        let mut scratch = std::mem::take(&mut self.scratch);
        match &mut self.tail {
            Some(tail) => tail.pull(frames * channels, &mut scratch),
            None => scratch.clear(),
        }

        let total = self.total as f32;
        let mut elapsed = self.elapsed;
        for (index, frame) in samples.chunks_mut(channels).enumerate() {
            let (fade_out, fade_in) = equal_power_gains(elapsed as f32 / total);
            let base = index * channels;
            for (offset, sample) in frame.iter_mut().enumerate() {
                let outgoing = scratch.get(base + offset).copied().unwrap_or(0.0);
                *sample = *sample * incoming_scale * fade_in + outgoing * fade_out;
            }
            elapsed = elapsed.saturating_add(1);
        }

        self.scratch = scratch;
        self.elapsed = elapsed;
        if self.tail.as_ref().is_some_and(Tail::is_spent) {
            self.tail = None;
        }
        self.elapsed >= self.total
    }

    /// The outgoing track's decode/resample error, if it hit one, reported once.
    pub(super) fn take_error(&mut self) -> Option<String> {
        self.tail.as_mut().and_then(Tail::take_error)
    }

    /// Passes a mid-overlap speed change on to the track fading out. The overlap's own
    /// length is untouched: it is counted in output frames (see `Crossfade::new`'s
    /// caller), which is what keeps the fade the same audible length at any speed.
    pub(super) fn set_speed(&mut self, speed: f32) -> Result<(), crate::error::AudioError> {
        match self.tail.as_mut() {
            Some(tail) => tail.set_speed(speed),
            None => Ok(()),
        }
    }

    /// The state a crossfade reaches once the outgoing track has run out: the incoming
    /// track still fading in, nothing left to mix with it.
    #[cfg(test)]
    fn fading_in_only(total_frames: u64) -> Self {
        Self {
            tail: None,
            scratch: Vec::new(),
            total: total_frames.max(1),
            elapsed: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without a tail the mix is only the fade-in — which is also what the last part of
    /// every overlap with a short outgoing track looks like.
    #[test]
    fn with_no_tail_left_the_incoming_track_still_fades_up_to_unity() {
        let mut fade = Crossfade::fading_in_only(100);
        let mut samples = vec![1.0f32; 100];
        assert!(
            fade.mix(&mut samples, 1, 1.0),
            "100 frames ends a 100 frame overlap"
        );
        assert!(samples[0].abs() < 1e-6, "starts silent: {}", samples[0]);
        assert!(
            samples[99] > 0.99,
            "ends at unity: {} (sin of a quarter turn)",
            samples[99]
        );
        for pair in samples.windows(2) {
            assert!(pair[1] >= pair[0], "the fade-in only ever rises");
        }
    }

    #[test]
    fn the_incoming_replaygain_scale_is_applied_to_the_fade_in() {
        let mut fade = Crossfade::fading_in_only(10);
        let mut samples = vec![1.0f32; 10];
        fade.mix(&mut samples, 1, 0.5);
        let (_, fade_in) = equal_power_gains(0.9);
        assert!((samples[9] - 0.5 * fade_in).abs() < 1e-6, "{}", samples[9]);
    }

    #[test]
    fn a_buffer_past_the_end_of_the_overlap_is_handed_over_at_full_gain() {
        let mut fade = Crossfade::fading_in_only(4);
        let mut samples = vec![1.0f32; 8];
        assert!(fade.mix(&mut samples, 1, 1.0));
        for sample in &samples[4..] {
            assert!((sample - 1.0).abs() < 1e-6, "{sample}");
        }
    }

    #[test]
    fn a_multi_channel_buffer_fades_every_channel_the_same_way() {
        let mut fade = Crossfade::fading_in_only(4);
        let mut samples = vec![1.0f32; 8];
        fade.mix(&mut samples, 2, 1.0);
        for frame in samples.chunks(2) {
            assert_eq!(frame[0], frame[1], "both channels share the frame's gain");
        }
    }
}
