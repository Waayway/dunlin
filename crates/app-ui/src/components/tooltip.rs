use gpui::component::tooltip::Tooltip;
use gpui::{AnyView, App, SharedString, Window};

/// Builds the closure `Styled::tooltip` wants: the kit's own tooltip, showing `text`
/// in full — for a label truncated with an ellipsis elsewhere (the sidebar's playlist
/// names) or a player-bar control's name.
pub(crate) fn simple_tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}
