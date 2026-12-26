# Integrations: MPRIS, scrobbling, Discord presence

The `integrations` crate holds everything that connects the player to the rest of the desktop. Each part
reads the app's player through `app_core::Player` (`state()` and `subscribe()`) and calls the same trait
back when it controls playback, so none of it knows about gpui or TIDAL.

Nothing here can take the app down: no session bus, no token, no Discord and no network each end as a
status line, not an error dialog.

```rust
let mut integrations = Integrations::start(player, config.integrations, secrets, window);
for status in integrations.statuses() {
    println!("{}: {:?}", status.name, status.state);
}
// on quit
integrations.shutdown();
```

`statuses()` has one entry per integration, in order: MPRIS, ListenBrainz, Last.fm, Discord. Each is
`Running`, `Disabled` (off in the config), `NotConfigured` (the user has not set it up — show it calmly)
or `Failed` (it should have run and could not).

## Environment variables

| Variable | What it is | Needed for |
| --- | --- | --- |
| `DUNLIN_LASTFM_API_KEY` | the application's Last.fm API key, from <https://www.last.fm/api/account/create> | Last.fm |
| `DUNLIN_LASTFM_API_SECRET` | the shared secret of that same application | Last.fm |
| `DUNLIN_DISCORD_APP_ID` | a Discord application id, from <https://discord.com/developers/applications> | Discord presence |
| `DBUS_SESSION_BUS_ADDRESS` | set by the desktop session; read, never written | MPRIS |

The API key and secret are deliberately not compiled in: they belong to whoever builds the app, and a
secret in the source would be published with it. Without them Last.fm reports `NotConfigured` and
everything else keeps working.

User secrets — the ListenBrainz token and the Last.fm session key — never go in the config file. They go
through the `SecretStore` trait, which the app implements on the OS keyring, under these keys:

- `listenbrainz.user-token`
- `lastfm.session-key`
- `lastfm.username` (not secret, stored alongside so both are cleared together)

## Config keys

Serde, with a default for every field, so an old or partial config file still loads. Shown as JSON with
the defaults:

```json
{
  "mpris":    { "enabled": true,  "bus_name_suffix": "dunlin", "identity": "Dunlin", "desktop_entry": "dunlin" },
  "scrobble": { "queue_capacity": 1000, "retry_base_secs": 30, "retry_max_secs": 3600, "max_attempts": 20, "queue_dir": null },
  "listenbrainz": { "enabled": false, "base_url": "https://api.listenbrainz.org", "timeout_secs": 10 },
  "lastfm":   { "enabled": false, "api_url": "https://ws.audioscrobbler.com/2.0/", "timeout_secs": 10 },
  "presence": { "enabled": false, "app_id": "", "timestamps": "elapsed", "large_image": "" }
}
```

- `mpris.bus_name_suffix` ends up as `org.mpris.MediaPlayer2.<suffix>`. Two instances of the app cannot
  own the same name; the second one reports `Failed`.
- `scrobble.queue_dir` unset means the app data dir (`~/.local/share/dunlin` on Linux), where the queues
  are `scrobbles-listenbrainz.jsonl` and `scrobbles-lastfm.jsonl`.
- `listenbrainz.base_url` can point at a self-hosted instance.
- `presence.timestamps` is `elapsed`, `remaining` or `off`. `presence.enabled: false` is the
  `--no-presence` switch.
- `presence.large_image` is an asset key uploaded to the Discord application; empty sends no image.

## What the scrobbling rules are

Both services get the same decision, from `ListenTracker`:

- now-playing as soon as a track starts playing;
- a scrobble once the track has *actually been played* for half its length or four minutes, whichever
  comes first, and only for tracks longer than 30 seconds;
- pausing does not count (the position stands still), seeking does not count (the jump is too large to be
  playback), restarting a track is a new listen, and skipping early does not scrobble at all;
- the timestamp is when playback of that track started, not when the scrobble was sent.

Listens that could not be sent go to a bounded file of JSON lines, written atomically, and are retried
with exponential backoff (30 s doubling to an hour). A service that refuses a listen for good gets it
dropped; a service that needs the user (an expired Last.fm session) keeps everything queued until the
user authorises again.

## Manual tests on the owner's machine

None of this needs a TIDAL account except playback itself. Every toggle below is in
Settings (**Ctrl+,**) → Integrations, and each one takes effect immediately — no restart,
because the settings page's `enabled` flags are followed live by the app and started or
stopped on their own thread.

### MPRIS (needs a desktop session)

Turn "Desktop media controls (MPRIS)" on in the Integrations section; the row says
"Running on the session bus as org.mpris.MediaPlayer2.dunlin" once it has, or "No session
bus" if there is none. Start the app, play something, then in a terminal:

```sh
nix shell nixpkgs#playerctl
playerctl --list-all                 # expect org.mpris.MediaPlayer2.dunlin, shown as "dunlin"
playerctl -p dunlin metadata         # title, artist, album, length, artUrl, trackid
playerctl -p dunlin status           # Playing
playerctl -p dunlin pause            # the app pauses; status becomes Paused
playerctl -p dunlin play-pause
playerctl -p dunlin next
playerctl -p dunlin previous
playerctl -p dunlin position 30      # jumps to 0:30
playerctl -p dunlin position 10+     # relative seek
playerctl -p dunlin volume 0.3       # the app's volume slider moves
playerctl -p dunlin stop             # pauses and rewinds to the start
playerctl -p dunlin raise            # the window comes to the front
```

