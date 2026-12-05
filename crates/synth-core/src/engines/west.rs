//! "Fold": west-coast synthesis. Each voice is a complex oscillator (a modulator that
//! bends the carrier's phase, pulses its level and moves the fold), a sine-to-triangle
//! carrier through an antialiased wavefolder, and a low-pass gate: one vactrol that
//! opens a 2-pole low-pass and a VCA together, pinged at note start and closing softly
//! over Decay, its tail slowing as it falls.
//!
//! The oscillators, the folder and the gate run at twice the sample rate and come down
//! through `dsp::halfband`; the folder also uses first-order antiderivative antialiasing.
//! The part brings the amp envelope, velocity, level, pan and pitch (D6). In Ping mode a
//! voice ends on its own once its gate has closed (D34).

use crate::dsp::blep;
use crate::dsp::halfband::Halfband;
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_2, TAU};

pub const RATIOS: &[&str] = &["0.25", "0.5", "1", "1.5", "2", "3", "4", "5", "7"];
const RATIO_VALUES: [f32; 9] = [0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 7.0];
pub const MOD_SHAPES: &[&str] = &["Sine", "Triangle", "Saw", "Square"];
pub const LPG_MODES: &[&str] = &["Both", "Filter", "Gate"];
pub const PING_MODES: &[&str] = &["Ping", "Hold"];
const FILTER: usize = 1;
const GATE: usize = 2;

