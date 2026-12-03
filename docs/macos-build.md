# Building and testing Dunlin on macOS

Dunlin has **never been compiled on a Mac**. Everything here was written on a Linux host
with no Apple SDK: the dependency graph resolves for `aarch64-apple-darwin` and
`x86_64-apple-darwin`, and ten of the eighteen OS-independent crates type-check for both,
but `app-ui` and `dunlin` — the gpui half — have not been near a compiler that could
build them. Expect the first build to fail somewhere, and send the failure back
(see [What to send back](#what-to-send-back)).

## 1. Prerequisites

```sh
xcode-select --install                                   # the command line tools
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # rustup
source "$HOME/.cargo/env"
brew install imagemagick                                 # only for the icon
```

`cmake` and a C compiler come with the Xcode command line tools; `rusqlite` compiles
SQLite from its bundled amalgamation and `rustls` compiles `aws-lc`, so both need that
compiler and nothing else. No Homebrew OpenSSL, no `pkg-config` packages, no Apple
developer account.

## 2. Build

```sh
git clone <this repo> dunlin && cd dunlin
cargo build --release -p dunlin
```

If it fails, **stop here** and run:

```sh
./scripts/build-report.sh --release
```

That writes `dunlin-build-report.txt` — OS version, arch, rustc/cargo versions, target
list, and the first error with context. Paste the whole file. It contains no tokens, no
environment dump and no paths outside the repo; the one line with your machine's hostname
is `uname -a`, and it is labelled as such.

## 3. Run the fakes first

```sh
cargo run --release -p dunlin -- --fake
```

`--fake` touches no network, no TIDAL account, no keychain and no settings file. It is the
cheapest way to find out whether gpui opens a window at all. If this works and nothing
else does, that is still a very useful result.

## 4. Package

```sh
./scripts/package-macos.sh              # host architecture
./scripts/package-macos.sh --universal  # arm64 + x86_64, joined with lipo
./scripts/package-macos.sh --dmg        # also write a .dmg
```

Produces `target/macos/Dunlin.app` and a `.zip`. The signature is **ad-hoc**
(`codesign -s -`), which is free and needs no developer account — so Gatekeeper will
refuse the first launch with *"Dunlin cannot be opened because the developer cannot be
verified"*. Two ways past it:

- Right-click (Control-click) `Dunlin.app` in Finder → **Open**, then **Open** again; or
- `xattr -dr com.apple.quarantine /Applications/Dunlin.app`

### Notarisation (later, optional)

Notarising removes the Gatekeeper prompt for everyone. It needs a paid Apple Developer
account ($99/year), a Developer ID Application certificate, then
`codesign --options runtime --timestamp -s "Developer ID Application: …"` followed by
`xcrun notarytool submit … --wait` and `xcrun stapler staple Dunlin.app`. Nothing in this
repo assumes it, and nothing here needs it for your own machine.

## 5. Sign in

Run the app from Finder (not from the terminal) once, so the keychain prompt is attached
to the bundle, and sign in. The session goes into **the macOS Keychain** (`keyring` with
the `apple-native` feature). The app logs which store it picked at startup:

```
INFO app_store::chooser: the session is stored in the OS keyring backend="the macOS Keychain"
```

If you instead see a warning that this build has no keyring backend, the session is going
into a 0600 file — report that, it means a feature flag got lost.

## 6. The checklist

Work through these and say which ones pass. "Did not get that far" is a valid answer for
every line.

| # | What | Expect |
| --- | --- | --- |
| 1 | The window opens | sharp text at Retina scale, no blurry upscaling, native traffic lights (we draw none of our own) |
| 2 | Menu bar | a **Dunlin** menu with About, Settings…, Hide ⌘H, Hide Others ⌥⌘H, Quit ⌘Q, and a **Window** menu with Minimize ⌘M, Zoom, Toggle Full Screen |
| 3 | ⌘Q and ⌘H | quit and hide; ⌘, opens Settings |
| 4 | Full screen | Ctrl+⌘F, and the green button, both work. (F11 is the Linux/Windows key and is *not* expected to work here) |
| 5 | Shortcuts | ⌘K opens the palette, ⌘F search, Space play/pause, ← / → seek, ⌘V pastes into the login and token fields |
| 6 | Login persists | sign in, **quit the app completely**, relaunch: still signed in. This is the keychain test and the one most likely to be broken |
| 7 | Media keys & Now Playing | see the [media-controls checklist](#7-media-controls-checklist) below |
| 8 | Sleep prevention | start playing, leave it; the display must not sleep. Check with `pmset -g assertions` — there should be a `PreventUserIdleDisplaySleep` assertion named "Dunlin is playing audio", and it must disappear within a second of pausing |
| 9 | Audio device switching | Settings → output device: switching between the built-in speakers and another device while playing |
| 10 | Bluetooth headphones | connect while playing; then disconnect mid-track and say what happens (silence, a crash, a resume on speakers) |
| 11 | Discord presence | if you run Discord: Settings → Integrations → Discord, then play something. It talks over a Unix socket on macOS and is expected to work |
| 12 | Scrobbling | ListenBrainz / Last.fm are plain HTTPS and have no OS-specific part; a quick check is still worth it |
| 13 | Dock icon | the rust ring and cream mark on slate, not a generic blank page |

### 7. Media-controls checklist

macOS media controls (phase 12) go through `souvlaki` 0.9.3's wrapper around
`MPRemoteCommandCenter`/`MPNowPlayingInfoCenter`, owned on gpui's main thread by
`crates/dunlin/src/os_media`. **This has never run on a Mac** — it was written and unit-
tested (with a fake, no OS backend) entirely on this Linux host. The whole point of this
checklist is to find out what actually happens.

First, the log line at startup (`RUST_LOG=info` or louder) says which way it went, now with
enough detail to act on without a second round trip:

```
INFO dunlin::os_media::runtime: OS media controls registered backend="souvlaki 0.9.3" thread=ThreadId(1) run_as="a .app bundle"
```

or, if registration failed for some reason this host could not reproduce:

```
WARN dunlin::os_media::runtime: OS media controls failed to register err=...
```

`run_as` says whether this process is a `.app` bundle or an unbundled `cargo run`/`cargo
build` binary — see "Bundled vs. unbundled" below, since that distinction is one of the
suspects if registration itself succeeds but the keys still do nothing.

A failure here must never crash the app or block it from opening — if it does, that is
itself a bug worth reporting. Either way, Settings → Integrations shows the same thing in
the MPRIS row: *Active: media keys, headset buttons and Control Center can control
Dunlin*, or the failure reason in place of that text. Once at least one event has reached
the app, the row also grows a second line: *last OS media key received: Toggle, 3 s ago*
— if that line never appears no matter what you press, the OS is not routing keys to this
process at all (see "Bundled vs. unbundled" and "Who else might be grabbing the keys").

At `RUST_LOG=info`, every media key, headset button or Control Center command the app
receives logs one line with what it was routed to:

```
INFO dunlin::os_media::runtime: OS media event received, routed to event=Toggle command=PlayPause
```

If pressing a key never produces this line, the OS never gave the key to this process —
skip straight to "Who else might be grabbing the keys" rather than looking at `dunlin`'s
own code, which never ran. At `RUST_LOG=debug`, every Now Playing metadata and playback
publish also logs (`RUST_LOG=info` only logs the *first* one of each, so Settings →
Integrations and the log agree on "it published something" without debug-level spam while
playing normally).

| # | Press / do | Expect |
| --- | --- | --- |
| 7a | Play something, then open Control Center (or ⌥-click the menu bar's Now Playing icon) | Dunlin's name, the track title, artist and cover art; a scrubber at the right position |
| 7b | F7 / F8 / F9 (or Fn+F7/F8/F9, depending on keyboard settings) | previous / play-pause / next, matching the in-app transport buttons exactly — previous restarts the current track instead of going back if you are more than 3 seconds into it, same as clicking the in-app button does |
| 7c | A Bluetooth headset or AirPods' play/pause/next/previous controls | the same as the F-keys above |
| 7d | Drag Control Center's scrubber to a new position | playback jumps there immediately, same as dragging the in-app seek bar |
| 7e | Pause from Control Center, then lock the screen | the lock screen shows the same Now Playing info and still responds to its own media keys |
| 7f | Let the queue play out to the end | the Now Playing widget and Control Center's media controls disappear (nothing left to control) rather than freezing on the last track |
| 7g | Quit the app while something is playing | the Now Playing widget disappears; no crash on the way out |

### 8. The media keys probe

If the checklist above fails anywhere from 7b, `crates/dunlin/examples/media_keys_probe.rs`
isolates the question to one of three things, without any of `dunlin`'s own `Player`,
settings or UI code running at all:

```sh
cargo run --example media_keys_probe -p dunlin
```

It registers the same `souvlaki` wrapper the real app uses, from the same kind of gpui run
loop (no window), publishes one fake Now Playing item ("Dunlin probe", Playing, 0:10 of
3:00 — no real audio anywhere), and prints every event it receives with a timestamp. Press
F7/F8/F9 or a headset's buttons, then read the outcome:

| What happened | Means |
| --- | --- |
| Nothing prints, and Control Center/the menu bar's Now Playing icon shows nothing for "Dunlin probe" | **Registration problem.** `souvlaki`/`MPRemoteCommandCenter` never accepted the registration, or the probe never ran this far — check its own startup lines first. |
| Control Center shows "Dunlin probe", but pressing the keys prints nothing here | **Routing problem.** The OS accepted the registration but is not giving this process the keys — see "Who else might be grabbing the keys" below. This is the case that most needs a Mac to diagnose further, and the one `scripts/package-macos.sh`'s bundle/Info.plist work (below) and the unbundled-binary theory both aim at. |
| The keys DO print here | `souvlaki` and macOS both work end to end. The real app's own wiring in `crates/dunlin/src/os_media` — not `souvlaki`, not macOS — is what to look at next, and the richer logging above is where to look. |

Run it both ways — `cargo run --example media_keys_probe -p dunlin` (unbundled) and copied
into a `.app` shell by hand, or just note whether `run_as` differs — to tell whether the
bundled/unbundled distinction below actually matters in practice, since this host cannot
tell either way.

### 9. Bundled vs. unbundled, and who else might be grabbing the keys

Two macOS facts established from reading `souvlaki`'s source and Apple's own docs (listed
here because reasoning about them, not running them, is all this host can do):

- **`LSUIElement` is not set** in the Info.plist `scripts/package-macos.sh` writes (checked
  directly: the key is simply absent). An absent `LSUIElement` defaults to `false`, i.e.
  `NSApplicationActivationPolicyRegular` — a normal foreground app with a Dock icon and a
  menu bar, not an accessory/background one. This is the right setting for media keys:
  Apple's `MPRemoteCommandCenter`/`MPNowPlayingInfoCenter` do not require foreground
  activation policy, but there is no reason for Dunlin to be an accessory app either, and
  ruling this out first is free. Nothing to fix here; recorded so a future change to the
  Info.plist does not reintroduce it by accident.
- **Bundle identity is what distinguishes `cargo run`/`cargo build` from
  `scripts/package-macos.sh`'s output**, not anything about audio. A `.app` bundle has an
  `Info.plist` with `CFBundleIdentifier` (`app_ui::brand::BUNDLE_ID`, written by the
  package script and set at runtime via `cx.set_app_identity` in `main.rs`); a plain
  `cargo run` binary has no `Info.plist` and no bundle identifier at all. The new `run_as`
  field in the registration log line (above) says which one a given run was, precisely so
  this does not have to be guessed after the fact.

One fact this host could **not** establish, because it needs a Mac and is widely reported
rather than independently confirmed here: whether `MPRemoteCommandCenter` actually routes
hardware media keys to an **unbundled** binary at all, versus accepting the registration
calls without error but never delivering events to a process with no bundle identity. If
the probe above registers cleanly (shows up in Control Center) but never receives a key
press while run with `cargo run` (unbundled), and *does* receive them once copied into a
`.app` and run from there, that is the distinction, proven rather than assumed. Build a
bundle to test this with:

```sh
./scripts/package-macos.sh
```

Two equivalent one-line ways to run the result — both execute the identical signed binary
with the identical `Info.plist`, so they should behave the same for media keys; the point
of listing both is to try the one closer to how you'd normally launch it too:

```sh
open target/macos/Dunlin.app                                  # like double-clicking it in Finder
./target/macos/Dunlin.app/Contents/MacOS/dunlin                # the same binary, direct exec
```

It is **not known from here** whether the Now Playing association additionally needs real
audio actually playing through this process (as opposed to a merely-claimed `Playing`
state with silence, which is what both the probe and a freshly-opened, nothing-queued
Dunlin would be). The probe's fake Now Playing item has no audio behind it at all, which is
exactly what makes it a test of this: if its keys work, real audio is not required; if they
do not, that is now a real candidate rather than a guess, and worth re-testing with Dunlin
actually playing a track (checklist item 7a) before concluding anything.

**Who else might be grabbing the keys.** macOS gives hardware media keys to whichever app
most recently told `MPNowPlayingInfoCenter` it is `Playing` — if Music, a Safari/Chrome tab,
Spotify or anything else currently holds that slot, Dunlin's own keys will not arrive even
with a perfectly correct registration. To tell:

1. Open Control Center (or ⌥-click the menu bar's Now Playing icon) *before* pressing any
   key, and read whose name and artwork are shown. If it is not Dunlin (or "Dunlin probe"),
   that app currently owns the slot.
2. Pause or quit that app, then either press Play in Dunlin (checklist 7a) or re-run the
   probe — `MPNowPlayingInfoCenter`'s most-recent-`Playing` rule means a fresh `Playing`
   publish should reclaim the slot immediately.
3. If the slot now shows Dunlin and the keys still do nothing, the problem is not another
   app; it is one of the two rows above.

## Known gaps on macOS, stated up front

- **Windows still has no media controls (SMTC).** macOS media controls shipped in
  phase 12 (see the checklist above); `SystemMediaTransportControls` for Windows did
  not, deliberately, so as not to block the macOS work on an equally untestable second
  platform. `souvlaki`'s Windows backend exists and would reuse the same
  `OsMediaControls` trait; the follow-up is getting an `HWND` from gpui's `Window` via
  `raw_window_handle::HasWindowHandle` and wiring up `docs/windows-build.md`'s own
  checklist the same way this one was.
- **Cover art depends on the cache.** `souvlaki` loads art from a URL on a background
  queue; Dunlin passes the same `file://` URL (or TIDAL's own resource URL if nothing is
  cached yet) that MPRIS already uses on Linux, through the existing image cache — no new
  download path. A track whose cover has never loaded in the app may show up without
  artwork in Control Center for a moment.
- **The icon is not a TIDAL mark and never will be**, by design. Dunlin is an unofficial
  client.
- **The app is unsigned and unnotarised.** See above.

## What to send back

1. `dunlin-build-report.txt` from `./scripts/build-report.sh --release` — always, whether
   it succeeded or not.
2. The checklist above with a pass/fail/not-reached per line.
3. For anything that looks wrong on screen: a screenshot.
4. For a crash: the macOS crash report from Console.app → Crash Reports, or the terminal
   output of `RUST_LOG=warn ./target/macos/Dunlin.app/Contents/MacOS/dunlin`.
5. If item 7 (media keys) fails anywhere: the `RUST_LOG=info` startup and event lines (see
   "Media-controls checklist" above), the `cargo run --example media_keys_probe -p dunlin`
   output with which keys you pressed, and whether you tried it bundled vs. unbundled (see
   "Bundled vs. unbundled" above) — that combination is enough to place the failure in one
   of registration, routing or `dunlin`'s own wiring without another round trip.

Please do not paste anything from `RUST_LOG=trace` without reading it first — the HTTP
layer logs URLs, and a TIDAL URL can carry a session token.
