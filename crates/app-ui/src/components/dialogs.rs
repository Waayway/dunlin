use gpui::component::input::{Escape, Input};
use gpui::{
    AnyElement, Context, FocusHandle, Focusable, IntoElement, SharedString, Styled, Window, div,
    prelude::*, px,
};

use crate::app::AppShell;
use crate::text::plural;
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
        // None of the three below carries a text box of its own to focus, unlike the
        // new-playlist dialog above (which focuses its input instead) — without moving
        // focus here, `Escape` would have nothing inside the dialog to bubble up from,
        // since the window's focus stays wherever it was on the page behind it (D-19).
        if let Some((_, name)) = self.pending_delete.clone() {
            self.dialog_focus.focus(window, cx);
            return Some(self.render_delete_dialog(theme, name, cx));
        }
        if self.pending_history_clear {
            self.dialog_focus.focus(window, cx);
            return Some(self.render_clear_history_dialog(theme, cx));
        }
        if self.pending_sign_out {
            self.dialog_focus.focus(window, cx);
            return Some(self.render_sign_out_dialog(theme, cx));
        }
        if self.keyboard.pending.is_some() {
            self.dialog_focus.focus(window, cx);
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
            self.dialog_button(
                theme,
                "rebind-cancel",
                "Cancel",
                DialogButtonTone::Neutral,
                cx,
            )
            .into_any_element(),
            self.dialog_button(
                theme,
                "rebind-replace",
                "Replace",
                DialogButtonTone::Primary,
                cx,
            )
            .into_any_element(),
        ];
        dialog_frame(
            theme,
            "This shortcut is taken",
            body,
            buttons,
            &self.dialog_focus,
            |this, cx| this.dismiss_pending_rebind(cx),
            cx,
        )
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
            self.dialog_button(
                theme,
                "clear-history-cancel",
                "Cancel",
                DialogButtonTone::Neutral,
                cx,
            )
            .into_any_element(),
            self.dialog_button(
                theme,
                "clear-history-confirm",
                "Clear",
                DialogButtonTone::Danger,
                cx,
            )
            .into_any_element(),
        ];
        dialog_frame(
            theme,
            "Clear play history?",
            body,
            buttons,
            &self.dialog_focus,
            |this, cx| this.cancel_clear_history(cx),
            cx,
        )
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
            self.dialog_button(
                theme,
                "sign-out-cancel",
                "Cancel",
                DialogButtonTone::Neutral,
                cx,
            )
            .into_any_element(),
            self.dialog_button(
                theme,
                "sign-out-confirm",
                "Sign out",
                DialogButtonTone::Danger,
                cx,
            )
            .into_any_element(),
        ];
        dialog_frame(
            theme,
            "Sign out?",
            body,
            buttons,
            &self.dialog_focus,
            |this, cx| this.cancel_sign_out(cx),
            cx,
        )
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
                    format!("{} will be added.", plural(track_count, "track"))
                })
                .into_any_element(),
            Input::new(&self.inputs.new_playlist).into_any_element(),
        ];
        let buttons = vec![
            self.dialog_button(
                theme,
                "new-playlist-cancel",
                "Cancel",
                DialogButtonTone::Neutral,
                cx,
            )
            .into_any_element(),
            self.dialog_button(
                theme,
                "new-playlist-create",
                "Create",
                DialogButtonTone::Primary,
                cx,
            )
            .into_any_element(),
        ];
        dialog_frame(
            theme,
            "New playlist",
            body,
            buttons,
            &self.dialog_focus,
            |this, cx| this.cancel_new_playlist(cx),
            cx,
        )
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
            self.dialog_button(
                theme,
                "delete-cancel",
                "Cancel",
                DialogButtonTone::Neutral,
                cx,
            )
            .into_any_element(),
            self.dialog_button(
                theme,
                "delete-confirm",
                "Delete",
                DialogButtonTone::Danger,
                cx,
            )
            .into_any_element(),
        ];
        dialog_frame(
            theme,
            "Delete playlist?",
            body,
            buttons,
            &self.dialog_focus,
            |this, cx| this.cancel_delete_playlist(cx),
            cx,
        )
    }

    fn dialog_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        label: &'static str,
        tone: DialogButtonTone,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (bg, text_color) = match tone {
            DialogButtonTone::Neutral => (theme.surface_active, theme.text),
            DialogButtonTone::Primary => (theme.accent, theme.accent_text),
            // A destructive confirm (Delete, Clear, Sign out) reads as danger rather
            // than as the same accent an ordinary "Create"/"Replace" confirm uses.
            DialogButtonTone::Danger => (theme.danger, theme.accent_text),
        };
        div()
            .id(SharedString::from(id))
            .px(theme.gap)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .cursor_pointer()
            .bg(bg)
            .text_color(text_color)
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

