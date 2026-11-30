use super::*;
use crate::decoder::Decoder;
use crate::source::FileSource;

fn decode_fixture(name: &str) -> AudioBuffer {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let mut decoder = Decoder::new(Box::new(FileSource::open(path).unwrap())).unwrap();
    let mut samples = Vec::new();
    let mut channels = 1;
    let mut sample_rate = 0;
    while let Some(buf) = decoder.next_packet().unwrap() {
        channels = buf.channels;
        sample_rate = buf.sample_rate;
        samples.extend(buf.samples);
    }
    AudioBuffer {
        samples,
        channels,
        sample_rate,
    }
}

/// Zero-crossing frequency estimate for a mono signal. Trims 10% off each
/// end first, since the sinc filter's startup/flush transient would
/// otherwise skew the crossing count.
fn estimate_frequency_hz(samples: &[f32], sample_rate: u32) -> f64 {
    let trim = samples.len() / 10;
    let steady = &samples[trim..samples.len() - trim];
    let mut crossings = 0u32;
    for pair in steady.windows(2) {
        if pair[0] <= 0.0 && pair[1] > 0.0 {
            crossings += 1;
        }
    }
    let duration = steady.len() as f64 / sample_rate as f64;
    crossings as f64 / duration
}

#[test]
fn no_op_when_rates_match() {
    let input = AudioBuffer {
        samples: vec![0.1, 0.2, -0.3, 0.4],
        channels: 2,
        sample_rate: 44_100,
    };
    let mut resampler = Resampler::new(44_100, 44_100, 2).unwrap();
    let out = resampler.process(&input).unwrap();
    assert_eq!(out, input);
}

#[test]
fn upsample_44100_to_48000_preserves_length_and_pitch() {
    let input = decode_fixture("sine1k_44100.wav");
    let mut resampler = Resampler::new(input.sample_rate, 48_000, input.channels).unwrap();

    let mut out = resampler.process(&input).unwrap();
    let flushed = resampler.flush().unwrap();
    out.samples.extend(flushed.samples);

    let expected_frames = (input.frames() as f64 * 48_000.0 / input.sample_rate as f64) as usize;
    let actual_frames = out.samples.len() / input.channels as usize;
    let tolerance = (expected_frames / 20).max(CHUNK_SIZE); // within 5% or one chunk
    assert!(
        actual_frames.abs_diff(expected_frames) <= tolerance,
        "expected ~{expected_frames} frames, got {actual_frames}"
    );

    let freq = estimate_frequency_hz(&out.samples, 48_000);
    assert!(
        (freq - 1000.0).abs() < 50.0,
        "estimated frequency {freq} Hz, expected ~1000 Hz"
    );
}

#[test]
fn downsample_96000_to_44100_preserves_length_and_pitch() {
    let input = decode_fixture("sine1k_96000.wav");
    let mut resampler = Resampler::new(input.sample_rate, 44_100, input.channels).unwrap();

    let mut out = resampler.process(&input).unwrap();
    let flushed = resampler.flush().unwrap();
    out.samples.extend(flushed.samples);

    let expected_frames = (input.frames() as f64 * 44_100.0 / input.sample_rate as f64) as usize;
    let actual_frames = out.samples.len() / input.channels as usize;
    let tolerance = (expected_frames / 20).max(CHUNK_SIZE);
    assert!(
        actual_frames.abs_diff(expected_frames) <= tolerance,
        "expected ~{expected_frames} frames, got {actual_frames}"
    );

    let freq = estimate_frequency_hz(&out.samples, 44_100);
    assert!(
        (freq - 1000.0).abs() < 50.0,
        "estimated frequency {freq} Hz, expected ~1000 Hz"
    );
}

/// Speed is a change of ratio, so the output *shortens* in proportion: the whole point
/// of this item. Same input, same device rate, three speeds.
#[test]
fn the_rendered_length_scales_with_the_speed_factor() {
    let input = decode_fixture("sine1k_44100.wav");
    for speed in [0.5f32, 0.75, 1.0, 1.25, 2.0] {
        let mut resampler =
            Resampler::with_speed(input.sample_rate, input.sample_rate, input.channels, speed)
                .unwrap();
        let mut out = resampler.process(&input).unwrap();
        out.samples.extend(resampler.flush().unwrap().samples);

        let channels = input.channels as usize;
        let expected = (input.frames() as f64 / speed as f64) as usize;
        let actual = out.samples.len() / channels;
        let tolerance = (expected / 20).max(CHUNK_SIZE);
        assert!(
            actual.abs_diff(expected) <= tolerance,
            "at {speed}x: expected ~{expected} frames, got {actual}"
        );
    }
}

