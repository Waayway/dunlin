use std::rc::Rc;

use gpui::component::WindowExt as _;
use gpui::component::button::Button;
use gpui::component::notification::Notification;
use gpui::{Context, Window};

use crate::app::AppShell;

/// What an undo toast's action button runs (see `AppShell::show_undo_toast`).
type UndoAction = Rc<dyn Fn(&mut AppShell, &mut Context<AppShell>)>;

/// A result the user should be told about once, queued for the kit's notification layer
/// (the same toast "Added to queue" uses, see `components/context_menu.rs`).
///
/// Pushing a notification needs a real `&mut Window`, and the places that *find out*
/// about a result — a `cx.spawn` callback that has just awaited a library call, a
/// retrying background load — are exactly the places gpui hands no window. So they queue
/// the line here and `Render::render`, the one method that always has the window, hands
/// the queue to the kit. One mechanism, and no reaching back for a window handle: phase 6b
/// found that re-entering a window that is already being updated is silently inert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Toast {
    pub(crate) text: String,
    pub(crate) kind: ToastKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToastKind {
    Error,
    Success,
}

impl AppShell {
    /// Queues `text` as an error toast. Deliberately not deduplicated: two refused likes
    /// are two pieces of news, and the kit stacks and auto-hides them itself.
    pub(crate) fn show_error_toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.toasts.push(Toast {
            text: text.into(),
            kind: ToastKind::Error,
        });
        cx.notify();
    }

    /// Queues `text` as a success toast (D-28's "New playlist" case: creating one is a
    /// network round trip, so the confirmation can only land back here, not at the click
    /// that opened the dialog).
    pub(crate) fn show_success_toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.toasts.push(Toast {
            text: text.into(),
            kind: ToastKind::Success,
        });
        cx.notify();
    }

    /// A toast with an Undo action that reverses whatever just happened (D-28, D-31):
    /// unlike every plain toast above, a notification with an action does not autohide
    /// on its own, so the row/curve staying changed is not the only way back from a
    /// slip of the finger. Needs a real `&mut Window` to push (see [`Toast`]'s doc), so
    /// — unlike the queued ones above — this only works where the caller already has
    /// one, which every call site so far does.
    pub(crate) fn show_undo_toast(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        message: impl Into<String>,
        undo: impl Fn(&mut AppShell, &mut Context<AppShell>) + 'static,
    ) {
        let shell = cx.entity();
        let undo: UndoAction = Rc::new(undo);
        window.push_notification(
            Notification::success(message.into()).action(move |_notification, _window, _cx| {
                let shell = shell.clone();
                let undo = undo.clone();
                Button::new("undo-toast-action").label("Undo").on_click(
                    move |_event, _window, cx| {
                        let undo = undo.clone();
                        shell.update(cx, move |shell, cx| undo(shell, cx));
                    },
                )
            }),
            cx,
        );
    }

    /// Hands every queued toast to the kit and empties the queue. Called from `render`.
    pub(crate) fn flush_toasts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.toasts.is_empty() {
            return;
        }
        for toast in std::mem::take(&mut self.toasts) {
            let notification = match toast.kind {
                ToastKind::Error => Notification::error(toast.text),
                ToastKind::Success => Notification::success(toast.text),
            };
            window.push_notification(notification, cx);
        }
    }
}
