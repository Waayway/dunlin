use std::path::Path;

use app_core::CoreError;
use gpui::{Background, Rgba, linear_color_stop, linear_gradient};
use image::{DynamicImage, GenericImageView, imageops::FilterType};

use crate::theme::{Theme, contrast_ratio};

/// How small the cover is downscaled before averaging — plenty for a dominant colour,
/// tiny enough that decoding and averaging never shows up as a stutter.
const SAMPLE_SIZE: u32 = 16;

/// The cover's dominant colour: a downscaled copy's pixels, averaged. A pure function
/// over already-decoded pixels (no file I/O), so it is unit-testable with a handful of
/// generated images rather than real cover art.
///
/// Averaging after a heavy downscale (rather than, say, a histogram of the most common
/// exact colour) is deliberate: cover art is photographic/painted, not flat-filled, so
/// "the most common single pixel" is usually noise — the downscale's own resampling
/// filter already blends a region into one representative colour, and averaging those
/// gives a stable result that does not jump between near-identical shades.
pub fn dominant_color(image: &DynamicImage) -> Rgba {
    let small = image.resize_exact(SAMPLE_SIZE, SAMPLE_SIZE, FilterType::Triangle);
    let (mut r, mut g, mut b) = (0u64, 0u64, 0u64);
    let mut count = 0u64;
    for (_, _, pixel) in small.pixels() {
        let [red, green, blue, _] = pixel.0;
        r += u64::from(red);
        g += u64::from(green);
        b += u64::from(blue);
        count += 1;
    }
    // `count` is `SAMPLE_SIZE * SAMPLE_SIZE`, never zero.
    Rgba {
        r: (r / count) as f32 / 255.0,
        g: (g / count) as f32 / 255.0,
        b: (b / count) as f32 / 255.0,
        a: 1.0,
    }
}

/// Reads and decodes `path` (the cover's locally cached file — see
/// `AppShell::cover_local_path`), then returns its [`dominant_color`]. The only part of
/// this module that touches disk; always run through `services.background` (never on
/// gpui's own thread), same as every other cache lookup in this app.
///
/// `image::load_from_memory` (content-sniffed format), not `image::open` (which guesses
/// the format from the path's *extension*): `app_images::DiskCache` names cached files
/// by a hex hash of the URL with no extension at all, so `image::open` would fail to
/// guess a format for every single cover, always.
pub fn dominant_color_from_path(path: &Path) -> Result<Rgba, CoreError> {
    let bytes = std::fs::read(path)
        .map_err(|err| CoreError::Other(format!("could not read {}: {err}", path.display())))?;
    image::load_from_memory(&bytes)
        .map(|image| dominant_color(&image))
        .map_err(|err| CoreError::Other(format!("could not decode {}: {err}", path.display())))
}

/// The view's background: a soft diagonal gradient from the theme surface to the
/// cover's dominant colour, blended towards the surface far enough that body text drawn
/// in `theme.text`/`theme.text_muted` stays within the same contrast bar every other
/// surface in the app meets (see `theme::tests::assert_each_palette`). Falls back to a
/// plain `theme.surface` wash when there is no cover yet (`dominant` is `None`) — the
/// same "no art yet" story every other cover-driven background in this app tells.
pub fn background_gradient(theme: &Theme, dominant: Option<Rgba>) -> Background {
    let accent = match dominant {
        Some(color) => readable_accent(theme, color),
        None => theme.surface,
    };
    linear_gradient(
        160.0,
        linear_color_stop(theme.surface, 0.0),
        linear_color_stop(accent, 1.0),
    )
}

