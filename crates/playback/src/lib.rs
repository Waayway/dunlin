//! `app_core::Player` implemented over `audio-engine`: resolves streams through an
//! injected `StreamResolver`, drives gapless prefetch and failed-track skip from the
//! engine's own event stream, and reports finished listens through an injected
//! `PlayReporter`. No TIDAL, no gpui — `dunlin` wires this to both.

mod crossfade_cell;
#[cfg(test)]
mod dash_fixture;
mod devices;
mod engine_player;
mod equalizer_curve;
mod events;
mod load;
mod prefetch;
mod quality_cell;
mod queue;
mod queue_ops;
mod source_factory;
mod speed_cell;
mod state_hub;

pub use devices::CpalDevices;
pub use engine_player::EnginePlayer;
