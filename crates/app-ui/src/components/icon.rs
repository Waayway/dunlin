use gpui::Styled as _;
use gpui::component::Icon;
use gpui::component::Sizable as _;
use gpui::{IntoElement, Pixels, Rgba};

/// One vector icon at `size`, tinted `color` — a thin wrapper around the kit's
/// `Icon` builder so call sites don't need its `Sizable`/`Styled` imports.
pub fn icon(source: impl Into<Icon>, size: Pixels, color: Rgba) -> impl IntoElement {
    Icon::new(source).with_size(size).text_color(color)
}
