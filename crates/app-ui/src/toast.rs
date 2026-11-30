use gpui::component::WindowExt as _;
use gpui::component::notification::Notification;
use gpui::{Context, Window};

use crate::app::AppShell;

/// A failure the user should be told about once, queued for the kit's notification layer
/// (the same toast "Added to queue" uses, see `components/context_menu.rs`).
///
/// Pushing a notification needs a real `&mut Window`, and the places that *find out*
/// about a failure — a `cx.spawn` callback that has just awaited a library call, a
/// retrying background load — are exactly the places gpui hands no window. So they queue
/// the line here and `Render::render`, the one method that always has the window, hands
/// the queue to the kit. One mechanism, and no reaching back for a window handle: phase 6b
/// found that re-entering a window that is already being updated is silently inert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Toast {
    pub(crate) text: String,
}

impl AppShell {
    /// Queues `text` as an error toast. Deliberately not deduplicated: two refused likes
    /// are two pieces of news, and the kit stacks and auto-hides them itself.
    pub(crate) fn show_error_toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.toasts.push(Toast { text: text.into() });
        cx.notify();
    }

    /// Hands every queued toast to the kit and empties the queue. Called from `render`.
    pub(crate) fn flush_toasts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.toasts.is_empty() {
            return;
        }
        for toast in std::mem::take(&mut self.toasts) {
            window.push_notification(Notification::error(toast.text), cx);
        }
    }
}
