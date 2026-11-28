use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use app_core::{Player, PlayerState};
use mpris_server::zbus::{self, block_on};
use mpris_server::{Server, Signal};

use crate::mpris::art::ArtUrlSource;
use crate::mpris::config::MprisConfig;
use crate::mpris::diff::{changed_properties, seeked};
use crate::mpris::error::MprisError;
use crate::mpris::iface::MprisPlayer;
use crate::mpris::runner::CommandRunner;
use crate::mpris::snapshot::MprisSnapshot;
use crate::window::WindowControl;

/// How long the server thread waits for a player update before checking whether it should
/// stop. Also the upper bound on how long `shutdown` blocks.
const POLL: Duration = Duration::from_millis(200);

/// Depth of the command queue between D-Bus and the player. Deeper than any plausible
/// burst of media key presses, shallow enough that a wedged player drops commands rather
/// than replaying minutes of them later.
const COMMAND_QUEUE: usize = 32;

/// A running MPRIS server. Dropping it (or calling `shutdown`) stops both of its threads
/// and gives up the bus name.
#[derive(Debug)]
pub struct MprisHandle {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl MprisHandle {
    /// Stops the server and waits for its threads. Idempotent.
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            tracing::warn!("the MPRIS thread panicked");
        }
    }
}

impl Drop for MprisHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Claims `org.mpris.MediaPlayer2.<suffix>` on the session bus and keeps it in step with
/// the player, on two threads of its own: one serving D-Bus, one applying commands.
///
/// Returns `Err(MprisError::NoSessionBus)` — not a panic — on a host without a session
/// bus, which is the normal case for a CI runner or a headless build host. The caller is
/// expected to log that and carry on without MPRIS.
pub fn start(
    player: Arc<dyn Player>,
    window: Arc<dyn WindowControl>,
    art: Arc<dyn ArtUrlSource>,
    config: MprisConfig,
) -> Result<MprisHandle, MprisError> {
    if !session_bus_configured() {
        return Err(MprisError::NoSessionBus);
    }
    // Subscribe before the thread exists, so no state change slips between the first
    // snapshot and the subscription.
    let updates = player.subscribe();
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let (ready_tx, ready_rx) = channel();

    let thread = thread::Builder::new()
        .name("dunlin-mpris".to_string())
        .spawn(move || serve(player, window, art, config, updates, thread_stop, ready_tx))
        .map_err(|err| MprisError::Thread(err.to_string()))?;

    match ready_rx.recv() {
        Ok(Ok(())) => Ok(MprisHandle {
            stop,
            thread: Some(thread),
        }),
        Ok(Err(err)) => {
            let _ = thread.join();
            Err(err)
        }
        Err(_) => {
            let _ = thread.join();
            Err(MprisError::Thread(
                "the MPRIS thread stopped before it was ready".to_string(),
            ))
        }
    }
}

/// D-Bus finds the session bus through this variable; without it there is nothing to
/// connect to and zbus would only produce a less specific error.
fn session_bus_configured() -> bool {
    std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
}

fn serve(
    player: Arc<dyn Player>,
    window: Arc<dyn WindowControl>,
    art: Arc<dyn ArtUrlSource>,
    config: MprisConfig,
    updates: Receiver<PlayerState>,
    stop: Arc<AtomicBool>,
    ready: Sender<Result<(), MprisError>>,
) {
    let suffix = config.bus_name_suffix.clone();
    let (commands_tx, commands_rx) = sync_channel(COMMAND_QUEUE);
    let runner = CommandRunner::new(Arc::clone(&player));
    let worker = match thread::Builder::new()
        .name("dunlin-mpris-commands".to_string())
        .spawn(move || runner.run_until_closed(commands_rx))
    {
        Ok(worker) => worker,
        Err(err) => {
            let _ = ready.send(Err(MprisError::Thread(err.to_string())));
            return;
        }
    };

    let iface = MprisPlayer::new(player, window, art, config, commands_tx);
    // `block_on` must not be nested, so every await below is its own call: between them
    // zbus serves incoming calls on its own helper thread.
    let server = match block_on(Server::new(&suffix, iface)) {
        Ok(server) => {
            if ready.send(Ok(())).is_err() {
                return;
            }
            tracing::info!(bus_name = %server.bus_name(), "MPRIS server listening");
            server
        }
        Err(err) => {
            let _ = ready.send(Err(classify(err)));
            return;
        }
    };

    let mut last = server.imp().snapshot();
    while !stop.load(Ordering::Relaxed) {
        match updates.recv_timeout(POLL) {
            Ok(state) => {
                let next = server.imp().snapshot_of(&state);
                publish(&server, &last, &next);
                last = next;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                tracing::debug!("the player went away; stopping the MPRIS server");
                break;
            }
        }
    }

    if let Err(err) = block_on(server.release_bus_name()) {
        tracing::debug!(%err, "releasing the MPRIS bus name failed");
    }
    // Dropping the server drops the interface, and with it the command queue's sender,
    // which is what tells the command thread to stop.
    drop(server);
    if worker.join().is_err() {
        tracing::warn!("the MPRIS command thread panicked");
    }
}

fn publish(server: &Server<MprisPlayer>, last: &MprisSnapshot, next: &MprisSnapshot) {
    let properties = changed_properties(last, next);
    if !properties.is_empty()
        && let Err(err) = block_on(server.properties_changed(properties))
    {
        tracing::warn!(%err, "could not announce MPRIS property changes");
    }
    if let Some(position) = seeked(last, next)
        && let Err(err) = block_on(server.emit(Signal::Seeked { position }))
    {
        tracing::warn!(%err, "could not emit the MPRIS Seeked signal");
    }
}

/// A connection failure that means "there is no bus here" rather than "the bus said no".
fn classify(err: zbus::Error) -> MprisError {
    match err {
        zbus::Error::Address(_) | zbus::Error::InputOutput(_) => MprisError::NoSessionBus,
        other => MprisError::Bus(other.to_string()),
    }
}
