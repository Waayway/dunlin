use super::{QueuedTrack, Worker};
use crate::decoder::Decoder;
use crate::engine::command::{Command, TrackMeta};
use crate::engine::event::{EngineEvent, PlaybackState};
use crate::engine::gain::{FadeGoal, GainRamp};
use crate::engine::track_gain::TrackGain;
use crate::error::AudioError;
use crate::loudness;
use crate::resampler::Resampler;
use crate::sink::AudioSink;
use crate::source::{AudioSource, TimeSeekSource};
use std::sync::Arc;
use std::time::Duration;

impl<F> Worker<F>
where
    F: Fn(Option<&str>) -> Box<dyn AudioSink>,
{
    pub(super) fn handle_command(&mut self, command: Command) {
        match command {
            Command::Load { source, hint, gain } => self.load(source, hint, gain),
            Command::QueueNext { source, hint, gain } => self.queue_next(source, hint, gain),
            Command::Play => self.play(),
            Command::Pause => self.pause(),
            Command::Stop => self.stop(),
            Command::Seek(position) => self.seek(position),
            Command::SetVolume(volume) => self.set_volume(volume),
            Command::SetDevice(name) => self.set_device(name),
            Command::SetReplayGain(settings) => self.replaygain = settings,
            Command::SetLoudness(settings) => self.leveling = settings,
            // A stage that already exists is retuned in place (no reset, no click — see
            // `crate::equalizer`'s module docs); one that does not exist yet (no buffer
            // has reached the sink since the curve went flat, or none ever has) is left
            // to the lazy build on the next buffer, where the rate and channel count the
            // samples actually arrive at are known — the same lazy build the loudness
            // meter uses.
            Command::SetEqualizer {
                curve,
                preamp_db,
                auto_headroom,
            } => {
                self.eq_curve = curve;
                self.eq_preamp_db = preamp_db;
                self.eq_auto_headroom = auto_headroom;
                if let Some(stage) = self.equalizer.as_mut() {
                    stage.retune(&self.eq_curve, self.eq_preamp_db, self.eq_auto_headroom);
                }
            }
            Command::SetOutputRatePolicy(policy) => self.policy = policy,
            Command::SetCrossfade(length) => {
                self.crossfade = length.min(crate::engine::crossfade::MAX_CROSSFADE)
            }
            Command::SetSpeed(speed) => self.set_speed(speed),
        }
    }

    /// Changes the playback speed of everything in flight: the track being decoded, a
    /// track pre-opened by `QueueNext` (whose resampler was built at the old speed), and
    /// the outgoing track of an overlap in progress — otherwise half of a crossfade would
    /// be left running at yesterday's tempo.
    ///
    /// `frames_written` is *not* rescaled: it counts output frames, and the position is
    /// derived from it at the current speed, so the track's reported position would jump
    /// if this touched it. The samples already written stay written; everything from here
    /// on is produced at the new ratio.
    fn set_speed(&mut self, speed: f32) {
        let speed = crate::speed::clamp_speed(speed);
        if speed == self.speed {
            return;
        }
        // Scaled so the position the next tick reports is the one the last tick did:
        // `frames_written * speed` is the track time played, and only `speed` changed.
        self.frames_written =
            (self.frames_written as f64 * self.speed as f64 / speed as f64) as u64;
        self.speed = speed;

        if let Some(resampler) = self.resampler.as_mut()
            && let Err(e) = resampler.set_speed(speed)
        {
            self.emit(EngineEvent::Error(format!("speed change failed: {e}")));
        }
        // Read the format out first: `resampler_for` needs `&self`, and nothing has been
        // decoded through a pre-opened track's resampler yet, so rebuilding it outright is
        // the whole job.
        if let Some(format) = self.next.as_ref().map(|next| next.format) {
            let resampler = self.resampler_for(format);
            if let Some(next) = self.next.as_mut() {
                next.resampler = resampler;
            }
        }
        if let Some(fade) = self.fade.as_mut()
            && let Err(e) = fade.set_speed(speed)
        {
            self.emit(EngineEvent::Error(format!(
                "speed change failed for the track fading out: {e}"
            )));
        }
    }

    fn load(&mut self, source: Box<dyn AudioSource>, hint: TrackMeta, gain: TrackGain) {
        self.decoder = None;
        self.resampler = None;
        // Whatever the limiter was still holding back belongs to the sink session this
        // `Load` closes below, not to the one it is about to open — carrying it over
        // would splice a couple of milliseconds of the abandoned track onto the front
        // of the new one. The equalizer's own filter state is left alone, same as it
        // always has been: a biquad's last two samples are not real buffered audio, so
        // crossing them over here is an inaudible transient rather than a content leak.
        self.limiter = None;
        self.next = None;
        self.fade_goal = FadeGoal::None;
        // Whatever was fading out belonged to the queue this `Load` replaces.
        self.fade = None;
        self.gain = GainRamp::new();
        self.frames_written = 0;
        self.discard_frames = 0;
        self.duration_hint = hint.duration_hint;

        // Both are read off the source before the decoder takes ownership of
        // it; from then on only symphonia can reach it.
        let time_seek = source.time_seek();
        let byte_seekable = source.is_seekable();

        let decoder = match Decoder::new(source) {
            Ok(decoder) => decoder,
            Err(e) => {
                self.emit(EngineEvent::Error(format!("failed to open track: {e}")));
                return;
            }
        };
        let format = decoder.format();
        self.track_scale = self.scale_for(&gain);
        // A `Load` replaces whatever was being measured; nothing is reported for the
        // track it interrupted (see `EngineEvent::LoudnessMeasured`).
        self.meter = None;
        self.measure = self.should_measure(&gain);

        self.refresh_supported_rates(format.channels);
        let output_rate = self.output_rate_for(format.sample_rate);
        let wanted_rate = self.policy.output_rate_for(format.sample_rate);
        if output_rate != wanted_rate {
            // The line that turns "every track failed with `Sample rate 44100 Hz is not
            // supported`" into one readable sentence in the log.
            tracing::info!(
                wanted = wanted_rate,
                picked = output_rate,
                "the output device does not run the wanted sample rate; resampling"
            );
        }
        self.sink.close();
        if let Err(e) = self.sink.open(output_rate, format.channels) {
            self.emit(EngineEvent::Error(format!("failed to open sink: {e}")));
            return;
        }
        self.maybe_emit_output_changed();
        self.output_rate = output_rate;
        self.output_channels = format.channels;
        self.resampler = self.resampler_for(format);
        self.time_seek = time_seek;
        self.byte_seekable = byte_seekable;
        self.source_format = Some(format);
        self.state = PlaybackState::Stopped;
        self.emit(EngineEvent::FormatChanged {
            sample_rate: format.sample_rate,
            bit_depth: format.bits_per_sample,
            channels: format.channels,
        });
        self.decoder = Some(decoder);
    }

    /// The resampler for a track decoded at `format` given the output-rate policy and the
    /// playback speed. Under `Native` at normal speed the rates match and it is a no-op
    /// pass-through; under `Fixed` it is the real conversion into the device's rate, and
    /// at any other speed it is the conversion that makes the track play faster or slower
    /// (see [`Resampler::with_speed`]).
    pub(super) fn resampler_for(&self, format: crate::decoder::TrackFormat) -> Option<Resampler> {
        let output_rate = self.output_rate_for(format.sample_rate);
        Resampler::with_speed(format.sample_rate, output_rate, format.channels, self.speed).ok()
    }

    /// The rate the sink is opened at for a track decoded at `native`: what the
    /// [`OutputRatePolicy`](super::OutputRatePolicy) wants, moved to the nearest rate the
    /// device actually runs when it cannot run that one.
    pub(super) fn output_rate_for(&self, native: u32) -> u32 {
        let wanted = self.policy.output_rate_for(native);
        match &self.supported {
            Some(rates) => rates.pick(wanted),
            None => wanted,
        }
    }

    /// Asks the sink which rates the device runs at.
    pub(super) fn refresh_supported_rates(&mut self, channels: u16) {
        self.supported = self.sink.supported_rates(channels);
    }

    /// Moves the output to `rate` mid-track (the new device runs a different set of rates).
    /// Position is counted in output frames, so the count is rescaled to keep the same track
    /// time, and the resamplers that were built for the old rate are rebuilt.
    fn retarget_output_rate(&mut self, rate: u32, format: crate::decoder::TrackFormat) {
        if self.output_rate != 0 {
            self.frames_written =
                (self.frames_written as f64 * rate as f64 / self.output_rate as f64) as u64;
        }
        self.output_rate = rate;
        self.resampler = self.resampler_for(format);
        // A pre-opened next track was resampled for the old rate, and so was the tail of a
        // crossfade in progress; neither can be reused.
        if let Some(format) = self.next.as_ref().map(|next| next.format) {
            let resampler = self.resampler_for(format);
            if let Some(next) = self.next.as_mut() {
                next.resampler = resampler;
            }
        }
        self.fade = None;
    }

    /// Pre-opens the next track now (so a bad URL/corrupt file surfaces as
    /// an `Error` immediately, not as a surprise at the track boundary)
    /// without disturbing what is currently playing.
    fn queue_next(&mut self, source: Box<dyn AudioSource>, hint: TrackMeta, gain: TrackGain) {
        if self.decoder.is_none() {
            self.emit(EngineEvent::Error(
                "cannot queue without a track already loaded".to_string(),
            ));
            return;
        }
        let time_seek = source.time_seek();
        let byte_seekable = source.is_seekable();
        let decoder = match Decoder::new(source) {
            Ok(decoder) => decoder,
            Err(e) => {
                self.emit(EngineEvent::Error(format!(
                    "failed to open queued track: {e}"
                )));
                return;
            }
        };
        let format = decoder.format();
        let track_scale = self.scale_for(&gain);
        let measure = self.should_measure(&gain);
        let resampler = self.resampler_for(format);
        self.next = Some(QueuedTrack {
            decoder,
            resampler,
            track_scale,
            measure,
            format,
            hint,
            time_seek,
            byte_seekable,
        });
    }

    /// The normalisation multiplier for a track: its tag if one applies, otherwise what
    /// a previous play of it measured, otherwise none at all. Fixed here, when the track
    /// is loaded or queued — which is why `SetReplayGain`/`SetLoudness` only take effect
    /// from the next track on.
    fn scale_for(&self, gain: &TrackGain) -> f32 {
        loudness::track_scale(
            gain.tags.as_ref(),
            gain.measured.as_ref(),
            &self.replaygain,
            &self.leveling,
        )
    }

    /// Whether this track has to be measured while it plays.
    fn should_measure(&self, gain: &TrackGain) -> bool {
        loudness::needs_measuring(
            gain.tags.as_ref(),
            gain.measured.as_ref(),
            &self.replaygain,
            &self.leveling,
        )
    }

    fn play(&mut self) {
        if self.decoder.is_none() {
            self.emit(EngineEvent::Error("no track loaded".to_string()));
            return;
        }
        if self.state != PlaybackState::Playing {
            self.fade_goal = FadeGoal::None;
            self.gain.set_target(self.volume);
            self.state = PlaybackState::Playing;
            self.emit(EngineEvent::StateChanged(PlaybackState::Playing));
        }
    }

    fn pause(&mut self) {
        if self.state == PlaybackState::Playing {
            self.gain.set_target(0.0);
            self.fade_goal = FadeGoal::Pause;
        }
    }

    pub(super) fn stop(&mut self) {
        self.decoder = None;
        self.resampler = None;
        self.next = None;
        self.fade_goal = FadeGoal::None;
        self.fade = None;
        self.gain = GainRamp::new();
        self.frames_written = 0;
        self.discard_frames = 0;
        self.duration_hint = None;
        self.time_seek = None;
        self.byte_seekable = false;
        self.source_format = None;
        // Stopping is not "the track ended": nothing is reported for a track the user
        // walked away from half way through.
        self.abandon_measurement();
        self.sink.close();
        if self.state != PlaybackState::Stopped {
            self.state = PlaybackState::Stopped;
            self.emit(EngineEvent::StateChanged(PlaybackState::Stopped));
        }
    }

    fn seek(&mut self, position: Duration) {
        if self.decoder.is_none() {
            self.emit(EngineEvent::Error("no track loaded".to_string()));
            return;
        }
        if self.state == PlaybackState::Playing {
            self.gain.set_target(0.0);
            self.fade_goal = FadeGoal::Seek(position);
        } else {
            self.perform_seek(position);
        }
    }

    /// Three cases, in order of preference: a byte-seekable source is seeked
    /// through symphonia; a source that offers [`TimeSeekSource`] (DASH, whose
    /// byte offsets mean nothing) is restarted at the segment holding
    /// `position` and then over-decoded frames are discarded; anything else
    /// reports an error and keeps playing where it was, which is the behaviour
    /// this engine has always had for an unseekable stream.
    pub(super) fn perform_seek(&mut self, position: Duration) {
        // A seek lands inside the track that is playing; the one fading out under it is
        // the one the user has just left behind, so it stops rather than fading on over a
        // position it has nothing to do with.
        self.fade = None;
        // A seeked play is not the whole track in order, so what the meter has is no
        // longer this track's integrated loudness. It will be measured the next time it
        // is played from the start.
        self.abandon_measurement();
        if self.decoder.is_some() {
            let result = if self.byte_seekable {
                self.seek_by_bytes(position)
            } else if let Some(handle) = self.time_seek.clone() {
                self.seek_by_time(&handle, position)
            } else {
                Err(AudioError::Seek(
                    "this stream supports neither byte nor time seeking".to_string(),
                ))
            };
            if let Err(e) = result {
                self.emit(EngineEvent::Error(format!("seek failed: {e}")));
            }
        }
        if self.state == PlaybackState::Playing {
            self.gain.set_target(self.volume);
        }
    }

    fn seek_by_bytes(&mut self, position: Duration) -> Result<(), AudioError> {
        let Some(decoder) = &mut self.decoder else {
            return Ok(());
        };
        decoder.seek(position)?;
        let format = decoder.format();
        self.resampler = self.resampler_for(format);
        // A seek is a position discontinuity: whatever the limiter's lookahead buffer
        // still held was audio from before the jump, and must not bleed into what plays
        // from `position` on — see `load`'s own reset for the fuller reasoning.
        self.limiter = None;
        self.discard_frames = 0;
        self.frames_written = self.output_frames_at(position);
        Ok(())
    }

    /// Restarts the stream at a segment boundary and decodes from there. The
    /// old decoder (and with it the old source and its fetch thread) is
    /// dropped, so nothing of the pre-seek stream is left to confuse the
    /// demuxer.
    fn seek_by_time(
        &mut self,
        handle: &Arc<dyn TimeSeekSource>,
        position: Duration,
    ) -> Result<(), AudioError> {
        let restart = handle.restart_at(position)?;
        let start = restart.start;
        let decoder = Decoder::new(restart.source)?;
        let format = decoder.format();
        self.decoder = Some(decoder);
        self.resampler = self.resampler_for(format);
        // Same reset as `seek_by_bytes`: this is still a position discontinuity, so the
        // limiter's lookahead buffer is dropped rather than carried into the restarted
        // stream.
        self.limiter = None;
        // Decoder-rate frames: the discard happens before resampling, so the speed does
        // not come into it (the resampler is what applies the speed, further down).
        let overshoot = position.saturating_sub(start);
        self.discard_frames = (overshoot.as_secs_f64() * format.sample_rate as f64).round() as u64;
        self.frames_written = self.output_frames_at(position);
        Ok(())
    }

    /// The output-frame count a **track** position corresponds to at the current speed —
    /// the inverse of the position arithmetic in `maybe_emit_position`, so a seek to 1:30
    /// goes on reporting 1:30 whatever speed the track is being played at.
    fn output_frames_at(&self, position: Duration) -> u64 {
        (position.as_secs_f64() / self.speed as f64 * self.output_rate as f64) as u64
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume.max(0.0);
        if self.state == PlaybackState::Playing && matches!(self.fade_goal, FadeGoal::None) {
            self.gain.set_target(self.volume);
        }
    }

    fn set_device(&mut self, name: Option<String>) {
        if name == self.device {
            return;
        }
        self.device = name.clone();
        self.sink.close();
        self.sink = (self.sink_factory)(name.as_deref());
        self.maybe_emit_output_changed();
        if self.output_rate == 0 {
            return;
        }
        // The new device may run a different set of rates than the old one did: choose again
        // for the track that is playing, or the reopen below fails on the old rate.
        self.refresh_supported_rates(self.output_channels);
        if let Some(format) = self.source_format {
            let rate = self.output_rate_for(format.sample_rate);
            if rate != self.output_rate {
                self.retarget_output_rate(rate, format);
            }
        }
        if let Err(e) = self.sink.open(self.output_rate, self.output_channels) {
            self.emit(EngineEvent::Error(format!("failed to open device: {e}")));
            return;
        }
        self.maybe_emit_output_changed();
    }
}
