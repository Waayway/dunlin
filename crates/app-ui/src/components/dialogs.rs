use gpui::component::input::{Escape, Input};
use gpui::{
    AnyElement, Context, Focusable, IntoElement, SharedString, Styled, Window, div, prelude::*, px,
};

use crate::app::AppShell;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

/// Both of the shell's small modal panels: the new-playlist name box and the
/// before-you-delete confirmation. They share one centred-overlay shape so a second
/// dialog never has to reinvent it.
impl AppShell {
    pub(crate) fn render_dialogs(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.new_playlist.is_some() {
            return Some(self.render_new_playlist_dialog(theme, window, cx));
        }
        if let Some((_, name)) = self.pending_delete.clone() {
            return Some(self.render_delete_dialog(theme, name, cx));
        }
        if self.pending_history_clear {
            return Some(self.render_clear_history_dialog(theme, cx));
        }
        if self.pending_sign_out {
            return Some(self.render_sign_out_dialog(theme, cx));
        }
        if self.keyboard.pending.is_some() {
            return Some(self.render_rebind_dialog(theme, cx));
        }
        None
    }

    /// The fourth dialog: a shortcut the user pressed that another action already runs.
    ///
    /// A question rather than a silent swap, because the cost is not obvious from the row
    /// they are looking at: the other action ends up with no shortcut at all, and this is
    /// where it says so by name.
    fn render_rebind_dialog(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let Some(pending) = self.keyboard.pending else {
            return div().into_any_element();
        };
        let rebound = app_actions::find(pending.id).map(|action| action.label);
        let holder = app_actions::find(pending.holder).map(|action| action.label);
        let body = vec![
            div()
                .text_color(theme.text_muted)
                .type_body()
                .child(format!(
                    "{} already uses {}. Giving it to {} leaves {} with no shortcut.",
                    holder.unwrap_or("Another action"),
                    pending.chord,
                    rebound.unwrap_or("this action"),
                    holder.unwrap_or("it"),
                ))
                .into_any_element(),
        ];
        let buttons = vec![
            self.dialog_button(theme, "rebind-cancel", "Cancel", false, cx)
                .into_any_element(),
            self.dialog_button(theme, "rebind-replace", "Replace", true, cx)
                .into_any_element(),
        ];
        dialog_frame(theme, "This shortcut is taken", body, buttons)
    }

    /// The third dialog, on the same shared frame: clearing the local play history.
    fn render_clear_history_dialog(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let body = vec![
            div()
                .text_color(theme.text_muted)
                .type_body()
                .child(
                    "This deletes every play recorded on this computer. Nothing is removed \
                     from your TIDAL account, and it cannot be undone.",
                )
                .into_any_element(),
        ];
        let buttons = vec![
            self.dialog_button(theme, "clear-history-cancel", "Cancel", false, cx)
                .into_any_element(),
            self.dialog_button(theme, "clear-history-confirm", "Clear", true, cx)
                .into_any_element(),
        ];
        dialog_frame(theme, "Clear play history?", body, buttons)
    }

    /// Sign out (Settings > Account, D-5): the TIDAL account itself is untouched, but
    /// this is still destructive on this computer, so it gets the same confirm every
    /// other "clears something you cannot get back" action does.
    fn render_sign_out_dialog(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let body = vec![
            div()
                .text_color(theme.text_muted)
                .type_body()
                .child(
                    "This removes the tracks saved for offline listening on this computer \
                     and clears the queue. Your TIDAL account is not affected.",
                )
                .into_any_element(),
        ];
        let buttons = vec![
            self.dialog_button(theme, "sign-out-cancel", "Cancel", false, cx)
                .into_any_element(),
            self.dialog_button(theme, "sign-out-confirm", "Sign out", true, cx)
                .into_any_element(),
        ];
        dialog_frame(theme, "Sign out?", body, buttons)
    }

    fn render_new_playlist_dialog(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let track_count = self
            .new_playlist
            .as_ref()
            .map(|draft| draft.tracks.len())
            .unwrap_or(0);
        // The box is the one place keystrokes should go while the dialog is open.
        self.inputs
            .new_playlist
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);

        let body = vec![
            div()
                .text_color(theme.text_muted)
                .type_body()
                .child(if track_count == 0 {
                    "Empty to start with.".to_string()
                } else {
                    format!("{track_count} track(s) will be added.")
                })
                .into_any_element(),
            Input::new(&self.inputs.new_playlist).into_any_element(),
        ];
        let buttons = vec![
            self.dialog_button(theme, "new-playlist-cancel", "Cancel", false, cx)
                .into_any_element(),
            self.dialog_button(theme, "new-playlist-create", "Create", true, cx)
                .into_any_element(),
        ];
        let frame = dialog_frame(theme, "New playlist", body, buttons);
        // The kit's `InputState` has no "Cancelled" event of its own (unlike our old,
        // deleted `TextInput`): an `Escape` with nothing to clean/unmark just
        // propagates past it, so this is where it lands instead.
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_action(cx.listener(|this, _: &Escape, _window, cx| {
                this.cancel_new_playlist(cx);
            }))
            .child(frame)
            .into_any_element()
    }

    fn render_delete_dialog(
        &mut self,
        theme: &Theme,
        playlist_name: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = vec![
            div()
                .text_color(theme.text_muted)
                .type_body()
                .child(format!(
                    "This deletes \"{playlist_name}\" from your TIDAL account. It cannot be undone."
                ))
                .into_any_element(),
        ];
        let buttons = vec![
            self.dialog_button(theme, "delete-cancel", "Cancel", false, cx)
                .into_any_element(),
            self.dialog_button(theme, "delete-confirm", "Delete", true, cx)
                .into_any_element(),
        ];
        dialog_frame(theme, "Delete playlist?", body, buttons)
    }

    fn dialog_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        primary: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id(SharedString::from(id))
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(if primary {
                theme.accent
            } else {
                theme.surface_active
            })
            .text_color(if primary {
                theme.accent_text
            } else {
                theme.text
            })
            .type_body()
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| match id {
                "new-playlist-create" => this.submit_new_playlist(cx),
                "new-playlist-cancel" => this.cancel_new_playlist(cx),
                "delete-confirm" => this.confirm_delete_playlist(cx),
                "clear-history-confirm" => this.confirm_clear_history(cx),
                "clear-history-cancel" => this.cancel_clear_history(cx),
                "sign-out-confirm" => this.confirm_sign_out(cx),
                "sign-out-cancel" => this.cancel_sign_out(cx),
                "rebind-replace" => this.confirm_pending_rebind(cx),
                "rebind-cancel" => this.dismiss_pending_rebind(cx),
                _ => this.cancel_delete_playlist(cx),
            }))
            .child(label)
    }
}

/// The shared centred-overlay shape, so a third dialog does not have to reinvent it.
fn dialog_frame(
    theme: &Theme,
    heading: &'static str,
    body: Vec<AnyElement>,
    buttons: Vec<AnyElement>,
) -> AnyElement {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(360.0))
                .flex()
                .flex_col()
                .gap(theme.gap)
                .p(theme.padding)
                .rounded(theme.radius_lg)
                .bg(theme.surface)
                .border_1()
                .border_color(theme.border)
                .child(div().text_color(theme.text).type_title3().child(heading))
                .children(body)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .gap(theme.gap_small)
                        .children(buttons),
                ),
        )
        .into_any_element()
}
