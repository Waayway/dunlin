use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// The player bar's vector icons, vendored from Lucide (ISC licence, see
/// `assets/icons/LICENSE`) and embedded in the binary with `include_bytes!` — no
/// `AssetSource::list` caller needs a real filesystem walk, and no asset can go
/// missing at runtime the way a loose file on disk could.
macro_rules! icon_paths {
    ($($variant:ident => $file:literal),+ $(,)?) => {
        /// One of the player bar's vector icons. `path()` is the string gpui's
        /// `svg().path(..)` resolves through `IconAssets`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum IconName {
            $($variant),+
        }

        impl IconName {
            pub fn path(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!("icons/", $file, ".svg")),+
                }
            }
        }

        const ICON_BYTES: &[(&str, &[u8])] = &[
            $((concat!("icons/", $file, ".svg"), include_bytes!(concat!("../assets/icons/", $file, ".svg")).as_slice())),+
        ];
    };
}

icon_paths! {
    Shuffle => "shuffle",
    SkipBack => "skip-back",
    Play => "play",
    Pause => "pause",
    SkipForward => "skip-forward",
    Repeat => "repeat",
    RepeatOne => "repeat-1",
    Heart => "heart",
    HeartFilled => "heart-filled",
    ListMusic => "list-music",
    Mic => "mic",
    Volume0 => "volume-0",
    Volume1 => "volume-1",
    Volume2 => "volume-2",
    VolumeX => "volume-x",
}

/// gpui's `AssetSource`, registered on the `Application` in `main` — the SVG
/// renderer loads an icon's bytes through this instead of the filesystem, so the
/// binary works unpacked, under Nix, anywhere.
pub struct IconAssets;

impl AssetSource for IconAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICON_BYTES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(ICON_BYTES
            .iter()
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_name_loads_non_empty_bytes() {
        let source = IconAssets;
        for name in [
            IconName::Shuffle,
            IconName::SkipBack,
            IconName::Play,
            IconName::Pause,
            IconName::SkipForward,
            IconName::Repeat,
            IconName::RepeatOne,
            IconName::Heart,
            IconName::HeartFilled,
            IconName::ListMusic,
            IconName::Mic,
            IconName::Volume0,
            IconName::Volume1,
            IconName::Volume2,
            IconName::VolumeX,
        ] {
            let bytes = source
                .load(name.path())
                .expect("asset source load must not error")
                .unwrap_or_else(|| panic!("{} must be embedded", name.path()));
            assert!(!bytes.is_empty(), "{} must not be empty", name.path());
        }
    }

    #[test]
    fn an_unknown_path_is_none_not_an_error() {
        let source = IconAssets;
        assert!(source.load("icons/does-not-exist.svg").unwrap().is_none());
    }
}
