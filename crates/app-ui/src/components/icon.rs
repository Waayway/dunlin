use gpui::{IntoElement, Pixels, Rgba, Styled, svg};

use crate::icons::IconName;

/// One vector icon at `size`, tinted `color` — gpui rasterises the SVG as an alpha
/// mask (`svg_renderer.rs::render_alpha_mask`) and paints it with `text_color`, so the
/// icon follows the theme instead of carrying its own fixed colour.
pub fn icon(name: IconName, size: Pixels, color: Rgba) -> impl IntoElement {
    svg().path(name.path()).w(size).h(size).text_color(color)
}
