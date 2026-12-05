//! "Squelch": a one-oscillator bassline synth with a squealing resonant filter, accent
//! and slide. A free-running polyBLEP saw, or a square shaped from that saw (slightly
//! uneven, with a sloped top), into the diode-style low-pass of [`crate::dsp::diode`],
//! then a gentle drive through [`crate::dsp::soft_limit`] (which keeps a voice under 2,
//! and the part's default level under 1).
//!
//! - **The filter envelope** is decay-only: each `start` opens the cutoff by Env mod
//!   (up to 5 octaves) and it falls over Decay.
//! - **Accent:** a note played at or above Accent at (the velocity as played, before the
//!   part's curve, D46) is louder by Accent × 6 dB, gets a short extra filter decay, and
//!   charges the part's accent sweep. Consecutive accents push the cutoff higher (the
//!   "wow"); the sweep falls back over about a second as the part plays.
//! - **Slide:** in Legato with glide the part moves the voice without calling `start`,
//!   so the filter envelope carries on and only the pitch glides.

use crate::dsp::{blep, diode::Diode, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;

const WAVES: &[&str] = &["Saw", "Square"];
/// Env mod at full opens the filter this many octaves.
pub const ENV_OCTAVES: f32 = 5.0;
/// The accent's own filter decay (to about -26 dB) and, at Accent 1, how far it opens
/// the filter in octaves.
pub const ACCENT_DECAY: f32 = 0.2;
const ACCENT_OCTAVES: f32 = 2.5;
/// The accent sweep at full charge, in octaves at Accent 1; what each accent adds of
/// the room left; and its time constant.
const SWEEP_OCTAVES: f32 = 2.0;
const SWEEP_CHARGE: f32 = 0.4;
pub const SWEEP_TAU: f32 = 0.35;
/// The keyboard tracking's centre (C3).
const KEY_CENTRE: f32 = 48.0;
/// The square: the saw shifted by this much, then through a steep tanh (uneven duty,
/// sloped top).
const SQUARE_OFFSET: f32 = 0.18;
const SQUARE_GAIN: f32 = 4.0;
/// The DC blocker's corner, between the filter and the drive.
const DC_HZ: f32 = 8.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const WAVE: usize = 0;
    pub const TUNE: usize = 1;
    pub const CUTOFF: usize = 2;
    pub const RESO: usize = 3;
    pub const ENVMOD: usize = 4;
    pub const DECAY: usize = 5;
    pub const ACCENT: usize = 6;
    pub const ACCVEL: usize = 7;
    pub const DRIVE: usize = 8;
    pub const KEYTRACK: usize = 9;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "acid",
    name: "Squelch",
    blurb: "A one-oscillator bassline synth with a screaming resonant filter, accent and slide",
    macros: &[
        MacroSpec::new("wave", "Wave", (0.0, 1.0, 0.0), "", MacroScale::Choice(WAVES)).with_blurb("The oscillator: a saw, or a rounder, slightly uneven square"),
        MacroSpec::new("tune", "Tune", (-12.0, 12.0, 0.0), "st", MacroScale::Linear).with_blurb("Coarse tuning, in semitones"),
        MacroSpec::new("cutoff", "Cutoff", (40.0, 8000.0, 400.0), "Hz", MacroScale::Log).with_blurb("Where the filter starts, before the envelope opens it"),
        MacroSpec::new("reso", "Reso", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("The squeal: the filter rings at its cutoff"),
        MacroSpec::new("envmod", "Env mod", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How far each note opens the filter (up to 5 octaves)"),
        MacroSpec::new("decay", "Decay", (0.05, 3.0, 0.4), "s", MacroScale::Log).with_blurb("How fast the filter closes again after each note"),
        MacroSpec::new("accent", "Accent", (0.0, 1.0, 0.6), "%", MacroScale::Linear)
            .with_blurb("How much accented notes jump in level, brightness and sweep (play at or above Accent at)"),
        MacroSpec::new("accvel", "Accent at", (1.0, 127.0, 100.0), "", MacroScale::Int).with_blurb("The velocity at or above which a note is accented"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Saturation after the filter"),
        MacroSpec::new("keytrack", "Keytrack", (0.0, 1.0, 0.25), "%", MacroScale::Linear).with_blurb("How much the cutoff follows the note"),
    ],
};

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// The oscillator's phase in cycles: free-running, never reset by a note.
    phase: f32,
    filter: Diode,
    /// The filter envelope and the accent's own envelope, 1 at the note start, falling.
    env: f32,
    accent_env: f32,
    /// The note's gain (Accent × 6 dB on an accented note).
    gain: f32,
    /// The log2 cutoff (macro and keytrack) reached at the end of the last call, so the
    /// knob ramps across a call.
    base: f32,
    dc_x: f32,
    dc_y: f32,
}

pub struct Acid {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// The accent sweep, 0..1, as it was at part clock `sweep_at`: charged by each
    /// accented note, falling over SWEEP_TAU from then on (through silences too).
    sweep: f32,
    sweep_at: u64,
}

impl Default for Acid {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), sweep: 0.0, sweep_at: 0 }
    }
}

