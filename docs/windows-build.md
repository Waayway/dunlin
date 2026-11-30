# Building and testing Dunlin on Windows

Dunlin has **never been compiled on Windows**. Everything here was written on a Linux host
with no MSVC: the dependency graph resolves for `x86_64-pc-windows-msvc`, and ten of the
eighteen OS-independent crates type-check for `x86_64-pc-windows-gnu`, but `app-ui` and
`dunlin` — the gpui half, which is DirectX there — have not been near a compiler that
could build them. Expect the first build to fail somewhere, and send the failure back
(see [What to send back](#what-to-send-back)).

## 1. Prerequisites

1. **Visual Studio Build Tools** with the *Desktop development with C++* workload.
   Download from <https://visualstudio.microsoft.com/visual-cpp-build-tools/>, or:
   ```powershell
   winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--quiet --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```
2. **rustup**:
   ```powershell
   winget install --id Rustlang.Rustup
   rustup default stable-x86_64-pc-windows-msvc
   ```
3. Optional, only for the icon: **Git for Windows** (for `bash`) and **ImageMagick**
   (`winget install ImageMagick.ImageMagick`).

The MSVC target is required. `x86_64-pc-windows-gnu` is used on the Linux host for
type-checking only; gpui's Windows backend wants MSVC.

Nothing else is needed: `rusqlite` compiles SQLite from its bundled amalgamation and
`rustls` compiles `aws-lc` — both with the MSVC compiler you just installed. No vcpkg, no
system OpenSSL.

## 2. Build

Open an **x64 Native Tools Command Prompt for VS 2022** (so `link.exe` is on `PATH`), then:

```powershell
git clone <this repo> dunlin
cd dunlin
cargo build --release -p dunlin
```

If it fails, **stop here** and run:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-report.ps1 -Release
```

That writes `dunlin-build-report.txt` — Windows version and build, CPU, rustc/cargo
versions, whether `link.exe` was found, and the first error with context. Paste the whole
file. It contains no tokens, no environment dump, no user profile path and no machine name.

## 3. Run the fakes first

```powershell
cargo run --release -p dunlin -- --fake
```

`--fake` touches no network, no TIDAL account, no Credential Manager and no settings file.
It is the cheapest way to find out whether gpui opens a window at all.

## 4. Package

```powershell
powershell -ExecutionPolicy Bypass -File scripts\package-windows.ps1
```

Produces `target\windows\Dunlin\` (`dunlin.exe`, `Dunlin.ico`, `LICENSE.txt`) and
`target\windows\Dunlin-<version>-x86_64.zip`.

The exe is **unsigned**, so SmartScreen will show *"Windows protected your PC"* on the
first run: click **More info** → **Run anyway**. Code-signing needs a paid certificate and
is assumed nowhere in this repo.

An installer (WiX or Inno Setup) is a later option. A folder plus a `.zip` needs no extra
tooling and is enough to test with.

### Embedding the icon (not done yet)

`Dunlin.ico` sits *next to* `dunlin.exe` rather than inside it, so Explorer shows a generic
icon for the binary itself. Embedding needs a resource compiled at build time — the
`winresource` crate driving `rc.exe` — which means a `build.rs` in `crates/dunlin` that is
a no-op everywhere but Windows. That build script could not be compiled or tested on the
Linux host, and shipping an untested build script that runs on every build of every
platform was the worse trade. The follow-up is three lines of `build.rs` plus a
`[target.'cfg(windows)'.build-dependencies]` entry, to be added by whoever can run it once.

## 5. Sign in

Run `dunlin.exe` and sign in. The session goes into the **Windows Credential Manager**
(`keyring` with the `windows-native` feature). The app logs which store it picked at
startup — run it from a console with `set RUST_LOG=info` to see:

```
INFO app_store::chooser: the session is stored in the OS keyring backend="the Windows Credential Manager"
```

If you instead see a warning that this build has no keyring backend, the session is going
into a file — report that, it means a feature flag got lost.

## 6. The checklist

Work through these and say which ones pass. "Did not get that far" is a valid answer for
every line.

| # | What | Expect |
| --- | --- | --- |
| 1 | The window opens | sharp text on a high-DPI display and at 125%/150% scaling, native title bar and buttons (we draw none of our own) |
| 2 | Taskbar | one grouped button; right-click it and check it is not split across two entries (that is the AppUserModelID working) |
| 3 | Shortcuts | Ctrl+K palette, Ctrl+F search, Ctrl+, Settings, Space play/pause, ← / → seek, Ctrl+V pastes into the login and token fields |
| 4 | Full screen | **F11** |
| 5 | Menu bar | there is none, and that is expected: Windows apps have no application menu bar and gpui draws none |
| 6 | Login persists | sign in, **quit the app completely**, relaunch: still signed in. This is the Credential Manager test and the one most likely to be broken. `Control Panel → Credential Manager → Windows Credentials` should list a `dunlin` entry |
| 7 | Settings survive a restart | change a setting, quit, relaunch. (`settings.json` is written with a write-then-rename; on Windows that rename is retried a few times in case an indexer has the file open — if settings ever fail to save, that is the code to suspect) |
| 8 | SMTC / media keys | **expected to do nothing.** Windows media controls are not implemented (see below). Say whether the media keys on your keyboard do something unexpected instead |
| 9 | Sleep prevention | start playing, leave it; the display must not sleep. Check with `powercfg /requests` in an **elevated** prompt — there should be a DISPLAY/SYSTEM request from `dunlin.exe`, and it must disappear within a second of pausing |
| 10 | Audio device switching | Settings → output device: switching between speakers and another device while playing |
| 11 | Bluetooth headphones | connect while playing; then disconnect mid-track and say what happens (silence, a crash, a resume on speakers) |
| 12 | Default-device change | change the Windows default playback device while Dunlin is playing and say what happens |
| 13 | Discord presence | if you run Discord: Settings → Integrations → Discord, then play something. It talks over a named pipe on Windows and is expected to work |
| 14 | Scrobbling | ListenBrainz / Last.fm are plain HTTPS and have no OS-specific part; a quick check is still worth it |

## Known gaps on Windows, stated up front

- **No OS media controls.** No `SystemMediaTransportControls` panel, no media-key
  handling, no lock-screen artwork. On Linux MPRIS covers all of that over D-Bus. The
  Windows equivalent needs an `HWND` and lives on the window's message loop, which gpui
  owns. The app reports it: Settings → Integrations shows the media-controls row as *not
  available on this platform*. The follow-up is written up in the phase 10 report — in
  short: gpui's `Window` does implement `raw_window_handle::HasWindowHandle`, so the
  `HWND` is reachable; what is missing is an owner for the SMTC object on gpui's main
  thread, in `crates/dunlin`, fed from `cx.foreground_executor()`.
- **The icon is not embedded in the exe.** See above.
- **The exe is unsigned.** See above.
- **No MSI/installer.** See above.

## What to send back

1. `dunlin-build-report.txt` from `scripts\build-report.ps1 -Release` — always, whether it
   succeeded or not.
2. The checklist above with a pass/fail/not-reached per line.
3. For anything that looks wrong on screen: a screenshot.
4. For a crash: the terminal output of `set RUST_LOG=warn` then `dunlin.exe`, or the
   Windows Event Viewer entry under *Windows Logs → Application*.

Please do not paste anything from `RUST_LOG=trace` without reading it first — the HTTP
layer logs URLs, and a TIDAL URL can carry a session token.