/// A dialog's own emphasis: `Neutral` (Cancel, everywhere), `Primary` for a confirm
/// that only moves something forward (Create, Replace), `Danger` for one that destroys
/// something on confirm (Delete, Clear, Sign out) — D-19 asked these off the accent
/// colour, which otherwise looks identical to an ordinary confirm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialogButtonTone {
    Neutral,
    Primary,
    Danger,
}

/// The shared centred-overlay shape, so a second dialog never has to reinvent it:
/// `.occlude()` so a click on the scrim (or anywhere outside the card) never reaches the
/// page underneath, and `on_escape` so every dialog closes the same way a click on
/// "Cancel" would (D-19 — before this, only the new-playlist dialog had its own
/// one-off `Escape` handler). `.track_focus` is what makes that handler reachable at
/// all: gpui dispatches an action from the window's *currently focused* node upward,
/// so without this the scrim's `on_action` would only ever fire for the one dialog
/// (new-playlist) whose own input happens to carry focus inside it.
fn dialog_frame(
    theme: &Theme,
    heading: &'static str,
    body: Vec<AnyElement>,
    buttons: Vec<AnyElement>,
    focus: &FocusHandle,
    on_escape: impl Fn(&mut AppShell, &mut Context<AppShell>) + 'static,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    div()
        .id("dialog-scrim")
        .track_focus(focus)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .bg(theme.scrim)
        .flex()
        .items_center()
        .justify_center()
        .on_action(cx.listener(move |this, _: &Escape, _window, cx| on_escape(this, cx)))
        .child(
            div()
                .id("dialog-card")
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use app_settings::{MemoryStore, SettingsHub};
    use gpui::base::Root;
    use gpui::component::input::Escape;
    use gpui::{Entity, TestAppContext, WindowAppearance};

    use super::*;

    fn shell(cx: &mut TestAppContext) -> Entity<AppShell> {
        cx.update(|cx| {
            gpui::init(cx);
            crate::theme::set_theme(cx, crate::theme::Theme::dark());
        });
        let services = app_fakes::services();
        let settings = Arc::new(SettingsHub::load(Box::new(MemoryStore::new())));
        let mut built = None;
        cx.add_window_view(|window, cx| {
            let shell = cx.new(|cx| {
                AppShell::new(
                    services,
                    settings,
                    WindowAppearance::Dark,
                    None,
                    None,
                    window,
                    cx,
                )
            });
            built = Some(shell.clone());
            Root::new(shell, window, cx)
        });
        built.expect("the shell entity")
    }

    /// D-19: before `render_dialogs` moved focus into the scrim, `Escape` had nothing
    /// inside a dialog with no text box of its own (every one but new-playlist) to
    /// bubble up from — the window's focus stayed wherever it was on the page behind
    /// it, and the dialog's own `on_action::<Escape>` was never reached. Clearing
    /// history is the representative case: it opens with nothing focused at all.
    #[gpui::test]
    async fn escape_closes_the_clear_history_dialog(cx: &mut TestAppContext) {
        let shell = shell(cx);
        shell.update(cx, |shell, cx| shell.ask_clear_history(cx));
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| assert!(shell.pending_history_clear));

        let window = cx.update(|cx| cx.windows().first().copied().expect("a window"));
        cx.dispatch_action(window, Escape);
        cx.run_until_parked();

        shell.read_with(cx, |shell, _| {
            assert!(
                !shell.pending_history_clear,
                "Escape did not reach the dialog"
            );
        });
    }

    /// The same mechanism guards the sign-out dialog (D-5), which is just as reachable
    /// with nothing else on the page ever having been focused first.
    #[gpui::test]
    async fn escape_closes_the_sign_out_dialog(cx: &mut TestAppContext) {
        let shell = shell(cx);
        shell.update(cx, |shell, cx| shell.ask_sign_out(cx));
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| assert!(shell.pending_sign_out));

        let window = cx.update(|cx| cx.windows().first().copied().expect("a window"));
        cx.dispatch_action(window, Escape);
        cx.run_until_parked();

        shell.read_with(cx, |shell, _| {
            assert!(!shell.pending_sign_out, "Escape did not reach the dialog");
        });
    }
}