/// The log2 cutoff from the Cutoff knob and keytrack, before the envelopes.
fn base_cutoff(ctx: &VoiceCtx) -> f32 {
    let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
    mac(m::CUTOFF).log2() + mac(m::KEYTRACK) * (ctx.note - KEY_CENTRE) / 12.0
}

impl Acid {
    /// The accent sweep at part clock `clock`.
    fn sweep_at(&self, clock: u64) -> f32 {
        let secs = clock.saturating_sub(self.sweep_at) as f32 / self.sample_rate;
        self.sweep * (-secs / SWEEP_TAU).exp()
    }
}

impl Instrument for Acid {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.sweep = 0.0;
        self.sweep_at = 0;
        // each slot's oscillator starts somewhere different and never resets after
        self.voices = (0..SLOTS).map(|i| Voice { phase: (i as f32 * 0.618_034).fract(), gain: 1.0, ..Voice::default() }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let accent = mac(m::ACCENT);
        // the threshold is a MIDI velocity; the played velocity is 0..1 in 127ths
        let accented = ctx.played_velocity * 127.0 >= mac(m::ACCVEL) - 0.5;
        if accented {
            let now = self.sweep_at(ctx.clock);
            self.sweep = now + SWEEP_CHARGE * (1.0 - now);
            self.sweep_at = ctx.clock;
        }
        let v = &mut self.voices[voice];
        v.env = 1.0;
        v.accent_env = if accented { 1.0 } else { 0.0 };
        v.gain = if accented { 10f32.powf(accent * 6.0 / 20.0) } else { 1.0 };
        // the filter and the DC blocker carry on (a mono retrigger reuses the voice)
        v.base = base_cutoff(ctx);
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        // the sweep across this call
        let (sweep_from, sweep_to) = (self.sweep_at(ctx.clock), self.sweep_at(ctx.clock + n as u64));
        let square = mac(m::WAVE) >= 0.5;
        let hz = note_hz(ctx.note + mac(m::TUNE));
        let dt = (hz / sr).min(0.45);
        let reso = mac(m::RESO);
        let envmod = mac(m::ENVMOD) * ENV_OCTAVES;
        let accent = mac(m::ACCENT);
        let env_k = (-3.0 / (mac(m::DECAY) * sr)).exp();
        let acc_k = (-3.0 / (ACCENT_DECAY * sr)).exp();
        let drive = 1.0 + 3.0 * mac(m::DRIVE);
        let dc_r = 1.0 - std::f32::consts::TAU * DC_HZ / sr;
        let top = (0.45 * sr).log2();
        let v = &mut self.voices[voice];
        let base_to = base_cutoff(ctx);
        let (base_step, sweep_step) = ((base_to - v.base) / n as f32, (sweep_to - sweep_from) / n as f32);
        let (mut base, mut sweep) = (v.base, sweep_from);
        for x in l[..n].iter_mut() {
            let saw = blep::saw(v.phase, dt);
            let osc = if square { (SQUARE_GAIN * (saw + SQUARE_OFFSET)).tanh() } else { saw };
            v.phase += dt;
            v.phase -= v.phase.floor();
            base += base_step;
            sweep += sweep_step;
            let oct = base + envmod * v.env + accent * (ACCENT_OCTAVES * v.accent_env + SWEEP_OCTAVES * sweep);
            let y = v.filter.tick(osc, oct.min(top).exp2(), reso, sr);
            v.env *= env_k;
            v.accent_env *= acc_k;
            // the square's DC out first, so the drive clips both sides alike (and a
            // blocker after the limit could overshoot it on low notes)
            let ac = y - v.dc_x + dc_r * v.dc_y;
            v.dc_x = y;
            v.dc_y = crate::dsp::flush(ac);
            *x = soft_limit(drive * v.gain * ac);
        }
        v.base = base_to;
        if v.env < 1e-9 {
            v.env = 0.0;
        }
        if v.accent_env < 1e-9 {
            v.accent_env = 0.0;
        }
        r[..n].copy_from_slice(&l[..n]);
    }
}