/// Blends `color` towards `theme.surface` until text drawn in `theme.text_muted` (the
/// lower of the two body-text tones, so the stronger one clears the bar for free) over
/// the blended result still meets the same 4.5:1 body-text contrast bar
/// `theme::tests::assert_each_palette` already holds every surface to. A vivid cover
/// (saturated red, near-white, near-black) would otherwise wash out the title/artist
/// text sitting on top of it.
fn readable_accent(theme: &Theme, color: Rgba) -> Rgba {
    const BODY_TEXT_MIN: f32 = 4.5;
    let mut mix = 0.35;
    let mut blended = blend(theme.surface, color, mix);
    while contrast_ratio(theme.text_muted, blended) < BODY_TEXT_MIN && mix > 0.0 {
        mix -= 0.05;
        blended = blend(theme.surface, color, mix);
    }
    blended
}

/// `base` at `t == 0.0`, `over` at `t == 1.0`, linear in between.
fn blend(base: Rgba, over: Rgba, t: f32) -> Rgba {
    Rgba {
        r: base.r + (over.r - base.r) * t,
        g: base.g + (over.g - base.g) * t,
        b: base.b + (over.b - base.b) * t,
        a: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use image::{Rgba as ImageRgba, RgbaImage};

    use super::*;

    fn solid(color: [u8; 3]) -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(32, 32, |_, _| {
            ImageRgba([color[0], color[1], color[2], 255])
        }))
    }

    fn close(a: f32, b: f32, tol: f32) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn a_solid_color_image_is_its_own_dominant_color() {
        let color = dominant_color(&solid([200, 40, 40]));
        assert!(close(color.r, 200.0 / 255.0, 0.02));
        assert!(close(color.g, 40.0 / 255.0, 0.02));
        assert!(close(color.b, 40.0 / 255.0, 0.02));
    }

    #[test]
    fn a_half_and_half_image_averages_the_two_halves() {
        let image = DynamicImage::ImageRgba8(RgbaImage::from_fn(32, 32, |x, _| {
            if x < 16 {
                ImageRgba([0, 0, 0, 255])
            } else {
                ImageRgba([255, 255, 255, 255])
            }
        }));
        let color = dominant_color(&image);
        assert!(close(color.r, 0.5, 0.05));
        assert!(close(color.g, 0.5, 0.05));
        assert!(close(color.b, 0.5, 0.05));
    }

    #[test]
    fn the_same_image_always_gives_the_same_color() {
        let a = dominant_color(&solid([10, 200, 90]));
        let b = dominant_color(&solid([10, 200, 90]));
        // `Rgba` has no `Debug` impl, so a plain `==` rather than `assert_eq!`.
        assert!(a == b);
    }

    #[test]
    fn a_missing_file_fails_instead_of_panicking() {
        let result = dominant_color_from_path(Path::new("/no/such/cover.png"));
        assert!(result.is_err());
    }

    #[test]
    fn with_no_cover_the_background_is_a_plain_surface_wash() {
        let theme = Theme::dark();
        let gradient = background_gradient(&theme, None);
        let expected = linear_gradient(
            160.0,
            linear_color_stop(theme.surface, 0.0),
            linear_color_stop(theme.surface, 1.0),
        );
        // `Background` has no `Debug` impl, so a plain `==` rather than `assert_eq!`.
        assert!(gradient == expected);
    }

    #[test]
    fn text_over_the_gradient_stays_readable_in_both_themes_for_vivid_covers() {
        for theme in [Theme::dark(), Theme::light()] {
            for (label, color) in [
                (
                    "red",
                    Rgba {
                        r: 1.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    },
                ),
                (
                    "black",
                    Rgba {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    },
                ),
                (
                    "white",
                    Rgba {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 1.0,
                    },
                ),
                (
                    "green",
                    Rgba {
                        r: 0.1,
                        g: 0.8,
                        b: 0.3,
                        a: 1.0,
                    },
                ),
            ] {
                let accent = readable_accent(&theme, color);
                let ratio = contrast_ratio(theme.text_muted, accent);
                assert!(
                    ratio >= 4.5,
                    "text_muted over the blended accent was only {ratio:.2}:1 for {label}"
                );
            }
        }
    }
}
