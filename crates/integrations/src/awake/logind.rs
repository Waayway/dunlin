use std::path::Path;

use mpris_server::zbus::OwnedFd;
use mpris_server::zbus::{Connection, block_on};

use crate::awake::error::AwakeError;
use crate::awake::inhibitor::{InhibitLease, Inhibitor};

const DESTINATION: &str = "org.freedesktop.login1";
const PATH: &str = "/org/freedesktop/login1";
const INTERFACE: &str = "org.freedesktop.login1.Manager";

/// Only idle actions — screen blanking and the idle suspend — are inhibited. Not
/// `sleep`: a user who closes the lid or runs `systemctl suspend` means it, and an audio
/// player that refuses to let the machine sleep is a bug report, not a feature.
const WHAT: &str = "idle";

/// `block` (rather than `delay`) is what logind wants for "do not do this at all while I
/// hold the fd"; `delay` only postpones the action by the configured grace period.
const MODE: &str = "block";

const WHO: &str = "Dunlin";
const WHY: &str = "Audio is playing";

/// The real Linux inhibitor: logind's `Inhibit`, which answers with a file descriptor.
/// Holding the descriptor is the inhibition; closing it releases it, which is exactly
/// `InhibitLease`'s drop-to-release contract.
#[derive(Debug, Default)]
pub struct LogindInhibitor;

/// Holds the descriptor logind handed back. `zvariant::OwnedFd` closes it on drop.
struct FdLease(#[allow(dead_code)] OwnedFd);

impl InhibitLease for FdLease {}

impl Inhibitor for LogindInhibitor {
    fn take(&self) -> Result<Box<dyn InhibitLease>, AwakeError> {
        if !system_bus_present() {
            return Err(AwakeError::NoSystemBus);
        }
        let fd = block_on(inhibit())?;
        Ok(Box::new(FdLease(fd)))
    }

    fn name(&self) -> &'static str {
        "logind"
    }
}

/// Checked before connecting so a container or a build host reports "no system bus"
/// rather than a zbus error string nobody can act on — the same courtesy
/// `mpris::server` extends to a missing session bus.
fn system_bus_present() -> bool {
    std::env::var_os("DBUS_SYSTEM_BUS_ADDRESS").is_some()
        || Path::new("/run/dbus/system_bus_socket").exists()
}

async fn inhibit() -> Result<OwnedFd, AwakeError> {
    let connection = Connection::system()
        .await
        .map_err(|err| AwakeError::Refused(err.to_string()))?;
    let reply = connection
        .call_method(
            Some(DESTINATION),
            PATH,
            Some(INTERFACE),
            "Inhibit",
            &(WHAT, WHO, WHY, MODE),
        )
        .await
        .map_err(|err| AwakeError::Refused(err.to_string()))?;
    reply
        .body()
        .deserialize::<OwnedFd>()
        .map_err(|err| AwakeError::Refused(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_with_no_system_bus_is_told_so_rather_than_failing_obscurely() {
        // The agent host has no system bus. On a machine that has one this test would
        // still not talk to it: `take` is not called, only the probe is.
        if system_bus_present() {
            return;
        }
        // `Box<dyn InhibitLease>` is not `Debug`, so the `Ok` side cannot be unwrapped
        // into an assertion message; matching on the error directly says the same thing.
        match LogindInhibitor.take() {
            Err(AwakeError::NoSystemBus) => {}
            Err(other) => panic!("expected NoSystemBus, got {other}"),
            Ok(_) => panic!("there is no bus to inhibit on"),
        }
        assert_eq!(LogindInhibitor.name(), "logind");
    }
}
