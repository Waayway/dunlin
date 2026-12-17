# Audio buffering (D17, phase 22a)

The owner's report, driving with the Android app: "it many times stops for a brief second and then
continues." Two different mechanisms answer it, and a third exists to tell them apart. This is the one
document for all three — what is buffered, where, for how long, how a dropped connection is handled, what
the tests actually proved, and what they could not.

## The two buffers between the network and the speaker

**1. The in-memory read-ahead.** Always on, unconditionally, regardless of the `BufferAhead` setting below —
this is what the engine has always done:

- `HttpSource` (BTS, the common case: MP3/AAC/FLAC over one URL) keeps `read_ahead_capacity` bytes buffered
  ahead of what the decoder has consumed — 4 MB (`source/http/mod.rs`), roughly 30 seconds of 1 Mbps
  lossless.
- `DashSource` (hi-res, segmented) keeps `prefetch_segments` segments fetched ahead — 3
  (`source/dash/config.rs`), roughly 12 seconds for a typical segment length.

A signal dip longer than that window — a tunnel, a dead zone, a cell hand-over — empties the buffer before
the connection recovers, and the decoder blocks waiting for bytes that are not there yet. That wait is a
**stall** (see "Measuring it" below) and, if it is long enough, the stutter the owner hears.

**2. The disk spool (`BufferAhead::Long`, the default).** A `SpoolSource` (`audio-engine/src/source/spool/`)
wraps the network source and writes everything it reads into a temporary file, one connection, sequentially,
as fast as the network gives it — bounded only by the track's own size, never by an in-memory window. The
decoder reads from that file instead of from the network directly, so:

- playback can start as soon as the decoder's own container probe has enough bytes on disk, without waiting
  for the whole track;
- a read that is already on disk is a local file read, never a network wait, however long ago it was
  fetched;
- RAM stays small (one file handle and a ring of in-flight state, not megabytes of buffered audio) — the
  point of writing to disk rather than growing the in-memory window instead.

Both the **current** track and the **next** one (the existing gapless prefetch,
`playback::load::resolve_and_queue_next`) go through the same `source_factory::build_source`, so under
`Long` the next track is also spooled to disk in full while the current one plays — never more than current
+ next on disk at once, since the engine only ever keeps one track queued ahead and the prior "current"
spool is dropped (and its file deleted) at the gapless boundary.

### Where the spool file lives

A `SpoolConfig { dir, ahead }` the host hands in at player construction (`EnginePlayer::new`'s `spool_dir`
parameter): the desktop's XDG cache dir (`directories::ProjectDirs` → `<cache>/spool`, same crate
`app-images` already uses for the cover cache) or, on Android, a `spool` subdirectory of the app's own cache
dir (`Context.getCacheDir()`, already passed in as `RealDirs.cache_dir` through `dunlin-ffi`'s `CoreConfig` —
no new plumbing was needed there). Each file is named by hashing the resolved stream URL
(`source/spool/name.rs`) — **never** the track's title — and is:

- deleted when the `SpoolSource` is dropped (track finished, skipped, or the prefetch it belonged to was
  cancelled);
- wiped of every leftover `.spool` file at host start-up (`wipe_spool_dir`, called once before anything
  plays) — a file that survived a crash belongs to a track no longer in the queue, and nothing after a
  restart knows what it was;
- never written at all if free space is under 500 MB (`source::spool::disk::MIN_FREE_BYTES`) — the source
  falls back to exactly today's in-memory-only behaviour and logs why, because buffering ahead must never be
  the reason a track fails to play.

### What is *not* spooled

