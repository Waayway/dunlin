use app_queue::SleepMode;
use gpui::assets::IconName;
use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::{
    AnyElement, Context, Entity, IntoElement, MouseButton, MouseDownEvent, Pixels, Point,
    SharedString, Styled, Window, div, prelude::*, px,
};

use crate::app::AppShell;
use crate::components::icon::icon;
use crate::components::popup_layer::popup_layer;
use crate::components::tooltip::simple_tooltip;
use crate::sleep_state::sleep_label;
use crate::theme::Theme;

/// Width of the sleep popup: the widest row is "End of track", so it needs far less
/// than the track menu's 240px.
const SLEEP_MENU_WIDTH: Pixels = px(176.0);

/// The open sleep menu: the kit's own `PopupMenu` (built once, by `open_sleep_menu`, so
/// it survives the re-render every countdown tick causes) and where it was opened.
pub(crate) struct OpenSleepMenu {
    pub(crate) popup: Entity<PopupMenu>,
    pub(crate) position: Point<Pixels>,
}

impl AppShell {
    /// The sleep button, shared by the player bar's secondary zone and the Now Playing
    /// header: a moon, tinted with the accent while a timer is armed, that opens the
    /// preset menu. Its tooltip is the countdown itself (`sleep_label`), so hovering it
    /// answers "how long have I got" without a page to go to.
    pub(crate) fn sleep_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        filled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let armed = self.sleep.is_armed();
        let label = sleep_label(self.sleep.mode(), self.sleep_remaining());
        let color = if armed { theme.accent_text } else { theme.text };
        div()
            .id(SharedString::from(id))
            .w(theme.icon_button_size)
            .h(theme.icon_button_size)
            .rounded(theme.radius_small)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(armed, |button| button.bg(theme.accent))
            // The player bar's own buttons sit on `surface_active`; the Now Playing
            // header's are bare over the cover wash (`filled` picks which).
            .when(!armed && filled, |button| button.bg(theme.surface_active))
            .when(!armed, |button| {
                button.hover(|button| button.bg(theme.surface_hover))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_sleep_menu(event.position, window, cx);
                }),
            )
            .child(icon(IconName::Moon, theme.icon_size, color))
            .tooltip(simple_tooltip(label))
    }

    /// The countdown as text, for the places with room for it (the Now Playing header,
    /// and the player bar at its widest tier). Nothing when no timer is armed.
    pub(crate) fn sleep_readout(&self, theme: &Theme) -> Option<impl IntoElement + use<>> {
        let remaining = self.sleep_remaining()?;
        Some(
            div()
                .whitespace_nowrap()
                .text_color(theme.text_muted)
                .child(crate::sleep_state::clock_label(remaining)),
        )
    }

    /// Builds the preset menu: "Off" (only worth offering while a timer is armed), then
    /// `SleepMode::PRESETS`, with a check mark on the armed one — the kit's own
    /// `PopupMenuItem::checked`, the same rows and hover behaviour as the track menu.
    pub(crate) fn open_sleep_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Only one popup at a time: opening this closes a track menu left open behind it.
        self.menu = None;
        let shell = cx.entity();
        let armed = self.sleep.mode();

        let popup = PopupMenu::build(window, cx, move |mut menu, _window, _cx| {
            menu = menu
                .item(PopupMenuItem::label("Sleep timer"))
                .separator()
                .item(sleep_item(&shell, None, armed.is_none()));
            for mode in SleepMode::PRESETS {
                menu = menu.item(sleep_item(&shell, Some(mode), armed == Some(mode)));
            }
            menu
        });

        self.sleep_menu = Some(OpenSleepMenu { popup, position });
        cx.notify();
    }

    pub(crate) fn close_sleep_menu(&mut self, cx: &mut Context<Self>) {
        self.sleep_menu = None;
        cx.notify();
    }

    /// Picking a row: a preset arms (or re-arms) the timer, "Off" cancels it.
    fn pick_sleep_mode(&mut self, mode: Option<SleepMode>, cx: &mut Context<Self>) {
        match mode {
            Some(mode) => self.arm_sleep_timer(mode, cx),
            None => self.cancel_sleep_timer(cx),
        }
        self.close_sleep_menu(cx);
    }

    pub(crate) fn render_sleep_menu(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.sleep_menu.as_ref()?;
        let (popup, anchor) = (menu.popup.clone(), menu.position);
        Some(popup_layer(
            "sleep-menu-backdrop",
            SLEEP_MENU_WIDTH,
            anchor,
            popup,
            |shell, cx| shell.close_sleep_menu(cx),
            window,
            cx,
        ))
    }
}

/// One menu row: a preset, or `None` for the "Off" row.
fn sleep_item(shell: &Entity<AppShell>, mode: Option<SleepMode>, checked: bool) -> PopupMenuItem {
    let shell = shell.clone();
    let label = mode.map_or_else(|| "Off".to_string(), SleepMode::label);
    PopupMenuItem::new(label)
        .checked(checked)
        .on_click(move |_event, _window, cx| {
            shell.update(cx, |shell, cx| shell.pick_sleep_mode(mode, cx));
        })
}
