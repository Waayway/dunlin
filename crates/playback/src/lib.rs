//! `app_core::Player` implemented over `audio-engine`: resolves streams through an
//! injected `StreamResolver`, drives gapless prefetch and failed-track skip from the
//! engine's own event stream, and reports finished listens through an injected
//! `PlayReporter`. No TIDAL, no gpui and no output device — the sink arrives as a
//! factory closure, so this crate compiles for Android too; `dunlin` wires in TIDAL and
//! `audio_cpal::CpalSink`.

mod audio_cache_cell;
mod autoplay;
mod autoplay_cell;
mod buffer_ahead_cell;
mod cache_promotion;
mod crossfade_cell;
#[cfg(test)]
mod dash_fixture;
mod engine_player;
mod eq_profiles_cell;
mod equalizer_curve;
mod events;
mod load;
mod prefetch;
mod quality_cell;
mod queue;
mod queue_ops;
mod source_deps;
mod source_factory;
mod speed_cell;
mod state_hub;

pub use engine_player::EnginePlayer;
