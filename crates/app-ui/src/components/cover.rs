use gpui::{Background, hsla, linear_color_stop, linear_gradient};

/// A deterministic two-tone gradient, standing in for real cover art: the fakes have none,
/// and TIDAL's own artwork isn't ours to ship.
pub fn gradient_cover(seed: &str) -> Background {
    let hash = seed.bytes().fold(0u32, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    let hue_a = (hash % 360) as f32 / 360.0;
    let hue_b = ((hash / 7) % 360) as f32 / 360.0;
    linear_gradient(
        135.0,
        linear_color_stop(hsla(hue_a, 0.55, 0.38, 1.0), 0.0),
        linear_color_stop(hsla(hue_b, 0.6, 0.55, 1.0), 1.0),
    )
}
