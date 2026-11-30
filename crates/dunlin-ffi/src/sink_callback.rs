use thiserror::Error;

/// The platform's PCM output, implemented on the foreign side: `AudioTrack` on Android,
/// `AVAudioEngine`/`AudioQueue` on iOS. The desktop's equivalent is
/// `audio_cpal::CpalSink`, and this trait is deliberately the *same* contract — see the
/// mapping table in [`crate::foreign_sink`].
///
/// Four methods, because `audio_engine::AudioSink` has four. There is no `pause`,
/// `resume` or `flush`: the engine does not have them to call. It pauses by fading its
/// gain and stopping writes (`FadeGoal::Pause`), and it never flushes — a seek leaves
/// whatever the sink has already buffered to play out, which is what the desktop sink
/// does too. Adding methods the engine never calls would be three pieces of Kotlin that
/// are never exercised and quietly rot.
///
/// **Threading.** Every method is called from the engine's own playback thread (the one
/// `audio_engine::Engine` spawns in `Engine::with_output_rate_policy`), never from the
/// FFI's tokio runtime and never from a UI thread. UniFFI's generated Kotlin callback
/// scaffolding attaches that native thread to the JVM for the duration of the call
/// (`uniffi` 0.33's JNA callbacks go through `com.sun.jna.CallbackThreadInitializer`
/// defaults, i.e. the thread is attached as a daemon and detached when it dies), so an
/// implementation may do ordinary JVM work — including allocating and blocking. It must
/// not assume a `Looper`, and it must not call back into the core.
///
/// **Blocking.** `write` may block, and blocking *is* the back-pressure: the engine's
/// writer loop retries whatever was not accepted and has nothing else to do in the
/// meantime. Tens of milliseconds is expected and fine. What a long block costs is
/// command latency: the same thread polls the command channel between buffers, so a
/// pause or a seek is served at most one `write` late. A sink that would block for much
/// longer than a buffer should accept what it can and return the count instead —
/// `AudioTrack.WRITE_NON_BLOCKING` maps onto that exactly.
#[uniffi::export(with_foreign)]
pub trait PcmSinkCallback: Send + Sync {
    /// Opens (or reopens) the output at this format. Called before the first `write` of a
    /// track, and again — always after a [`PcmSinkCallback::release`] — when the next
    /// track's sample rate or channel count differs.
    fn open(&self, sample_rate: u32, channels: u16) -> Result<(), SinkError>;

    /// Writes interleaved samples and returns how many were **accepted**, which may be
    /// fewer than were offered (that is the back-pressure signal; the engine retries the
    /// remainder after a 2 ms sleep). Samples, not frames: a stereo buffer of 1 024
    /// frames is 2 048 samples, and `AudioTrack`'s own float `write` counts the same way.
    ///
    /// Returning more than were offered is a bug on the foreign side; the adapter clamps
    /// it rather than trusting it (an over-count would make the engine skip real audio).
    fn write(&self, samples: Vec<f32>) -> Result<u32, SinkError>;

    /// Samples already accepted by `write` but not yet audible, in milliseconds. The
    /// engine subtracts it from the position it reports, so a wrong answer here shows up
    /// as a seek bar that leads or lags the sound. A sink that cannot tell should answer
    /// the size of its own buffer; `0` is better than a guess that is too large (the
    /// position would stall at zero for the first second of every track).
    ///
    /// Fallible even though `AudioSink::latency` is not, and that is deliberate. UniFFI
    /// only routes an exception back as a value for a method that returns `Result`; for
    /// an infallible one the generated Rust has nothing to put the error in and
    /// **panics** — on the engine playback thread, which is the one thing this whole
    /// design is trying to prevent. `AudioTrack.getTimestamp` throwing
    /// `IllegalStateException` on a released track is exactly how that would happen. The
    /// adapter absorbs a failure here as "0 ms, counted", because absorbing it is all the
    /// engine could do with it anyway.
    fn latency_ms(&self) -> Result<u32, SinkError>;

    /// Stops the output and releases the device. Called at the end of a track with
    /// nothing queued behind it, and before a reopen at a different format. Must be
    /// idempotent: the engine may release a sink it never opened.
    ///
    /// Named `release`, not `close`, for one hard reason: UniFFI gives every
    /// foreign-trait implementation a generated `close()` of its own (the handle
    /// cleanup it inherits from `AutoCloseable`), so a trait method called `close`
    /// makes the generated Kotlin fail to compile with "conflicting overloads" —
    /// `scripts/check-kotlin-bindings.sh` caught exactly that. It happens to be the
    /// better name anyway: `AudioTrack`'s own teardown call is `release()`. It maps to
    /// `AudioSink::close`.
    ///
    /// Fallible for the same reason as [`PcmSinkCallback::latency_ms`]: an exception from
    /// an infallible callback method panics the engine thread. A failure is counted and
    /// otherwise ignored — there is nothing to retry about a teardown.
    fn release(&self) -> Result<(), SinkError>;
}

/// Why a [`PcmSinkCallback`] call failed.
///
/// A mirror of `audio_engine::SinkError` with the same three cases, because the engine's
/// error is not a `uniffi` type and this crate must not make `audio-engine` depend on
/// `uniffi` to borrow one. [`crate::foreign_sink`] maps variant for variant.
#[derive(Debug, Clone, PartialEq, Eq, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum SinkError {
    /// There is no usable output at all (no `AudioTrack` could be constructed, the device
    /// was taken away). The engine stops playback and reports the message.
    #[error("{message}")]
    NoDevice { message: String },
    /// The output exists but refused this call — a bad format, a failed write, a track in
    /// an unexpected state.
    #[error("{message}")]
    Device { message: String },
    /// The foreign side threw something that is not a [`SinkError`], or the FFI contract
    /// was broken. **This is the variant that keeps the engine thread alive**: without a
    /// `From<UnexpectedUniFFICallbackError>` impl, UniFFI's generated scaffolding panics
    /// on an unexpected foreign exception
    /// (`uniffi_core`'s `handle_callback_unexpected_error` default is
    /// `panic!("Callback interface failure")`), and that panic would unwind out of a
    /// `write` call on the playback thread. With it, the exception arrives as an ordinary
    /// `Err`, the engine emits one error event and stops, and the shell shows it in
    /// `PlayerSnapshot.error`.
    #[error("{message}")]
    Callback { message: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for SinkError {
    fn from(error: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Callback {
            message: format!("the audio output failed: {}", error.reason),
        }
    }
}
