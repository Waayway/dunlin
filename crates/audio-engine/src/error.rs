use thiserror::Error;

/// Errors from sources, demuxing/decoding and resampling.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("http source error: {0}")]
    Http(String),
    #[error("unsupported or corrupt stream: {0}")]
    Decode(String),
    #[error("seek failed: {0}")]
    Seek(String),
    #[error("resample error: {0}")]
    Resample(String),
}

/// Errors from an [`crate::sink::AudioSink`].
#[derive(Debug, Error)]
pub enum SinkError {
    #[error("no audio output device available")]
    NoDevice,
    #[error("device error: {0}")]
    Device(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
