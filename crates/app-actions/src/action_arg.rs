use app_catalog::TrackSort;
use app_core::{CrossfadeSecs, EqPreset, PlaybackSpeed, RepeatMode, ShuffleMode};
use app_queue::SleepMode;
use app_settings::ThemeChoice;

use crate::context::ActionContext;

/// The argument an action is carried out with.
///
/// Typed, not a string: the shells that dispatch these ([`crate::Invocation`]) hand the
/// value straight to the service that takes it, so a palette row cannot invent a speed
/// the engine refuses or a sort field a list does not offer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActionArg {
    /// The action takes no argument — most of them.
    None,
    Shuffle(ShuffleMode),
    Repeat(RepeatMode),
    Speed(PlaybackSpeed),
    /// `None` cancels the timer; the presets arm it.
    Sleep(Option<SleepMode>),
    Crossfade(CrossfadeSecs),
    EqualizerPreset(EqPreset),
    Theme(ThemeChoice),
    Sort(TrackSort),
}

/// Which argument an action takes, and so which choices a menu offers for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgumentKind {
    None,
    Shuffle,
    Repeat,
    Speed,
    Sleep,
    Crossfade,
    EqualizerPreset,
    Theme,
    Sort,
}

/// One concrete choice of an action's argument: the value, what to call it, and whether
/// it is the one already in force.
#[derive(Debug, Clone, PartialEq)]
pub struct ArgumentChoice {
    pub arg: ActionArg,
    pub label: String,
    pub checked: bool,
}

/// The crossfade lengths a menu offers out of the 0..=12 s range — the settings page's
/// slider covers every second in between.
const CROSSFADE_CHOICES: [u8; 5] = [0, 3, 6, 9, 12];

impl ArgumentKind {
    /// Every choice this argument offers in `context`, in the order a menu lists them.
    /// Empty for [`ArgumentKind::None`], which is what tells a palette that the action
    /// itself is the one row.
    pub fn choices(self, context: &ActionContext) -> Vec<ArgumentChoice> {
        match self {
            Self::None => Vec::new(),
            Self::Shuffle => ShuffleMode::ALL
                .into_iter()
                .map(|mode| ArgumentChoice {
                    arg: ActionArg::Shuffle(mode),
                    label: shuffle_label(mode).to_string(),
                    checked: context.shuffle == mode,
                })
                .collect(),
            Self::Repeat => RepeatMode::ALL
                .into_iter()
                .map(|mode| ArgumentChoice {
                    arg: ActionArg::Repeat(mode),
                    label: repeat_label(mode).to_string(),
                    checked: context.repeat == mode,
                })
                .collect(),
            Self::Speed => PlaybackSpeed::PRESETS
                .into_iter()
                .map(|speed| ArgumentChoice {
                    arg: ActionArg::Speed(speed),
                    label: speed.label(),
                    checked: context.speed == speed,
                })
                .collect(),
            Self::Sleep => std::iter::once(ArgumentChoice {
                arg: ActionArg::Sleep(None),
                label: "Off".to_string(),
                checked: !context.sleep_armed,
            })
            .chain(SleepMode::PRESETS.into_iter().map(|mode| ArgumentChoice {
                arg: ActionArg::Sleep(Some(mode)),
                label: mode.label(),
                checked: false,
            }))
            .collect(),
            Self::Crossfade => CROSSFADE_CHOICES
                .into_iter()
                .map(CrossfadeSecs::new)
                .map(|secs| ArgumentChoice {
                    arg: ActionArg::Crossfade(secs),
                    label: secs.label(),
                    checked: context.crossfade == secs,
                })
                .collect(),
            Self::EqualizerPreset => EqPreset::ALL
                .into_iter()
                .map(|preset| ArgumentChoice {
                    arg: ActionArg::EqualizerPreset(preset),
                    label: preset.label().to_string(),
                    checked: context.equalizer_preset == preset,
                })
                .collect(),
            Self::Theme => ThemeChoice::ALL
                .into_iter()
                .map(|choice| ArgumentChoice {
                    arg: ActionArg::Theme(choice),
                    label: choice.label().to_string(),
                    checked: context.theme == choice,
                })
                .collect(),
            // The fields a list offers depend on the data its rows carry, and so does
            // what its own order is called — both come from the kind, the same way the
            // sort menu on the page itself reads them.
            Self::Sort => match context.sort_list {
                None => Vec::new(),
                Some(kind) => std::iter::once(ArgumentChoice {
                    arg: ActionArg::Sort(TrackSort::NONE),
                    label: kind.own_order_label().to_string(),
                    checked: context.sort.is_none(),
                })
                .chain(kind.fields().iter().map(|field| {
                    let sort = TrackSort::by(*field);
                    ArgumentChoice {
                        arg: ActionArg::Sort(sort),
                        label: kind.field_label(*field).to_string(),
                        checked: context.sort.field == Some(*field),
                    }
                }))
                .collect(),
            },
        }
    }
}

