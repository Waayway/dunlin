use app_core::AudioDevices;

/// The display names of every output device the default host offers, in the host's own
/// order, de-duplicated. Never panics and never fails: a machine with no sound card (the
/// agent host, a headless CI box) simply has no devices, which is a legitimate answer.
///
/// Returned as plain `String`s so nothing above this crate has to name a `cpal` type.
pub fn output_device_names() -> Vec<String> {
    use cpal::traits::HostTrait;

    let Ok(devices) = cpal::default_host().output_devices() else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for device in devices {
        let name = device.to_string();
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// `app_core::AudioDevices` over `cpal`'s enumeration.
///
/// It lives here rather than in `audio-engine` for the same reason the gain mapping lives
/// in `playback`: `audio-engine` deliberately does not depend on `app-core`. This crate
/// depends on both, and it is the only crate that may name `cpal`, so the two vocabularies
/// meet here. The settings page then sees only `Vec<String>`.
#[derive(Default)]
pub struct CpalDevices;

impl AudioDevices for CpalDevices {
    fn output_devices(&self) -> Vec<String> {
        output_device_names()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerating_devices_never_panics_and_never_repeats_a_name() {
        // This host has no real sound card; ALSA may still report a virtual entry.
        let names = output_device_names();
        let mut sorted = names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
        assert!(names.iter().all(|name| !name.is_empty()));
    }

    #[test]
    fn enumeration_is_whatever_the_host_offers_and_never_panics() {
        // The agent host has no sound card, so the only honest assertion is that asking
        // works at all and gives distinct, non-empty names (ALSA may still report a
        // virtual default entry here).
        let names = CpalDevices.output_devices();
        assert!(names.iter().all(|name| !name.is_empty()));
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len());
    }
}
