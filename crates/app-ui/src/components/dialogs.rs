use gpui::{AnyElement, Context, IntoElement, SharedString, Styled, Window, div, prelude::*, px};

use crate::app::AppShell;
use crate::theme::Theme;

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
        if let Some(playlist) = self.pending_delete.clone() {
            return Some(self.render_delete_dialog(theme, playlist.as_str().to_string(), cx));
        }
        if self.pending_history_clear {
            return Some(self.render_clear_history_dialog(theme, cx));
        }
        None
    }

    /// The third dialog, on the same shared frame: clearing the local play history.
    fn render_clear_history_dialog(&mut self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let body = vec![
            div()
                .text_color(theme.text_muted)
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

    fn render_new_playlist_dialog(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = self
            .new_playlist
            .as_ref()
            .map(|draft| draft.title.clone())
            .unwrap_or_default();
        let track_count = self
            .new_playlist
            .as_ref()
            .map(|draft| draft.tracks.len())
            .unwrap_or(0);
        // The box is the one place keystrokes should go while the dialog is open.
        self.new_playlist_focus.focus(window, cx);

        let body = vec![
            div()
                .text_color(theme.text_muted)
                .child(if track_count == 0 {
                    "Empty to start with.".to_string()
                } else {
                    format!("{track_count} track(s) will be added.")
                })
                .into_any_element(),
            self.text_box(theme, "new-playlist-name", &title, cx)
                .into_any_element(),
        ];
        let buttons = vec![
            self.dialog_button(theme, "new-playlist-cancel", "Cancel", false, cx)
                .into_any_element(),
            self.dialog_button(theme, "new-playlist-create", "Create", true, cx)
                .into_any_element(),
        ];
        dialog_frame(theme, "New playlist", body, buttons)
    }

    fn render_delete_dialog(
        &mut self,
        theme: &Theme,
        playlist: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = vec![
            div()
                .text_color(theme.text_muted)
                .child(format!(
                    "This deletes {playlist} from your TIDAL account. It cannot be undone."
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

    /// A one-line text box over the same key handling the search box uses
    /// (`paste::apply_key`), so typing, backspace and paste behave the same everywhere
    /// instead of each input growing its own rules.
    fn text_box(
        &mut self,
        theme: &Theme,
        id: &'static str,
        value: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shown = if value.is_empty() {
            "Playlist name".to_string()
        } else {
            value.to_string()
        };
        let muted = value.is_empty();
        div()
            .id(SharedString::from(id))
            .track_focus(&self.new_playlist_focus)
            .w_full()
            .px(theme.gap_small)
            .py(theme.gap_small)
            .rounded(theme.radius_small)
            .bg(theme.background)
            .border_1()
            .border_color(theme.border_focus)
            .text_color(if muted { theme.text_muted } else { theme.text })
            .on_key_down(
                cx.listener(|this, event: &gpui::KeyDownEvent, _window, cx| {
                    let clipboard = crate::paste::is_paste(&event.keystroke)
                        .then(|| cx.read_from_clipboard().and_then(|item| item.text()))
                        .flatten();
                    this.handle_new_playlist_key(event, clipboard, cx);
                }),
            )
            .child(shown)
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
            .hover(|row| row.bg(theme.surface_hover))
            .on_click(cx.listener(move |this, _event, _window, cx| match id {
                "new-playlist-create" => this.submit_new_playlist(cx),
                "new-playlist-cancel" => this.cancel_new_playlist(cx),
                "delete-confirm" => this.confirm_delete_playlist(cx),
                "clear-history-confirm" => this.confirm_clear_history(cx),
                "clear-history-cancel" => this.cancel_clear_history(cx),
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
                .rounded(theme.radius)
                .bg(theme.surface)
                .border_1()
                .border_color(theme.border)
                .child(div().text_color(theme.text).child(heading))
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
