use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// The one icon gpui-kit's bundled Lucide catalogue has no name for: a solid-fill
/// heart for the "favorited" state (Lucide's own `heart` is outline-only). Vendored
/// under the kit's own `icons/<name>.svg` path scheme, so it loads through the same
/// `Icon::path` call as every kit icon — see `assets/icons/LICENSE`.
pub(crate) const HEART_FILLED_ICON_PATH: &str = "icons/heart-filled.svg";

/// The equalizer section's own band-kind glyphs (`point_panel.rs`'s type buttons):
/// original artwork, not in Lucide's catalogue at all, each a tiny filter-response
/// curve rather than a generic symbol.
pub(crate) const EQ_PEAK_ICON_PATH: &str = "icons/eq-peak.svg";
pub(crate) const EQ_LOW_SHELF_ICON_PATH: &str = "icons/eq-low-shelf.svg";
pub(crate) const EQ_HIGH_SHELF_ICON_PATH: &str = "icons/eq-high-shelf.svg";
pub(crate) const EQ_LOW_PASS_ICON_PATH: &str = "icons/eq-low-pass.svg";
pub(crate) const EQ_HIGH_PASS_ICON_PATH: &str = "icons/eq-high-pass.svg";

/// Every icon vendored under `assets/icons/` ourselves rather than drawn from
/// gpui-kit-assets' Lucide bundle — one array so `AppAssets::load`/`list` serve all of
/// them with one loop instead of a growing chain of `if path == ...`.
const CUSTOM_ICONS: [(&str, &[u8]); 6] = [
    (
        HEART_FILLED_ICON_PATH,
        include_bytes!("../assets/icons/heart-filled.svg"),
    ),
    (
        EQ_PEAK_ICON_PATH,
        include_bytes!("../assets/icons/eq-peak.svg"),
    ),
    (
        EQ_LOW_SHELF_ICON_PATH,
        include_bytes!("../assets/icons/eq-low-shelf.svg"),
    ),
    (
        EQ_HIGH_SHELF_ICON_PATH,
        include_bytes!("../assets/icons/eq-high-shelf.svg"),
    ),
    (
        EQ_LOW_PASS_ICON_PATH,
        include_bytes!("../assets/icons/eq-low-pass.svg"),
    ),
    (
        EQ_HIGH_PASS_ICON_PATH,
        include_bytes!("../assets/icons/eq-high-pass.svg"),
    ),
];

// Icons that are not part of gpui-kit-assets' curated default bundle (its full
// Lucide catalogue has every one of these, just not pre-embedded), named exactly as
// the kit's own `IconName` enum spells them. Despite the name, not just the player
// bar any more: the sidebar's `nav_row` icons (D-43) and a track row's "now playing"
// marker (D-11) ride along on the same bundle rather than a second macro call.
gpui::assets::icon_assets!(
    PlayerBarIcons,
    [
        Shuffle,
        DiscAlbum,
        Users,
        SkipBack,
        Play,
        Pause,
        SkipForward,
        Repeat,
        Repeat1,
        Heart,
        ListMusic,
        Mic,
        Volume,
        Volume1,
        Volume2,
        VolumeX,
        // The Now Playing view's expand/collapse buttons (`maximize.svg`/`minimize.svg`
        // are curated-default already, used for the *OS* fullscreen toggle instead, so
        // the two icons stay visually distinct).
        Maximize2,
        Minimize2,
        // The playback-speed control's gauge (`components/speed_menu.rs`), beside the
        // sleep timer's moon — which is curated-default already, unlike this one.
        Gauge,
        // The sidebar's nav icons (D-43): home, library, history, activity. `Search` is
        // curated-default already (the kit's own `Input` clear button draws it too), so
        // it is not repeated here.
        House,
        Library,
        Clock,
        AudioLines,
        // A track row's "now playing" marker, replacing the row number (D-11).
        AudioWaveform,
        // The login screen's mark (D-38) — Dunlin is a shorebird; this is a generic
        // Lucide bird rather than custom artwork.
        Bird,
    ]
);

