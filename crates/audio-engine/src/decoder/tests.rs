use super::*;
use crate::source::{FileSource, MemorySource};

fn fixture(name: &str) -> Box<dyn AudioSource> {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    Box::new(FileSource::open(path).unwrap_or_else(|e| panic!("open fixture {name}: {e}")))
}

fn decode_all(mut decoder: Decoder) -> (TrackFormat, usize) {
    let format = decoder.format();
    let mut frames = 0usize;
    while let Some(buf) = decoder.next_packet().expect("decode") {
        frames += buf.frames();
    }
    (format, frames)
}

#[test]
fn decodes_wav_fixture() {
    let decoder = Decoder::new(fixture("tone_mono_44100.wav")).expect("open wav");
    let (format, frames) = decode_all(decoder);
    assert_eq!(format.sample_rate, 44_100);
    assert_eq!(format.channels, 1);
    assert!(frames > 40_000, "expected ~1s of frames, got {frames}");
}

#[test]
fn decodes_flac_fixture() {
    let decoder = Decoder::new(fixture("tone_stereo_44100.flac")).expect("open flac");
    let (format, frames) = decode_all(decoder);
    assert_eq!(format.sample_rate, 44_100);
    assert_eq!(format.channels, 2);
    assert!(frames > 40_000, "expected ~1s of frames, got {frames}");
}

#[test]
fn decodes_mp3_fixture() {
    let decoder = Decoder::new(fixture("tone_stereo_44100.mp3")).expect("open mp3");
    let (format, frames) = decode_all(decoder);
    assert_eq!(format.sample_rate, 44_100);
    assert_eq!(format.channels, 2);
    // MP3 encoders pad with a little silence; just check it is in the right ballpark.
    assert!(frames > 30_000, "expected ~1s of frames, got {frames}");
}

#[test]
fn decodes_aac_in_mp4_fixture() {
    let decoder = Decoder::new(fixture("tone_stereo_44100.m4a")).expect("open m4a");
    let (format, frames) = decode_all(decoder);
    assert_eq!(format.sample_rate, 44_100);
    assert_eq!(format.channels, 2);
    assert!(frames > 30_000, "expected ~1s of frames, got {frames}");
}

#[test]
fn decodes_ogg_vorbis_fixture() {
    let decoder = Decoder::new(fixture("tone_stereo_44100.ogg")).expect("open ogg");
    let (format, frames) = decode_all(decoder);
    assert_eq!(format.sample_rate, 44_100);
    assert_eq!(format.channels, 2);
    assert!(frames > 30_000, "expected ~1s of frames, got {frames}");
}

/// The DASH/fMP4-FLAC finding from the research spike, pinned as a test:
/// symphonia's `isomp4` demuxer does handle a fragmented MP4 (init +
/// moof/mdat) with a `fLaC` sample entry, so hi-res DASH segments (same
/// shape, concatenated) need no special-cased fallback parser.
#[test]
fn decodes_fragmented_mp4_flac_fixture() {
    let decoder =
        Decoder::new(fixture("tone_stereo_44100_frag.m4a")).expect("open fragmented mp4 flac");
    let (format, frames) = decode_all(decoder);
    assert_eq!(format.sample_rate, 44_100);
    assert_eq!(format.channels, 2);
    assert!(frames > 40_000, "expected ~1s of frames, got {frames}");
}

#[test]
fn seek_lands_near_requested_position() {
    let mut decoder = Decoder::new(fixture("tone_stereo_44100.flac")).expect("open flac");
    decoder.seek(Duration::from_millis(500)).expect("seek");
    let buf = decoder
        .next_packet()
        .expect("decode")
        .expect("packet after seek");
    assert!(buf.frames() > 0);
}

#[test]
fn truncated_file_errors_without_panicking() {
    let bytes = std::fs::read(format!(
        "{}/tests/fixtures/tone_stereo_44100.flac",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let truncated = bytes[..bytes.len() / 3].to_vec();
    let source: Box<dyn AudioSource> = Box::new(MemorySource::new(truncated));

    match Decoder::new(source) {
        Err(_) => {} // probing failed outright: fine, no panic.
        // Either running to completion or hitting an error partway is fine;
        // a panic is not.
        Ok(mut decoder) => while let Ok(Some(_)) = decoder.next_packet() {},
    }
}

#[test]
fn bit_flipped_file_errors_without_panicking() {
    let mut bytes = std::fs::read(format!(
        "{}/tests/fixtures/tone_stereo_44100.flac",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    for i in (100..bytes.len()).step_by(97) {
        bytes[i] ^= 0xFF;
    }
    let source: Box<dyn AudioSource> = Box::new(MemorySource::new(bytes));

    match Decoder::new(source) {
        Err(_) => {}
        Ok(mut decoder) => while let Ok(Some(_)) = decoder.next_packet() {},
    }
}
