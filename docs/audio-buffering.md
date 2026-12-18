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

## Local cache (D17, phase 22b)

The second half of D17: a **setting, off by default**, that keeps a complete copy of a track that was
actually played (to the end, or at least half of it) in the app's private storage, up to a size the owner
picks, replayed from disk with no network at all. Unlike the spool above, this storage survives a track
change, a restart and a crash — it is a cache, not a buffer — which is exactly why D2 (no audio caching in
any release) had to be explicitly, personally reversed for this one owner's own builds (D17) rather than
quietly extended to cover it.

### What is cached, and when

A track is promoted into the cache only once it has actually played past the point of no return: credited
*playing* time (never a seek's jump, never paused time — the same accounting `app_core::ListenTracker`
already uses for scrobbling) reaching half the track's duration (`playback::cache_promotion::CachePromotion`).
A track skipped before that — including a gapless-prefetched *next* track that never starts, or starts and
is skipped early — is never kept: its spool file is deleted exactly as it always was under `BufferAhead::Long`.
There is no separate "finished to the end" check: playing a track through to its end necessarily plays past
its own halfway point first, so the one threshold covers both of the brief's cases.

Mechanically, this rides on top of the phase 22a spool rather than fetching a track twice: enabling the cache
makes `playback::source_factory::build_source` spool the track in full even if `Read-ahead` is set to
`Standard` (there is otherwise never a complete file to keep), and `audio_engine::source::spool::SpoolSource`
gained a `Promotion` — a `should_keep` flag, read only at `Drop`, and an `on_promote` callback run with the
finished file's path instead of deleting it. `CachePromotion` is what flips that flag, from the very same
position ticks that already credit a listen. The flag is staged (`Inner::pending_cache_keep`) between the
source being built and the engine's own `TrackStarted` confirming which track it was actually for, so a load
that gets superseded before it is ever confirmed current cannot credit playback time — or a promotion —
against the wrong track.

### The cache itself (`audio-cache`, a new crate)

A small, platform-free crate (compiles for Android unchanged, like `audio-engine`) holding an on-disk,
size-bounded, least-recently-used cache: `AudioCache::{lookup, record_hit, record_miss, promote, invalidate,
clear, set_max_bytes, set_protected}`. Each entry's on-disk name is a hash of the track id *and* quality
(`audio_cache::key::file_name`) — never the title, same discipline the spool's own file names already follow.
An index file (`index.json`, write-temp-then-rename, the same atomicity `app_settings`'s own settings file
uses) holds each entry's file name, size, quality and a logical recency counter (not wall time, so eviction
order is exact and deterministic to test). Loading the index verifies every entry against the directory it
describes: a missing file or one whose recorded size no longer matches is dropped — and the stray file, if
any, removed — rather than trusted, so a crash can never leave the index pointing at something missing or
half-written. Eviction walks oldest-used-first until back under budget, skipping whatever `set_protected` was
last told is the track currently playing or queued up next (`playback::events`, at every `TrackStarted`).

Replaying a cache hit never touches the network: `load.rs` looks the track up *before* calling the
`StreamResolver` at all, and only calls it when there is no hit or the cached quality is too low for what
`QualityPreference` now asks for (`source_factory::cache_write::{minimum_quality, cached_quality_is_sufficient}`)
— in which case the network is used and, once that new download is itself played past halfway, it replaces
the old entry (`AudioCache::promote` always keeps at most one entry per track, deleting the file it replaces).
A cached file that turns out unreadable or corrupt is dropped from the index and the resolve falls through to
the network, logged, exactly as the brief asks.

### Where it lives, and its limits

Durable storage, not disposable cache storage, on purpose — unlike the spool and the cover-art cache, which
the OS may clear without asking and which would be useless here: desktop under `directories::ProjectDirs`'
**data** dir (`~/.local/share/dunlin/audio-cache` on Linux, the same directory `app_history`'s SQLite file
already uses), Android under a subdirectory of `Context.getNoBackupFilesDir()` — chosen over `getCacheDir()`
for the same reason, and excluded from Android's auto-backup so a cached track is never silently copied to
a cloud backup either. The size is one of four choices (1/5/10/20 GB, default 5 — `app_core::AudioCacheLimit`),
off by default (`app_core::AudioCacheSettings`); lowering the limit evicts down to it immediately
(`AudioCache::set_max_bytes`), the same "now, not at the next write" promise the cover-art cache already
makes. Settings schema v16 → v17 (`app_settings::migrate`): purely additive, so there is no `upgrade_16_to_17`
— an older file's missing field lands on `AudioCacheSettings::default()`, which is exactly the "no cache at
all" behaviour it already had.

