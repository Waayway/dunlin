mod commands;

use super::command::{Command, TrackMeta};
use super::event::{EngineEvent, PlaybackState};
use super::gain::{FadeGoal, GainRamp};
use crate::decoder::{Decoder, TrackFormat};
use crate::resampler::Resampler;
use crate::sink::AudioSink;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

const POSITION_INTERVAL: Duration = Duration::from_millis(250);
const WRITE_RETRY_DELAY: Duration = Duration::from_millis(2);

/// A pre-opened `QueueNext` track, ready to continue from at the current
/// track's end-of-stream.
struct QueuedTrack {
    decoder: Decoder,
    resampler: Option<Resampler>,
    replaygain_scale: f32,
    format: TrackFormat,
    hint: TrackMeta,
}

struct Worker<F> {
    sink_factory: F,
    sink: Box<dyn AudioSink>,
    decoder: Option<Decoder>,
    resampler: Option<Resampler>,
    next: Option<QueuedTrack>,
    events: Sender<EngineEvent>,
    state: PlaybackState,
    volume: f32,
    gain: GainRamp,
    fade_goal: FadeGoal,
    replaygain_scale: f32,
    output_rate: u32,
    output_channels: u16,
    frames_written: u64,
    last_position_emit: Instant,
}

pub(super) fn run<F>(sink_factory: F, commands: Receiver<Command>, events: Sender<EngineEvent>)
where
    F: Fn(Option<&str>) -> Box<dyn AudioSink>,
{
    let initial_sink = sink_factory(None);
    let mut worker = Worker {
        sink_factory,
        sink: initial_sink,
        decoder: None,
        resampler: None,
        next: None,
        events,
        state: PlaybackState::Stopped,
        volume: 1.0,
        gain: GainRamp::new(),
        fade_goal: FadeGoal::None,
        replaygain_scale: 1.0,
        output_rate: 0,
        output_channels: 0,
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

    fn step(&mut self) {
        let Some(decoder) = &mut self.decoder else {
            return;
        };
        match decoder.next_packet() {
            Ok(Some(buffer)) => self.handle_decoded(buffer),
            Ok(None) => self.finish_track(),
            Err(e) => {
                self.emit(EngineEvent::Error(format!("decode error: {e}")));
                self.stop();
            }
        }
    }

    fn finish_track(&mut self) {
        if let Some(resampler) = &mut self.resampler {
            match resampler.flush() {
                Ok(tail) if !tail.samples.is_empty() => self.emit_and_write(tail),
                Err(e) => self.emit(EngineEvent::Error(format!("resample flush error: {e}"))),
                _ => {}
            }
        }
        let Some(next) = self.next.take() else {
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

    /// Switches to a `QueueNext`-ed track at the current track's boundary.
    /// Sample-exact (no inserted silence) when the format matches; a sink
    /// reopen (the smallest gap this crate can offer without a real
    /// double-buffered device path) otherwise.
    fn continue_gaplessly(&mut self, next: QueuedTrack) {
        if next.format.sample_rate != self.output_rate
            || next.format.channels != self.output_channels
        {
            self.sink.close();
            if let Err(e) = self
                .sink
                .open(next.format.sample_rate, next.format.channels)
            {
                self.emit(EngineEvent::Error(format!(
                    "failed to open sink for queued track: {e}"
                )));
                self.decoder = None;
                self.state = PlaybackState::Stopped;
                self.emit(EngineEvent::StateChanged(PlaybackState::Stopped));
                return;
            }
            self.output_rate = next.format.sample_rate;
            self.output_channels = next.format.channels;
            self.emit(EngineEvent::FormatChanged {
                sample_rate: next.format.sample_rate,
                bit_depth: next.format.bits_per_sample,
                channels: next.format.channels,
            });
        }
        self.decoder = Some(next.decoder);
        self.resampler = next.resampler;
        self.replaygain_scale = next.replaygain_scale;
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
        self.gain.apply(
            &mut buffer.samples,
            buffer.channels,
            buffer.sample_rate,
            self.replaygain_scale,
        );
        self.write_to_sink(&buffer.samples, buffer.channels);
        self.settle_fade();
        self.maybe_emit_position();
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
        let played = Duration::from_secs_f64(self.frames_written as f64 / self.output_rate as f64);
        let position = played
            .checked_sub(self.sink.latency())
            .unwrap_or(Duration::ZERO);
        self.emit(EngineEvent::Position(position));
    }
}
