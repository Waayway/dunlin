mod commands;

use super::command::{Command, TrackMeta};
use super::crossfade::{Crossfade, Tail};
use super::event::{EngineEvent, PlaybackState};
use super::gain::{FadeGoal, GainRamp};
use super::output_rate::OutputRatePolicy;
use crate::decoder::{Decoder, TrackFormat};
use crate::equalizer::{EqCurve, Equalizer, Limiter};
use crate::loudness::{LevelingSettings, LoudnessMeter};
use crate::rates::RateSet;
use crate::resampler::Resampler;
use crate::sink::AudioSink;
use crate::source::TimeSeekSource;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

const POSITION_INTERVAL: Duration = Duration::from_millis(250);
const WRITE_RETRY_DELAY: Duration = Duration::from_millis(2);

/// A pre-opened `QueueNext` track, ready to continue from at the current
/// track's end-of-stream.
struct QueuedTrack {
    decoder: Decoder,
    resampler: Option<Resampler>,
    track_scale: f32,
    /// Whether this track still has to be measured while it plays — decided when it was
    /// queued, from the same (tags, cached measurement) pair the scale came from.
    measure: bool,
    format: TrackFormat,
    hint: TrackMeta,
    time_seek: Option<Arc<dyn TimeSeekSource>>,
    byte_seekable: bool,
}

struct Worker<F> {
    sink_factory: F,
    sink: Box<dyn AudioSink>,
    /// The device the sink was built for (`None` = the system default). `SetDevice` with
    /// this same name is a no-op: the app re-sends every setting on each settings change
    /// (an equalizer point dragged at 60 Hz is 60 of them a second), and tearing down and
    /// reopening the output for each one is audible as the stream stuttering or dropping.
    device: Option<String>,
    /// The name `maybe_emit_output_changed` last reported (or `None`, at startup), so a
    /// sink that keeps resolving to the same device across opens — overwhelmingly the
    /// common case — emits `EngineEvent::OutputChanged` once rather than on every
    /// `Load`.
    last_output_name: Option<String>,
    decoder: Option<Decoder>,
    resampler: Option<Resampler>,
    next: Option<QueuedTrack>,
    events: Sender<EngineEvent>,
    state: PlaybackState,
    volume: f32,
    gain: GainRamp,
    fade_goal: FadeGoal,
    /// How long the next track should overlap this one, from `Command::SetCrossfade`.
    /// Zero (the default) is the gapless boundary this engine has always had.
    crossfade: Duration,
    /// The overlap in progress, if any — the *previous* track fading out under the one
    /// that is now playing. See [`Crossfade`].
    fade: Option<Crossfade>,
    /// Playback speed, from `Command::SetSpeed`: the factor the resamplers consume their
    /// input at. 1.0 (the default) is the bypass this engine has always had.
    speed: f32,
    /// The one normalisation multiplier for the track being decoded: its ReplayGain tag
    /// if it had a usable one, otherwise what a previous play measured, otherwise 1.0.
    /// See [`crate::loudness::track_scale`].
    track_scale: f32,
    /// The live ReplayGain tuning, changed by `Command::SetReplayGain`.
    replaygain: crate::replaygain::ReplayGainSettings,
    /// The live loudness-leveling tuning, changed by `Command::SetLoudness`.
    leveling: LevelingSettings,
    /// The live equalizer curve, changed by `Command::SetEqualizer`. Flat by default,
    /// which is a bypass rather than a stage applying 0 dB bands.
    eq_curve: EqCurve,
    /// The pre-amp applied before the curve's bands, changed alongside `eq_curve` by
    /// the same command. 0 dB by default.
    eq_preamp_db: f32,
    /// Whether the automatic headroom is on, changed alongside `eq_curve` by the same
    /// command. Off by default: pushing a band up then keeps that band's own gain
    /// instead of turning the whole signal down to make room for it. The peak limiter
    /// below applies either way, so this only decides whether headroom is pre-emptive
    /// or purely reactive, not whether clipping is possible.
    eq_auto_headroom: bool,
    /// The filters that curve was turned into, built on the first buffer that reaches the
    /// sink (which is where the output rate and channel count are known) and rebuilt when
    /// the curve or the format changes. `None` while the curve is flat and the pre-amp
    /// is 0 dB.
    equalizer: Option<Equalizer>,
    /// The peak limiter that follows the equalizer's filters, built and rebuilt the same
    /// way and for the same reason `equalizer` is, but tracked separately: a seek or a
    /// fresh `Load` resets this one (it holds real, buffered audio) without disturbing
    /// `equalizer`'s filter state (a few samples of history, harmless to carry over) —
    /// see `commands::Worker::load`/`seek_by_bytes`/`seek_by_time` and this crate's
    /// `equalizer` module docs.
    limiter: Option<Limiter>,
    /// Whether the track being decoded is being measured as it plays.
    measure: bool,
    /// That track's meter, built on the first buffer that reaches the sink (which is
    /// where the rate and channel count the samples arrive at are known).
    meter: Option<LoudnessMeter>,
    policy: OutputRatePolicy,
    /// The rates the current output device runs at, when the sink can tell (see
    /// [`AudioSink::supported_rates`]). Refreshed when a track loads and when the device
    /// changes, and only then: everything that needs "the rate for this format" asks
    /// [`Worker::output_rate_for`], which must give the same answer for as long as one track
    /// plays, whatever a gapless boundary or a speed change recomputes in between.
    supported: Option<RateSet>,
    output_rate: u32,
    output_channels: u16,
    /// The format of the track being decoded, which is what the UI's quality
    /// badge wants — not the same thing as the sink's rate under
    /// `OutputRatePolicy::Fixed`.
    source_format: Option<TrackFormat>,
    /// The current track's length as the caller's `TrackMeta` gave it, used to find the
    /// crossfade's starting point when the container itself does not say how long the
    /// track is (a DASH stream whose init segment carries no frame count).
    duration_hint: Option<Duration>,
    /// Time seeking for the current track, when its source offers it (DASH).
    time_seek: Option<Arc<dyn TimeSeekSource>>,
    /// Whether the current track's source can be seeked by byte offset.
    byte_seekable: bool,
    /// Decoded frames still to be thrown away after a time seek restarted the
    /// stream at a segment boundary ahead of the requested time.
    discard_frames: u64,
    frames_written: u64,
    last_position_emit: Instant,
}

