use app_core::PlaybackSpeed;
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
use crate::player_bar_state::PlayerBarAction;
use crate::theme::Theme;

/// Width of the speed popup: the widest rows are "Playback speed" and the −/+ pair, which
/// still need less than the track menu's 240px.
const SPEED_MENU_WIDTH: Pixels = px(192.0);

/// The open speed menu: the kit's own `PopupMenu` and where it was opened — the same pair
/// (and the same reasoning about surviving a re-render) as
/// [`crate::components::sleep_menu::OpenSleepMenu`].
pub(crate) struct OpenSpeedMenu {
    pub(crate) popup: Entity<PopupMenu>,
    pub(crate) position: Point<Pixels>,
}

impl AppShell {
    /// The speed button, shared by the player bar's secondary zone and the Now Playing
    /// header: a gauge, tinted with the accent while the speed is anything but normal,
    /// that opens the preset menu. Its tooltip names the speed, so hovering it answers
    /// "why does this sound off" without a page to go to.
    pub(crate) fn speed_button(
        &mut self,
        theme: &Theme,
        id: &'static str,
        filled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let speed = self.playback_speed();
        let changed = !speed.is_normal();
        let color = if changed {
            theme.accent_text
        } else {
            theme.text
        };
        div()
            .id(SharedString::from(id))
            .w(theme.icon_button_size)
            .h(theme.icon_button_size)
            .rounded(theme.radius_small)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(changed, |button| button.bg(theme.accent))
            // The player bar's own buttons sit on `surface_active`; the Now Playing
            // header's are bare over the cover wash (`filled` picks which) — exactly as
            // the sleep button does.
            .when(!changed && filled, |button| button.bg(theme.surface_active))
            .when(!changed, |button| {
                button.hover(|button| button.bg(theme.surface_hover))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_speed_menu(event.position, window, cx);
                }),
            )
            .child(icon(IconName::Gauge, theme.icon_size, color))
            .tooltip(simple_tooltip(speed_label(speed)))
    }

    /// The speed as text, for the places with room for it (the Now Playing header, and
    /// the player bar at its widest tier). Nothing at all at normal speed: a `1x` badge
    /// permanently on the bar would be noise.
    pub(crate) fn speed_readout(&self, theme: &Theme) -> Option<impl IntoElement + use<>> {
        let speed = self.playback_speed();
        (!speed.is_normal()).then(|| {
            // `accent`, not `accent_text`: this text sits on the ordinary background,
            // where `accent_text` (which is only ever legible *on* the accent fill) would
            // be all but invisible. The accent itself says "this is not the default"
            // without shouting, and matches the tinted button beside it.
            div()
                .whitespace_nowrap()
                .text_color(theme.accent)
                .child(speed.label())
        })
    }

    /// The speed the player is running at. Read from the player rather than kept in the
    /// shell: it is playback state, so an MPRIS client's `Rate` set shows up here too.
    pub(crate) fn playback_speed(&self) -> PlaybackSpeed {
        self.services.player.state().speed
    }

    /// Builds the preset menu: `PlaybackSpeed::PRESETS` with a check mark on the one in
    /// use, then the −/+ pair that walks the full 0.05 grid between them. The kit's own
    /// `PopupMenuItem::checked`, the same rows and hover behaviour as the sleep menu.
    pub(crate) fn open_speed_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Only one popup at a time: opening this closes anything left open behind it.
        self.menu = None;
        self.sleep_menu = None;
        let shell = cx.entity();
        let speed = self.playback_speed();

        let popup = PopupMenu::build(window, cx, move |mut menu, _window, _cx| {
            menu = menu
                .item(PopupMenuItem::label("Playback speed"))
                .separator();
            for preset in PlaybackSpeed::PRESETS {
                menu = menu.item(speed_item(&shell, preset.label(), preset, preset == speed));
            }
            menu = menu.separator();
            // Stepping rows rather than a slider: the popup is built once (so a check
            // mark could not follow a live change anyway), and one step is one press.
            menu = menu.item(speed_item(
                &shell,
                "Slower (−0.05)".to_string(),
                speed.stepped(-1),
                false,
            ));
            menu.item(speed_item(
                &shell,
                "Faster (+0.05)".to_string(),
                speed.stepped(1),
                false,
            ))
        });

        self.speed_menu = Some(OpenSpeedMenu { popup, position });
        cx.notify();
    }

    pub(crate) fn close_speed_menu(&mut self, cx: &mut Context<Self>) {
        self.speed_menu = None;
        cx.notify();
    }

    /// Picking a row: set that speed and close. Through the same `dispatch_player_action`
    /// path as every other transport control, so it is one background step and never a
    /// blocking call on the UI thread.
    fn pick_speed(&mut self, speed: PlaybackSpeed, cx: &mut Context<Self>) {
        self.dispatch_player_action(PlayerBarAction::SetSpeed(speed), cx);
        self.close_speed_menu(cx);
    }

    pub(crate) fn render_speed_menu(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.speed_menu.as_ref()?;
        let (popup, anchor) = (menu.popup.clone(), menu.position);
        Some(popup_layer(
            "speed-menu-backdrop",
            SPEED_MENU_WIDTH,
            anchor,
            popup,
            |shell, cx| shell.close_speed_menu(cx),
            window,
            cx,
        ))
    }
}

/// One menu row: the speed it sets, and whether it is the one in use.
fn speed_item(
    shell: &Entity<AppShell>,
    label: String,
    speed: PlaybackSpeed,
    checked: bool,
) -> PopupMenuItem {
    let shell = shell.clone();
    PopupMenuItem::new(label)
        .checked(checked)
        .on_click(move |_event, _window, cx| {
            shell.update(cx, |shell, cx| shell.pick_speed(speed, cx));
        })
}

/// The speed button's tooltip: normal speed says what the button is *for*, anything else
/// says what it is doing — the same shape as `sleep_state::sleep_label`.
pub(crate) fn speed_label(speed: PlaybackSpeed) -> String {
    if speed.is_normal() {
        "Playback speed".to_string()
    } else {
        format!("Playing at {}", speed.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_names_the_speed_only_when_it_is_not_the_normal_one() {
        assert_eq!(speed_label(PlaybackSpeed::NORMAL), "Playback speed");
        assert_eq!(speed_label(PlaybackSpeed::MAX), "Playing at 2x");
        assert_eq!(speed_label(PlaybackSpeed::MIN), "Playing at 0.5x");
        assert_eq!(
            speed_label(PlaybackSpeed::from_f32(1.25)),
            "Playing at 1.25x"
        );
    }
}
