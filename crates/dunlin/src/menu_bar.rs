//! The application menu bar: on macOS the one in the screen's top bar, on Windows and
//! Linux whatever gpui's platform does with `set_menus` (today: nothing, which is the
//! right answer on both).
//!
//! A macOS app without this looks broken in a way no Linux user would notice — no ⌘Q, no
//! ⌘H, no Settings item, and the menu bar showing the binary's name. The items are gpui
//! `Action`s dispatched by the OS menu, not keystrokes the shell's `on_key_down` sees, so
//! each one either talks to gpui directly (hide, minimise, zoom, fullscreen, quit) or goes
//! through `AppShell::run_action_by_id` into the same registry action a click would run.
//!
//! The accelerators are written in gpui's platform-neutral `secondary-` spelling, resolved
//! per OS by `KeyBinding::load`: ⌘Q on macOS, Ctrl+Q elsewhere. `MENU_SHORTCUTS` is the
//! whole table and is unit-tested against all three OSes without opening a window.

use app_ui::{APP_NAME, ActionId, AppShell};

use gpui::{AnyWindowHandle, App, Entity, KeyBinding, Menu, MenuItem, OperatingSystem, actions};

actions!(
    dunlin,
    [
        About,
        OpenSettings,
        HideApp,
        HideOthers,
        MinimizeWindow,
        ZoomWindow,
        ToggleFullScreen,
        QuitApp,
    ]
);

/// Every menu accelerator, in one table: the action's name as the menu shows it and the
/// keystroke in gpui's platform-neutral spelling.
///
/// `ctrl-cmd-f` for fullscreen is deliberately *not* `secondary-`: it is the macOS system
/// binding, and it is also the chord `app-ui`'s `Modifiers` cannot express (there is no
/// separate `control` flag, so Ctrl+Cmd+F collapses onto Cmd+F = search). The menu is
/// where macOS gets its fullscreen key; F11 in the registry is where Linux and Windows do.
const MENU_SHORTCUTS: &[(&str, &str)] = &[
    ("OpenSettings", "secondary-,"),
    ("HideApp", "secondary-h"),
    ("HideOthers", "alt-secondary-h"),
    ("MinimizeWindow", "secondary-m"),
    ("ToggleFullScreen", "ctrl-cmd-f"),
    ("QuitApp", "secondary-q"),
];

/// Whether this OS draws an application menu bar at all.
///
/// gpui's Linux (X11/Wayland) and Windows platforms accept `set_menus` and do nothing with
/// it, so calling it there would be harmless — but the *key bindings* would not be: ⌘,
/// resolves to Ctrl+, off macOS, which `app-actions` already binds to Settings, and two
/// handlers for one chord is how a menu ends up opening a page twice. So the whole thing
/// is installed where there is a menu bar and nowhere else.
fn has_menu_bar(os: OperatingSystem) -> bool {
    os == OperatingSystem::Mac
}

/// The menus, in macOS's conventional order. Built fresh on each call because `MenuItem`
/// boxes its action and so is not `Clone`.
fn menus() -> Vec<Menu> {
    vec![
        Menu::new(APP_NAME).items(vec![
            MenuItem::action(format!("About {APP_NAME}"), About),
            MenuItem::separator(),
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action(format!("Hide {APP_NAME}"), HideApp),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::separator(),
            MenuItem::action(format!("Quit {APP_NAME}"), QuitApp),
        ]),
        Menu::new("Window").items(vec![
            MenuItem::action("Minimize", MinimizeWindow),
            MenuItem::action("Zoom", ZoomWindow),
            MenuItem::separator(),
            MenuItem::action("Toggle Full Screen", ToggleFullScreen),
        ]),
    ]
}

/// Installs the keymap, the menus and the handlers. Call once, after the window is open:
/// the four window items need a window to act on.
pub fn install(window: AnyWindowHandle, shell: Entity<AppShell>, cx: &mut App) {
    let os = cx.platform_info().os;
    if !has_menu_bar(os) {
        tracing::debug!(?os, "no application menu bar on this platform");
        return;
    }
    bind_keys(cx);

    cx.on_action(|_: &QuitApp, cx: &mut App| cx.quit());
    cx.on_action(|_: &HideApp, cx: &mut App| cx.hide());
    cx.on_action(|_: &HideOthers, cx: &mut App| cx.hide_other_apps());
    cx.on_action(move |_: &MinimizeWindow, cx: &mut App| {
        on_window(window, cx, |window| window.minimize_window());
    });
    cx.on_action(move |_: &ZoomWindow, cx: &mut App| {
        on_window(window, cx, |window| window.zoom_window());
    });
    cx.on_action(move |_: &ToggleFullScreen, cx: &mut App| {
        on_window(window, cx, |window| window.toggle_fullscreen());
    });
    // About and Settings are the same page: the About section (version, licence, the
    // "unofficial client" line) lives at the bottom of Settings, and giving the menu its
    // own dialog would be a second place to keep that text correct.
    let settings_shell = shell.clone();
    cx.on_action(move |_: &OpenSettings, cx: &mut App| {
        run_in_shell(window, &settings_shell, ActionId::GoSettings, cx);
    });
    cx.on_action(move |_: &About, cx: &mut App| {
        run_in_shell(window, &shell, ActionId::GoSettings, cx);
    });

    cx.set_menus(menus());
}