pub(super) fn run<F>(
    sink_factory: F,
    commands: Receiver<Command>,
    events: Sender<EngineEvent>,
    policy: OutputRatePolicy,
) where
    F: Fn(Option<&str>) -> Box<dyn AudioSink>,
{
    let initial_sink = sink_factory(None);
    let mut worker = Worker {
        sink_factory,
        sink: initial_sink,
        device: None,
        last_output_name: None,
        decoder: None,
        resampler: None,
        next: None,
        events,
        state: PlaybackState::Stopped,
        volume: 1.0,
        gain: GainRamp::new(),
        fade_goal: FadeGoal::None,
        crossfade: Duration::ZERO,
        fade: None,
        speed: crate::speed::NORMAL_SPEED,
        track_scale: 1.0,
        replaygain: crate::replaygain::ReplayGainSettings::default(),
        leveling: LevelingSettings::default(),
        eq_curve: EqCurve::flat(),
        eq_preamp_db: 0.0,
        eq_auto_headroom: false,
        equalizer: None,
        limiter: None,
        measure: false,
        meter: None,
        policy,
        supported: None,
        output_rate: 0,
        output_channels: 0,
        source_format: None,
        duration_hint: None,
        time_seek: None,
        byte_seekable: false,
        discard_frames: 0,
        frames_written: 0,
        last_position_emit: Instant::now(),
    };

    loop {
        if worker.state == PlaybackState::Playing {
            match drain_commands(&commands, &mut worker) {
                ControlFlow::Continue => {}
                ControlFlow::Shutdown => return,
            }
            if worker.state == PlaybackState::Playing {
                worker.step();
            }
        } else {
            match commands.recv() {
                Ok(command) => worker.handle_command(command),
                Err(_) => return, // Engine dropped: channel disconnected.
            }
        }
    }
}

