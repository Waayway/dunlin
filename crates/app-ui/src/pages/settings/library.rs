use gpui::{Context, IntoElement};

use crate::app::AppShell;
use crate::theme::Theme;

use super::{section, setting_row, toggle_row};

impl AppShell {
    pub(crate) fn settings_library(
        &mut self,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let restore = self.settings.current().restore_queue;
        section(
            theme,
            "Library",
            vec![setting_row(
                theme,
                "Restore the queue on start",
                Some(
                    "Come back to the queue you closed the app with, paused where you left it."
                        .into(),
                ),
                toggle_row(
                    theme,
                    "restore-queue",
                    restore,
                    cx.listener(move |shell, _event, _window, cx| {
                        shell.edit_settings(|settings| settings.restore_queue = !restore, cx);
                        // Turning it off should also drop what is already saved, rather
                        // than leaving a queue on disk that will never be read.
                        if restore {
                            let _ = shell.settings.clear_queue();
                        }
                    }),
                ),
            )],
        )
    }
}
