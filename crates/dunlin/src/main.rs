mod art_urls;
mod integrations_control;
mod integrations_runtime;
mod keep_awake_runtime;
mod menu_bar;
mod os_media;
mod secret_store;
mod tokio_bridge;
mod window_control;

use std::sync::Arc;

use app_core::{AlbumId, ImageSize, LoginState, PlayerSettings, PlaylistId, Services, Session};
use app_settings::{Settings, SettingsHub, ThemeChoice};
use app_ui::nav::NavAction;
use app_ui::{AppAssets, AppShell, Theme, register_fonts, set_theme};
use audio_cpal::CpalSink;
use clap::Parser;
use gpui::{App, AppContext, Focusable, TitlebarOptions, WindowOptions, px, size};
use integrations_control::AppIntegrationsControl;
use integrations_runtime::IntegrationsRuntime;
use keep_awake_runtime::KeepAwakeRuntime;
use tokio_bridge::TokioRuntimeBridge;

/// `dunlin --fake` (default for screenshots) runs entirely on in-memory fakes: no
/// network, no account, no keyring/filesystem session. Default (real) mode restores a
/// saved session if there is one, otherwise shows the login screen; catalog and
/// library pages then load real TIDAL data once signed in.
#[derive(Parser)]
struct Cli {
    /// Fakes only: no network, no account, no disk/keyring access.
    #[arg(long)]
    fake: bool,
    /// Fakes only: start the fake session in this state instead of logged in. One of
    /// logged-out, awaiting-browser, awaiting-device-code, failed, logged-in.
    #[arg(long, value_name = "NAME")]
    fake_login_state: Option<String>,
    /// Fakes only, hidden: delay every fake catalog/library call by this many
    /// milliseconds, for screenshotting the Loading state.
    #[arg(long, value_name = "MS", hide = true)]
    fake_delay_ms: Option<u64>,
    /// Fakes only, hidden: fail every fake catalog/library call, for screenshotting
    /// the error + Retry state.
    #[arg(long, hide = true)]
    fake_fail: bool,
    /// Fakes only, hidden: refuse every favorite add/remove with this message, pages and
    /// lists still loading normally — the shape of the bug the owner hit ("the heart flips
    /// back and nothing says why"), for screenshotting the failure toast.
    #[arg(long, value_name = "MESSAGE", hide = true)]
    fake_favorite_error: Option<String>,
    /// Fakes only, hidden: start the fake player already playing an ordinary track, for
    /// screenshotting the player bar without a click sequence to reach it.
    #[arg(long, hide = true)]
    fake_player_playing: bool,
    /// Fakes only, hidden: start the fake player already showing an error, for
    /// screenshotting the player bar's dismissible error line.
    #[arg(long, hide = true)]
    fake_player_error: bool,
    /// Fakes only, hidden: start the fake player already buffering, for screenshotting
    /// the player bar's buffering indicator.
    #[arg(long, hide = true)]
    fake_player_buffering: bool,
    /// Fakes only, hidden: start the fake player on a track with a deliberately long
    /// title, for screenshotting the player bar's one-line truncation.
    #[arg(long, hide = true)]
    fake_player_long_title: bool,
    /// Fakes only, hidden: start the fake player on an AI-flagged track, for
    /// screenshotting the player bar/Now Playing AI badge without a window-width-
    /// sensitive click sequence.
    #[arg(long, hide = true)]
    fake_player_ai: bool,
    /// Fakes only, hidden: open the fullscreen Now Playing view immediately at
    /// startup, for the screenshot recipe (no click/shortcut needed to reach it).
    #[arg(long, hide = true)]
    fake_open_now_playing: bool,
    /// Fakes only, hidden: seeds the fake player's current output to a car speaker
    /// system, for screenshotting the Equalizer section's Output row and Editing
    /// selector (phase 16) — nothing in `--fake` mode has a real device to report one.
    #[arg(long, hide = true)]
    fake_output_car: bool,
    /// Fakes only, hidden: open the "Analog Ghosts" fixture album (the one flagged
    /// AI) immediately at startup — a click sequence that would have to be redone,
    /// width-sensitively, at every `--width` otherwise.
    #[arg(long, hide = true)]
    fake_open_album_ai: bool,
    /// Fakes only, hidden: open the "Deep Focus" fixture playlist (AI-flagged and
    /// ordinary tracks mixed, one with a deliberately long title) immediately at
    /// startup, for the same reason as `fake_open_album_ai`.
    #[arg(long, hide = true)]
    fake_open_playlist_ai: bool,
    /// Fakes only, hidden: open the "World Mix" fixture album (one track title per
    /// script: Latin, Cyrillic, Greek, Vietnamese, Japanese, Arabic) immediately at
    /// startup, for the same reason as `fake_open_album_ai`.
    #[arg(long, hide = true)]
    fake_open_mixed_script: bool,
    /// Fakes only: also start the desktop integrations (MPRIS, scrobbling, Discord
    /// presence) against the fake player. Off by default, because a `--fake` run must not
    /// claim the real app's bus name or send a fake listen to a real account; with the
    /// flag the MPRIS bus name gets a `.fake` suffix for the same reason.
    #[arg(long)]
    fake_integrations: bool,
    /// Fakes only: which integration situation the Integrations section should show,
    /// for screenshots and manual looks: all-off, connected or unconfigured. Reports
    /// only; nothing is started.
    #[arg(long, value_name = "NAME")]
    fake_integration_state: Option<FakeIntegrationStateArg>,
    /// Force a theme instead of following the system appearance: dark, light or
    /// system (default). Mainly for screenshots, where the headless display has no
    /// real desktop appearance setting to follow.
    #[arg(long, value_name = "NAME", default_value = "system")]
    theme: ThemeArg,
    /// Fakes only, hidden: resize the "Current obsessions" fixture playlist to this
    /// many tracks, for measuring scrollbar/virtual-list performance at a chosen row
    /// count (`RUST_LOG=app_ui=debug` logs each page render's build time and row count).
    #[arg(long, value_name = "N", hide = true)]
    fake_tracks: Option<usize>,
    /// Fakes only, hidden: start at this volume **slider position** (0.0 = mute, 1.0 =
    /// 0 dB), for screenshotting the readout's states (`0` = Mute, `0.25` = -45 dB,
    /// `0.7` = -18 dB, `1` = 0 dB) without dragging a slider on a headless display.
    #[arg(long, value_name = "P", hide = true)]
    fake_volume: Option<f32>,
}

