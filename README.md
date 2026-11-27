# Dunlin

A native desktop client for TIDAL, written in Rust with [gpui](https://www.gpui.rs/). Dunlin is to TIDAL what
[Hummingbird](https://github.com/hummingbird-player/hummingbird) is to a local music folder: a fast, small,
good-looking player with no web component.

> **Unofficial.** Dunlin is not affiliated with, endorsed by or connected to TIDAL. It uses the same
> unofficial client interface as other open-source TIDAL players, which is a grey area under TIDAL's terms of
> service. Use it with your own account and at your own risk. It ships no TIDAL credentials and no TIDAL
> branding.

**Status: early development, nothing to install yet.** The shell UI runs on fake data; login, catalog and
playback are being built phase by phase.

## Planned

Hi-res playback (PKCE login), gapless, ReplayGain, search, albums, artists, playlists, mixes and radio,
collection and favorites, synced lyrics, queue, MPRIS and media keys, Last.fm and ListenBrainz scrobbling,
Discord presence, casting (Chromecast, DLNA), visualiser, music video.

See [docs/plans](docs/plans) for the design and [docs/research](docs/research) for how other clients do it.

## Run

Needs Nix with flakes. The repo is private, so use the ssh form:

    nix run git+ssh://git@github.com/Waayway/dunlin -- --fake     # UI on fake data, no login
    nix run git+ssh://git@github.com/Waayway/dunlin               # real mode: sign in with TIDAL

On a non-NixOS distribution the GPU driver may need [nixGL](https://github.com/nix-community/nixGL).

## Build

The dev shell carries the toolchain and system libraries:

    direnv allow          # or: nix develop
    just check            # fmt, clippy, tests
    just run              # run the app on fake data

## License

Apache-2.0, see [LICENSE](LICENSE).

## Name

A dunlin is a small shorebird that works the tideline.