/// The source registered on the `Application`: our one custom icon first, then the
/// player bar's selected Lucide icons, falling back to gpui-kit's own default bundle
/// (dialogs, inputs, menus and every other kit component draw their chrome icons —
/// search, close, chevrons, check — from there). `Application::with_assets` takes
/// exactly one source, so all three have to be merged into one.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(&(_, bytes)) = CUSTOM_ICONS
            .iter()
            .find(|&&(icon_path, _)| icon_path == path)
        {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        if let Some(bytes) = PlayerBarIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names = Vec::new();
        names.extend(
            CUSTOM_ICONS
                .iter()
                .filter(|&&(icon_path, _)| icon_path.starts_with(path))
                .map(|&(icon_path, _)| SharedString::from(icon_path)),
        );
        names.extend(PlayerBarIcons.list(path)?);
        names.extend(gpui::assets::Assets.list(path)?);
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::assets::IconName;

    #[test]
    fn app_assets_loads_the_custom_heart_filled_icon() {
        let bytes = AppAssets.load(HEART_FILLED_ICON_PATH).unwrap().unwrap();
        assert!(!bytes.is_empty());
    }

    #[test]
    fn app_assets_loads_every_equalizer_band_kind_icon() {
        for path in [
            EQ_PEAK_ICON_PATH,
            EQ_LOW_SHELF_ICON_PATH,
            EQ_HIGH_SHELF_ICON_PATH,
            EQ_LOW_PASS_ICON_PATH,
            EQ_HIGH_PASS_ICON_PATH,
        ] {
            let bytes = AppAssets
                .load(path)
                .expect("asset source load must not error")
                .unwrap_or_else(|| panic!("{path} must be embedded"));
            assert!(!bytes.is_empty(), "{path} must not be empty");
        }
    }

    #[test]
    fn app_assets_loads_every_player_bar_icon() {
        for name in [
            IconName::Shuffle,
            IconName::DiscAlbum,
            IconName::Users,
            IconName::SkipBack,
            IconName::Play,
            IconName::Pause,
            IconName::SkipForward,
            IconName::Repeat,
            IconName::Repeat1,
            IconName::Heart,
            IconName::ListMusic,
            IconName::Mic,
            IconName::Volume,
            IconName::Volume1,
            IconName::Volume2,
            IconName::VolumeX,
            IconName::Maximize2,
            IconName::Minimize2,
            IconName::Gauge,
            IconName::House,
            IconName::Library,
            IconName::Clock,
            IconName::AudioLines,
            IconName::AudioWaveform,
            IconName::Bird,
        ] {
            let path = name.path();
            let bytes = AppAssets
                .load(&path)
                .expect("asset source load must not error")
                .unwrap_or_else(|| panic!("{path} must be embedded"));
            assert!(!bytes.is_empty(), "{path} must not be empty");
        }
    }

    /// The sleep timer's moon is in gpui-kit-assets' curated default bundle already, so
    /// unlike the player bar's transport icons it is not in `icon_assets!` above — this
    /// is what would catch it dropping out of that bundle (the button would otherwise
    /// render empty, which no unit test could see).
    #[test]
    fn app_assets_loads_the_sleep_timers_moon_without_embedding_it_twice() {
        let path = IconName::Moon.path();
        assert!(PlayerBarIcons.load(&path).unwrap().is_none());
        let bytes = AppAssets.load(&path).unwrap();
        assert!(bytes.is_some_and(|bytes| !bytes.is_empty()));
    }

    #[test]
    fn app_assets_falls_back_to_the_kit_for_its_own_chrome_icons() {
        // `icons/search.svg` ships in gpui-kit-assets' curated default bundle (the
        // kit's own components, e.g. `Input`'s clear button, draw it); we vendor no
        // icon by that name, so this only loads through the fallback.
        assert!(PlayerBarIcons.load("icons/search.svg").unwrap().is_none());
        let bytes = AppAssets.load("icons/search.svg").unwrap();
        assert!(bytes.is_some_and(|bytes| !bytes.is_empty()));
    }

    #[test]
    fn an_unknown_path_falls_through_to_the_kits_own_not_found_error() {
        // The kit's own default `Assets` (unlike our old, deleted `IconAssets`)
        // reports a missing asset as an `Err`, not `Ok(None)` — the fallback below
        // only has a path to defer to once ours and the kit's are both exhausted.
        assert!(AppAssets.load("icons/does-not-exist.svg").is_err());
    }
}
