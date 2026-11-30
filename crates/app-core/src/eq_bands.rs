/// How many bands the equalizer has. Fixed, not configurable: the settings page draws one
/// row per band and the presets are written as ten numbers, so a tenth-and-a-half band
/// would mean a new settings version rather than a new slider.
pub const EQ_BAND_COUNT: usize = 10;

/// The band centres, in Hz: the ISO one-octave series every ten-band equalizer uses, so a
/// curve copied from another player means the same thing here.
///
/// They live in the shared vocabulary rather than in `audio-engine` because they are a
/// product decision (what the settings page offers) as much as a filter parameter: the
/// engine's own equalizer takes whatever bands it is handed, which is also what makes it
/// testable with a single band.
pub const EQ_BAND_CENTRES_HZ: [f32; EQ_BAND_COUNT] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0, 16_000.0,
];

/// The Q of every band's peaking filter. 1.41 makes each band about one octave wide
/// between its -3 dB points, which is exactly the spacing of [`EQ_BAND_CENTRES_HZ`]:
/// neighbouring bands meet rather than leaving a dip between them or piling up on top of
/// each other. Shared by all ten, so the curve a user draws is the shape they see.
pub const EQ_BAND_Q: f32 = 1.41;

/// A short label for band `index` — "63 Hz", "1 kHz" — for the settings page's rows.
/// Out-of-range indices cannot happen through [`EQ_BAND_CENTRES_HZ`]'s own iteration;
/// asking for one anyway reads as 0 Hz rather than panicking.
pub fn eq_band_label(index: usize) -> String {
    let hz = EQ_BAND_CENTRES_HZ.get(index).copied().unwrap_or(0.0);
    if hz >= 1_000.0 {
        format!("{:.0} kHz", hz / 1_000.0)
    } else if hz.fract() == 0.0 {
        format!("{hz:.0} Hz")
    } else {
        format!("{hz:.1} Hz")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_centres_are_ten_ascending_octaves() {
        assert_eq!(EQ_BAND_CENTRES_HZ.len(), EQ_BAND_COUNT);
        for pair in EQ_BAND_CENTRES_HZ.windows(2) {
            // The ISO series is rounded to numbers a label can show (63 rather than
            // 62.996), so "one octave" is within a couple of percent, not exact.
            let ratio = pair[1] / pair[0];
            assert!(
                (ratio - 2.0).abs() < 0.05,
                "{pair:?} is not one octave apart"
            );
        }
    }

    #[test]
    fn every_band_has_a_label_a_human_reads() {
        let labels: Vec<String> = (0..EQ_BAND_COUNT).map(eq_band_label).collect();
        assert_eq!(labels[0], "31.5 Hz");
        assert_eq!(labels[1], "63 Hz");
        assert_eq!(labels[5], "1 kHz");
        assert_eq!(labels[9], "16 kHz");
        assert_eq!(
            eq_band_label(99),
            "0 Hz",
            "an impossible index must not panic"
        );
    }
}