enum ControlFlow {
    Continue,
    Shutdown,
}

/// Whether two tracks look the same to the quality badge.
fn same_format(current: Option<&TrackFormat>, next: &TrackFormat) -> bool {
    current.is_some_and(|f| {
        f.sample_rate == next.sample_rate
            && f.channels == next.channels
            && f.bits_per_sample == next.bits_per_sample
    })
}

fn drain_commands<F>(commands: &Receiver<Command>, worker: &mut Worker<F>) -> ControlFlow
where
    F: Fn(Option<&str>) -> Box<dyn AudioSink>,
{
    loop {
        match commands.try_recv() {
            Ok(command) => worker.handle_command(command),
            Err(TryRecvError::Empty) => return ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => return ControlFlow::Shutdown,
        }
    }
}

impl<F> Worker<F>
where
    F: Fn(Option<&str>) -> Box<dyn AudioSink>,
{
    fn emit(&self, event: EngineEvent) {
        let _ = self.events.send(event);
    }

    /// Emits `EngineEvent::OutputChanged` when the sink's own resolved name
    /// (`AudioSink::output_name`) differs from what was last reported — see that
    /// event's own doc comment for why this is keyed off the sink's answer rather than
    /// the raw device name a `SetDevice` command carried.
    pub(super) fn maybe_emit_output_changed(&mut self) {
        let name = self.sink.output_name();
        if name != self.last_output_name {
            self.last_output_name = name.clone();
            self.emit(EngineEvent::OutputChanged { name });
        }
    }

    fn step(&mut self) {
        self.maybe_start_crossfade();
        let Some(decoder) = &mut self.decoder else {
            return;
        };
        match decoder.next_packet() {
            Ok(Some(buffer)) => {
                if let Some(buffer) = self.after_discard(buffer) {
                    self.handle_decoded(buffer)
                }
            }
            Ok(None) => self.finish_track(),
            Err(e) => {
                self.emit(EngineEvent::Error(format!("decode error: {e}")));
                self.stop();
            }
        }
    }

    /// Drops the frames a time seek overshot by: the stream restarts at a
    /// segment boundary, which is at or before the time asked for, so the
    /// difference is thrown away here instead of being played back.
    fn after_discard(
        &mut self,
        mut buffer: crate::decoder::AudioBuffer,
    ) -> Option<crate::decoder::AudioBuffer> {
        if self.discard_frames == 0 {
            return Some(buffer);
        }
        let frames = buffer.frames() as u64;
        if frames <= self.discard_frames {
            self.discard_frames -= frames;
            return None;
        }
        let drop_samples = self.discard_frames as usize * buffer.channels.max(1) as usize;
        buffer
            .samples
            .drain(..drop_samples.min(buffer.samples.len()));
        self.discard_frames = 0;
        Some(buffer)
    }

    /// Starts the overlap with the pre-opened `QueueNext` track when the current track is
    /// within `crossfade` of its end — see [`Crossfade`] for why the incoming track takes
    /// over as "the track playing" right here rather than at the boundary.
    ///
    /// Three things make it keep today's gapless behaviour instead: no crossfade
    /// configured, nothing queued to fade into, or a queued track whose rate/channels
    /// would need the sink reopened (which no overlap can survive, since both tracks have
    /// to go through one open device).
    fn maybe_start_crossfade(&mut self) {
        if self.crossfade.is_zero() || self.fade.is_some() || self.decoder.is_none() {
            return;
        }
        let Some(overlap) = self.crossfade_frames() else {
            return;
        };
        let Some(remaining) = self.remaining_frames() else {
            return;
        };
        if remaining == 0 || remaining > overlap {
            return;
        }
        let sink_fits = self.next.as_ref().is_some_and(|next| {
            self.output_rate_for(next.format.sample_rate) == self.output_rate
                && next.format.channels == self.output_channels
        });
        if !sink_fits {
            return;
        }
        let (Some(next), Some(decoder)) = (self.next.take(), self.decoder.take()) else {
            return;
        };
        let tail = Tail::new(decoder, self.resampler.take(), self.track_scale);
        self.fade = Some(Crossfade::new(overlap.min(remaining), tail));
        // The same pair of events a gapless boundary emits, in the same order: as far as
        // everything above the engine is concerned the next track starts here, which is
        // exactly what a crossfade means. The outgoing track is therefore measured up to
        // here rather than through its own tail: the seconds it spends fading out under
        // the incoming track are a small part of a gated measurement, and not worth a
        // second meter inside `Tail`.
        self.emit_measurement();
        self.emit(EngineEvent::TrackEnded);
        self.start_track(next);
    }

    /// The configured overlap in output frames, or `None` before the sink's rate is known.
    ///
    /// Deliberately **not** scaled by the playback speed: an 8-second crossfade is 8
    /// seconds of what the listener hears, at any speed. At 2x that is 16 seconds of each
    /// track's own material, which is the right trade — the alternative (holding the
    /// overlap at a fixed amount of *track* time) would make a crossfade at 2x last 4
    /// audible seconds and stop sounding like the setting that was chosen.
    fn crossfade_frames(&self) -> Option<u64> {
        if self.output_rate == 0 {
            return None;
        }
        let seconds = self.crossfade.min(crate::engine::crossfade::MAX_CROSSFADE);
        Some((seconds.as_secs_f64() * self.output_rate as f64) as u64)
    }

    /// How much of the current track is still to be written, in output frames, from the
    /// container's own length (or the caller's hint when the container has none). `None`
    /// when neither knows, which is what makes an endless stream simply never crossfade.
    ///
    /// Output frames, so the playback speed divides: a 3-minute track at 2x is 90 seconds
    /// of output, and the overlap above (which is in output frames too) therefore starts
    /// at the same audible distance from the end whatever the speed.
    fn remaining_frames(&self) -> Option<u64> {
        let duration = self
            .source_format
            .and_then(|format| format.duration)
            .or(self.duration_hint)?;
        let total = (duration.as_secs_f64() / self.speed as f64 * self.output_rate as f64) as u64;
        Some(total.saturating_sub(self.frames_written))
    }

    fn finish_track(&mut self) {
        if let Some(resampler) = &mut self.resampler {
            match resampler.flush() {
                Ok(tail) if !tail.samples.is_empty() => self.emit_and_write(tail),
                Err(e) => self.emit(EngineEvent::Error(format!("resample flush error: {e}"))),
                _ => {}
            }
        }
        // After the resampler flush above, so the meter has seen every sample the sink
        // did, and before `TrackEnded`, so a caller keying a cache by "the track that is
        // playing" is still looking at the track this measurement belongs to.
        self.emit_measurement();
        // A track that ends while it is still fading in was shorter than the overlap it
        // was given (a 5-second interlude under a 12-second crossfade, say). The outgoing
        // track's remaining audio is dropped rather than left mixing under a third track.
        self.fade = None;
        let Some(next) = self.next.take() else {
            // Nothing will push another buffer through the limiter again, so whatever
            // it is still holding back for its lookahead window has to come out now or
            // be lost — the last couple of milliseconds of the track. Not done on the
            // gapless path below: the limiter is a stage on the *output*, like the
            // equalizer it follows, and keeps running across that boundary instead.
            self.flush_limiter();
            self.decoder = None;
            self.sink.close();
            self.state = PlaybackState::Stopped;
            self.emit(EngineEvent::StateChanged(PlaybackState::Stopped));
            // Emitted last: a WavSink's file is only complete once close()
            // above has run, and callers reasonably treat TrackEnded as the
            // signal that the sink has seen everything there is to see.
            self.emit(EngineEvent::TrackEnded);
            return;
        };
        self.emit(EngineEvent::TrackEnded);
        self.continue_gaplessly(next);
    }

    /// Releases whatever the limiter is still holding back for its lookahead window —
    /// see `finish_track`'s only caller for why this matters and the gapless path's
    /// absence of it.
    fn flush_limiter(&mut self) {
        let Some(limiter) = self.limiter.as_mut() else {
            return;
        };
        let mut tail = limiter.flush();
        if tail.is_empty() {
            return;
        }
        self.gain
            .apply(&mut tail, self.output_channels, self.output_rate, 1.0);
        self.write_to_sink(&tail, self.output_channels);
        self.maybe_emit_position();
    }

    /// Switches to a `QueueNext`-ed track at the current track's boundary.
    /// Sample-exact (no inserted silence) when the format matches; a sink
    /// reopen (the smallest gap this crate can offer without a real
    /// double-buffered device path) otherwise.
    fn continue_gaplessly(&mut self, next: QueuedTrack) {
        let target_rate = self.output_rate_for(next.format.sample_rate);
        if target_rate != self.output_rate || next.format.channels != self.output_channels {
            self.sink.close();
            if let Err(e) = self.sink.open(target_rate, next.format.channels) {
                self.emit(EngineEvent::Error(format!(
                    "failed to open sink for queued track: {e}"
                )));
                self.decoder = None;
                self.state = PlaybackState::Stopped;
                self.emit(EngineEvent::StateChanged(PlaybackState::Stopped));
                return;
            }
            self.maybe_emit_output_changed();
            self.output_rate = target_rate;
            self.output_channels = next.format.channels;
        }
        self.start_track(next);
    }

    /// Makes a pre-opened `QueueNext` track the one being decoded, and announces it. The
    /// sink is left exactly as it is: both callers have already made sure it fits (the
    /// gapless path by reopening it, the crossfade path by declining to start an overlap
    /// that would need a reopen).
    fn start_track(&mut self, next: QueuedTrack) {
        // Reported per *track*, not per sink open: under
        // `OutputRatePolicy::Fixed` a 44.1 -> 96 kHz boundary never reopens
        // the sink, but the quality badge still has to change.
        if !same_format(self.source_format.as_ref(), &next.format) {
            self.emit(EngineEvent::FormatChanged {
                sample_rate: next.format.sample_rate,
                bit_depth: next.format.bits_per_sample,
                channels: next.format.channels,
            });
        }
        self.source_format = Some(next.format);
        self.decoder = Some(next.decoder);
        self.resampler = next.resampler;
        self.time_seek = next.time_seek;
        self.byte_seekable = next.byte_seekable;
        self.discard_frames = 0;
        // The position counter belongs to the track that is playing, so it
        // restarts here; otherwise the new track would report the previous
        // one's elapsed time (and, across a rate change, scaled by the wrong
        // rate).
        self.frames_written = 0;
        self.track_scale = next.track_scale;
        // The meter belongs to the track, not to the sink: a fresh one per track, built
        // when its first buffer arrives.
        self.measure = next.measure;
        self.meter = None;
        self.duration_hint = next.hint.duration_hint;
        self.emit(EngineEvent::TrackStarted { hint: next.hint });
        // `state` stays `Playing`: no stop/restart, no silence inserted.
    }

    fn handle_decoded(&mut self, buffer: crate::decoder::AudioBuffer) {
        let resampled = match &mut self.resampler {
            Some(resampler) => match resampler.process(&buffer) {
                Ok(out) => out,
                Err(e) => {
                    self.emit(EngineEvent::Error(format!("resample error: {e}")));
                    return;
                }
            },
            None => buffer,
        };
        self.emit_and_write(resampled);
    }

    fn emit_and_write(&mut self, mut buffer: crate::decoder::AudioBuffer) {
        if buffer.samples.is_empty() {
            return;
        }
        // The gain staging, in this order and no other:
        //
        //   decoded (and resampled) -> ReplayGain/leveling -> equalizer -> volume -> sink
        //
        // Normalisation first, so the equalizer is fed a signal that has already been
        // evened out and a boosted band means the same thing on a quiet track and a loud
        // one. The volume ramp last, because it is the stage the listener is holding: the
        // equalizer must not change what the slider reads, and the slider must not change
        // what the equalizer's headroom protects.
        //
        // Measured before any of it — the point is to measure the track as mastered — and
        // before the mix below, which would otherwise fold the outgoing track of an
        // overlap into the incoming one's measurement.
        self.measure_buffer(&buffer);
        // During an overlap the mix applies *both* tracks' normalisation scales itself,
        // so the master ramp below must not apply this track's a second time.
        let scale = self.track_scale;
        let mut extra_scale = scale;
        if let Some(fade) = self.fade.as_mut() {
            let finished = fade.mix(&mut buffer.samples, buffer.channels, scale);
            let tail_error = fade.take_error();
            if finished {
                self.fade = None;
            }
            if let Some(message) = tail_error {
                self.emit(EngineEvent::Error(message));
            }
            extra_scale = 1.0;
        }
        if !self.eq_curve.is_flat() || self.eq_preamp_db != 0.0 {
            // The ramp below folds `extra_scale` in for free, but only *after* the
            // equalizer would have run — so with a curve to apply, normalisation is
            // applied here instead and the ramp is left with the volume alone. With a
            // flat curve and no pre-amp none of this happens and the samples take
            // exactly the path they took before the equalizer existed, bit for bit.
            if extra_scale != 1.0 {
                for sample in buffer.samples.iter_mut() {
                    *sample *= extra_scale;
                }
                extra_scale = 1.0;
            }
            self.equalize(&mut buffer);
        }
        self.gain.apply(
            &mut buffer.samples,
            buffer.channels,
            buffer.sample_rate,
            extra_scale,
        );
        self.write_to_sink(&buffer.samples, buffer.channels);
        self.settle_fade();
        self.maybe_emit_position();
    }

    /// Runs the equalizer's filters, then its limiter, over one buffer — building each on
    /// the first buffer that needs it and rebuilding it when the rate or the channel
    /// count changes (both are derived from the format, and there is one filter chain —
    /// and one limiter — per channel count rather than per channel). The two are tracked
    /// independently rather than as one "fits" check: a seek or fresh `Load` resets
    /// `self.limiter` on its own (see this struct's field docs) without touching
    /// `self.equalizer`, and rebuilding only the one that is actually missing is what
    /// lets the limiter come back on the next buffer without losing the filters'
    /// continuity across that same reset.
    ///
    /// `buffer.samples` may come out shorter than it went in (the limiter buffers up to
    /// its lookahead window before releasing anything) or, right after this stage is
    /// built, empty — both are handled downstream: an empty slice is a no-op for the
    /// volume ramp and the sink write that follow.
    ///
    /// Only called with a curve that is not flat or a pre-amp that is not 0 dB; a flat,
    /// preamp-less curve never gets this far, which is what keeps the bypass free.
    fn equalize(&mut self, buffer: &mut crate::decoder::AudioBuffer) {
        let equalizer_fits = self
            .equalizer
            .as_ref()
            .is_some_and(|stage| stage.fits(buffer.sample_rate, buffer.channels));
        if !equalizer_fits {
            self.equalizer = Some(Equalizer::new(
                &self.eq_curve,
                buffer.sample_rate,
                buffer.channels,
                self.eq_preamp_db,
                self.eq_auto_headroom,
            ));
        }
        let limiter_fits = self
            .limiter
            .as_ref()
            .is_some_and(|limiter| limiter.fits(buffer.sample_rate, buffer.channels));
        if !limiter_fits {
            self.limiter = Some(Limiter::new(buffer.sample_rate, buffer.channels));
        }
        if let Some(stage) = self.equalizer.as_mut() {
            stage.process(&mut buffer.samples);
        }
        if let Some(limiter) = self.limiter.as_mut() {
            buffer.samples = limiter.process(&buffer.samples);
        }
    }

    /// Feeds the meter, building it on the first buffer of a track — and rebuilding it if
    /// the format changes mid-track, which would otherwise weight the rest of the track
    /// with filter coefficients derived for the wrong sample rate.
    fn measure_buffer(&mut self, buffer: &crate::decoder::AudioBuffer) {
        if !self.measure {
            return;
        }
        let fits = self
            .meter
            .as_ref()
            .is_some_and(|meter| meter.fits(buffer.sample_rate, buffer.channels));
        if !fits {
            self.meter = Some(LoudnessMeter::new(buffer.sample_rate, buffer.channels));
        }
        if let Some(meter) = self.meter.as_mut() {
            meter.push(&buffer.samples);
        }
    }

    /// Reports what the track that just ended measured, if it was being measured at all
    /// and there was enough of it to gate. Takes the meter either way, so a measurement
    /// is never reported twice or carried into the next track.
    pub(super) fn emit_measurement(&mut self) {
        if let Some(measurement) = self.meter.take().and_then(|meter| meter.measurement()) {
            self.emit(EngineEvent::LoudnessMeasured(measurement));
        }
    }

    /// Gives up on measuring the current track, without reporting anything: what played
    /// is no longer the whole track in order, so its integrated loudness would be wrong.
    pub(super) fn abandon_measurement(&mut self) {
        self.meter = None;
        self.measure = false;
    }

    fn write_to_sink(&mut self, samples: &[f32], channels: u16) {
        let channels = channels.max(1) as usize;
        let mut offset = 0;
        while offset < samples.len() {
            match self.sink.write(&samples[offset..]) {
                Ok(0) => std::thread::sleep(WRITE_RETRY_DELAY),
                Ok(n) => {
                    offset += n;
                    self.frames_written += (n / channels) as u64;
                }
                Err(e) => {
                    self.emit(EngineEvent::Error(format!("sink error: {e}")));
                    return;
                }
            }
        }
    }

    fn settle_fade(&mut self) {
        if !self.gain.is_settled() {
            return;
        }
        match std::mem::replace(&mut self.fade_goal, FadeGoal::None) {
            FadeGoal::None => {}
            FadeGoal::Pause => {
                self.state = PlaybackState::Paused;
                self.emit(EngineEvent::StateChanged(PlaybackState::Paused));
            }
            FadeGoal::Seek(position) => self.perform_seek(position),
        }
    }

    fn maybe_emit_position(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_position_emit) < POSITION_INTERVAL {
            return;
        }
        self.last_position_emit = now;
        if self.output_rate == 0 {
            return;
        }
        // **Track** time, not wall-clock: the frames written are output frames, and at
        // speed `s` each of them carries `s` frames of the track. So a position of 1:30 is
        // 1:30 into the track however fast it is being played, which is what the seek bar,
        // the track's own length and every listen threshold above the engine assume. The
        // sink's latency is wall-clock, so it is scaled the same way before subtracting.
        let played = Duration::from_secs_f64(
            self.frames_written as f64 * self.speed as f64 / self.output_rate as f64,
        );
        let latency = self.sink.latency().mul_f64(self.speed as f64);
        let position = played.checked_sub(latency).unwrap_or(Duration::ZERO);
        self.emit(EngineEvent::Position(position));
    }
}
