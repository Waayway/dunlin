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
| 7 | Now Playing / media keys | **expected to do nothing.** macOS media controls are not implemented (see below). Say whether the F7/F8/F9 keys do something unexpected instead |
| 8 | Sleep prevention | start playing, leave it; the display must not sleep. Check with `pmset -g assertions` — there should be a `PreventUserIdleDisplaySleep` assertion named "Dunlin is playing audio", and it must disappear within a second of pausing |
| 9 | Audio device switching | Settings → output device: switching between the built-in speakers and another device while playing |
| 10 | Bluetooth headphones | connect while playing; then disconnect mid-track and say what happens (silence, a crash, a resume on speakers) |
| 11 | Discord presence | if you run Discord: Settings → Integrations → Discord, then play something. It talks over a Unix socket on macOS and is expected to work |
| 12 | Scrobbling | ListenBrainz / Last.fm are plain HTTPS and have no OS-specific part; a quick check is still worth it |
| 13 | Dock icon | the shorebird, not a generic blank page |

## Known gaps on macOS, stated up front

- **No OS media controls.** No Now Playing widget in Control Centre, no media-key
  handling, no lock-screen artwork. On Linux MPRIS covers all of that over D-Bus; macOS
  needs `MPNowPlayingInfoCenter` and `MPRemoteCommandCenter`, which must be driven from
  the main thread that owns the app's run loop. gpui owns that thread and exposes no hook
  to run code on it from an integration thread, so the only honest options were "a design
  that cannot be tested from here" or "a no-op that says so". The app reports it: Settings
  → Integrations shows the media-controls row as *not available on this platform*.
  The follow-up is written up in the phase 10 report — in short: own a `MediaControls` on
  gpui's main thread from `crates/dunlin`, feed it from `cx.foreground_executor()`, and
  re-evaluate `souvlaki` once its 1.0 rewrite is published.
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

Please do not paste anything from `RUST_LOG=trace` without reading it first — the HTTP
layer logs URLs, and a TIDAL URL can carry a session token.
