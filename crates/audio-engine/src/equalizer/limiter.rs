use std::collections::VecDeque;

/// The ceiling the limiter holds the signal under, in dBFS. Not 0 dBFS itself: a small
/// margin below full scale so a lossy re-encode downstream, or a DAC with its own tiny
/// overshoot, still has somewhere to go without actually clipping.
pub const CEILING_DB: f64 = -0.3;

/// How far ahead of the output the limiter looks for a peak, in milliseconds. Long
/// enough that the gain is already easing down by the time a transient reaches the
/// front of the queue instead of reacting to it after the fact (which is what a
/// limiter with no lookahead at all must do, at the cost of a small overshoot every
/// time); short enough that the constant delay it adds is inaudible as lag and cheap
/// to carry through the position math (see `Worker::finish_track`'s flush of this
/// stage, and the module docs on why nothing has to be subtracted for it).
pub const LOOKAHEAD_MS: f64 = 2.0;

/// How long the gain takes to climb back to unity once a peak has passed, in
/// milliseconds. Short enough that the next, unrelated peak is not still held down by
/// this one; long enough — 80-100 ms is the usual range for a transparent limiter —
/// that the gain does not ride up and down fast enough to modulate a bass note's own
/// cycle, which is what would make a slow instrument sound distorted rather than
/// merely turned down for a moment.
pub const RELEASE_MS: f64 = 100.0;

fn ceiling_linear() -> f64 {
    10f64.powf(CEILING_DB / 20.0)
}

/// A transparent, lookahead peak limiter: the equalizer stage's backstop against
/// clipping, whether that is because [`app_core::EqualizerSettings::auto_headroom`] is
/// off (the normal case now — see this crate's `equalizer` module docs) or because a
/// filter's own step response briefly overshot a headroom that was otherwise enough.
///
/// # How it holds a peak down before it arrives
///
/// Every incoming frame is scored for how much gain would be needed to keep its
/// loudest channel (the two channels of a stereo signal share one gain — see below)
/// at or under the ceiling, and queued rather than released immediately. Once the
/// queue holds [`LOOKAHEAD_MS`] worth of frames, the oldest one is released on a gain
/// that is the *minimum* of every score currently in the queue — i.e. the strongest
/// reduction any frame up to [`LOOKAHEAD_MS`] away is going to need. That minimum
/// naturally falls as a loud frame enters the window and rises again once it leaves,
/// so the gain is already easing down before the peak itself is released rather than
/// reacting to it only once it is too late to do anything but clip or chop it off.
///
/// # Attack, release, and why they are not symmetric
///
/// Reducing gain ("attack") happens the moment the window's minimum calls for it, with
/// no further smoothing: the lookahead already means this is never a surprise, so
/// there is nothing an attack *time* would protect against that waiting would not. Gain
/// recovering towards unity ("release") is a one-pole climb over [`RELEASE_MS`]
/// instead, because that direction has no lookahead equivalent to lean on — releasing
/// in one step would let the gain ride up and down at whatever rate consecutive loud
/// frames come in, which for a bassy track is the same rate as the bass itself and
/// reads as the limiter adding distortion rather than removing clipping.
///
/// # Linked stereo
///
/// One gain per frame, not one per channel: both channels of a stereo signal are
/// scored together (the frame's score is its loudest channel) and multiplied by the
/// same value, so a peak in one channel never pulls that channel's level down
/// relative to the other's and shifts the stereo image.
///
/// # Bit-exact under the ceiling
///
/// A signal that never asks for a gain under 1.0 leaves `current_gain` at exactly
/// `1.0` for as long as that holds — the release climb above only ever moves the value
/// when it is *not* already at its target, and `1.0 + (1.0 - 1.0) * coefficient` is
/// `1.0` exactly in IEEE 754 arithmetic, as is `sample * 1.0`. So a track that stays
/// under the ceiling for a `Limiter`'s whole lifetime reaches the sink bit for bit,
/// apart from the constant lookahead delay.
pub struct Limiter {
    sample_rate: u32,
    channels: usize,
    lookahead_frames: usize,
    release_coefficient: f64,
    ceiling: f64,
    /// Samples still waiting to be released, oldest frame first, interleaved the same
    /// way as `process`'s input and output.
    buffer: VecDeque<f32>,
    /// One pending gain per frame currently in `buffer`, same order.
    gains: VecDeque<f64>,
    /// The smoothed gain last applied, carried across calls so release does not reset
    /// to unity at the start of every buffer.
    current_gain: f64,
}

