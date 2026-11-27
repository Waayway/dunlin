use app_ui::{AppShell, Theme};
use gpui::{App, AppContext, Application, Focusable, WindowOptions};
use gpui_platform::current_platform;

fn main() {
    Application::with_platform(current_platform(false)).run(|cx: &mut App| {
        cx.set_global(Theme::default());

        let window = cx.open_window(WindowOptions::default(), |window, cx| {
            let shell = cx.new(|cx| AppShell::new(app_fakes::services(), cx));
            let focus_handle = shell.read(cx).focus_handle(cx);
            window.focus(&focus_handle, cx);
            shell
        });

        if let Err(err) = window {
            eprintln!("failed to open window: {err}");
            cx.quit();
        }
    });
}
