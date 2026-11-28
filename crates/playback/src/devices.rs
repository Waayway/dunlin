use app_core::AudioDevices;

/// `app_core::AudioDevices` over `cpal`'s enumeration.
///
/// It lives here rather than in `audio-engine` for the same reason the gain mapping
/// does: `audio-engine` deliberately does not depend on `app-core`, so this crate — which
/// already depends on both — is where the two vocabularies meet. The settings page then
/// sees only `Vec<String>` and never names a `cpal` type.
#[derive(Default)]
pub struct CpalDevices;

impl AudioDevices for CpalDevices {
    fn output_devices(&self) -> Vec<String> {
        audio_engine::sink::output_device_names()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
