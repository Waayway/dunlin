# `tidlers`, vendored

| | |
|---|---|
| Upstream | <https://codeberg.org/tomkoid/tidlers> |
| Version | 0.6.0, exactly as published on crates.io |
| Licence | MIT — `LICENSE.txt`, kept verbatim (© 2026 Tomkoid) |
| `.crate` sha256 | `75ebece2130dd0f39534e0faadddbd238d30c04f94af778e2d3473b50f780e2a` |

That sha256 is the registry checksum this repository's `Cargo.lock` carried for
`tidlers 0.6.0` before the patch, and it is also
`sha256sum ~/.cargo/registry/cache/*/tidlers-0.6.0.crate`. Keep it: it is the only way to
tell "upstream 0.6.0 plus our patch" from "0.6.0 plus something else".

The tree is the unpacked `.crate` with `.cargo-ok` (cargo's own unpack marker) removed and
nothing else added or taken away — its own `Cargo.lock`, `flake.nix`, `.envrc`, CI files
and `Cargo.toml.orig` are all upstream's and are left alone, so re-vendoring a later
release is a copy and a diff rather than a merge. `Cargo.toml` is the version cargo
normalises on publish, not upstream's hand-written one (that is `Cargo.toml.orig`).

The workspace points at this copy from the root `Cargo.toml`:

```toml
exclude = ["vendor/tidlers"]

[patch.crates-io]
tidlers = { path = "vendor/tidlers" }
```

`exclude` keeps it out of `members`, which is what keeps `cargo fmt --check`,
`cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` from
touching it. It is a dependency, not our code: we do not format it, we do not hold it to
our lint level, and we do not run its tests.

## Why it is vendored

`reqwest` 0.13's `rustls` backend uses `rustls-platform-verifier` for any client that adds
no root certificate of its own. On Android that crate needs JNI initialisation
(`init_with_env`) and its `global()` is an `.expect(...)`, so an uninitialised process does
not fall back — it panics inside the TLS verifier. `app_http::client_builder()` exists to
answer that (bundled `webpki-roots` on Android) and cover art and audio streaming already
go through it, but `tidlers` builds its own client in a private constructor
(`src/requests.rs`, `RequestClient::new` → `reqwest::Client::new()`) and exposes no way to
pass one in. So every TIDAL API call — login, catalogue, library, lyrics, stream manifest —
would have taken reqwest's default on a phone.

## Local changes

Two, both additive. Nothing upstream's own callers can observe unless they opt in: with
neither new function called, this crate behaves exactly as 0.6.0 does.

1. **`src/requests.rs` + `src/lib.rs`: an injectable process-wide HTTP client.** A
   `static HTTP_CLIENT: OnceLock<reqwest::Client>`, a public
   `set_http_client(client) -> Result<(), reqwest::Client>` (first call wins; a later call
   hands the client back untouched), and `RequestClient::new` clones the installed client
   when there is one, else calls `reqwest::Client::new()` exactly as before. Every
   `RequestClient` in the crate is built through that one constructor — `TidalClient::new`,
   `TidalAuth`'s serde default and `TidalClient::from_json`'s `..Self::default()` all reach
   it — so one hook covers the whole crate, including a restored session's token refresh.

2. **`src/urls.rs` + `src/requests.rs`: a `test-base-urls` feature, off by default.** Adds
   `set_test_base_url(prefix)`, which sends every request's *origin* somewhere else
   (`https://auth.tidal.com/v1/oauth2/token` → `<prefix>/v1/oauth2/token`), so a test can
   point the client at a local server instead of TIDAL. It is applied in one place — where
   `requests_basic` resolves a request's base URL — rather than at the eight `urls.rs`
   constants, which have 71 call sites between them. Consequence, stated because it is a
   real gap: the two constants that are *not* request base URLs are not covered, namely
   `PKCE_AUTH_URL` (the authorize URL handed to a browser) and `PKCE_URI_REDIRECT` (the
   redirect URI sent as a form field). A test driving the PKCE browser flow against a local
   server would need more than this.

   The feature is enabled only by `tidal-api`'s `[dev-dependencies]`. With cargo's v2+
   feature resolver that keeps it out of every build that is not building tests — including
   the release `dunlin-ffi` the Android app links.

## How to drop the patch

Upstream's issue tracker is the place to offer change 1 (change 2 is a test seam for this
repository and is not worth upstreaming as it stands). Once a release carries an
equivalent — a `set_http_client`, or a `TidalClient` constructor that takes a
`reqwest::Client` — do all of:

1. Point `crates/tidal-api/Cargo.toml` at the new version and rewrite
   `crates/tidal-api/src/http_client.rs` to call whatever upstream named it.
2. Delete the `[patch.crates-io]` block and the `exclude = ["vendor/tidlers"]` line from
   the root `Cargo.toml`, and delete this directory.
3. Replace the `test-base-urls` seam. Without it `crates/tidal-api/tests/device_login.rs`,
   `device_login_untrusted.rs` and `injected_client.rs` cannot reach a local server; if
   upstream offers no equivalent, those three tests go back to being impossible and the
   device-code login is untested again. That is the cost of dropping the patch, and it is
   the reason to upstream a base-URL seam too rather than only the client.
4. `cargo update -p tidlers` and run the full gate: the vendored copy is the only thing
   keeping the Android TLS behaviour, so a regression here is a phone-only failure that no
   desktop run will show.
