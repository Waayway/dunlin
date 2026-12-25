use std::time::Duration;

use app_settings::Settings;
use gpui::Context;

use crate::app::AppShell;
use crate::theme::{Theme, set_theme};

/// How long after the last change the settings file is written. A slider drag or a run
/// of clicks is one save, not forty — the same reason (and the same `cx.spawn` + timer +
/// generation-counter shape) the search box debounces `Catalog::search`.
const PERSIST_DEBOUNCE: Duration = Duration::from_millis(400);

impl AppShell {
    /// The single entry point for every control on the settings page.
    ///
    /// Updates the hub (which broadcasts the whole `Settings` to every subscriber: this
    /// shell, the theme and anything else listening), applies the consequences that have
    /// to happen now, and schedules one debounced write.
    pub(crate) fn edit_settings(
        &mut self,
        edit: impl FnOnce(&mut Settings),
        cx: &mut Context<Self>,
    ) {
        let settings = self.settings.update(edit);
        self.apply_settings(&settings, cx);
        self.persist_settings_soon(cx);
        cx.notify();
    }

    /// A change to the equalizer only: updates the hub and tells the player about the
    /// equalizer and nothing else. A point dragged across the graph is dozens of these a
    /// second, and [`Self::apply_settings`] re-sends *every* setting (output device,
    /// loudness, crossfade, image-cache limit, the theme...); that is right for a click on
    /// a settings control, and wasteful for a drag.
    pub(crate) fn edit_equalizer(
        &mut self,
        edit: impl FnOnce(&mut Settings),
        cx: &mut Context<Self>,
    ) {
        let settings = self.settings.update(edit);
        self.settings_error = self
            .services
            .player_settings
            .set_equalizer_profiles(
                settings.equalizer.clone(),
                settings.output_equalizers.clone(),
            )
            .err()
            .map(|err| err.to_string());
        self.persist_settings_soon(cx);
        cx.notify();
    }

    /// Pushes `settings` into everything that acts on them. Called from `edit_settings`
    /// and once at startup, so "what a setting does" is written down exactly once.
    pub(crate) fn apply_settings(&mut self, settings: &Settings, cx: &mut Context<Self>) {
        let player = self.services.player_settings.clone();
        player.set_quality_preference(settings.quality);
        player.set_buffer_ahead(settings.buffer_ahead);
        player.set_audio_cache(settings.audio_cache);
        player.set_autoplay(settings.autoplay);
        // The catalog reads this on every call (`FilteredCatalog`), so a block takes
        // effect on the next load with nothing else to invalidate.
        self.services.filter.set(settings.catalog_filter());
        let mut failure = None;
        for result in [
            player.set_output_device(settings.output_device.clone()),
            player.set_output_rate_policy(settings.output_rate_policy),
            player.set_replay_gain(settings.replay_gain, settings.effective_pre_amp_db()),
            player.set_loudness_leveling(settings.loudness_leveling, settings.loudness_target),
            player.set_equalizer_profiles(
                settings.equalizer.clone(),
                settings.output_equalizers.clone(),
            ),
            player.set_crossfade(settings.crossfade_secs),
            self.services
                .images
                .set_cache_limit_bytes(settings.image_cache_bytes()),
        ] {
            if let Err(err) = result {
                failure = Some(err.to_string());
            }
        }
        self.settings_error = failure;
        // The theme is a gpui global, so changing it here is what repaints the whole
        // shell — including this page. `--theme` outranks the saved choice, or every
        // setting change in a forced-theme run would quietly drop back to the setting.
        set_theme(
            cx,
            Theme::for_choice(
                self.theme_override.unwrap_or(settings.theme),
                self.system_appearance,
            ),
        );
        self.cache_usage_bytes = None;
        self.audio_cache_usage_bytes = None;
        cx.refresh_windows();
    }

    /// Writes the settings `PERSIST_DEBOUNCE` after the last change, unless another
    /// change arrives first (the generation counter is what makes the older timer give
    /// up rather than write a value that has already been replaced).
    fn persist_settings_soon(&mut self, cx: &mut Context<Self>) {
        self.settings_save_generation += 1;
        let generation = self.settings_save_generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PERSIST_DEBOUNCE).await;
            let _ = this.update(cx, |shell, cx| {
                if shell.settings_save_generation != generation {
                    return;
                }
                if let Err(err) = shell.settings.persist() {
                    shell.settings_error = Some(err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The Storage section's current-usage number, measured once per visit to the page
    /// (walking the cache directory on every repaint would be silly).
    pub(crate) fn image_cache_usage(&mut self) -> u64 {
        match self.cache_usage_bytes {
            Some(bytes) => bytes,
            None => {
                let bytes = self.services.images.cache_usage_bytes();
                self.cache_usage_bytes = Some(bytes);
                bytes
            }
        }
    }

    pub(crate) fn clear_image_cache(&mut self, cx: &mut Context<Self>) {
        self.settings_error = match self.services.images.clear_cache() {
            Ok(()) => None,
            Err(err) => Some(err.to_string()),
        };
        // Covers already on screen come from `cover_cache`, which holds paths that no
        // longer exist; dropping it makes them re-fetch rather than show nothing.
        self.cover_cache.clear();
        self.cache_usage_bytes = None;
        cx.notify();
    }

    /// The Storage section's local-track-cache usage number (D17/phase 22b), measured
    /// once per visit to the page for the same reason as `image_cache_usage`.
    pub(crate) fn audio_cache_usage(&mut self) -> u64 {
        match self.audio_cache_usage_bytes {
            Some(bytes) => bytes,
            None => {
                let bytes = self.services.player_settings.audio_cache_usage_bytes();
                self.audio_cache_usage_bytes = Some(bytes);
                bytes
            }
        }
    }

    pub(crate) fn clear_audio_cache(&mut self, cx: &mut Context<Self>) {
        self.settings_error = match self.services.player_settings.clear_audio_cache() {
            Ok(()) => None,
            Err(err) => Some(err.to_string()),
        };
        self.audio_cache_usage_bytes = None;
        cx.notify();
    }
}

/// Bytes as something a human reads, for the Storage section.
pub fn human_bytes(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = MB * 1024.0;
    let bytes = bytes as f64;
    if bytes >= GB {
        format!("{:.1} GB", bytes / GB)
    } else if bytes >= MB {
        format!("{:.0} MB", bytes / MB)
    } else if bytes > 0.0 {
        format!("{:.0} kB", (bytes / 1024.0).max(1.0))
    } else {
        "empty".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_shown_at_a_sensible_scale() {
        assert_eq!(human_bytes(0), "empty");
        assert_eq!(human_bytes(512), "1 kB");
        assert_eq!(human_bytes(200 * 1024), "200 kB");
        assert_eq!(human_bytes(5 * 1024 * 1024), "5 MB");
        assert_eq!(human_bytes(2 * 1024 * 1024 * 1024), "2.0 GB");
    }
}
