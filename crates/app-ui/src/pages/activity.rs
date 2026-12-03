use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::app::AppShell;
use crate::components::status::{empty_line, loading_line, retry_block};
use crate::loadable::Loadable;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// My Activity: one calendar month's top tracks and top artists, with a step back
    /// and forward through the months. The lists themselves are the history page's
    /// `top_lists` — the same rows, told a different period.
    pub(crate) fn render_activity(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.ensure_activity_loaded(cx);
        let month = self.activity_month();
        let body: AnyElement = match self.activity_top.clone() {
            Loadable::NotRequested | Loadable::Loading => loading_line(theme).into_any_element(),
            Loadable::Failed { message } => retry_block(
                theme,
                &message,
                "retry-activity",
                cx.listener(|this, _, _, cx| {
                    this.activity_top = Loadable::NotRequested;
                    cx.notify();
                }),
            )
            .into_any_element(),
            Loadable::Ready(top) if top.is_empty() => {
                let nothing = format!("Nothing played in {}.", month.label());
                empty_line(theme, nothing).into_any_element()
            }
            Loadable::Ready(top) => div()
                .size_full()
                .child(self.top_lists(theme, &top, &month.label(), cx))
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h(px(0.0))
            .p(theme.page_padding)
            .gap(theme.gap)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme.gap_small)
                    .child(
                        div()
                            .text_color(theme.text)
                            .type_title1()
                            .child("My activity"),
                    )
                    .child(self.month_step(theme, "activity-previous", "‹", true, cx))
                    .child(
                        div()
                            .text_color(theme.text_muted)
                            .type_caption()
                            .child(SharedString::from(month.label())),
                    )
                    .child(self.month_step(theme, "activity-next", "›", false, cx)),
            )
            .child(div().flex_1().min_h(px(0.0)).child(body))
    }

    /// One month step. Forward is inert on the current month (there is nothing later to
    /// count), and says so by dimming rather than by vanishing — a button that moves
    /// when it disappears is worse than one that does nothing.
    fn month_step(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        backwards: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let inert = !backwards && self.activity_is_current_month();
        div()
            .id(SharedString::from(id))
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .border_1()
            .border_color(theme.border)
            .text_color(if inert { theme.text_muted } else { theme.text })
            .when(!inert, |button| {
                button
                    .cursor_pointer()
                    .hover(|button| button.bg(theme.surface_hover))
            })
            .on_click(cx.listener(move |shell, _event, _window, cx| {
                if inert {
                    return;
                }
                let month = shell.activity_month();
                let next = if backwards {
                    month.previous()
                } else {
                    month.next()
                };
                shell.show_activity_month(next, cx);
            }))
            .child(label)
            .into_any_element()
    }
}
