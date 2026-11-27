use super::{QueuedTrack, Worker};
use crate::decoder::Decoder;
use crate::engine::command::{Command, TrackMeta};
use crate::engine::event::{EngineEvent, PlaybackState};
use crate::engine::gain::{FadeGoal, GainRamp};
use crate::replaygain::{self, ReplayGainInfo, ReplayGainSettings};
use crate::resampler::Resampler;
use crate::sink::AudioSink;
use crate::source::AudioSource;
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
        }
    }

    fn load(
        &mut self,
        source: Box<dyn AudioSource>,
        hint: TrackMeta,
        gain: Option<ReplayGainInfo>,
    ) {
        let _ = hint;
        self.decoder = None;
        self.resampler = None;
        self.next = None;
        self.fade_goal = FadeGoal::None;
        self.gain = GainRamp::new();
        self.frames_written = 0;

        let decoder = match Decoder::new(source) {
            Ok(decoder) => decoder,
            Err(e) => {
                self.emit(EngineEvent::Error(format!("failed to open track: {e}")));
                return;
            }
        };
        let format = decoder.format();
        self.replaygain_scale = gain
            .map(|g| replaygain::linear_scale(&g, &ReplayGainSettings::default()))
            .unwrap_or(1.0);

        self.sink.close();
        if let Err(e) = self.sink.open(format.sample_rate, format.channels) {
            self.emit(EngineEvent::Error(format!("failed to open sink: {e}")));
            return;
        }
        self.output_rate = format.sample_rate;
        self.output_channels = format.channels;
        // Rates match today (sinks are reopened per track at its native
        // rate); the resampler is a real conversion path once a future
        // device constraint forces a fixed output rate (see research notes).
        self.resampler =
            Resampler::new(format.sample_rate, format.sample_rate, format.channels).ok();
        self.state = PlaybackState::Stopped;
        self.emit(EngineEvent::FormatChanged {
            sample_rate: format.sample_rate,
            bit_depth: format.bits_per_sample,
            channels: format.channels,
        });
        self.decoder = Some(decoder);
    }

    /// Pre-opens the next track now (so a bad URL/corrupt file surfaces as
    /// an `Error` immediately, not as a surprise at the track boundary)
    /// without disturbing what is currently playing.
    fn queue_next(
        &mut self,
        source: Box<dyn AudioSource>,
        hint: TrackMeta,
        gain: Option<ReplayGainInfo>,
    ) {
        if self.decoder.is_none() {
            self.emit(EngineEvent::Error(
                "cannot queue without a track already loaded".to_string(),
            ));
            return;
        }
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
        let replaygain_scale = gain
            .map(|g| replaygain::linear_scale(&g, &ReplayGainSettings::default()))
            .unwrap_or(1.0);
        let resampler =
            Resampler::new(format.sample_rate, format.sample_rate, format.channels).ok();
        self.next = Some(QueuedTrack {
            decoder,
            resampler,
            replaygain_scale,
            format,
            hint,
        });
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
        self.gain = GainRamp::new();
        self.frames_written = 0;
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

    pub(super) fn perform_seek(&mut self, position: Duration) {
        if let Some(decoder) = &mut self.decoder {
            match decoder.seek(position) {
                Ok(()) => {
                    self.resampler =
                        Resampler::new(self.output_rate, self.output_rate, self.output_channels)
                            .ok();
                    self.frames_written = (position.as_secs_f64() * self.output_rate as f64) as u64;
                }
                Err(e) => self.emit(EngineEvent::Error(format!("seek failed: {e}"))),
            }
        }
        if self.state == PlaybackState::Playing {
            self.gain.set_target(self.volume);
        }
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume.max(0.0);
        if self.state == PlaybackState::Playing && matches!(self.fade_goal, FadeGoal::None) {
            self.gain.set_target(self.volume);
        }
    }

    fn set_device(&mut self, name: Option<String>) {
        self.sink.close();
        self.sink = (self.sink_factory)(name.as_deref());
        if self.output_rate != 0
            && let Err(e) = self.sink.open(self.output_rate, self.output_channels)
        {
            self.emit(EngineEvent::Error(format!("failed to open device: {e}")));
        }
    }
}
