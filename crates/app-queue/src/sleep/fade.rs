use std::time::Duration;

use app_core::volume::{clamp_position, position_to_gain};

/// How long the fade-out before the timer fires lasts (the master plan's 10 s).
pub const FADE: Duration = Duration::from_secs(10);

/// Where the volume slider should sit with `remaining` left of the countdown, fading
/// from the `from` position the fade started at: `from` until the fade window opens,
/// then a straight line down to 0 (true silence).
///
/// Scaling the **slider position** is what makes this a dB fade rather than a linear-
/// amplitude one, for free: `app_core::volume`'s curve is `db = FLOOR_DB * (1 - position)`,
/// so a position falling linearly in time gives a dB value falling linearly in time —
/// from wherever the user had the slider down to the -60 dB floor, which is the "equal
/// slider distance is equal dB" property the volume curve was built for. The last step
/// lands on position 0, which that curve defines as exact silence rather than -60 dB, so
/// the fade ends in silence and not in a faint audible tail.
pub fn fade_position(from: f32, remaining: Duration) -> f32 {
    clamp_position(from) * scale(remaining)
}

/// [`fade_position`] as the linear amplitude gain the engine applies — the same number
/// `Player::set_volume` takes. Pure convenience for a caller that holds a gain rather
/// than a slider position (and what the fade's dB behaviour is asserted through).
pub fn fade_gain(from: f32, remaining: Duration) -> f32 {
    position_to_gain(fade_position(from, remaining))
}

/// How far into the fade `remaining` is: 1.0 before it opens, 0.0 when the time is up.
fn scale(remaining: Duration) -> f32 {
    if remaining >= FADE {
        return 1.0;
    }
    remaining.as_secs_f32() / FADE.as_secs_f32()
}
