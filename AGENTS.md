# AGENTS.md

Native desktop client for the TIDAL music streaming service, written in Rust with gpui.
Reference for look and architecture: Hummingbird (https://github.com/hummingbird-player/hummingbird,
gpui, local library only). This app is the same kind of app but its library is TIDAL.

Name: Dunlin (a shorebird). Do not use TIDAL branding or logos; Dunlin is an unofficial third-party client.

## Rules

- gpui is the UI toolkit. No webview, no Electron, no web component.
- Everything runs through the devShell: `direnv exec . <cmd>` from the repo root (flake.nix + .envrc).
- Structure: Cargo workspace, one crate per concern, many small files, one public type per file
  where practical, no god modules. Split a file before it passes ~300 lines.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
  must pass before every commit. No `unwrap`/`expect` outside tests. Errors via `thiserror`.
- UI code never calls the network or decodes audio directly: it talks to services through traits
  (so tests use fakes). Tests must never need a TIDAL account or network access.
- Never commit tokens, client secrets or a user's session. Secrets come from the environment or the
  OS keyring; `.env` is gitignored.
- Git: conventional commits, one commit per finished step. Identity is set repo-locally
  (Thijs van Waaij, GitHub noreply). Never change git config. Never add Co-Authored-By, Claude or
  Anthropic trailers or "generated with" footers anywhere (commits, PRs, docs).
- Disk: build output lives in `target/`; scratch under `$TMPDIR`, removed afterwards. Run `cargo clean`
  at the end of a job if `target/` is above ~5 GiB and nothing is running.
- The agent host has no GPU and no TIDAL account. Prove UI with the headless screenshot recipe
  (Xvfb + Mesa lavapipe, see docs/plans) and say what was and was not proven.

## Layout (target)

See `docs/plans/2026-11-27-tidal-gpui-app-design.md`.