/// Shuffle modes name themselves "Shuffle: album runs" for a transport tooltip; inside a
/// "Shuffle" row the prefix is already there, so the choice is named on its own.
fn shuffle_label(mode: ShuffleMode) -> &'static str {
    match mode {
        ShuffleMode::Off => "Off",
        ShuffleMode::Tracks => "On, track by track",
        ShuffleMode::AlbumRuns => "Album runs",
        ShuffleMode::ArtistRuns => "Artist runs",
    }
}

/// Same story as `shuffle_label`: `RepeatMode::label` is worded for the transport
/// button's own tooltip ("Repeat all"), which a row already headed "Repeat" does not
/// need repeated.
fn repeat_label(mode: RepeatMode) -> &'static str {
    match mode {
        RepeatMode::Off => "Off",
        RepeatMode::All => "All",
        RepeatMode::One => "One track",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_argument_less_action_offers_no_choices() {
        assert!(
            ArgumentKind::None
                .choices(&ActionContext::default())
                .is_empty()
        );
    }

    #[test]
    fn every_other_kind_offers_choices_with_labels() {
        let context = ActionContext {
            sort_list: Some(app_catalog::TrackListKind::Playlist),
            ..ActionContext::default()
        };
        for kind in [
            ArgumentKind::Shuffle,
            ArgumentKind::Repeat,
            ArgumentKind::Speed,
            ArgumentKind::Sleep,
            ArgumentKind::Crossfade,
            ArgumentKind::EqualizerPreset,
            ArgumentKind::Theme,
            ArgumentKind::Sort,
        ] {
            let choices = kind.choices(&context);
            assert!(!choices.is_empty(), "{kind:?} offers nothing");
            for choice in &choices {
                assert!(!choice.label.is_empty(), "{kind:?} has an unlabelled row");
            }
        }
    }

    /// Exactly one row is ticked, and it is the one the context says is in force.
    #[test]
    fn the_choice_in_force_is_the_one_that_is_ticked() {
        let context = ActionContext {
            shuffle: ShuffleMode::AlbumRuns,
            speed: PlaybackSpeed::from_f32(1.5),
            theme: ThemeChoice::Dark,
            ..ActionContext::default()
        };
        let ticked = |kind: ArgumentKind| -> Vec<String> {
            kind.choices(&context)
                .into_iter()
                .filter(|choice| choice.checked)
                .map(|choice| choice.label)
                .collect()
        };
        assert_eq!(ticked(ArgumentKind::Shuffle), vec!["Album runs"]);
        assert_eq!(ticked(ArgumentKind::Speed), vec!["1.5x"]);
        assert_eq!(ticked(ArgumentKind::Theme), vec!["Dark"]);
        assert_eq!(ticked(ArgumentKind::Crossfade), vec!["Off".to_string()]);
    }

    /// A sleep timer has no "current preset" to tick (the timer counts down from when it
    /// was armed, not from a stored choice), so only "Off" carries a tick, and only
    /// while nothing is armed.
    #[test]
    fn the_sleep_rows_tick_off_only_while_no_timer_is_armed() {
        let idle = ArgumentKind::Sleep.choices(&ActionContext::default());
        assert_eq!(idle[0].label, "Off");
        assert!(idle[0].checked);
        assert!(idle[1..].iter().all(|choice| !choice.checked));

        let armed = ArgumentKind::Sleep.choices(&ActionContext {
            sleep_armed: true,
            ..ActionContext::default()
        });
        assert!(armed.iter().all(|choice| !choice.checked));
    }

    /// Sorting needs a list to sort: with no track list on screen there is nothing to
    /// offer, and the first row is always that list's own order.
    #[test]
    fn sort_choices_follow_the_list_on_screen() {
        assert!(
            ArgumentKind::Sort
                .choices(&ActionContext::default())
                .is_empty()
        );

        let history = ArgumentKind::Sort.choices(&ActionContext {
            sort_list: Some(app_catalog::TrackListKind::History),
            ..ActionContext::default()
        });
        assert_eq!(history[0].label, "Most recent first");
        assert!(history[0].checked, "an unsorted list is in its own order");
        let labels: Vec<&str> = history.iter().map(|choice| choice.label.as_str()).collect();
        assert!(
            labels.contains(&"Date played"),
            "the history page renames its date field: {labels:?}"
        );
        assert!(
            !labels.contains(&"Release date"),
            "a list must not offer a field its rows have no data for: {labels:?}"
        );
    }
}
