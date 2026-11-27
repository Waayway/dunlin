use gpui::{App, Application, Context, Render, Window, WindowOptions, div, prelude::*};
use gpui_platform::current_platform;

struct EmptyWindow;

impl Render for EmptyWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn main() {
    Application::with_platform(current_platform(false)).run(|cx: &mut App| {
        if let Err(err) = cx.open_window(WindowOptions::default(), |_window, cx| {
            cx.new(|_cx| EmptyWindow)
        }) {
            eprintln!("failed to open window: {err}");
            cx.quit();
        }
    });
}
