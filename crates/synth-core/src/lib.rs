//! Synthmorph's DSP, with no UI and no plugin framework: a multi-timbral rack of
//! [`PARTS`] parts, each playing one instrument engine through a shared voice layer.
//!
//! Real-time rules (see `CLAUDE.md`): constructors and `reset` may allocate;
//! everything reachable from [`Synth::process`] must not allocate, lock, log or
//! make system calls. `tests/no_alloc.rs` checks this.

pub mod engine;
pub mod engines;
pub mod envelope;
pub mod event;
pub mod part;
pub mod smoother;
pub mod synth;
pub mod voice;

pub use engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, MACROS};
pub use engines::{EngineBank, EngineKind};
pub use event::{Event, Msg};
pub use part::{Part, PartParams};
pub use synth::{Settings, Synth};
pub use voice::MAX_VOICES;

/// Parts in the rack, each with its own MIDI channel, engine and voices.
pub const PARTS: usize = 8;

/// Frequency of a (fractional) MIDI note, A4 = 440 Hz.
#[inline]
pub fn note_hz(note: f32) -> f32 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}
