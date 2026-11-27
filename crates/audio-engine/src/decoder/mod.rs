mod buffer;

pub use buffer::{AudioBuffer, TrackFormat};

use crate::error::AudioError;
use crate::source::AudioSource;
use std::time::Duration;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Time;
use symphonia::default::{get_codecs, get_probe};

/// Opens a seekable [`AudioSource`], probes its container, and decodes
/// packets into interleaved `f32`. Handles FLAC, MP3, AAC-in-MP4, OGG and
/// WAV (whatever the `symphonia` feature set in `Cargo.toml` enables).
pub struct Decoder {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    format: TrackFormat,
}

impl Decoder {
    pub fn new(source: Box<dyn AudioSource>) -> Result<Self, AudioError> {
        let media_source: Box<dyn MediaSource> = Box::new(source);
        let mss = MediaSourceStream::new(media_source, MediaSourceStreamOptions::default());

        let reader = get_probe()
            .probe(
                &Hint::new(),
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|e| AudioError::Decode(e.to_string()))?;

        let track = reader
            .tracks()
            .iter()
            .find(|t| t.codec_params.as_ref().is_some_and(|p| p.is_audio()))
            .cloned()
            .ok_or_else(|| AudioError::Decode("no audio track found".to_string()))?;

        let audio_params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| AudioError::Decode("track has no audio codec parameters".to_string()))?
            .clone();

        let decoder = get_codecs()
            .make_audio_decoder(&audio_params, &AudioDecoderOptions::default())
            .map_err(|e| AudioError::Decode(e.to_string()))?;

        let sample_rate = audio_params
            .sample_rate
            .ok_or_else(|| AudioError::Decode("unknown sample rate".to_string()))?;
        let channels = audio_params.channels.map(|c| c.count() as u16).unwrap_or(2);
        let duration = track
            .num_frames
            .map(|frames| Duration::from_secs_f64(frames as f64 / sample_rate as f64));

        Ok(Self {
            reader,
            decoder,
            track_id: track.id,
            format: TrackFormat {
                sample_rate,
                channels,
                bits_per_sample: audio_params.bits_per_sample,
                duration,
            },
        })
    }

    pub fn format(&self) -> TrackFormat {
        self.format
    }

    /// Decodes the next packet belonging to this decoder's track. Returns
    /// `Ok(None)` at end of stream. A single malformed packet is skipped
    /// (symphonia's own `DecodeError`); any other error is fatal and
    /// returned, never a panic.
    pub fn next_packet(&mut self) -> Result<Option<AudioBuffer>, AudioError> {
        loop {
            let packet = match self.reader.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(audio_buf) => {
                    let spec = audio_buf.spec();
                    let sample_rate = spec.rate();
                    let channels = spec.channels().count() as u16;
                    let mut samples = Vec::new();
                    audio_buf.copy_to_vec_interleaved::<f32>(&mut samples);
                    return Ok(Some(AudioBuffer {
                        samples,
                        channels,
                        sample_rate,
                    }));
                }
                Err(SymphoniaError::DecodeError(_)) => continue,
                Err(e) => return Err(AudioError::Decode(e.to_string())),
            }
        }
    }

    /// Seeks to `position`. Fails (rather than hangs) on a non-seekable
    /// source, since symphonia's own seek surfaces the source's `Seek`
    /// error.
    pub fn seek(&mut self, position: Duration) -> Result<(), AudioError> {
        let time = Time::try_new(position.as_secs() as i64, position.subsec_nanos())
            .ok_or_else(|| AudioError::Seek("invalid seek position".to_string()))?;
        self.reader
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|e| AudioError::Seek(e.to_string()))?;
        self.decoder.reset();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
