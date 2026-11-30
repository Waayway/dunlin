use std::time::Duration;

/// What a `FakeLibrary` does to favorite calls instead of simply succeeding.
///
/// `Sim` fails (or delays) *every* catalog and library call, which is the right thing for
/// screenshotting a page's error state but useless for the favorites: the one bug this
/// exists for is "the heart flips back and nothing says why", and reproducing it needs a
/// library whose pages load fine and whose favorite *writes* are refused. `dunlin
/// --fake --fake-favorite-error "<message>"` sets `write_error`; the other two fields are
/// for the unit tests of the id-set load (`app-ui`'s `favorite_action`).
#[derive(Debug, Clone, Default)]
pub struct FavoriteScript {
    /// Every favorite add/remove fails with this message, pages and lists still load.
    pub write_error: Option<String>,
    /// How many of the favorite id-list calls fail before they start succeeding — the
    /// retry path, where try 1 and 2 fail and try 3 lands.
    pub load_failures: u32,
    /// How long every favorite id-list call takes, for the "clicked while still loading"
    /// case.
    pub load_delay: Option<Duration>,
}

impl FavoriteScript {
    /// The script behind `--fake-favorite-error`.
    pub fn write_error(message: impl Into<String>) -> Self {
        Self {
            write_error: Some(message.into()),
            ..Self::default()
        }
    }

    /// The script behind the id-load retry test.
    pub fn load_failures(count: u32) -> Self {
        Self {
            load_failures: count,
            ..Self::default()
        }
    }
}
