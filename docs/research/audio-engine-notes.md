# `audio-engine` dependency spike and the DASH/fMP4-FLAC question

Status: research spike, 2026-11-27/28. Crate: `crates/audio-engine`. Fixtures (ffmpeg-generated,
committed under `crates/audio-engine/tests/fixtures/`): ~1s mono/stereo sine tones in WAV, FLAC,
MP3, AAC-in-MP4, OGG/Vorbis, and a fragmented-MP4 FLAC file.

## Dependency choices

- **`symphonia` 0.6.1** (crates.io, newest stable with FLAC/MP3/AAC/ISO-MP4/OGG/WAV): built with
  `default-features = false` and an explicit feature list, so the heavy default set (ADPCM, MKV,
  Vorbis, all-meta, opt-simd) isn't dragged in just because it's the default:
  `flac, mp3, aac, isomp4, ogg, wav, pcm, vorbis, opt-simd`. `pcm` is needed for WAV's raw PCM
  codec (the `wav`/`aiff` features only register the RIFF *demuxer*; the sample codec itself is
  behind `pcm`). `vorbis` was added after the first test run: the `ogg` feature only registers the
  OGG *container*, and a real-world `.ogg` file almost always carries Vorbis audio, so decoding one
  without the `vorbis` codec feature fails with "unsupported audio codec" even though the container
  parses fine. `opt-simd` is symphonia's own SIMD fast path (pulls in `rustfft`/`strength_reduce`,
  no behavioural difference, just speed).
- **`rubato` 0.16.2**, not the newest `5.1.0`. `5.x` (and `1.0`+) rewrote the buffer API around the
  `audioadapter`/`audioadapter-buffers` crates (`Adapter`/`AdapterMut` traits over arbitrary sample
  layouts) instead of the old `Vec<Vec<T>>` per-channel buffers. That's a reasonable direction, but
  it's a materially bigger integration (a new trait family to learn and wrap) for no behavioural
  gain here — we only need a straightforward "de-interleave, feed fixed-size chunks to
  `SincFixedIn`, re-interleave" pipeline, which `0.16.2`'s plain `Vec<Vec<f32>>` API does directly.
  `0.16.2` is the last release on the old API, still on crates.io, MIT-licensed, builds clean.
  `default-features = false` (skips the `fft_resampler`/`realfft`/`num-complex` dependency chain —
  that feature is only for the synchronous `Fft` resampler, which nothing here uses). Revisit the
  `5.x` Adapter API if a future phase needs synchronous FFT resampling or non-interleaved device
  buffers directly.
- **`cpal` 0.18.2**: current stable. Its `Error`/`ErrorKind` are unified in this version (older
  cpal had a separate error enum per operation) — every `cpal::Error` is converted to a `String` at
  our boundary (`SinkError::Device`), so that detail doesn't leak.
- **`rtrb` 0.4.1**: current stable, SPSC ring buffer, `Producer`/`Consumer` are each `Send` as long
  as `T: Send` (true for `f32`) — exactly the shape needed to hand samples from the engine's write
  path to cpal's realtime callback without a mutex.
- **`reqwest` 0.13.5**, `default-features = false`, features `["blocking", "rustls"]`. `rustls` is
  reqwest's own feature name for `default-tls` behind `rustls-platform-verifier` — no OpenSSL or
  `native-tls` crate anywhere in the dependency tree (confirmed from the `cargo build` output: no
  `openssl-sys`/`native-tls` entries, only `rustls`/`aws-lc-rs`/`hyper-rustls`). Blocking, not
  async: `HttpSource`'s background read-ahead thread is a plain `std::thread`, matching the rest of
  the engine (no tokio anywhere in this crate, per the brief).
- **`thiserror` 2**, **`tracing` 0.1**: latest stable, used exactly as the brief names them.

## `cpal` device enumeration on a host with no sound card

Proven in `sink::cpal_sink::tests`: `cpal::default_host().output_devices()` does not panic. On the
actual agent host it unexpectedly returns `Ok` with **one** enumerated entry (apparently a
host-level virtual/default ALSA PCM descriptor — ALSA itself logs `cannot find card '0'` /
`Unknown PCM default` to stderr during the attempt, which is diagnostic noise cpal surfaces as part
of opening it, not a crash), rather than the empty list the brief anticipated. The important
behaviour is unaffected either way: `CpalSink::open` with a device name that matches nothing
returns `SinkError::NoDevice`, never a panic, and the default-device path returns a clean `Result`
either way (`NoDevice` or a device-level `Err`) without hanging.

## The DASH / fragmented-MP4-FLAC question