/// `KeyBinding::load` rather than `KeyBinding::new`, because only `load` resolves
/// `secondary-` against the host OS — and `new` panics on anything it cannot parse, which
/// is not a way to lose an app that was otherwise fine.
fn bind_keys(cx: &mut App) {
    let mut bindings = Vec::with_capacity(MENU_SHORTCUTS.len());
    for (name, keystroke) in MENU_SHORTCUTS {
        let action: Box<dyn gpui::Action> = match *name {
            "OpenSettings" => Box::new(OpenSettings),
            "HideApp" => Box::new(HideApp),
            "HideOthers" => Box::new(HideOthers),
            "MinimizeWindow" => Box::new(MinimizeWindow),
            "ToggleFullScreen" => Box::new(ToggleFullScreen),
            "QuitApp" => Box::new(QuitApp),
            other => {
                tracing::warn!(action = other, "no menu action by that name");
                continue;
            }
        };
        match KeyBinding::load(keystroke, action, None, false, None, cx) {
            Ok(binding) => bindings.push(binding),
            Err(err) => tracing::warn!(%keystroke, %err, "a menu accelerator did not parse"),
        }
    }
    cx.bind_keys(bindings);
}

fn on_window(window: AnyWindowHandle, cx: &mut App, act: impl FnOnce(&mut gpui::Window)) {
    if let Err(err) = window.update(cx, |_, window, _| act(window)) {
        tracing::debug!(%err, "the menu's window command found no window");
    }
}

fn run_in_shell(window: AnyWindowHandle, shell: &Entity<AppShell>, id: ActionId, cx: &mut App) {
    let shell = shell.clone();
    if let Err(err) = window.update(cx, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.run_action_by_id(id, window, cx));
    }) {
        tracing::debug!(%err, ?id, "the menu's action found no window");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every name in the table has a real action behind it: the `match` in `bind_keys`
    /// would otherwise drop an accelerator with nothing but a warn line to show for it.
    #[test]
    fn every_shortcut_names_an_action_the_binder_knows() {
        let known = [
            "OpenSettings",
            "HideApp",
            "HideOthers",
            "MinimizeWindow",
            "ToggleFullScreen",
            "QuitApp",
        ];
        for (name, _) in MENU_SHORTCUTS {
            assert!(known.contains(name), "{name} has no arm in `bind_keys`");
        }
    }

    /// The point of `secondary-`: one table, resolved to ⌘ on macOS and Ctrl on the other
    /// two. Parsed here with gpui's own parser, so a typo in the table fails the suite
    /// rather than the owner's first launch.
    #[test]
    fn every_accelerator_parses_on_all_three_oses() {
        for (name, keystroke) in MENU_SHORTCUTS {
            for os in [
                OperatingSystem::Mac,
                OperatingSystem::Windows,
                OperatingSystem::Linux,
            ] {
                let parsed = gpui::Keystroke::parse_with_os(keystroke, os);
                assert!(
                    parsed.is_ok(),
                    "{name}'s {keystroke} does not parse on {os:?}"
                );
            }
        }
    }

    #[test]
    fn secondary_is_the_command_key_on_macos_and_control_elsewhere() {
        let mac = gpui::Keystroke::parse_with_os("secondary-q", OperatingSystem::Mac).unwrap();
        assert!(mac.modifiers.platform && !mac.modifiers.control);

        for os in [OperatingSystem::Windows, OperatingSystem::Linux] {
            let other = gpui::Keystroke::parse_with_os("secondary-q", os).unwrap();
            assert!(
                other.modifiers.control && !other.modifiers.platform,
                "{os:?}"
            );
        }
    }

    /// macOS fullscreen is Ctrl+Cmd+F, which is exactly the chord `app-ui`'s keymap cannot
    /// express — so it has to come from here, with both modifiers really set.
    #[test]
    fn fullscreen_is_the_macos_system_chord_not_a_secondary_one() {
        let (_, keystroke) = MENU_SHORTCUTS
            .iter()
            .find(|(name, _)| *name == "ToggleFullScreen")
            .expect("fullscreen is in the table");
        let parsed = gpui::Keystroke::parse_with_os(keystroke, OperatingSystem::Mac).unwrap();
        assert!(parsed.modifiers.control && parsed.modifiers.platform);
        assert_eq!(parsed.key, "f");
    }

    #[test]
    fn only_macos_claims_to_draw_a_menu_bar() {
        assert!(has_menu_bar(OperatingSystem::Mac));
        assert!(!has_menu_bar(OperatingSystem::Windows));
        assert!(!has_menu_bar(OperatingSystem::Linux));
    }
}