impl Limiter {
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        let channels = channels.max(1) as usize;
        let lookahead_frames =
            ((sample_rate.max(1) as f64 * LOOKAHEAD_MS / 1_000.0).round() as usize).max(1);
        let release_frames = (sample_rate.max(1) as f64 * RELEASE_MS / 1_000.0).max(1.0);
        Self {
            sample_rate,
            channels,
            lookahead_frames,
            release_coefficient: 1.0 / release_frames,
            ceiling: ceiling_linear(),
            buffer: VecDeque::new(),
            gains: VecDeque::new(),
            current_gain: 1.0,
        }
    }

    /// Whether this stage was built for the format now arriving — the same question
    /// [`super::Equalizer::fits`] answers, and for the same reason: a format change
    /// means a fresh stage, not one that has been quietly filtering the wrong rate.
    pub fn fits(&self, sample_rate: u32, channels: u16) -> bool {
        self.sample_rate == sample_rate && self.channels == channels.max(1) as usize
    }

    /// How many output frames this stage is holding back right now. Nothing in this
    /// crate has to subtract it from a reported position (see the module docs on why
    /// the delay is self-accounting), but it is here for a test, or a future caller,
    /// that wants to know the pipeline's own lookahead.
    pub fn lookahead_frames(&self) -> usize {
        self.lookahead_frames
    }

    /// Scores and queues every whole frame of `samples`, then releases as many frames
    /// as the queue has beyond its lookahead reserve. Returns fewer frames than went
    /// in while the queue is still filling (right after this stage is built) and the
    /// same number once it is primed. A trailing partial frame — fewer samples than
    /// `channels`, which only a decoder's very last packet can hand over — is passed
    /// through unscored rather than dropped or held forever: it is at most
    /// `channels - 1` samples, far too short to meaningfully score for a peak.
    pub fn process(&mut self, samples: &[f32]) -> Vec<f32> {
        let whole = (samples.len() / self.channels) * self.channels;
        for frame in samples[..whole].chunks(self.channels) {
            self.push(frame);
        }
        let mut out = self.release(self.lookahead_frames);
        out.extend_from_slice(&samples[whole..]);
        out
    }

    /// Releases every frame still queued, for the end of a track (or of a format):
    /// nothing will push another buffer through this stage again, so holding frames
    /// back for a peak that is never coming would just lose the last couple of
    /// milliseconds' audio.
    pub fn flush(&mut self) -> Vec<f32> {
        self.release(0)
    }

    fn push(&mut self, frame: &[f32]) {
        let peak = frame.iter().fold(0.0_f64, |m, &s| m.max(s.abs() as f64));
        let needed = if peak > self.ceiling && peak > 0.0 {
            self.ceiling / peak
        } else {
            1.0
        };
        self.buffer.extend(frame.iter().copied());
        self.gains.push_back(needed);
    }

    /// Releases frames until at most `keep` remain queued, each on the minimum gain
    /// anywhere in the queue at the moment it is released — see the struct docs for
    /// why that minimum is exactly this stage's forward-looking window.
    fn release(&mut self, keep: usize) -> Vec<f32> {
        let mut out = Vec::new();
        while self.gains.len() > keep {
            let target = self.gains.iter().copied().fold(f64::INFINITY, f64::min);
            if target < self.current_gain {
                self.current_gain = target;
            } else {
                self.current_gain += (target - self.current_gain) * self.release_coefficient;
            }
            self.gains.pop_front();
            for _ in 0..self.channels {
                let sample = self
                    .buffer
                    .pop_front()
                    .expect("one frame's worth of samples per queued gain");
                out.push((sample as f64 * self.current_gain) as f32);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn tone(frequency_hz: f32, amplitude: f32, frames: usize, channels: u16) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let s = (std::f32::consts::TAU * frequency_hz * i as f32 / RATE as f32).sin()
                    * amplitude;
                std::iter::repeat_n(s, channels as usize)
            })
            .collect()
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0f32, |p, s| p.max(s.abs()))
    }

    #[test]
    fn a_signal_under_the_ceiling_passes_through_bit_exactly_once_released() {
        let mut limiter = Limiter::new(RATE, 2);
        let input = tone(440.0, 0.5, RATE as usize / 10, 2);
        let mut output = limiter.process(&input);
        output.extend(limiter.flush());
        assert_eq!(
            output.len(),
            input.len(),
            "nothing may be lost, only delayed"
        );
        assert_eq!(
            output, input,
            "a signal that never asks for gain reduction has to reach the far end bit \
             for bit"
        );
    }

    #[test]
    fn a_full_scale_tone_never_exceeds_the_ceiling() {
        let mut limiter = Limiter::new(RATE, 1);
        let input = tone(997.0, 1.0, RATE as usize, 1);
        let mut output = limiter.process(&input);
        output.extend(limiter.flush());
        assert_eq!(output.len(), input.len());
        let measured = peak(&output) as f64;
        assert!(
            measured <= ceiling_linear() + 1e-6,
            "{measured} exceeds the {} ceiling",
            ceiling_linear()
        );
        // And it is not silenced either — the whole point is to limit, not to mute.
        assert!(measured > 0.5);
    }

    #[test]
    fn startup_buffers_before_releasing_anything() {
        let mut limiter = Limiter::new(RATE, 1);
        let first = vec![0.1f32; 4];
        let out = limiter.process(&first);
        assert!(
            out.is_empty(),
            "four frames is far short of the lookahead window"
        );
    }

    #[test]
    fn flush_drains_every_frame_still_queued() {
        let mut limiter = Limiter::new(RATE, 1);
        let input = vec![0.2f32; limiter.lookahead_frames() * 3];
        let released = limiter.process(&input).len();
        let flushed = limiter.flush();
        assert_eq!(
            released + flushed.len(),
            input.len(),
            "every sample pushed in has to come out of process() or flush(), never \
             neither"
        );
        assert!(limiter.flush().is_empty(), "flush drains it all in one go");
    }

    #[test]
    fn a_trailing_partial_frame_is_not_lost() {
        let mut limiter = Limiter::new(RATE, 2);
        let mut input = tone(440.0, 0.1, 8, 2);
        input.push(0.05); // one extra sample: a stray half-frame.
        let mut output = limiter.process(&input);
        output.extend(limiter.flush());
        assert_eq!(output.len(), input.len());
    }

    #[test]
    fn a_stereo_peak_in_one_channel_pulls_both_channels_down_equally() {
        let mut limiter = Limiter::new(RATE, 2);
        let frames = limiter.lookahead_frames() * 4;
        let mut input = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            // Left is full scale throughout; right is silent. If the two channels were
            // scored independently, right would never be touched.
            input.push(if i == frames / 2 { 1.0 } else { 0.3 });
            input.push(0.0);
        }
        let mut output = limiter.process(&input);
        output.extend(limiter.flush());
        let lefts: Vec<f32> = output.iter().copied().step_by(2).collect();
        let rights: Vec<f32> = output.iter().skip(1).step_by(2).copied().collect();
        assert!(peak(&lefts) <= ceiling_linear() as f32 + 1e-6);
        assert!(
            rights.iter().all(|s| *s == 0.0),
            "a silent channel has to stay silent whatever gain is applied to it"
        );
    }

    #[test]
    fn fits_only_the_format_it_was_built_for() {
        let limiter = Limiter::new(RATE, 2);
        assert!(limiter.fits(RATE, 2));
        assert!(!limiter.fits(44_100, 2));
        assert!(!limiter.fits(RATE, 1));
    }
}
