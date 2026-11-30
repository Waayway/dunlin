use app_core::AudioDevices;

/// An [`AudioDevices`] for a platform that does not let an app enumerate outputs.
///
/// The desktop answers this trait with `audio_cpal::CpalDevices`, which asks ALSA,
/// CoreAudio or WASAPI for a list of device names and offers them in a settings dropdown.
/// Android has no equivalent an app may show: output selection belongs to the system
/// (the output switcher, a Bluetooth connection, a car head unit taking over), and the
/// routing changes under the app rather than being chosen by it. `cpal` is also a
/// desktop-only crate here by design — `scripts/check-core-deps.sh` forbids a shared
/// crate from reaching it — so the shared core needs an implementation of its own.
///
/// An empty list is exactly what the settings page already handles: it adds the "system
/// default" entry itself (which maps to `None`, not to a name), so a platform with no
/// names to offer shows that single entry and nothing else.
pub struct NoDevices;

impl AudioDevices for NoDevices {
    fn output_devices(&self) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_no_devices_to_choose_from() {
        assert!(NoDevices.output_devices().is_empty());
    }
}
