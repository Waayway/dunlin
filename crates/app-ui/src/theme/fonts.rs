use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{App, Font, FontFallbacks, SharedString, font};

/// Regular (400), SemiBold (600) and Bold (700) — the three weights the type scale
/// uses. `assets/fonts/manrope/` also carries ExtraBold (the wordmark only, not the
/// app) and its OFL licence, neither of which belongs in the binary.
const MANROPE_REGULAR: &[u8] =
    include_bytes!("../../../../assets/fonts/manrope/Manrope-Regular.ttf");
const MANROPE_SEMIBOLD: &[u8] =
    include_bytes!("../../../../assets/fonts/manrope/Manrope-SemiBold.ttf");
const MANROPE_BOLD: &[u8] = include_bytes!("../../../../assets/fonts/manrope/Manrope-Bold.ttf");

const MANROPE_FAMILY: &str = "Manrope";

/// Set once [`register`] has installed the bundled weights; read by [`root_font`] and
/// [`family`]. A plain `AtomicBool` rather than a global `Theme` field: registration
/// happens once, at start-up, before any `Theme` exists, and every later theme switch
/// should keep answering whatever this first call decided.
static REGISTERED: AtomicBool = AtomicBool::new(false);

/// Registers the three bundled Manrope weights with gpui's text system. Called once,
/// at start-up (`main`, right after `gpui::init`) — `add_fonts` is cheap to call again,
/// but nothing here needs to.
///
/// Never panics: a platform whose text backend refuses the bytes (a corrupt install,
/// an exotic backend) logs a warning and leaves [`family`]/[`root_font`] answering the
/// platform's own UI font, so the app still draws text rather than crashing over a
/// typeface.
pub fn register(cx: &App) {
    let fonts = vec![
        Cow::Borrowed(MANROPE_REGULAR),
        Cow::Borrowed(MANROPE_SEMIBOLD),
        Cow::Borrowed(MANROPE_BOLD),
    ];
    match cx.text_system().add_fonts(fonts) {
        Ok(()) => REGISTERED.store(true, Ordering::Relaxed),
        Err(error) => {
            tracing::warn!(
                "Manrope failed to register, falling back to the system font: {error:#}"
            );
        }
    }
}

/// The family every element should draw in: `"Manrope"` once [`register`] has
/// succeeded, gpui's own virtual system-font name otherwise.
pub(crate) fn family() -> SharedString {
    if REGISTERED.load(Ordering::Relaxed) {
        MANROPE_FAMILY.into()
    } else {
        ".SystemUIFont".into()
    }
}

/// The font to set once, on the root of the render tree, so every element inherits it:
/// [`family`], plus a fallback chain for the scripts the bundled weights do not cover
/// (CJK, Arabic, Hebrew, Thai, Devanagari — `docs/design/README.md`'s type section).
/// gpui's wgpu/cosmic-text backend resolves a fallback per missing *glyph*, not per
/// run, so a title mixing Latin and one of these scripts still draws in a single pass
/// instead of falling back for the whole string.
pub(crate) fn root_font() -> Font {
    Font {
        fallbacks: Some(FontFallbacks::from_fonts(fallback_families())),
        ..font(family())
    }
}

/// The platform UI fonts most likely to carry the scripts Manrope lacks, in the same
/// order gpui's own built-in fallback stack tries them (`.SystemUIFont` first, so a
/// script this list also misses still reaches the platform's real default).
fn fallback_families() -> Vec<String> {
    [
        ".SystemUIFont",
        "Segoe UI",
        "Noto Sans",
        "Adwaita Sans",
        "Cantarell",
        "DejaVu Sans",
        "Arial",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A TrueType font's first four bytes are its version tag, `0x00010000` — a cheap
    /// sanity check that catches a bundled file being swapped for garbage (or an LFS
    /// pointer checked out instead of the real binary) without parsing the whole font.
    fn is_truetype(bytes: &[u8]) -> bool {
        bytes.len() > 4 && bytes[0..4] == [0x00, 0x01, 0x00, 0x00]
    }

    #[test]
    fn the_three_bundled_weights_are_non_empty_truetype_fonts() {
        for (label, bytes) in [
            ("Regular", MANROPE_REGULAR),
            ("SemiBold", MANROPE_SEMIBOLD),
            ("Bold", MANROPE_BOLD),
        ] {
            assert!(!bytes.is_empty(), "Manrope {label} is empty");
            assert!(
                is_truetype(bytes),
                "Manrope {label} does not start with the TrueType version tag"
            );
        }
    }

    /// The three weights are meant to be distinct files, not the same bytes renamed.
    #[test]
    fn the_three_bundled_weights_are_distinct_files() {
        assert_ne!(MANROPE_REGULAR, MANROPE_SEMIBOLD);
        assert_ne!(MANROPE_REGULAR, MANROPE_BOLD);
        assert_ne!(MANROPE_SEMIBOLD, MANROPE_BOLD);
    }

    #[test]
    fn family_falls_back_to_the_system_font_until_registered() {
        // `REGISTERED` is process-global and other tests may have already flipped it
        // (test binaries share one process) — this only asserts the *unregistered*
        // value is the system font, not that it is still unregistered right now.
        if !REGISTERED.load(Ordering::Relaxed) {
            assert_eq!(family(), SharedString::from(".SystemUIFont"));
        }
    }

    #[test]
    fn the_fallback_chain_starts_with_the_system_font_and_has_no_duplicates() {
        let chain = fallback_families();
        assert_eq!(chain.first().map(String::as_str), Some(".SystemUIFont"));
        let unique: std::collections::HashSet<&String> = chain.iter().collect();
        assert_eq!(unique.len(), chain.len(), "{chain:?} has a repeated family");
    }
}
