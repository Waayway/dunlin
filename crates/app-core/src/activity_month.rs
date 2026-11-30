use crate::TopPeriod;

const SECONDS_PER_DAY: i64 = 24 * 60 * 60;

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// One calendar month, the window the My Activity page counts over.
///
/// Months are UTC months: `played_at` is a Unix timestamp and the app carries no
/// timezone database, so a play in the first or last hours of a local month can land in
/// the neighbouring UTC one. That is a known, documented edge rather than a surprise —
/// the alternative is a timezone dependency for a page about which artist won the month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivityMonth {
    year: i64,
    /// 1 to 12.
    month: u32,
}

impl ActivityMonth {
    /// Clamps `month` into 1..=12, so no caller can build a 13th month.
    pub fn new(year: i64, month: u32) -> Self {
        Self {
            year,
            month: month.clamp(1, 12),
        }
    }

    /// The month a Unix timestamp falls in.
    pub fn from_unix(unix: u64) -> Self {
        let days = (unix / SECONDS_PER_DAY as u64) as i64;
        let (year, month, _) = civil_from_days(days);
        Self { year, month }
    }

    pub fn year(&self) -> i64 {
        self.year
    }

    pub fn month(&self) -> u32 {
        self.month
    }

    /// Midnight UTC on the first of the month, as a Unix timestamp. Zero for any month
    /// before the epoch: the history cannot hold a play from 1969, and a negative
    /// timestamp has nowhere to go in a `u64` column.
    pub fn start_unix(&self) -> u64 {
        let seconds = days_from_civil(self.year, self.month, 1) * SECONDS_PER_DAY;
        seconds.max(0) as u64
    }

    /// Midnight UTC on the first of the *next* month: the exclusive end of the window.
    pub fn end_unix(&self) -> u64 {
        self.next().start_unix()
    }

    /// The window to hand `PlayHistory::top_tracks`/`top_artists`.
    pub fn period(&self) -> TopPeriod {
        TopPeriod::range(self.start_unix(), self.end_unix())
    }

    pub fn previous(&self) -> Self {
        if self.month == 1 {
            Self {
                year: self.year - 1,
                month: 12,
            }
        } else {
            Self {
                year: self.year,
                month: self.month - 1,
            }
        }
    }

    pub fn next(&self) -> Self {
        if self.month == 12 {
            Self {
                year: self.year + 1,
                month: 1,
            }
        } else {
            Self {
                year: self.year,
                month: self.month + 1,
            }
        }
    }

    /// "November 2026" — the page's heading.
    pub fn label(&self) -> String {
        let name = MONTH_NAMES[(self.month - 1) as usize];
        format!("{name} {}", self.year)
    }

    /// True when this month contains `unix`, i.e. "is this the current month" when asked
    /// with now. The page uses it to stop the "next month" button at today.
    pub fn contains(&self, unix: u64) -> bool {
        *self == Self::from_unix(unix)
    }
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's `days_from_civil`, the
/// standard branch-free algorithm; the same one `chrono` is built on). Written out
/// rather than pulled in as a dependency: the app needs exactly these two functions.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = month as i64;
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted + 2) / 5 + day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The inverse: the civil date `days` days after 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-30 12:00:00 UTC.
    const NOV_30_2026: u64 = 1_796_040_000;

    #[test]
    fn a_timestamp_lands_in_its_own_month() {
        let month = ActivityMonth::from_unix(NOV_30_2026);
        assert_eq!((month.year(), month.month()), (2026, 11));
        assert_eq!(month.label(), "November 2026");
        assert!(month.contains(NOV_30_2026));
    }

    #[test]
    fn the_epoch_is_january_1970() {
        let month = ActivityMonth::from_unix(0);
        assert_eq!(month.label(), "January 1970");
        assert_eq!(month.start_unix(), 0);
    }

    #[test]
    fn the_window_is_the_whole_month_and_nothing_after_it() {
        let month = ActivityMonth::new(2026, 11);
        assert_eq!(month.start_unix(), 1_793_491_200, "2026-11-01T00:00:00Z");
        assert_eq!(month.end_unix(), 1_796_083_200, "2026-12-01T00:00:00Z");
        assert_eq!(
            month.end_unix() - month.start_unix(),
            30 * 24 * 60 * 60,
            "November has 30 days"
        );
        let period = month.period();
        assert!(period.contains(month.start_unix()));
        assert!(period.contains(month.end_unix() - 1));
        assert!(
            !period.contains(month.end_unix()),
            "the end is exclusive, so a play at midnight belongs to December"
        );
    }

    #[test]
    fn february_has_a_leap_day_when_it_should() {
        let leap = ActivityMonth::new(2024, 2);
        assert_eq!((leap.end_unix() - leap.start_unix()) / 86_400, 29);
        let common = ActivityMonth::new(2023, 2);
        assert_eq!((common.end_unix() - common.start_unix()) / 86_400, 28);
        let century = ActivityMonth::new(1900, 2);
        assert_eq!(
            (century.next().start_unix() as i64 - century.start_unix() as i64) / 86_400,
            0,
            "a pre-epoch month is clamped to zero rather than going negative"
        );
    }

    #[test]
    fn stepping_crosses_the_year_boundary() {
        let january = ActivityMonth::new(2026, 1);
        assert_eq!(january.previous(), ActivityMonth::new(2025, 12));
        let december = ActivityMonth::new(2026, 12);
        assert_eq!(december.next(), ActivityMonth::new(2027, 1));
        assert_eq!(january.previous().next(), january);
    }

    #[test]
    fn every_month_of_a_year_round_trips_through_its_own_start() {
        for month in 1..=12 {
            let subject = ActivityMonth::new(2026, month);
            assert_eq!(
                ActivityMonth::from_unix(subject.start_unix()),
                subject,
                "month {month} must contain its own first second"
            );
            assert_eq!(
                ActivityMonth::from_unix(subject.end_unix() - 1),
                subject,
                "month {month} must contain its own last second"
            );
        }
    }

    #[test]
    fn a_nonsense_month_number_is_clamped() {
        assert_eq!(ActivityMonth::new(2026, 0).month(), 1);
        assert_eq!(ActivityMonth::new(2026, 99).month(), 12);
    }
}
