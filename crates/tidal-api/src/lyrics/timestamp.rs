use std::time::Duration;

/// Peels one leading `[mm:ss]`/`[mm:ss.f]`/`[mm:ss.ff]`/`[mm:ss.fff]` stamp off `line`,
/// returning the offset it denotes and the rest of the line.
///
/// `None` the moment the line does not *start* with a well-formed stamp, which is also
/// how LRC metadata tags (`[ar:Someone]`, `[length:03:21]`) and ordinary bracketed text
/// (`[chorus]`) are rejected: the caller then keeps the whole line as plain text.
pub fn strip_one(line: &str) -> Option<(Duration, &str)> {
    let rest = line.strip_prefix('[')?;
    let close = rest.find(']')?;
    let stamp = parse(&rest[..close])?;
    Some((stamp, &rest[close + 1..]))
}

/// Parses the inside of a stamp: minutes `:` seconds, optionally `.` a 1-to-3 digit
/// fraction. Minutes may run past 59 (a long track's stamps do); seconds may not, since
/// `[01:75]` is a malformed stamp rather than a line at 2:15.
fn parse(body: &str) -> Option<Duration> {
    let (minutes, rest) = body.split_once(':')?;
    let (seconds, fraction) = match rest.split_once('.') {
        Some((seconds, fraction)) => (seconds, Some(fraction)),
        None => (rest, None),
    };

    let minutes: u64 = digits(minutes, 1, 4)?;
    let seconds: u64 = digits(seconds, 1, 2)?;
    if seconds > 59 {
        return None;
    }
    // A 1-digit fraction is tenths, 2 is hundredths, 3 is milliseconds; TIDAL has been
    // seen using 2 and 3, and the LRC format in the wild uses all three.
    let millis = match fraction {
        None => 0,
        Some(fraction) => {
            let value: u64 = digits(fraction, 1, 3)?;
            value * 10u64.pow(3 - fraction.len() as u32)
        }
    };

    Some(Duration::from_millis(
        (minutes * 60 + seconds) * 1_000 + millis,
    ))
}

/// `body` parsed as a decimal number, but only if it is `min..=max` ASCII digits and
/// nothing else — `str::parse` would accept `+7`, `-0` and unicode digits.
fn digits(body: &str, min: usize, max: usize) -> Option<u64> {
    if body.len() < min || body.len() > max || !body.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    body.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp(line: &str) -> Option<(u64, &str)> {
        strip_one(line).map(|(time, rest)| (time.as_millis() as u64, rest))
    }

    #[test]
    fn a_full_stamp_with_hundredths() {
        assert_eq!(stamp("[01:02.34]Hello"), Some((62_340, "Hello")));
    }

    #[test]
    fn a_stamp_with_no_fractional_part() {
        assert_eq!(stamp("[01:02]Hello"), Some((62_000, "Hello")));
    }

    #[test]
    fn one_and_three_digit_fractions_scale_correctly() {
        assert_eq!(stamp("[00:01.5]x"), Some((1_500, "x")));
        assert_eq!(stamp("[00:01.50]x"), Some((1_500, "x")));
        assert_eq!(stamp("[00:01.500]x"), Some((1_500, "x")));
        assert_eq!(stamp("[00:01.005]x"), Some((1_005, "x")));
    }

    #[test]
    fn minutes_past_fifty_nine_are_fine_but_seconds_are_not() {
        assert_eq!(stamp("[100:02.00]x"), Some((6_002_000, "x")));
        assert_eq!(stamp("[01:60.00]x"), None);
        assert_eq!(stamp("[01:75]x"), None);
    }

    #[test]
    fn lrc_metadata_tags_and_bracketed_text_are_not_stamps() {
        assert_eq!(stamp("[ar:Nova Fenwick]"), None);
        assert_eq!(stamp("[length:03:21]"), None);
        assert_eq!(stamp("[chorus]"), None);
        assert_eq!(stamp("[]"), None);
        assert_eq!(stamp("[01:]"), None);
        assert_eq!(stamp("[:02]"), None);
        assert_eq!(stamp("[01:02"), None);
        assert_eq!(stamp("no bracket at all"), None);
    }

    #[test]
    fn signs_and_non_ascii_digits_are_rejected() {
        assert_eq!(stamp("[+1:02]x"), None);
        assert_eq!(stamp("[01:-2]x"), None);
        assert_eq!(stamp("[٠١:٠٢]x"), None);
        assert_eq!(stamp("[01:02.+1]x"), None);
    }

    #[test]
    fn the_rest_of_the_line_comes_back_untouched_including_leading_space() {
        assert_eq!(
            stamp("[00:05.00] two spaces  here"),
            Some((5_000, " two spaces  here"))
        );
        assert_eq!(stamp("[00:05.00]"), Some((5_000, "")));
    }
}
