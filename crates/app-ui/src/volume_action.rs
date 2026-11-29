use std::time::Duration;

use app_core::volume::{DEFAULT_POSITION, STEP, STEP_LARGE, clamp_position, gain_to_position};
use gpui::Context;

use crate::app::AppShell;
use crate::player_bar_state::PlayerBarAction;

/// How long after the last volume change the position is written into the settings. A
/// drag is one settings edit, not forty: each edit broadcasts the whole `Settings` (and
/// so re-applies every other setting — see `AppShell::apply_settings`), which is far too
/// much to do per mouse-move. The player itself is told immediately; only the *saved*
/// position waits.
const COMMIT_DEBOUNCE: Duration = Duration::from_millis(250);

/// The mute button's memory, pure: what the new position should be and what to remember.
///
/// Muting remembers where the slider was so unmuting goes back there; unmuting with
/// nothing remembered (the app started muted, or the user dragged to silence by hand)
/// falls back to the default position rather than to unity, which would be a surprise at
/// -60 dB of headroom.
pub(crate) fn toggle_mute(position: f32, remembered: Option<f32>) -> (f32, Option<f32>) {
    let position = clamp_position(position);
    if position > 0.0 {
        return (0.0, Some(position));
    }
    let restored = remembered.map(clamp_position).filter(|value| *value > 0.0);
    (restored.unwrap_or(DEFAULT_POSITION), None)
}

/// One arrow press or one wheel notch, as a signed position delta: `direction`'s sign is
/// all that is used (a wheel reports pixels on one platform and lines on another), and
/// Shift makes the step the larger one. Zero in means zero out, so a horizontal-only
/// wheel event moves nothing.
pub(crate) fn wheel_delta(direction: f32, shift: bool) -> f32 {
    let step = if shift { STEP_LARGE } else { STEP };
    if direction > 0.0 {
        step
    } else if direction < 0.0 {
        -step
    } else {
        0.0
    }
}

impl AppShell {
    /// The slider's click/drag: the position goes to the player now (converted to a gain
    /// by `player_bar_state::reduce`) and to the settings once the dust settles.
    pub(crate) fn set_volume_position(&mut self, position: f32, cx: &mut Context<Self>) {
        let position = clamp_position(position);
        // Dragging away from silence by hand is as much an unmute as the button is, so
        // the remembered position must not survive it and send the slider somewhere else
        // on the next button press.
        if position > 0.0 {
            self.volume_before_mute = None;
        }
        self.dispatch_player_action(PlayerBarAction::SetVolume(position), cx);
        self.commit_volume_soon(position, cx);
    }

    /// Up/Down on the focused slider, and the mouse wheel over it: `delta` positions.
    pub(crate) fn nudge_volume(&mut self, delta: f32, cx: &mut Context<Self>) {
        let position = app_core::volume::nudge_position(self.volume_position(), delta);
        self.set_volume_position(position, cx);
    }

    /// The volume icon doubling as a mute button.
    pub(crate) fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        let (position, remembered) = toggle_mute(self.volume_position(), self.volume_before_mute);
        self.dispatch_player_action(PlayerBarAction::SetVolume(position), cx);
        self.volume_before_mute = remembered;
        self.commit_volume_soon(position, cx);
    }

    /// Where the slider sits right now, from the player's own linear gain — the player is
    /// the single source of truth (MPRIS can move it too), so nothing here caches it.
    pub(crate) fn volume_position(&self) -> f32 {
        gain_to_position(self.services.player.state().volume)
    }

    /// Saves `position` as the volume setting `COMMIT_DEBOUNCE` after the last change,
    /// unless another change arrives first — the same generation-counter shape
    /// `persist_settings_soon` uses for the file write, one level up.
    fn commit_volume_soon(&mut self, position: f32, cx: &mut Context<Self>) {
        self.volume_commit_generation += 1;
        let generation = self.volume_commit_generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COMMIT_DEBOUNCE).await;
            let _ = this.update(cx, |shell, cx| {
                if shell.volume_commit_generation != generation {
                    return;
                }
                shell.edit_settings(|settings| settings.volume = position, cx);
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muting_remembers_where_the_slider_was() {
        assert_eq!(toggle_mute(0.7, None), (0.0, Some(0.7)));
        assert_eq!(toggle_mute(0.0, Some(0.7)), (0.7, None));
    }

    #[test]
    fn unmuting_with_nothing_remembered_lands_on_the_default() {
        assert_eq!(toggle_mute(0.0, None), (DEFAULT_POSITION, None));
        // A remembered silence is no use either (it would unmute to mute).
        assert_eq!(toggle_mute(0.0, Some(0.0)), (DEFAULT_POSITION, None));
    }

    #[test]
    fn an_arrow_or_a_wheel_notch_is_two_percent_and_five_with_shift() {
        assert_eq!(wheel_delta(1.0, false), STEP);
        assert_eq!(wheel_delta(-1.0, false), -STEP);
        assert_eq!(wheel_delta(120.0, true), STEP_LARGE);
        assert_eq!(wheel_delta(-0.5, true), -STEP_LARGE);
        assert_eq!(
            wheel_delta(0.0, false),
            0.0,
            "a sideways wheel moves nothing"
        );
    }

    #[test]
    fn a_broken_remembered_position_cannot_blast_the_user() {
        assert_eq!(toggle_mute(f32::NAN, None), (DEFAULT_POSITION, None));
        assert_eq!(toggle_mute(0.0, Some(f32::NAN)), (DEFAULT_POSITION, None));
        assert_eq!(toggle_mute(4.0, None), (0.0, Some(1.0)));
    }
}
