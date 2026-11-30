/// Parses the leading `YYYY` out of a tidlers `releaseDate` (`"YYYY-MM-DD"`). `None`
/// for anything that does not start with a 4-digit year, which is preferable to
/// failing the whole album/track mapping over a cosmetic field.
pub fn parse_release_year(date: &str) -> Option<u16> {
    date.split('-').next()?.parse().ok()
}

/// Parses a tidlers date (`"YYYY-MM-DD"`, or the `"YYYY-MM-DDTHH:MM:SS…"` shape the
/// favorites and playlist payloads use for `created`/`dateAdded`) into Unix seconds —
/// what `TrackMeta::added_at` holds, so the sort model compares one integer per row.
///
/// `None` for anything that does not start with a parseable date, same reasoning as
/// `parse_release_year`: a cosmetic field must not fail a whole mapping. Hand-rolled
/// rather than taken from a date crate because this is the only date arithmetic in the
/// workspace, and the app already stores every other timestamp as plain Unix seconds
/// (`Play::played_at`). Anything before 1970 clamps to 0, which only costs the ordering
/// of dates no streaming service has.
pub fn parse_epoch_secs(date: &str) -> Option<u64> {
    let (calendar, clock) = match date.split_once(['T', ' ']) {
        Some((calendar, clock)) => (calendar, Some(clock)),
        None => (date, None),
    };
    let mut parts = calendar.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next().unwrap_or("1").parse().unwrap_or(1);
    let day: i64 = parts.next().unwrap_or("1").parse().unwrap_or(1);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let seconds = days
        .checked_mul(86_400)?
        .checked_add(seconds_of_day(clock))?;
    Some(seconds.max(0) as u64)
}

/// Seconds since midnight from a `"HH:MM:SS…"` tail; 0 for a date with no time on it (or
/// a time we cannot read), which keeps whole-day dates ordered by their day.
fn seconds_of_day(clock: Option<&str>) -> i64 {
    let Some(clock) = clock else {
        return 0;
    };
    let mut parts = clock.split(':');
    let hours: i64 = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    let minutes: i64 = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    // The seconds field carries the fraction and the zone ("05.000+0000"), so only the
    // leading integer is read.
    let seconds: i64 = parts
        .next()
        .map(|part| {
            part.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        })
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0);
    if !(0..24).contains(&hours) || !(0..60).contains(&minutes) || !(0..60).contains(&seconds) {
        return 0;
    }
    hours * 3_600 + minutes * 60 + seconds
}

/// Days from 1970-01-01 to `year-month-day`, by Howard Hinnant's `days_from_civil`: the
/// standard shift-the-year-to-March trick, so leap years need no table.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_year_out_of_a_full_date() {
        assert_eq!(parse_release_year("2024-06-21"), Some(2024));
    }

    #[test]
    fn malformed_dates_are_none_not_an_error() {
        assert_eq!(parse_release_year(""), None);
        assert_eq!(parse_release_year("not-a-date"), None);
    }

    /// The epoch itself, a known date after it, and a leap day — checked against the
    /// values `date -u -d <date> +%s` gives.
    #[test]
    fn reads_plain_dates_as_unix_seconds() {
        assert_eq!(parse_epoch_secs("1970-01-01"), Some(0));
        assert_eq!(parse_epoch_secs("2022-06-21"), Some(1_655_769_600));
        assert_eq!(parse_epoch_secs("2024-02-29"), Some(1_709_164_800));
        assert_eq!(parse_epoch_secs("2000-03-01"), Some(951_868_800));
    }

    #[test]
    fn reads_the_time_a_favorites_payload_carries() {
        assert_eq!(
            parse_epoch_secs("2022-06-21T12:34:56.000+0000"),
            Some(1_655_769_600 + 12 * 3_600 + 34 * 60 + 56)
        );
        assert_eq!(
            parse_epoch_secs("2022-06-21 12:00:00"),
            Some(1_655_769_600 + 12 * 3_600)
        );
    }

    #[test]
    fn later_dates_are_bigger_numbers() {
        let earlier = parse_epoch_secs("2019-12-31T23:59:59").unwrap();
        let later = parse_epoch_secs("2020-01-01").unwrap();
        assert!(earlier < later);
    }

    #[test]
    fn a_date_before_the_epoch_clamps_to_zero_rather_than_wrapping() {
        assert_eq!(parse_epoch_secs("1900-01-01"), Some(0));
    }

    #[test]
    fn malformed_timestamps_are_none_or_midnight_never_a_panic() {
        assert_eq!(parse_epoch_secs(""), None);
        assert_eq!(parse_epoch_secs("not-a-date"), None);
        assert_eq!(parse_epoch_secs("2024-13-01"), None);
        assert_eq!(parse_epoch_secs("2024-00-10"), None);
        assert_eq!(parse_epoch_secs("2024-01-32"), None);
        assert_eq!(
            parse_epoch_secs("2024-01-02Tnonsense"),
            Some(parse_epoch_secs("2024-01-02").unwrap()),
            "an unreadable time falls back to midnight, not to no date at all"
        );
    }
}