/// The three states of `--fake-integration-state`, mapped onto `app-fakes`.
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum FakeIntegrationStateArg {
    AllOff,
    Connected,
    Unconfigured,
}

impl From<FakeIntegrationStateArg> for app_fakes::FakeIntegrationsState {
    fn from(arg: FakeIntegrationStateArg) -> Self {
        match arg {
            FakeIntegrationStateArg::AllOff => Self::AllOff,
            FakeIntegrationStateArg::Connected => Self::Connected,
            FakeIntegrationStateArg::Unconfigured => Self::Unconfigured,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum ThemeArg {
    Dark,
    Light,
    System,
}

fn parse_fake_login_state(name: &str) -> LoginState {
    match name {
        "logged-out" => LoginState::LoggedOut,
        "awaiting-browser" => LoginState::AwaitingBrowser {
            url: "https://login.tidal.com/authorize?fake=1".to_string(),
        },
        "awaiting-device-code" => LoginState::AwaitingDeviceCode {
            url: "https://link.tidal.com/FAKE".to_string(),
            user_code: "FAKE-CODE".to_string(),
        },
        "failed" => LoginState::Failed {
            reason: "fake failure for screenshots".to_string(),
        },
        "logged-in" => LoginState::LoggedIn {
            user: "Fake User".to_string(),
        },
        other => {
            eprintln!(
                "unknown --fake-login-state {other:?}; want one of logged-out, \
                 awaiting-browser, awaiting-device-code, failed, logged-in"
            );
            std::process::exit(2);
        }
    }
}

/// Builds the real (non-fake) services: a `TidalSession` restored from the OS keyring or
/// the 0600-file fallback, `TidalCatalog`/`TidalLibrary`/`TidalStreamResolver`/
/// `TidalPlayReporter` sharing its `ClientHandle` (so a token the session obtains is
/// immediately visible to all of them), and a `playback::EnginePlayer` over a real
/// `CpalSink`. Restoring is local-only (no network — see `tidal-api`'s `restore`), so
/// doing it here before the window opens does not risk blocking on the network; a
/// successful restore kicks off a country-code refresh as a detached background task.
fn real_services(bridge: Arc<TokioRuntimeBridge>, settings: &Settings) -> Services {
    let store = app_store::open_default_store("dunlin", "tidal-session", "com", "dunlin", "dunlin")
        .unwrap_or_else(|_| Box::new(app_store::MemoryStore::new()));
    let session = Arc::new(tidal_api::TidalSession::new(Arc::from(store)));
    let _ = pollster::block_on(session.restore());
    if matches!(session.state(), LoginState::LoggedIn { .. }) {
        let session = session.clone();
        bridge.spawn_detached(Box::pin(async move {
            let _ = session.refresh_country_code().await;
        }));
    }

    let handle = session.handle();
    let resolver: Arc<dyn app_core::StreamResolver> =
        Arc::new(tidal_api::TidalStreamResolver::new(handle.clone()));
    let reporter: Arc<dyn app_core::PlayReporter> = Arc::new(tidal_api::TidalPlayReporter::new(
        handle.clone(),
        bridge.handle(),
    ));
    // Measured loudness from earlier runs, so a track the user has heard before is
    // levelled from its first second rather than from its second play.
    let loudness_cache = app_loudness::real_cache("com", "dunlin", "dunlin");
    // The saved settings are applied as the player is built rather than pushed in
    // afterwards, so the very first track resolves at the user's quality and on the
    // user's device instead of briefly at the defaults.
    let spool_dir = directories::ProjectDirs::from("com", "dunlin", "dunlin")
        .map(|dirs| dirs.cache_dir().join("spool"))
        .unwrap_or_else(|| std::env::temp_dir().join("dunlin").join("spool"));
    audio_engine::source::wipe_spool_dir(&spool_dir);

    // The local track cache (D17/phase 22b) is durable, unlike the spool above: the
    // XDG **data** dir (`~/.local/share/dunlin` on Linux), the same one
    // `app_history::SqliteHistory::in_app_data_dir` uses, not the cache dir the OS may
    // clear without asking.
    let audio_cache_dir = directories::ProjectDirs::from("com", "dunlin", "dunlin")
        .map(|dirs| dirs.data_dir().join("audio-cache"))
        .unwrap_or_else(|| std::env::temp_dir().join("dunlin").join("audio-cache"));
    let audio_cache = Arc::new(audio_cache::AudioCache::open(
        audio_cache_dir,
        settings.audio_cache.limit.bytes(),
    ));

    // Built before the player so the very same instances (not fresh ones) are what an
    // autoplay fetch (phase 25/D18) reads live — `filter` is also what
    // `Services::filter` holds below, so a settings-page change reaches a fetch exactly
    // as it reaches the catalog.
    let radio: Arc<dyn app_core::RadioSource> =
        Arc::new(tidal_api::TidalRadio::new(handle.clone()));
    let filter = Arc::new(app_core::FilterState::new(settings.catalog_filter()));

    let engine_player = Arc::new(playback::EnginePlayer::with_output_rate_policy(
        |device_name: Option<&str>| {
            Box::new(CpalSink::with_device(device_name.map(str::to_string)))
                as Box<dyn audio_engine::sink::AudioSink>
        },
        resolver.clone(),
        reporter,
        bridge.clone(),
        settings.quality,
        loudness_cache.clone(),
        settings.output_rate_policy,
        spool_dir,
        audio_cache,
        radio.clone(),
        filter.clone(),
    ));
    if let Some(device) = settings.output_device.clone() {
        let _ = engine_player.set_output_device(Some(device));
    }
    let _ = engine_player.set_replay_gain(settings.replay_gain, settings.effective_pre_amp_db());
    let _ =
        engine_player.set_loudness_leveling(settings.loudness_leveling, settings.loudness_target);
    let _ = engine_player.set_crossfade(settings.crossfade_secs);
    engine_player.set_buffer_ahead(settings.buffer_ahead);
    engine_player.set_audio_cache(settings.audio_cache);
    engine_player.set_autoplay(settings.autoplay);

    let images: Arc<dyn app_core::ImageLoader> = match app_images::real_loader_with_limit(
        "com",
        "dunlin",
        "dunlin",
        settings.image_cache_bytes(),
    ) {
        Ok(loader) => Arc::new(loader),
        Err(_) => Arc::new(app_images::NullImageLoader),
    };

    Services {
        catalog: app_core::FilteredCatalog::wrap(
            Arc::new(tidal_api::TidalCatalog::new(handle.clone())),
            filter.clone(),
        ),
        library: Arc::new(tidal_api::CachedLibrary::new(Arc::new(
            tidal_api::TidalLibrary::new(handle.clone()),
        ))),
        player: engine_player.clone(),
        session,
        background: bridge,
        resolver,
        images,
        lyrics: Arc::new(tidal_api::TidalLyrics::new(handle.clone())),
        history: real_history(),
        player_settings: engine_player,
        devices: Arc::new(audio_cpal::CpalDevices),
        // Replaced in `main` once the integrations have started: they need the player,
        // which is built right here.
        integrations: Arc::new(app_core::NoIntegrations),
        radio,
        filter,
    }
}

/// The local play history. A store that will not open is not worth refusing to start
/// over: the page then stays empty and nothing is recorded.
fn real_history() -> Arc<dyn app_core::PlayHistory> {
    match app_history::SqliteHistory::in_app_data_dir("com", "dunlin", "dunlin") {
        Ok(store) => Arc::new(store),
        Err(err) => {
            eprintln!("the play history is unavailable: {err}");
            Arc::new(app_history::NoopPlayHistory)
        }
    }
}

/// Starts recording plays into the local history. The handle is leaked on purpose: the
/// recorder lives exactly as long as the process, and there is no shutdown hook to hand
/// it to (dropping it here would stop the thread immediately).
fn start_history_recorder(services: &Services) {
    match app_history::start(services.player.clone(), services.history.clone()) {
        Ok(handle) => std::mem::forget(handle),
        Err(err) => eprintln!("the play history is not being recorded: {err}"),
    }
}

/// `--theme`'s palette as the shell's standing override: `system` means "no override,
/// follow the saved choice", the other two outrank it for the whole run.
fn forced_theme(arg: ThemeArg) -> Option<app_settings::ThemeChoice> {
    match arg {
        ThemeArg::Dark => Some(app_settings::ThemeChoice::Dark),
        ThemeArg::Light => Some(app_settings::ThemeChoice::Light),
        ThemeArg::System => None,
    }
}

/// Opens the settings file, or falls back to an in-memory store when the config
/// directory cannot be used at all (a read-only home, a sandbox) — in which case the app
/// still runs, it just forgets the user's choices at exit. Never a reason not to start.
fn open_settings(fake: bool) -> Arc<SettingsHub> {
    if fake {
        // `--fake` must not read or write the real user's settings: screenshots have to
        // be reproducible and a fake run must not clobber a real config.
        return Arc::new(SettingsHub::load(
            Box::new(app_settings::MemoryStore::new()),
        ));
    }
    match app_settings::FileStore::in_config_dir("com", "dunlin", "dunlin") {
        Ok(store) => Arc::new(SettingsHub::load(Box::new(store))),
        Err(err) => {
            eprintln!("settings could not be opened ({err}); this run will not remember changes");
            Arc::new(SettingsHub::load(
                Box::new(app_settings::MemoryStore::new()),
            ))
        }
    }
}

/// What `--fake --fake-integrations` claims on the session bus, so a screenshot run can
/// never take `org.mpris.MediaPlayer2.dunlin` away from a real instance of the app.
const FAKE_BUS_SUFFIX: &str = "dunlin.fake";

/// Starts the desktop integrations against the player that is actually playing.
///
/// Three modes: real (the OS keyring behind the two user secrets), `--fake
/// --fake-integrations` (the fake player, an in-memory secret store and a different bus
/// name, for manual tests and screenshots) and plain `--fake`, where nothing starts at
/// all — a screenshot run must not touch the session bus, the keyring or the network.
///
/// Note what is *not* here: which integrations to start. That is
/// `Settings::integrations`, and `IntegrationsRuntime` follows the `SettingsHub` from now
/// on, so a toggle on the settings page starts or stops one integration without a restart.
fn start_integrations(
    cli: &Cli,
    services: &Services,
    settings: &Arc<SettingsHub>,
    window: Arc<dyn integrations::WindowControl>,
    bridge: Option<Arc<TokioRuntimeBridge>>,
    os_media_status: os_media::OsMediaStatus,
    os_media_last_event: Arc<os_media::LastEventTracker>,
) -> (
    IntegrationsRuntime,
    Option<Arc<dyn app_core::IntegrationsControl>>,
) {
    if cli.fake && !cli.fake_integrations {
        // `--fake` keeps `app-fakes`' own control, which is what the screenshot states
        // come from; nothing real starts.
        return (IntegrationsRuntime::off(), None);
    }
    let secrets: Arc<dyn integrations::SecretStore> = if cli.fake {
        settings.update(|settings| {
            settings.integrations.mpris.bus_name_suffix = FAKE_BUS_SUFFIX.to_string();
        });
        Arc::new(integrations::MemorySecretStore::new())
    } else {
        match secret_store::OsKeyringSecretStore::in_app_data_dir(
            "dunlin", "com", "dunlin", "dunlin",
        ) {
            Ok(store) => Arc::new(store),
            Err(err) => {
                eprintln!(
                    "no secret store could be opened ({err}); ListenBrainz and Last.fm \
                     will report that they still need setting up"
                );
                Arc::new(integrations::MemorySecretStore::new())
            }
        }
    };
    // A `--fake-integrations` run has no Tokio runtime yet (the fakes need none), but the
    // token and authorisation calls are blocking HTTP and want its blocking pool.
    let bridge = bridge.unwrap_or_else(|| Arc::new(TokioRuntimeBridge::start()));
    let runtime = IntegrationsRuntime::start(
        Arc::clone(&services.player),
        settings,
        Arc::clone(&secrets),
        window,
        Arc::clone(&services.images),
    );
    let control = Arc::new(AppIntegrationsControl::new(
        runtime.handle(),
        secrets,
        Arc::clone(settings),
        bridge.handle(),
        os_media_status,
        os_media_last_event,
    ));
    (runtime, Some(control))
}

/// Puts the queue from the last run back, paused and unresolved. Nothing is fetched
/// here: `Player::restore_queue` resolves no stream, so this costs no network call at
/// startup and the first Play is where the stream is actually opened.
fn restore_saved_queue(services: &Services, settings: &SettingsHub) {
    let Some(snapshot) = settings.saved_queue() else {
        return;
    };
    let tracks = snapshot.to_tracks();
    if tracks.is_empty() {
        return;
    }
    let _ = pollster::block_on(services.player.restore_queue(
        tracks,
        snapshot.safe_index(),
        snapshot.play_context(),
        snapshot.context_title.clone().unwrap_or_default(),
        snapshot.to_user_queue_tracks(),
        snapshot.position(),
    ));
}

fn main() {
    // `RUST_LOG=app_ui=debug` (or `trace`/`warn`/off by default) turns on the render
    // timing log `app_ui::app` emits per page render — see `AppShell::render_content`.
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();

    let theme_arg = cli.theme;
    let initial_nav = if cli.fake_open_now_playing {
        Some(NavAction::GoNowPlaying)
    } else if cli.fake_open_album_ai {
        Some(NavAction::OpenAlbum(AlbumId::new("album-analog-ghosts")))
    } else if cli.fake_open_playlist_ai {
        Some(NavAction::OpenPlaylist(PlaylistId::new(
            "playlist-deep-focus",
        )))
    } else if cli.fake_open_mixed_script {
        Some(NavAction::OpenAlbum(AlbumId::new("album-world-mix")))
    } else {
        None
    };

    gpui::application()
        .with_assets(AppAssets)
        .run(move |cx: &mut App| {
            gpui::init(cx);
            register_fonts(cx);
            // Before any window exists, as the API asks: on Windows this is the
            // AppUserModelID (taskbar grouping, jump list, notifications) and on macOS the
            // process identity the system presents the app under. The `.app` bundle's
            // `Info.plist` carries the same string — `scripts/package-macos.sh` writes it
            // from `app_ui::brand::BUNDLE_ID`, so the two cannot drift.
            cx.set_app_identity(app_ui::brand::BUNDLE_ID, app_ui::APP_NAME);
            set_theme(
                cx,
                match theme_arg {
                    ThemeArg::Dark => Theme::dark(),
                    ThemeArg::Light => Theme::light(),
                    // Corrected to the window's actual appearance as soon as it opens, below.
                    ThemeArg::System => Theme::dark(),
                },
            );

            let settings_hub = open_settings(cli.fake);
            if cli.fake {
                // In fake mode `--theme` is the whole truth about the theme, so write it
                // into the (in-memory, throwaway) settings too. Otherwise the first
                // setting a screenshot recipe changes — picking a sort, say — makes
                // `apply_settings` re-apply the *stored* choice and the override is gone
                // mid-recipe, which is what turned the first "sorted" screenshots light.
                settings_hub.update(|settings| {
                    settings.theme = match theme_arg {
                        ThemeArg::Dark => ThemeChoice::Dark,
                        ThemeArg::Light => ThemeChoice::Light,
                        ThemeArg::System => ThemeChoice::System,
                    };
                });
            }
            let settings = settings_hub.current();

            let (mut services, bridge) = if cli.fake {
                if let Some(count) = cli.fake_tracks {
                    app_fakes::set_long_playlist_track_count(count);
                }
                let state = cli
                    .fake_login_state
                    .as_deref()
                    .map(parse_fake_login_state)
                    .unwrap_or(LoginState::LoggedIn {
                        user: "Fake User".to_string(),
                    });
                let sim = app_fakes::Sim {
                    delay: cli.fake_delay_ms.map(std::time::Duration::from_millis),
                    fail: cli.fake_fail,
                };
                let mut services = app_fakes::services_with_login_state_and_sim(state, sim);
                if let Some(message) = cli.fake_favorite_error.clone() {
                    services.library = Arc::new(app_fakes::FakeLibrary::with_sim_and_script(
                        sim,
                        app_fakes::FavoriteScript::write_error(message),
                    ));
                }
                if cli.fake_player_playing
                    || cli.fake_player_buffering
                    || cli.fake_player_error
                    || cli.fake_player_long_title
                    || cli.fake_player_ai
                    || cli.fake_output_car
                {
                    services.player =
                        Arc::new(app_fakes::FakePlayer::with_sim(app_fakes::PlayerSim {
                            playing: cli.fake_player_playing,
                            buffering: cli.fake_player_buffering,
                            error: cli.fake_player_error.then(|| {
                                "simulated player error (--fake-player-error)".to_string()
                            }),
                            long_title: cli.fake_player_long_title,
                            ai: cli.fake_player_ai,
                            current_output: cli.fake_output_car.then(|| {
                                app_core::OutputInfo::new(
                                    app_core::OutputKey::new("car"),
                                    "Car Speakers",
                                    app_core::OutputKind::Car,
                                )
                            }),
                        }));
                }
                if let Some(state) = cli.fake_integration_state {
                    // The screenshot states of the Integrations section, without a session
                    // bus, a Discord client or an account anywhere. The toggles move with the
                    // reports, so a shot cannot show "On" above "Off".
                    let on = state != FakeIntegrationStateArg::AllOff;
                    settings_hub.update(|settings| {
                        let integrations = &mut settings.integrations;
                        integrations.mpris.enabled = on;
                        integrations.listenbrainz.enabled = on;
                        integrations.lastfm.enabled = on;
                        integrations.presence.enabled = on;
                    });
                    services.integrations =
                        Arc::new(app_fakes::FakeIntegrations::new(state.into()));
                }
                // The fakes start with a neutral `FilterState`; the real build seeds it
                // from the settings file (`real_services`). Doing the same here is what
                // makes a `--fake` run — and so every screenshot — show what a fresh
                // install does, AI filter included, rather than an unfiltered catalog.
                services.filter.set(settings.catalog_filter());
                (services, None)
            } else {
                let bridge = Arc::new(TokioRuntimeBridge::start());
                (real_services(Arc::clone(&bridge), &settings), Some(bridge))
            };
            // The saved volume is a slider **position** on the dB curve; the player (and
            // the engine, and MPRIS) speak linear gain, so it is converted here, once,
            // before anything can play. `--fake-volume` overrides it for screenshots.
            let start_position = cli.fake_volume.unwrap_or(settings.volume).clamp(0.0, 1.0);
            let _ = pollster::block_on(
                services
                    .player
                    .set_volume(app_core::volume::position_to_gain(start_position)),
            );
            start_history_recorder(&services);
            restore_saved_queue(&services, &settings_hub);

            // macOS's `MPRemoteCommandCenter`/`MPNowPlayingInfoCenter` must be driven from
            // this thread; off under plain `--fake` for the same reason the integrations
            // and the keep-awake watcher are, below: a screenshot run must touch nothing
            // real. Done before `start_integrations` so its settings-row status is ready
            // the moment `AppIntegrationsControl` exists.
            let (os_media_status, os_media_last_event) = if cli.fake && !cli.fake_integrations {
                (
                    os_media::OsMediaStatus::NotApplicable,
                    Arc::new(os_media::LastEventTracker::new()),
                )
            } else {
                let art = Arc::new(art_urls::CachedArtUrls::new(
                    Arc::clone(&services.images),
                    ImageSize::W640,
                ));
                os_media::install(Arc::clone(&services.player), art, cx)
            };

            // MPRIS's Raise and Quit arrive on the D-Bus thread and have to be run on this
            // one, so the integrations get a sender and the window gets the receiver below.
            let (window_control, window_requests) = window_control::channel();
            let (integrations, control) = start_integrations(
                &cli,
                &services,
                &settings_hub,
                window_control,
                bridge,
                os_media_status,
                os_media_last_event,
            );
            if let Some(control) = control {
                services.integrations = control;
            }
            // The idle inhibitor is a system service like the integrations are, and it is
            // off for the same `--fake` reason: a screenshot run must touch nothing.
            let mut keep_awake = if cli.fake && !cli.fake_integrations {
                KeepAwakeRuntime::off()
            } else {
                KeepAwakeRuntime::start(Arc::clone(&services.player), &settings_hub)
            };
            // Joins every integration thread before the process goes away, so a scrobble
            // worker gets to finish writing its queue, the bus name is released and a held
            // inhibitor is given back rather than leaking until logind notices the exit.
            cx.on_app_quit(move |_cx| {
                integrations.shutdown();
                keep_awake.shutdown();
                std::future::ready(())
            })
            .detach();

            let theme_choice = settings.theme;
            let window_options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(app_ui::APP_NAME.into()),
                    ..Default::default()
                }),
                // Wayland app_id / X11 WM_CLASS: lower-case, matching the desktop-file
                // naming convention, so compositor rules (Hyprland window rules, taskbar
                // grouping) can target this window reliably. macOS and Windows take their
                // identity from `set_app_identity` above instead.
                app_id: Some(app_ui::brand::APP_ID.to_string()),
                // Matches the player bar's narrowest responsive breakpoint (5d/6e): below
                // this the bar itself has nothing further to give up.
                window_min_size: Some(size(px(900.0), px(600.0))),
                ..Default::default()
            };
            let window = gpui::open_window(window_options, cx, move |window, cx| {
                let system_appearance = window.appearance();
                // `--theme` is the screenshot override and wins over everything; otherwise
                // the saved `ThemeChoice` decides, falling back to the desktop's own
                // appearance when it says "follow the system".
                if theme_arg == ThemeArg::System {
                    set_theme(cx, Theme::for_choice(theme_choice, system_appearance));
                    window
                        .observe_window_appearance(move |window, cx| {
                            set_theme(cx, Theme::for_choice(theme_choice, window.appearance()));
                            window.refresh();
                        })
                        .detach();
                }

                let shell = cx.new(|cx| {
                    AppShell::new(
                        services,
                        settings_hub,
                        system_appearance,
                        forced_theme(theme_arg),
                        initial_nav,
                        window,
                        cx,
                    )
                });
                let focus_handle = shell.read(cx).focus_handle(cx);
                window.focus(&focus_handle, cx);
                shell
            });

            match window {
                Ok((window, shell)) => {
                    window_control::serve(window_requests, window, cx);
                    // After the window, because Minimize/Zoom/Full Screen act on it.
                    menu_bar::install(window, shell, cx);
                }
                Err(err) => {
                    eprintln!("failed to open window: {err}");
                    cx.quit();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_flag_becomes_a_standing_override_and_system_becomes_none() {
        assert_eq!(
            forced_theme(ThemeArg::Dark),
            Some(app_settings::ThemeChoice::Dark)
        );
        assert_eq!(
            forced_theme(ThemeArg::Light),
            Some(app_settings::ThemeChoice::Light)
        );
        // `system` is "no override": the saved choice (and the desktop's appearance
        // behind it) keeps deciding, including after a settings edit re-applies it.
        assert_eq!(forced_theme(ThemeArg::System), None);
    }
}