/// FM 1 bends the carrier's phase by up to 4π radians: 2 cycles.
const FM_CYCLES: f32 = 2.0;
/// The folder's gain from Fold 0 to Fold 1, along Fold^1.5 so the low end of the knob is
/// gentle.
const FOLD_MIN: f32 = 1.0;
const FOLD_MAX: f32 = 12.0;
/// Below this Fold the folder fades out to the bare wave, so Fold 0 is a clean sine.
const FOLD_FADE: f32 = 0.1;
/// Mod to fold 1 swings the fold by this much each way.
const MOD_FOLD: f32 = 0.5;
/// The gate's cutoff: 20 Hz × 2^(10 v^1.3), so the tone darkens before the level goes.
const LPG_FLOOR_HZ: f32 = 20.0;
const LPG_OCTAVES: f32 = 10.0;
const CUTOFF_CURVE: f32 = 1.3;
/// The cutoff follows the key by this power of the pitch ratio to middle C.
const TRACK: f32 = 0.5;
const TRACK_HZ: f32 = 261.6;
/// In Filter mode the level still closes over the last 1 % of the vactrol, so a closed
/// gate is silent.
const FILTER_GATE: f32 = 0.01;
/// Resonance: from Q 0.707 to Q 2 (never self-oscillating).
const Q_MAX: f32 = 2.0;
/// The vactrol: its charge time, the ping's length (s), and its discharge time constant
/// against Decay (the time constant grows to 3× near empty).
const CHARGE: f32 = 0.0015;
const PING: f32 = 0.005;
const DISCHARGE: f32 = 0.65;
/// The gate's cutoff moves every this many oversampled samples.
const CUTOFF_EVERY: usize = 8;
/// A voice is done once its vactrol is under this and its output under -90 dB.
const CLOSED: f32 = 1e-3;
const SILENT: f32 = 3.2e-5;
/// A note restarted on a sounding voice glides from where the old one was over this long
/// (s), so the phases can reset without a click.
const DECLICK: f32 = 0.002;
const OUT: f32 = 1.15;
const DC_HZ: f32 = 20.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const RATIO: usize = 0;
    pub const MODFINE: usize = 1;
    pub const MODSHAPE: usize = 2;
    pub const FM: usize = 3;
    pub const AM: usize = 4;
    pub const SHAPE: usize = 5;
    pub const FOLD: usize = 6;
    pub const SYMMETRY: usize = 7;
    pub const MODFOLD: usize = 8;
    pub const LPGMODE: usize = 9;
    pub const DECAY: usize = 10;
    pub const PING: usize = 11;
    pub const STRIKE: usize = 12;
    pub const VELSTRIKE: usize = 13;
    pub const RESO: usize = 14;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "west",
    name: "Fold",
    blurb: "West-coast synthesis: a complex oscillator, a wavefolder and a low-pass gate that pings",
    macros: &[
        MacroSpec::new("ratio", "Mod ratio", (0.0, 8.0, 2.0), "×", MacroScale::Choice(RATIOS)).with_blurb("The modulator's pitch as a multiple of the note"),
        MacroSpec::new("modfine", "Mod fine", (-100.0, 100.0, 0.0), "ct", MacroScale::Linear).with_blurb("Detunes the modulator: slow beating and drift"),
        MacroSpec::new("modshape", "Mod shape", (0.0, 3.0, 0.0), "", MacroScale::Choice(MOD_SHAPES)).with_blurb("The modulator's wave"),
        MacroSpec::new("fm", "FM", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("How much the modulator bends the carrier's phase: bells and clangs"),
        MacroSpec::new("am", "AM", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("How much the modulator pulses the carrier's level"),
        MacroSpec::new("shape", "Shape", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("The carrier: sine to triangle"),
        MacroSpec::new("fold", "Fold", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How many times the wave folds over: from pure to bright and buzzy"),
        MacroSpec::new("symmetry", "Symmetry", (-1.0, 1.0, 0.0), "", MacroScale::Linear).with_blurb("Tilts the folds: adds even harmonics"),
        MacroSpec::new("modfold", "Mod to fold", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("The modulator moves the fold: a growling, shifting timbre"),
        MacroSpec::new("lpgmode", "LPG mode", (0.0, 2.0, 0.0), "", MacroScale::Choice(LPG_MODES)).with_blurb("Does the gate close the tone, the level, or both"),
        MacroSpec::new("decay", "Decay", (0.05, 5.0, 0.6), "s", MacroScale::Log).with_blurb("How long the gate takes to close"),
        MacroSpec::new("ping", "Ping", (0.0, 1.0, 0.0), "", MacroScale::Choice(PING_MODES)).with_blurb("Strike and close at once, or stay open while the key is held"),
        MacroSpec::new("strike", "Strike", (0.0, 1.0, 0.8), "%", MacroScale::Linear).with_blurb("How far a note opens the gate"),
        MacroSpec::new("velstrike", "Vel to strike", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("Harder hits open the gate further: louder and brighter"),
        MacroSpec::new("reso", "Resonance", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("A little emphasis at the gate's cutoff"),
    ],
};

/// The controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// The carrier's and the modulator's phase steps at the oversampled rate (cycles).
    dt: f32,
    mod_dt: f32,
    fm: f32,
    am: f32,
    shape: f32,
    fold: f32,
    symmetry: f32,
    modfold: f32,
    k: f32,
}

#[derive(Clone, Debug, Default)]
struct Voice {
    phase: f32,
    mod_phase: f32,
    /// The folder's last input and its antiderivative (ADAA).
    u: f32,
    big_f: f32,
    gain: f32,
    /// The vactrol 0..1, its target while held, and the ping's samples left.
    vactrol: f32,
    strike: f32,
    ping_left: u32,
    released: bool,
    lpg: Svf,
    cut_g: f32,
    down: Halfband,
    dc: (f32, f32),
    /// The last output, and the offset that bridges a restart to it.
    last: f32,
    fix: f32,
    fixing: bool,
    peak: f32,
    /// The part's clock where this voice's last render ended: a voice started right there
    /// was sounding.
    clock_end: u64,
    hold: bool,
    lpg_mode: usize,
    ramp: Ramp,
}

pub struct Fold {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Fold {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

fn choice(ctx: &VoiceCtx, i: usize, n: usize) -> usize {
    (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1)
}

/// The folder `sin(π/2 · g · u)` and its antiderivative.
#[inline]
fn fold_f(u: f32, g: f32) -> f32 {
    (FRAC_PI_2 * g * u).sin()
}

#[inline]
fn fold_big_f(u: f32, g: f32) -> f32 {
    -(FRAC_PI_2 * g * u).cos() / (FRAC_PI_2 * g)
}

impl Fold {
    fn ramp(&self, ctx: &VoiceCtx) -> Ramp {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let os = 2.0 * self.sample_rate;
        let hz = note_hz(ctx.note);
        let ratio = RATIO_VALUES[choice(ctx, m::RATIO, RATIO_VALUES.len())] * (mac(m::MODFINE) / 1200.0).exp2();
        let q = 0.707 + (Q_MAX - 0.707) * mac(m::RESO);
        Ramp {
            dt: (hz / os).min(0.45),
            mod_dt: (hz * ratio / os).min(0.45),
            fm: FM_CYCLES * mac(m::FM),
            am: mac(m::AM),
            shape: mac(m::SHAPE),
            fold: mac(m::FOLD),
            symmetry: mac(m::SYMMETRY),
            modfold: MOD_FOLD * mac(m::MODFOLD),
            k: 1.0 / q,
        }
    }
}

impl Instrument for Fold {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = (0..SLOTS).map(|_| Voice { gain: FOLD_MIN, down: Halfband::new(), ..Voice::default() }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let ramp = self.ramp(ctx);
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        // a repeatable strike: both phases from 0. The vactrol, the filter and the
        // decimator go on from where they are, and the output glides from its last value
        v.phase = 0.0;
        v.mod_phase = 0.0;
        v.u = 0.0;
        v.big_f = fold_big_f(0.0, v.gain);
        let vel = mac(m::VELSTRIKE);
        v.strike = mac(m::STRIKE) * (1.0 - vel + vel * ctx.velocity);
        v.ping_left = (PING * sr) as u32;
        v.released = false;
        v.hold = choice(ctx, m::PING, PING_MODES.len()) == 1;
        v.lpg_mode = choice(ctx, m::LPGMODE, LPG_MODES.len());
        // a voice that had already ended starts from silence: its old state is stale
        if v.clock_end != ctx.clock {
            v.last = 0.0;
            v.vactrol = 0.0;
            v.lpg.reset();
            v.down.reset();
            v.dc = (0.0, 0.0);
            v.fix = 0.0;
        }
        v.fixing = v.last != 0.0;
        v.ramp = ramp;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn finished(&self, voice: usize) -> bool {
        let v = &self.voices[voice];
        (!v.hold || v.released) && v.ping_left == 0 && v.vactrol < CLOSED && v.peak < SILENT
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let os = 2.0 * sr;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let to = self.ramp(ctx);
        let shape = choice(ctx, m::MODSHAPE, MOD_SHAPES.len());
        let decay = mac(m::DECAY);
        // the gate opens a little further for higher notes, so they keep their folds
        let track = (note_hz(ctx.note) / TRACK_HZ).powf(TRACK);
        let v = &mut self.voices[voice];
        let from = v.ramp;
        v.ramp = to;
        // the LPG mode follows the knob (it is a gate setting, not a strike)
        v.lpg_mode = choice(ctx, m::LPGMODE, LPG_MODES.len());
        let charge = 1.0 - (-1.0 / (CHARGE * sr)).exp();
        let tau0 = DISCHARGE * decay * sr;
        let dc = (-TAU * DC_HZ / sr).exp();
        let fix_decay = (-1.0 / (DECLICK * sr)).exp();
        let step = 1.0 / l.len().max(1) as f32;
        let mut peak = 0.0f32;
        let mut tick = 0usize;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let k = |x: f32, y: f32| x + (y - x) * t;
            // the vactrol: fast to charge toward the ping (and, held, the strike), slow
            // to discharge, slower still as it empties
            let target = if v.ping_left > 0 {
                v.ping_left -= 1;
                v.strike
            } else if v.hold && !v.released {
                v.strike
            } else {
                0.0
            };
            if target > v.vactrol {
                v.vactrol += (target - v.vactrol) * charge;
            } else {
                let tau = tau0 * 3.0 / (1.0 + 2.0 * v.vactrol);
                v.vactrol += (target - v.vactrol) / tau.max(1.0);
            }
            let vac = flush(v.vactrol);
            v.vactrol = vac;
            let level = match v.lpg_mode {
                FILTER => (vac / FILTER_GATE).min(1.0),
                _ => vac * vac.sqrt(),
            };
            let (dt, mod_dt) = (k(from.dt, to.dt), k(from.mod_dt, to.mod_dt));
            let (fm, am, cshape) = (k(from.fm, to.fm), k(from.am, to.am), k(from.shape, to.shape));
            let (fold, sym, modfold, damp) = (k(from.fold, to.fold), k(from.symmetry, to.symmetry), k(from.modfold, to.modfold), k(from.k, to.k));
            let mut pair = [0.0f32; 2];
            for x in &mut pair {
                if tick.is_multiple_of(CUTOFF_EVERY) {
                    let cutoff = if v.lpg_mode == GATE { 20_000.0 } else { LPG_FLOOR_HZ * track * (LPG_OCTAVES * vac.powf(CUTOFF_CURVE)).exp2() };
                    v.cut_g = prewarp(cutoff.min(0.45 * os), os);
                }
                tick += 1;
                // the modulator
                let mp = v.mod_phase;
                let md = match shape {
                    1 => blep::triangle(mp, mod_dt),
                    2 => blep::saw(mp, mod_dt),
                    3 => blep::pulse(mp, mod_dt, 0.5),
                    _ => (TAU * mp).sin(),
                };
                v.mod_phase = mp + mod_dt;
                v.mod_phase -= v.mod_phase.floor();
                // the carrier, its phase bent through zero by the modulator
                let mut cp = v.phase + fm * md;
                cp -= cp.floor();
                let sine = (TAU * cp).sin();
                // a triangle in phase with the sine (0 at 0, 1 at a quarter)
                let tri = 4.0 * (cp - 0.25 - (cp - 0.25).floor() - 0.5).abs() - 1.0;
                let carrier = (sine + (tri - sine) * cshape) * (1.0 + am * md);
                v.phase += dt;
                v.phase -= v.phase.floor();
                // the folder, antialiased by its antiderivative
                let amount = (fold + modfold * md).clamp(0.0, 1.0);
                let g = FOLD_MIN + (FOLD_MAX - FOLD_MIN) * amount * amount.sqrt();
                let u = carrier + sym;
                if g != v.gain {
                    v.gain = g;
                    v.big_f = fold_big_f(v.u, g);
                }
                let big_f = fold_big_f(u, g);
                let du = u - v.u;
                let folded = if du.abs() > 1e-4 { (big_f - v.big_f) / du } else { fold_f(0.5 * (u + v.u), g) };
                v.u = u;
                v.big_f = big_f;
                // Fold 0 is the bare wave: the folder fades in over the first tenth
                let wet = (fold / FOLD_FADE).min(1.0);
                let y = carrier + (folded - carrier) * wet;
                // the gate's low-pass
                *x = v.lpg.tick_g(y, v.cut_g, damp).lp;
            }
            let down = v.down.process(pair[0], pair[1]) * level;
            let y = down - v.dc.0 + dc * v.dc.1;
            v.dc = (down, flush(y));
            let mut y = soft_limit(OUT * y);
            if v.fixing {
                v.fix = v.last - y;
                v.fixing = false;
            }
            y += v.fix;
            v.fix = flush(v.fix * fix_decay);
            v.last = y;
            peak = peak.max(y.abs());
            *a = y;
            *b = y;
        }
        v.peak = peak;
        v.down.settle();
        v.clock_end = ctx.clock + l.len() as u64;
    }
}
