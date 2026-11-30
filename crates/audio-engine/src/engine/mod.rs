mod command;
mod crossfade;
mod event;
mod gain;
mod output_rate;
mod track_gain;
mod worker;

pub use command::{Command, TrackMeta};
pub use event::{EngineEvent, PlaybackState};
pub use output_rate::OutputRatePolicy;
pub use track_gain::TrackGain;

use crate::sink::AudioSink;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

pub type EngineEvents = Receiver<EngineEvent>;

/// Owns the playback thread. Dropping it disconnects the command channel
/// (which wakes the thread out of its blocking receive) and joins it, so it
/// never leaks a thread or hangs the caller.
pub struct Engine {
    commands: Option<Sender<Command>>,
    join: Option<JoinHandle<()>>,
}

impl Engine {
    /// `sink_factory` builds a fresh sink for a device name (`None` = the
    /// default device); it runs entirely on the playback thread, so a sink
    /// whose platform stream handle is not `Send` (e.g. `CpalSink`) is
    /// still fine to produce from it.
    pub fn new<F>(sink_factory: F) -> (Self, EngineEvents)
    where
        F: Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
    {
        Self::with_output_rate_policy(sink_factory, OutputRatePolicy::default())
    }

    /// As [`Engine::new`], but pinning how the sink's sample rate follows (or
    /// does not follow) each track's own rate. See [`OutputRatePolicy`].
    pub fn with_output_rate_policy<F>(
        sink_factory: F,
        policy: OutputRatePolicy,
    ) -> (Self, EngineEvents)
    where
        F: Fn(Option<&str>) -> Box<dyn AudioSink> + Send + 'static,
    {
        let (command_tx, command_rx) = mpsc::channel();
        let (event_tx, event_rx) = mpsc::channel();
        let join =
            std::thread::spawn(move || worker::run(sink_factory, command_rx, event_tx, policy));
        (
            Self {
                commands: Some(command_tx),
                join: Some(join),
            },
            event_rx,
        )
    }

    /// Queues a command; never blocks. Returns the command back on error,
    /// which only happens once the playback thread has already exited.
    pub fn send(&self, command: Command) -> Result<(), Command> {
        match &self.commands {
            Some(sender) => sender.send(command).map_err(|e| e.0),
            None => Err(command),
        }
    }

    /// A cloneable handle for sending commands from somewhere other than through `&self`
    /// directly — e.g. a reactive thread watching this engine's own events, which must
    /// not hold the `Engine` itself (or an `Arc` around it) for as long as it runs: that
    /// would keep `Engine::drop`'s own `commands = None` from ever being the *last*
    /// sender dropped, so its `handle.join()` would wait forever for a worker thread
    /// whose command channel never disconnects. `None` only once the playback thread has
    /// already exited (mirrors `send`).
    pub fn command_sender(&self) -> Option<Sender<Command>> {
        self.commands.clone()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Drop the sender first so the worker's blocking `recv` (when
        // paused/stopped) wakes with a disconnect error instead of hanging.
        self.commands = None;
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests;
