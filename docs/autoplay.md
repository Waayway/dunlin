# Autoplay (D18, phase 25)

The owner's ask: "when a playlist is done it should go into recommended from the playlist." With repeat
off, a queue that reaches its last track with nothing queued after it no longer just stops: it fetches a
station seeded from the context that just finished and keeps playing, chaining the same way again once
that station itself runs out.

## Where it lives

The setting (`autoplay: bool`, default on, `app_settings::Settings::autoplay`, schema v18) and the trigger
live in `playback`, not in `app-ui`: the phone is used in the car with the screen off, so the feature has to
keep working without a UI thread watching it. The actual "turn a seed into ranked tracks" step is
`app_radio::build_station` — a small async function over the existing `app_core::RadioSource` and
`app_radio::station`, shared by this feature and by the desktop's manual "Start radio" action
(`app-ui/src/radio_action.rs`), so there is exactly one place that fetches-then-ranks a station.

## When it fires

`EngineEvent::TrackStarted` only ever fires for the engine's own gapless/crossfade continuation (see its
own doc comment in `audio-engine`) — a fresh `Load` (the first track of a session, an explicit skip, a
retried failure, a queue of exactly one track) never emits it. The trigger is therefore checked on every
`EngineEvent::Position` tick instead (`playback::events`, alongside the existing gapless-prefetch check):
with autoplay on, repeat off, and `Queue::peek_next()` returning `None` (nothing queued after the current
track, context or user queue), the event thread fetches once — `Inner::autoplay_fetch_in_flight` is set
synchronously in the same tick that decides to fetch, so the next tick (and a chained autoplay's own end)
cannot start a second request before the first one resolves. A position tick is frequent enough
(`POLL_INTERVAL`-ish) that this still reaches "shortly after the last track starts" in practice, well
before the gapless-prefetch window near its end — the appended tracks are ready for a gapless boundary into
them, same as an ordinary context track.

The seed is the whole finished context, weighted the same way `app-radio`'s `RadioSeed` always weighs a
queue (the end most, via `RadioSeed::from_queue`) — `playback::autoplay::seed_tracks` mirrors `app-ui`'s own
`radio_action::radio_seed_tracks`. A fetch that fails or returns nothing (everything was already queued or
filtered out) leaves the queue exactly as it was; the station is never queued twice for one session (dedup
is by track id/edition inside `app_radio::station`, across the whole seed).

## What is visible

The fetched tracks are appended to the **context** queue (`Queue::append_autoplay`), not the user queue —
ordinary rows after the ones that were already there, never clobbering anything the user queued by hand in
the meantime (appending only ever adds). Each queue entry carries an origin
(`app_core::QueueOrigin::Context`/`User`/`Autoplay`, `PlayerState::queue_origins`, parallel to `queue`);
the desktop queue page shows a small "Recommended" sub-heading right before the first `Autoplay`-origin
row. Shuffling, reordering and removing keep the tag with its track by id, carried by
`playback::queue::remap_origins`. The Android queue screen does not show this label yet — `QueueItem`
(`dunlin-core::dto`) has no origin field, so the FFI boundary would need extending first; the setting and
the underlying trigger work identically on Android, only the visual marker is desktop-only so far.

## What was not changed

`Player::restore_queue` does not persist origins across a restart: a queue restored at startup reads back
as plain `Context` even if some of it was an autoplay extension when the session ended. The feature itself
still works the same from there (autoplay checks the live queue state, not history), so this only affects
the "Recommended" label surviving a restart mid-extension — a narrow enough gap, against the size of
threading a new field through the saved-queue format, to leave for a later phase if it turns out to matter.

## What could not be tested here

No real TIDAL account and no phone on the machine that wrote this: every test above uses
`app_fakes::FakeRadio`/`FixtureResolver`/`PacedSink` fixtures, never the network. The owner is the one who
can confirm a real playlist chains into a real station, and that it is inaudible on Android with the screen
off.
