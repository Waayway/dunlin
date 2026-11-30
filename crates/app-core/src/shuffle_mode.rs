/// How the pending **context** queue is ordered: as it was loaded (`Off`), or one of
/// three shuffles — track by track, or keeping every album's / every artist's tracks
/// together as one run.
///
/// The ordering itself is `app_queue::shuffle_order`: whichever mode is on, every track
/// plays exactly once before any of them plays again, and the same artist is kept off
/// both sides of a boundary whenever the queue allows it. `Tracks` is the default
/// "shuffle" a single press turns on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShuffleMode {
    #[default]
    Off,
    /// Smart shuffle: one track at a time, no repeat until the cycle is over, the same
    /// artist never back to back when that is possible at all.
    Tracks,
    /// Albums stay whole and in album order; it is the albums that are shuffled.
    AlbumRuns,
    /// Everything by one artist stays together; it is the artists that are shuffled.
    ArtistRuns,
}

impl ShuffleMode {
    /// Every mode, in the order the cycling button walks them. What a list of *choices*
    /// reads (the command palette's "Shuffle: …" rows), as opposed to
    /// [`ShuffleMode::next`], which is what the button itself does.
    pub const ALL: [Self; 4] = [Self::Off, Self::Tracks, Self::AlbumRuns, Self::ArtistRuns];

    /// The mode one press of the single cycling shuffle button moves to: off, shuffle,
    /// album runs, artist runs, off again — the same shape as [`crate::RepeatMode`]'s
    /// button, so the two transport mode buttons behave alike.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Tracks,
            Self::Tracks => Self::AlbumRuns,
            Self::AlbumRuns => Self::ArtistRuns,
            Self::ArtistRuns => Self::Off,
        }
    }

    /// Whether the queue is in *some* shuffled order — what a consumer that only knows
    /// "shuffled or not" (MPRIS's `Shuffle` property, the queue page's heading) asks.
    pub fn is_on(self) -> bool {
        self != Self::Off
    }

    /// The button's tooltip and the settings line: short, and distinct per mode.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Shuffle off",
            Self::Tracks => "Shuffle",
            Self::AlbumRuns => "Shuffle: album runs",
            Self::ArtistRuns => "Shuffle: artist runs",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY: [ShuffleMode; 4] = [
        ShuffleMode::Off,
        ShuffleMode::Tracks,
        ShuffleMode::AlbumRuns,
        ShuffleMode::ArtistRuns,
    ];

    #[test]
    fn next_visits_every_mode_once_and_returns_to_off() {
        let mut mode = ShuffleMode::Off;
        let mut seen = Vec::new();
        for _ in 0..EVERY.len() {
            mode = mode.next();
            seen.push(mode);
        }
        assert_eq!(
            seen,
            vec![
                ShuffleMode::Tracks,
                ShuffleMode::AlbumRuns,
                ShuffleMode::ArtistRuns,
                ShuffleMode::Off,
            ]
        );
    }

    #[test]
    fn only_off_is_off() {
        for mode in EVERY {
            assert_eq!(mode.is_on(), mode != ShuffleMode::Off);
        }
    }

    #[test]
    fn every_mode_has_its_own_label() {
        let mut labels: Vec<&str> = EVERY.map(ShuffleMode::label).to_vec();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), EVERY.len());
    }

    #[test]
    fn the_default_is_off() {
        assert_eq!(ShuffleMode::default(), ShuffleMode::Off);
    }
}