Also worth a look: the media keys on the keyboard, and the media widget in GNOME Shell or KDE Plasma
(title, artist, album art and the transport buttons). `dbus-monitor "type='signal',
interface='org.freedesktop.DBus.Properties'"` shows the property updates; there should be one per track
change, not one per second.

### ListenBrainz

1. Log in at <https://listenbrainz.org> and copy the user token from <https://listenbrainz.org/settings/>.
2. Turn "ListenBrainz scrobbling" on, paste the token into the masked box (it only ever shows dots — the
   box also refuses Copy and Cut) and press "Check token". The app validates it with
   `GET /1/validate-token` before saving anything: a wrong token is refused and nothing goes to the
   keyring; a good one is stored there (never in the settings file) and the row shows your account name,
   the number of listens waiting and when one was last submitted. "Forget token" deletes it again, which
   turns the row back to "No user token yet".
3. Play a track past half its length, then look at <https://listenbrainz.org/user/YOUR_NAME/> — the listen
   should be there, with the right timestamp.
4. Offline test: disconnect the network, play two tracks through, reconnect. Both listens should arrive
   within the backoff window, oldest first. `~/.local/share/dunlin/scrobbles-listenbrainz.jsonl` holds
   them in the meantime and is empty afterwards.

### Last.fm

1. Create an API account at <https://www.last.fm/api/account/create>; it gives an API key and a shared
   secret.
2. Export them before starting the app:
   ```sh
   export DUNLIN_LASTFM_API_KEY=...
   export DUNLIN_LASTFM_API_SECRET=...
   ```
   Without them the row says "Not configured: set the API key (see docs/integrations.md)" and offers no
   button — there is nothing it could do yet.
3. Turn "Last.fm scrobbling" on and press "Connect". That calls `auth.getToken` and opens
   `https://www.last.fm/api/auth/?api_key=...&token=...` in your browser (and shows the same URL under the
   button, in case nothing opened it for you).
4. Click "Yes, allow access" there, then come back and press "I have authorized": it calls
   `auth.getSession` and stores the session key in the keyring — never in the settings file. The session
   key does not expire. The row now shows your account name and a "Disconnect" button in place of
   "Connect"/"I have authorized".
5. Play a track past half its length and check <https://www.last.fm/user/YOUR_NAME> — the scrobble should
   appear, and "Scrobbling now" should have appeared when the track started.
6. To test re-authorisation, revoke the application at
   <https://www.last.fm/settings/applications> and play another track: the app should report that Last.fm
   needs authorising again and keep the listen queued. "Disconnect" deletes the stored session (and the
   remembered account name) and puts "Connect" back.

### Discord presence

1. Create an application at <https://discord.com/developers/applications>, copy its id, and optionally
   upload art under Rich Presence → Art Assets (the key goes in `presence.large_image`).
2. `export DUNLIN_DISCORD_APP_ID=...` and turn "Discord rich presence" on in the settings page. Without the
   variable the row says "Not configured: set DUNLIN_DISCORD_APP_ID" and there is nothing further to do;
   with it, start the app with Discord running.
3. Play something: the Discord profile should read the track title, the artist below it, the album as the
   image tooltip, and a time bar that counts up (or down, with `"timestamps": "remaining"`).
4. Pause: the presence disappears. Resume: it comes back.
5. Quit Discord while the app plays on: the row should say "Discord is not running" rather than an error.
   Start Discord again and the presence should reappear by itself within a few minutes (reconnect backs
   off from 15 s to 5 minutes), and the row goes back to "Connected to Discord".

### Keep the screen awake while playing

Not one of the four rows above — it has no settings-page section of its own and is not an
`IntegrationsControl` row, just a plain toggle: **Settings → Playback → "Keep the screen
awake while playing"**. While something is playing it asks the desktop not to blank the
screen or idle-suspend, and lets go the moment you pause; turning the setting off releases
it immediately even mid-track.

The backend (`crates/integrations/src/awake/`) is logind on Linux, `IOPMAssertion` on
macOS and `SetThreadExecutionState` on Windows; anywhere else it is a no-op stub that lets
the screen blank as normal. Play something with the toggle on and the screen should not
blank or lock on its own; pause and the normal timeout should apply again. On Linux,
`systemd-inhibit --list` should show Dunlin holding an `idle`/`sleep` inhibitor while
playing, and nothing once paused.

## What is verified without a desktop

`cargo test -p integrations` covers the pure mappers, the tracker rules, the queue (persistence, bounds,
retries, dropping), both HTTP clients against an in-process server (success, 401/403, 429 with
`Retry-After`, 400, 500, timeout, refused connection, Last.fm's documented error codes), the presence
activity builder and its reconnect behaviour against a fake backend, and the assembly end to end: a fake
player plays a track and a real HTTP request arrives at a fake ListenBrainz.

The MPRIS server is also tested end to end over a real session bus when one is available
(`crates/integrations/tests/mpris_session_bus.rs`), and skips itself when there is none. Media keys,
desktop widgets, Discord's own client and the real Last.fm and ListenBrainz services can only be checked
on a desktop, which is what the steps above are for.
