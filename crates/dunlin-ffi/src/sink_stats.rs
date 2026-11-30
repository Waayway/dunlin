/// What the foreign audio output has done so far, for a diagnostics screen.
///
/// This exists because the owner's phone is the only place the real sink ever runs: this
/// host has no audio device and no Android. Four counters and one message are the whole
/// channel through which "is audio working, and if not, why" can leave a phone, so they
/// are part of the exported surface rather than a log line.
///
/// Counters, never samples: nothing here carries audio, a URL, a token or a track title.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SinkStats {
    /// How many times the output was opened. More than one per track means the queue
    /// changed format; zero means nothing has ever tried to play.
    pub opens: u64,
    /// Interleaved samples the foreign side has accepted. Divide by (rate × channels) for
    /// seconds of audio handed over.
    pub samples_accepted: u64,
    /// Writes the foreign side only partly accepted. Back-pressure, not a fault — a
    /// healthy sink does this whenever its buffer is full. A number that climbs in step
    /// with `samples_accepted` means the buffer is too small for the write size.
    pub short_writes: u64,
    /// Failed `open`/`write` calls, including exceptions thrown by the foreign
    /// implementation.
    pub errors: u64,
    /// The most recent failure's message, or `None` if there has not been one. The
    /// message is the error's own text — on Android that is usually the Java exception's
    /// class and message, which is exactly what is needed to tell a format refusal from a
    /// missing permission from a released track.
    pub last_error: Option<String>,
}