### Privacy, hygiene, and what is honestly *not* done

Nothing here is encrypted — it sits in the app's own private storage (not the device's shared media store),
which this document says plainly rather than overclaiming. Signing out clears it (`dunlin_core::Core::logout`,
which is the one path both the desktop's own sign-out action and Android's FFI `logout` both call), so nothing
cached under one TIDAL account outlives that session on a shared machine. It never leaves the device: there is
no export, and no code path anywhere sends a cached file, its path, or its index anywhere but the local
filesystem.

**Desktop** has the Storage section's switch, size choice, "Currently using X" and "Clear cache" button next
to the cover-art cache row, and a `tracing::info!` line (on/off, limit, usage, entry count, hits, misses)
logged whenever the setting is applied. **Android** (phase 22b2) has the matching `dunlin-ffi` exports
(`audio_cache`/`set_audio_cache`/`audio_cache_usage`/`clear_audio_cache`), a "Keep played tracks" switch and
size choice near Settings > Read-ahead, a "Currently using X" line, a "Clear audio cache" button behind a
confirmation, and a `cache: on/off, size, entries, hits/misses` Diagnostics line next to the network and
audio-sink ones. The cache directory is Android's `noBackupFilesDir`, not `filesDir` or `cacheDir` — durable,
like the settings file and the play history, but excluded from the OS's own backup the same way they are
not.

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
  on the JVM (`MappingTest`) — all for `buffer_ahead`; see below for what `audio_cache` has and has not.
- The cache core (`audio_cache::tests`, spread across `key`/`index`/`store`): promote-then-hit; LRU order
  with a logical recency clock; lowering the limit evicts immediately; the currently-playing track survives
  eviction even as the oldest entry; promoting a track again at a different quality replaces the old file and
  deletes it; `clear` empties both the files and the index; a missing index, a truncated (corrupt) index, an
  entry whose file is missing, and an entry whose file is the wrong size (a stand-in for a crash mid-write)
  are all dropped rather than trusted, without panicking; the on-disk file name never contains the track id
  or a title.
- The spool's promotion mechanism in isolation (`audio_engine::source::spool::tests`): a fully downloaded
  file with `should_keep` set is handed to `on_promote` instead of deleted; one abandoned partway through is
  deleted even with `should_keep` set (never a partial file kept); one finished but never asked to be kept is
  deleted exactly as before this phase existed.
- The wiring in `playback` (`source_factory::tests`, `cache_promotion::tests`): a cache-write request forces
  full spooling even under `BufferAhead::Standard` and promotes the finished file into a real `AudioCache` on
  drop once kept; the played-enough tracker crosses its threshold at exactly half a track's duration (not
  `ListenTracker`'s lower scrobble minimum), including for a short track, and never crosses it on an early
  skip; quality tags round-trip through their on-disk string and an unrecognised one reads as the lowest
  quality rather than failing; every `QualityPreference` has a minimum quality a hit must meet.
- Default-off changes nothing: with the cache disabled, `load.rs` never calls into `AudioCache` at all (no
  lookup, no promotion wiring is even constructed) — the same "byte-for-byte today's behaviour" proof
  `BufferAhead::Standard` already has for the spool.

## What is not proven

Nothing here ran against a real network, a real TIDAL account, a real phone or a real car. Every test above
uses a local loopback HTTP/DASH fixture server or an in-memory fake source; the dropped-connection tests
simulate a drop by the test server closing early, not by an actual cell hand-over. The owner's own drive is
what will tell whether the Diagnostics `buffering:` line actually lands on "stalls" or "underruns" for his
reported stutter, and whether `Long` measurably reduces it.

The local cache adds its own gaps on top of that. Nothing exercises a *real* cache hit end to end through a
running `EnginePlayer` (play a real-shaped track past halfway, drop it, reload the same track id, and assert
the network fake was never called) — the coverage above proves each link of that chain (the promotion flag,
the spool handing off its file, the cache storing and returning it, the quality-floor comparison) separately
rather than as one running player, for lack of remaining time in this phase. Android's half is entirely
unbuilt (see the "Privacy, hygiene" section above and the phase 22b report), so nothing here says anything
about a phone's `noBackupFilesDir`, its storage limits, or Android's own backup exclusion actually behaving
as documented — that is read from the platform's own documentation, not exercised by a test. And the
"never evict the playing/next track" guarantee is proven at the `audio_cache` level (a protected key survives
eviction) and wired from `playback::events` on every `TrackStarted`, but not proven against a real race
between a promotion on one thread and an eviction from another beyond what the crate's own mutex already
serialises — there is no stress test hammering both at once.