/// ...and the pitch goes with it, which is what this item's "pitch changes with speed"
/// means: a 1 kHz tone at 2x reads as 2 kHz.
#[test]
fn the_pitch_rises_and_falls_with_the_speed() {
    let input = decode_fixture("sine1k_44100.wav");
    for (speed, expected_hz) in [(0.5f32, 500.0), (1.0, 1_000.0), (2.0, 2_000.0)] {
        let mut resampler =
            Resampler::with_speed(input.sample_rate, input.sample_rate, input.channels, speed)
                .unwrap();
        let mut out = resampler.process(&input).unwrap();
        out.samples.extend(resampler.flush().unwrap().samples);

        let freq = estimate_frequency_hz(&out.samples, input.sample_rate);
        assert!(
            (freq - expected_hz).abs() < expected_hz / 20.0,
            "at {speed}x: estimated {freq} Hz, expected ~{expected_hz} Hz"
        );
    }
}

/// Normal speed with matching rates is still the bypass, bit for bit — the property that
/// keeps the gapless and crossfade golden tests unchanged while this feature exists.
#[test]
fn normal_speed_at_a_matching_rate_is_still_the_untouched_bypass() {
    let input = AudioBuffer {
        samples: vec![0.1, 0.2, -0.3, 0.4],
        channels: 2,
        sample_rate: 44_100,
    };
    let mut resampler = Resampler::with_speed(44_100, 44_100, 2, 1.0).unwrap();
    assert_eq!(resampler.process(&input).unwrap(), input);
    assert!(resampler.flush().unwrap().samples.is_empty());
}

/// A speed change on a running resampler: the ratio moves, and the stream carries on
/// from where it was rather than restarting. Also the way back to 1.0, which returns to
/// the bypass.
#[test]
fn changing_the_speed_mid_stream_switches_ratio_and_back_to_the_bypass() {
    let frames = 8_192usize;
    let input = AudioBuffer {
        samples: (0..frames)
            .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / 44_100.0).sin() * 0.5)
            .collect(),
        channels: 1,
        sample_rate: 44_100,
    };

    let mut resampler = Resampler::new(44_100, 44_100, 1).unwrap();
    let at_normal = resampler.process(&input).unwrap().samples.len();
    assert_eq!(at_normal, frames, "1.0 passes through untouched");

    resampler.set_speed(2.0).unwrap();
    let at_double = resampler.process(&input).unwrap().samples.len();
    assert!(
        at_double < frames * 3 / 5,
        "2x should roughly halve the output, got {at_double} from {frames}"
    );

    resampler.set_speed(1.0).unwrap();
    let back = resampler.process(&input).unwrap();
    assert_eq!(back.samples, input.samples, "back to the bypass, untouched");

    // Out of range or nonsense from a caller can never become a ratio.
    assert!(resampler.set_speed(f32::NAN).is_ok());
    assert!(resampler.set_speed(99.0).is_ok());
    assert!(!resampler.process(&input).unwrap().samples.is_empty());
}

/// What `OutputRatePolicy::Fixed` costs: the CPU to resample one minute of
/// hi-res stereo audio (96 kHz) down to a device running at 48 kHz, in
/// `CHUNK_SIZE` blocks, exactly as the engine's write path does it.
///
/// `#[ignore]`d because it is a measurement, not an assertion about
/// behaviour, and a loaded CI box would make the number meaningless. Run it
/// with `cargo test -p audio-engine -- --ignored --nocapture`; the figure it
/// printed (and the decision it informed) is in the phase 2c report. The one
/// assertion is a sanity floor, not the point: if resampling ever costs more
/// than real time, `Fixed` would be unusable rather than merely more
/// expensive.
#[test]
#[ignore]
fn resampling_96k_to_48k_costs_a_small_fraction_of_real_time() {
    const SECONDS: usize = 60;
    const IN_RATE: u32 = 96_000;
    const OUT_RATE: u32 = 48_000;
    const CHANNELS: u16 = 2;

    let frames = SECONDS * IN_RATE as usize;
    let samples: Vec<f32> = (0..frames * CHANNELS as usize)
        .map(|i| {
            let frame = (i / CHANNELS as usize) as f32;
            (std::f32::consts::TAU * 1_000.0 * frame / IN_RATE as f32).sin() * 0.5
        })
        .collect();

    let mut resampler = Resampler::new(IN_RATE, OUT_RATE, CHANNELS).unwrap();
    let chunk = CHUNK_SIZE * CHANNELS as usize;
    let started = std::time::Instant::now();
    let mut out_frames = 0usize;
    for block in samples.chunks(chunk) {
        let input = AudioBuffer {
            samples: block.to_vec(),
            channels: CHANNELS,
            sample_rate: IN_RATE,
        };
        out_frames += resampler.process(&input).unwrap().samples.len() / CHANNELS as usize;
    }
    let elapsed = started.elapsed();

    let realtime_fraction = elapsed.as_secs_f64() / SECONDS as f64;
    println!(
        "resampled {SECONDS}s of {IN_RATE} Hz stereo to {OUT_RATE} Hz in {elapsed:?} \
         ({out_frames} frames out, {:.4}x of real time, i.e. {:.2}% of one core)",
        realtime_fraction,
        realtime_fraction * 100.0
    );
    assert!(
        realtime_fraction < 1.0,
        "resampling cost {realtime_fraction}x real time, which would starve playback"
    );
}