- A local `file://` fixture (this app's own tests, never a real TIDAL stream): it is already a plain file on
  disk, so wrapping it in a spool would only hash its name into a second, pointless copy.
- A DASH track **after a time-seek**: seeking by time restarts the DASH fetch directly at the segment
  holding the new position (`TimeSeekSource::restart_at`) and hands the decoder that raw source, bypassing
  the spool for the rest of that track. Byte-seeking a spooled `HttpSource` track, by contrast, stays inside
  the spool: a seek landing in the already-fetched span is a local file read, and a seek beyond it resumes
  the network fetch at that offset into the same spool file.

## A dropped connection

Both `HttpSource` (its seekable, range-request path) and `DashSource` retry a failed chunk or segment with
exponential backoff before giving up: 0.5 s, 1 s, 2 s, 4 s, then every 5 s, until 90 seconds of *total
waiting* have been spent on that one fetch (`source::retry::RetryPolicy`) — only then does the track fail.
A retry **resumes at the byte offset or segment it was already fetching**; it never restarts the track from
the beginning. Every second spent waiting on a retry counts as stalled time in the same counter a plain
buffer-empty wait does (below) — from the engine's point of view a dropped connection and an empty buffer
are the same symptom, just a longer one.

## Measuring it: the Diagnostics `buffering:` line

Every time a source's read has to wait because its buffer is empty — whether that is a plain in-memory
read-ahead running dry or a dropped-connection retry in progress — one **stall** is counted and the
milliseconds waited are added to a running total (`source::stall::StallCounters`, shared by every source an
`EnginePlayer` opens). Each stall is also logged at `info` with the track id and the wait, which is where to
look first if the Diagnostics numbers alone are not enough.

The Android Diagnostics screen (Settings → Diagnostics, visible to everyone, not only a debug build) shows
it next to the audio sink's own underrun count — the other possible cause of the same symptom, measured
independently by `AudioSinkReport` on the Kotlin side:

```
Network: 3 stall(s), 11.2 s waited; Audio: 0 underrun(s)
```

Read it as: **stalls climbing** means the network ran dry — the case `BufferAhead::Long` exists to reduce;
**underruns climbing instead** means the audio thread itself ran dry, a separate problem this phase does not
touch. Both are since-player-start counters, not per-track: nothing upstream of the counter knows where a
track boundary is except the engine's own `TrackStarted` event, and resetting on every track would hide a
slow drip of short stalls that only adds up to something worth noticing over several tracks — exactly the
"many times" of the owner's own report. (The counter does also keep a per-track pair internally, for a log
line that names *which* track stalled; only the since-start pair is wired to this screen today.)

## The setting

`BufferAhead { Standard, Long }` (`app_core::BufferAhead`), `Long` by default — Settings → Playback →
Read-ahead on the desktop, Settings → Read-ahead on Android (next to Streaming quality). `Standard` is
defined to be exactly today's behaviour: no spool, the in-memory read-ahead only. Settings schema v15 → v16
(`app_settings::migrate`) adds the field; unlike every other field added by an earlier version, an **existing**
install also lands on `Long`, not on the behaviour it already had — the one deliberate exception in that
file's whole migration history, because this is the owner's own fix for stutters he already hears, not a
feature an unrelated install should be surprised by (see `app_settings::migrate`'s v16 note and D17).

Changing it takes effect from the next track resolved on: a track already spooling, or already not
spooling, finishes exactly as it started. It reaches the engine through `PlayerSettings::set_buffer_ahead`
(no engine command needed — it only picks which source factory the next `Load`/`QueueNext` uses), and on
Android through `dunlin-ffi`'s `set_buffer_ahead`/`buffer_ahead`, pushed reactively from the Kotlin settings
store the same way the AI-track filter already is.

## What the tests actually proved

- The stall counter: a fake slow source causes a measured, logged stall, and the count/wait survive a track
  change (`source::stall`).
- The resume logic: a local test HTTP server that drops the connection a few times and then recovers is
  survived with no track failure; one that never recovers fails the track only after the retry budget is
  spent, proven fast with a shrunk schedule rather than waiting out the real 90 seconds
  (`source::http::tests`, `source::retry::tests`).
- The spool core: bytes read back out of a spool file checksum-equal to the original source; a seek inside
  the already-fetched span never touches the wrapped source again, one beyond it does; the file disappears
  on drop; a leftover file is wiped at start-up and spooling still works afterwards; the low-disk guard
  refuses to spool regardless of the setting (`source::spool::tests`).
- The setting wired end to end: `Standard` builds exactly today's (non-spooling) sources and proves nothing
  is ever written to the spool directory; `Long` spools a DASH source the same way it spools an HTTP one
  (`playback::source_factory::tests`).
- The full pipeline, not just the spool in isolation: a real `DashSource` played through a real `EnginePlayer`
  under the default `Long` setting — this is what caught `SpoolSource::is_seekable` unconditionally
  reporting `true`, which made symphonia reject a spooled DASH stream as corrupt (fixed: it now mirrors
  whether the byte length is known, matching `HttpSource`'s own honesty) — plus gapless advance, a mid-track
  seek, and a cancelled prefetch's fetch thread genuinely stopping rather than merely slowing down
  (`playback::engine_player::tests`).
- The settings migration and round trip, Rust-side and through `dunlin-ffi`'s FFI surface
  (`app_settings::migrate::tests`, `dunlin_core`/`dunlin_ffi` settings tests), and the Kotlin enum mapping
  on the JVM (`MappingTest`).

## What is not proven

Nothing here ran against a real network, a real TIDAL account, a real phone or a real car. Every test above
uses a local loopback HTTP/DASH fixture server or an in-memory fake source; the dropped-connection tests
simulate a drop by the test server closing early, not by an actual cell hand-over. The owner's own drive is
what will tell whether the Diagnostics `buffering:` line actually lands on "stalls" or "underruns" for his
reported stutter, and whether `Long` measurably reduces it.
