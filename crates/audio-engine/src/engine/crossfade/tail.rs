use std::collections::VecDeque;

use crate::decoder::Decoder;
use crate::resampler::Resampler;

/// The outgoing track of a crossfade: the decoder that was playing, kept alive past the
/// point where the next track took over so the mixer can go on pulling from it while it
/// fades out. Dropped the moment it runs dry, which is what releases its source (and, for
/// an HTTP/DASH stream, its fetch thread).
pub(in crate::engine) struct Tail {
    decoder: Decoder,
    resampler: Option<Resampler>,
    /// The outgoing track's own ReplayGain scale, baked into what `pull` hands back: the
    /// two tracks in an overlap have different scales, so neither can be applied to the
    /// mix downstream.
    scale: f32,
    /// Resampled samples decoded but not yet mixed — a packet of the outgoing track
    /// hardly ever matches the buffer the incoming track is being decoded in.
    pending: VecDeque<f32>,
    /// Set once the decoder has reported end-of-stream (or failed): nothing more will be
    /// decoded, though `pending` may still hold samples to mix.
    drained: bool,
    error: Option<String>,
}

impl Tail {
    pub(in crate::engine) fn new(
        decoder: Decoder,
        resampler: Option<Resampler>,
        scale: f32,
    ) -> Self {
        Self {
            decoder,
            resampler,
            scale,
            pending: VecDeque::new(),
            drained: false,
            error: None,
        }
    }

    /// Fills `out` with the next `wanted` samples, decoding as much as that needs. Fills
    /// it with fewer (`out.len() < wanted`, possibly nothing) only once the outgoing track
    /// has nothing left to give — its own end, or a decode error, which
    /// [`Tail::take_error`] reports once.
    pub(super) fn pull(&mut self, wanted: usize, out: &mut Vec<f32>) {
        while self.pending.len() < wanted && !self.drained {
            self.decode_more();
        }
        let take = wanted.min(self.pending.len());
        out.clear();
        out.extend(self.pending.drain(..take));
    }

    /// Whether the outgoing track is finished: nothing buffered and nothing left to
    /// decode. The mixer drops the tail at that point and finishes the fade-in alone.
    pub(super) fn is_spent(&self) -> bool {
        self.drained && self.pending.is_empty()
    }

    /// Follows a mid-overlap speed change, so both halves of the fade run at the one
    /// tempo. The resampler it carries is the one the outgoing track was playing through,
    /// which knows its own rates even while it is bypassing them, so this works from
    /// normal speed as well. `None` means no resampler could be built for the track at
    /// all, and then there is nothing to retune.
    pub(super) fn set_speed(&mut self, speed: f32) -> Result<(), crate::error::AudioError> {
        match self.resampler.as_mut() {
            Some(resampler) => resampler.set_speed(speed),
            None => Ok(()),
        }
    }

    pub(super) fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    fn decode_more(&mut self) {
        match self.decoder.next_packet() {
            Ok(Some(buffer)) => {
                let resampled = match &mut self.resampler {
                    Some(resampler) => match resampler.process(&buffer) {
                        Ok(out) => out,
                        Err(e) => return self.fail(format!("crossfade resample error: {e}")),
                    },
                    None => buffer,
                };
                self.push(&resampled.samples);
            }
            Ok(None) => {
                self.flush();
                self.drained = true;
            }
            Err(e) => self.fail(format!("crossfade decode error: {e}")),
        }
    }

    /// The resampler's own tail, same as the non-crossfaded end of a track does before
    /// moving on (see `Worker::finish_track`).
    fn flush(&mut self) {
        let flushed = match &mut self.resampler {
            Some(resampler) => resampler.flush(),
            None => return,
        };
        match flushed {
            Ok(tail) => self.push(&tail.samples),
            Err(e) => self.error = Some(format!("crossfade resample flush error: {e}")),
        }
    }

    fn push(&mut self, samples: &[f32]) {
        self.pending
            .extend(samples.iter().map(|sample| sample * self.scale));
    }

    /// A failure on the way out: the track is given up on (there is no point retrying a
    /// stream whose last seconds are all that is left of it) and the message is handed to
    /// the worker once, which emits it as an engine error.
    fn fail(&mut self, message: String) {
        self.error = Some(message);
        self.drained = true;
    }
}
