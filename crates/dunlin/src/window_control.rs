//! MPRIS's `Raise` and `Quit`, delivered to the gpui window.

use std::sync::Arc;

use app_ui::AppShell;
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::StreamExt;
use gpui::{App, WindowHandle};
use integrations::WindowControl;

/// What a desktop widget asked the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRequest {
    /// `org.mpris.MediaPlayer2.Raise`: bring the window to the front.
    Raise,
    /// `org.mpris.MediaPlayer2.Quit`.
    Quit,
}

/// An `integrations::WindowControl` that only sends a message.
///
/// It has to: `raise()` is called on the MPRIS D-Bus thread, and gpui's `App` may only be
/// touched on the main thread. An `UnboundedSender` can be used from any thread without an
/// executor, so the bus thread never blocks on the UI, and the pump installed by
/// [`serve`] does the actual window work on the main thread — the same
/// thread-to-foreground shape `app-ui`'s `player_watch` and `settings_watch` use.
pub struct ChannelWindowControl {
    requests: UnboundedSender<WindowRequest>,
}

impl WindowControl for ChannelWindowControl {
    fn raise(&self) {
        self.send(WindowRequest::Raise);
    }

    fn quit(&self) {
        self.send(WindowRequest::Quit);
    }
}

impl ChannelWindowControl {
    fn send(&self, request: WindowRequest) {
        // The receiver is gone only while the app is shutting down, which is exactly when
        // dropping the request is right.
        if self.requests.unbounded_send(request).is_err() {
            tracing::debug!(?request, "no window to deliver an MPRIS request to");
        }
    }
}

/// The control to hand to `integrations`, and the receiver to hand to [`serve`].
pub fn channel() -> (Arc<ChannelWindowControl>, UnboundedReceiver<WindowRequest>) {
    let (requests, receiver) = unbounded();
    (Arc::new(ChannelWindowControl { requests }), receiver)
}

/// Runs the requests on the main thread for as long as the app lives.
pub fn serve(
    mut requests: UnboundedReceiver<WindowRequest>,
    window: WindowHandle<AppShell>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        while let Some(request) = requests.next().await {
            match request {
                WindowRequest::Raise => {
                    if let Err(err) = window.update(cx, |_, window, _| window.activate_window()) {
                        tracing::debug!(%err, "could not raise the window");
                    }
                }
                WindowRequest::Quit => cx.update(|cx| cx.quit()),
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raise_and_quit_arrive_in_order() {
        let (control, mut requests) = channel();
        control.raise();
        control.quit();

        assert_eq!(requests.try_recv().unwrap(), WindowRequest::Raise);
        assert_eq!(requests.try_recv().unwrap(), WindowRequest::Quit);
    }

    #[test]
    fn a_request_with_no_window_left_is_dropped_rather_than_a_panic() {
        let (control, requests) = channel();
        drop(requests);
        control.raise();
        control.quit();
    }
}
