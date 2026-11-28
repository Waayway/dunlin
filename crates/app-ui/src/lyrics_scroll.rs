use std::time::Duration;

/// How long auto-scroll stays out of the way after the user scrolls by hand.
pub const MANUAL_PAUSE: Duration = Duration::from_secs(4);

/// Fraction of the remaining distance covered per frame — an exponential ease-out, so
/// the view starts moving at once and settles without overshooting (which a spring
/// would do, and which reads badly on text you are trying to read).
const EASE: f32 = 0.18;

/// Closer than this many pixels to the target counts as arrived, so the animation stops
/// asking for frames instead of chasing a fraction of a pixel forever.
const SETTLED: f32 = 0.5;

/// The scrolling element, as last laid out. `top` is in window coordinates (what gpui
/// reports); `max_scroll` is how far down it can be scrolled, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub top: f32,
    pub height: f32,
    pub max_scroll: f32,
}

/// One child of the scrolling element, as last laid out, in the same window
/// coordinates — but *unscrolled*: gpui records child bounds before the scroll offset is
/// applied, which is exactly what makes `centered_offset` independent of where the view
/// currently happens to sit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub top: f32,
    pub height: f32,
}

/// The scroll offset that puts `line` in the middle of `view`.
///
/// Negative means scrolled down, which is gpui's convention; the result is clamped to
/// what the element can actually scroll, so a line near either end simply ends up as
/// close to the middle as the content allows instead of leaving a gap.
pub fn centered_offset(view: Viewport, line: Line) -> f32 {
    let from_content_top = line.top - view.top;
    let centered = (view.height - line.height) / 2.0 - from_content_top;
    centered.clamp(-view.max_scroll.abs(), 0.0)
}

/// One frame of easing from `current` towards `target`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ease {
    pub offset: f32,
    /// True once `offset` *is* the target, so the caller can stop requesting frames.
    pub settled: bool,
}

pub fn ease_towards(current: f32, target: f32) -> Ease {
    let distance = target - current;
    if distance.abs() <= SETTLED {
        return Ease {
            offset: target,
            settled: true,
        };
    }
    Ease {
        offset: current + distance * EASE,
        settled: false,
    }
}

/// Jumps straight to `target`, for `App::reduce_motion`.
pub fn jump_to(target: f32) -> Ease {
    Ease {
        offset: target,
        settled: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Viewport = Viewport {
        top: 100.0,
        height: 400.0,
        max_scroll: 2_000.0,
    };

    #[test]
    fn a_line_already_in_the_middle_needs_no_scrolling() {
        // Content offset 180, line 40 tall: its centre is at 200, the view's is at 200.
        let line = Line {
            top: 100.0 + 180.0,
            height: 40.0,
        };
        assert_eq!(centered_offset(VIEW, line), 0.0);
    }

    #[test]
    fn a_line_below_the_middle_scrolls_down_by_the_difference() {
        let line = Line {
            top: 100.0 + 500.0,
            height: 40.0,
        };
        // Wanted content offset is 180, it is at 500, so scroll down 320.
        assert_eq!(centered_offset(VIEW, line), -320.0);
    }

    #[test]
    fn a_line_near_the_top_cannot_be_centered_and_is_not_pushed_off_screen() {
        let line = Line {
            top: 100.0 + 10.0,
            height: 40.0,
        };
        // Centering would need a *positive* offset (content pulled down), which is not
        // a thing: clamped to 0, so the line just sits where it is.
        assert_eq!(centered_offset(VIEW, line), 0.0);
    }

    #[test]
    fn a_line_at_the_very_end_is_clamped_to_the_last_scroll_position() {
        let view = Viewport {
            top: 100.0,
            height: 400.0,
            max_scroll: 50.0,
        };
        let line = Line {
            top: 100.0 + 900.0,
            height: 40.0,
        };
        assert_eq!(centered_offset(view, line), -50.0);
    }

    #[test]
    fn a_negative_max_scroll_is_treated_as_its_magnitude() {
        // Defensive: gpui reports a positive maximum, but the clamp must not panic with
        // an inverted range if that ever changes.
        let view = Viewport {
            top: 0.0,
            height: 100.0,
            max_scroll: -80.0,
        };
        let line = Line {
            top: 500.0,
            height: 20.0,
        };
        assert_eq!(centered_offset(view, line), -80.0);
    }

    #[test]
    fn easing_moves_towards_the_target_without_passing_it() {
        let mut offset = 0.0;
        let target = -400.0;
        let mut previous = f32::INFINITY;
        for _ in 0..200 {
            let step = ease_towards(offset, target);
            assert!(step.offset <= 0.0 && step.offset >= target, "{step:?}");
            assert!(step.offset < previous, "it has to keep moving: {step:?}");
            previous = step.offset;
            offset = step.offset;
            if step.settled {
                break;
            }
        }
        assert_eq!(offset, target);
    }

    #[test]
    fn easing_settles_in_well_under_a_second_of_frames() {
        let mut offset = 0.0;
        let frames = (0..200)
            .take_while(|_| {
                let step = ease_towards(offset, -600.0);
                offset = step.offset;
                !step.settled
            })
            .count();
        // 60fps: 45 frames is three quarters of a second, which is a scroll you can
        // follow with your eyes rather than one that snaps.
        assert!(frames < 45, "took {frames} frames");
    }

    #[test]
    fn an_already_settled_offset_asks_for_no_more_frames() {
        let step = ease_towards(-200.0, -200.2);
        assert!(step.settled);
        assert_eq!(step.offset, -200.2);
    }

    #[test]
    fn reduce_motion_arrives_immediately() {
        let step = jump_to(-640.0);
        assert!(step.settled);
        assert_eq!(step.offset, -640.0);
    }
}