Mare/tidlers' DASH manifests describe hi-res (`HI_RES_LOSSLESS`) streams as an **init segment**
plus numbered **fragmented-MP4 segments** (`moof`+`mdat` boxes) carrying FLAC frames, versus normal
Lossless/High/Low which is one plain FLAC or AAC URL (BTS). The open question: can `symphonia`
demux FLAC out of a fragmented MP4 directly, or does `audio-engine` need a hand-rolled fallback
(parse the `dfLa` box for STREAMINFO, hand FLAC frames from each `mdat` to the FLAC decoder
directly)?

**Answer: yes, symphonia handles it directly, no fallback needed.** Built a fixture with exactly
the DASH shape — one fragmented MP4, FLAC codec, no `moov`-based sample table:

```
ffmpeg -f lavfi -i "sine=frequency=440:duration=1:sample_rate=44100" -ac 2 -c:a flac -f mp4 \
  -movflags frag_keyframe+empty_moov+default_base_moof -strict -2 tone_stereo_44100_frag.m4a
```

`ffprobe` confirms the shape: `codec_tag_string=fLaC`, `codec_name=flac`, i.e. an ISO/IEC 14496-3
`fLaC` sample entry (the box that carries the `dfLa`/STREAMINFO data symphonia's own `isomp4`
reader already knows how to parse), inside a fragmented container (`empty_moov` means there is no
upfront sample table — everything comes from `moof`/`mdat` fragments, same as a DASH segment
sequence would look once concatenated). Feeding this file straight through `audio_engine::Decoder`
(`decoder::tests::decodes_fragmented_mp4_flac_fixture`) probes, opens, and decodes it exactly like
any other fixture: correct sample rate (44100), channel count (2), and frame count, via the normal
`isomp4` (format) + `flac` (codec) features already enabled — no extra code path. This matches
symphonia's documented format table (`ISO/MP4` listed with `Gapless: No`, but gapless is a separate
concern from basic decodability).

Consequence for the DASH source (phase 2b, when real segment URLs exist): the init segment and each
numbered media segment just need to be concatenated into one continuous byte stream (e.g. an
`AudioSource` that fetches init + segment 1 + segment 2 + ... in order, exactly how a browser's
Media Source Extensions would feed a `<video>`/`<audio>` element) and handed to `Decoder::new` —
symphonia's `isomp4` reader consumes the resulting `moof`/`mdat` sequence natively. **Not proven
here** (out of scope for this phase, flagged in the brief): fetching real numbered segments over
HTTP, concatenating a growing/streamed sequence rather than one static complete file, and whether a
real TIDAL hi-res DASH manifest's segments match this exact box layout (this fixture proves the
*codec-in-container* shape works; it does not prove TIDAL's encoder settings produce an identical
box structure — that needs a real manifest + real segments, which this host has no account or
network access to fetch).

## The DASH fixture set (phase 2c)

`crates/audio-engine/tests/fixtures/dash/` is a real DASH set, not hand-cut bytes — ffmpeg's own
`dash` muxer accepts FLAC, so the segments have the box layout a DASH packager produces:

```
ffmpeg -f lavfi -i "sine=frequency=440:duration=2:sample_rate=44100" -ac 2 -c:a flac -strict -2 \
  -f dash -seg_duration 0.5 -use_template 1 -use_timeline 1 \
  -init_seg_name init.mp4 -media_seg_name 'seg-$Number$.m4s' out.mpd
```

That is `init.mp4` (760 B) + four ~8 KB `seg-N.m4s` segments + the MPD ffmpeg wrote, kept as
`stream.mpd` because its `SegmentTemplate`/`SegmentTimeline` (`timescale="44100"`,
`<S t="0" d="22528" r="2"/><S d="20752"/>`) is the timeline the tests seek against. 44 KB in total.

What this set proves (`source::dash::tests`, `engine::tests::dash`): symphonia's `isomp4` reader
decodes init+segments concatenated over HTTP out of a **non-seekable** source (phase 2a only proved
it from a seekable local file), the four segments hold exactly 88 200 frames, and a restart at a
segment boundary re-probes cleanly — the thing the phase 2b report flagged as "the thing to spike
first". What it does not prove: that TIDAL's own packager produces this box layout, or that a real
hi-res manifest's timeline matches (no account, no network here).

## 24-bit precision note

`Decoder::next_packet` always returns interleaved `f32`. `f32`'s mantissa is 24 bits (23 explicit +
1 implicit), so it represents a 24-bit PCM sample (the hi-res lossless bit depth) exactly — no
rounding from the conversion itself. (32-bit float itself is never a *source* bit depth here;
TIDAL's hi-res tier is 24-bit FLAC.)
