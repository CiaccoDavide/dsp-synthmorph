//! "Hollow": objects that don't exist, struck, bowed or blown. An exciter drives up to
//! 24 modal resonators per voice, whose ratios, ring times and levels morph through
//! wood, glass and metal ([`super::hollow_modes`]).
//!
//! - **The resonators** are complex one-poles (phasors), retuned every call: a Material
//!   jump moves every mode's frequency and decay without a click, because a phasor keeps
//!   its amplitude when its coefficient changes. Modes above 0.45 × the sample rate, or
//!   beyond Modes, fade out in 5 ms and stop costing anything.
//! - **The input weights** (the material's levels, Size's low-mode emphasis and the
//!   strike or bow Position) shape what the exciter puts into each mode, never the
//!   output, so moving them doesn't step the sound either.
//! - **Strike:** a raised-cosine mallet (shorter for harder mallets and harder hits); it
//!   clears the resonators first, so repeats are clean.
//! - **Bow:** stick-slip friction, `F = Δv · e^(-(Δv/W)²)` on the difference between the
//!   bow's speed and the modes' summed velocity (their phasors' real parts), fed back
//!   every sample. Each mode's input is scaled by `1 - r`, but never less than a 10 ms
//!   time constant's, so a long-ringing metal mode starts as fast as wood; stick-slip
//!   holds the motion near the bow's speed either way.
//! - **Blow:** breath noise band-passed at the fundamental, each mode's input scaled by
//!   `sqrt(1 - r²)` so the level doesn't depend on ring time; Breath adds air on top.
//! - **Key-up** stops the bow or breath (a 50 ms fade) and pulls every ring time toward
//!   0.15 s by Release damp. Once nothing excites the modes and they are silent, the
//!   voice reports itself finished (D34).

use super::hollow_modes::{mode, MODES};
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};

const EXCITERS: &[&str] = &["Strike", "Bow", "Blow"];
/// The fundamental's ring time (to -60 dB) at C4 for wood, glass and metal (Size 0.5,
/// Decay 1), halving every two octaves up.
const T60_C4: [f32; 3] = [0.8, 3.0, 6.0];
/// Release damp at 1 pulls every ring time to this.
const DAMPED: f32 = 0.15;
/// How fast unused modes fade out, and the exciter's fade after key-up.
const FADE: f32 = 0.005;
const EXCITE_OFF: f32 = 0.05;
/// The bow's and the breath's attacks.
const BOW_ATTACK: f32 = 0.08;
const BLOW_ATTACK: f32 = 0.12;
/// The mallet's contact time: softest, and the hardest's share of it.
const MALLET_SOFT: f32 = 0.006;
const MALLET_HARD: f32 = 0.04;
/// Output gains, so each exciter peaks a little under 1.
const OUT_STRIKE: f32 = 1.0;
const OUT_BOW: f32 = 1.0;
const OUT_BLOW: f32 = 0.3;
/// The bow's loop gain and the breath's drive.
const BOW_GAIN: f32 = 6.0;
const BLOW_GAIN: f32 = 6.0;
/// The bow couples into a mode at least as if it rang this short (a time constant):
/// scaling by `1 - r` alone would let a long-ringing metal mode take seconds to start.
const BOW_COUPLING: f32 = 0.01;
/// A voice is finished once its modes' energy is under this (about -100 dB).
const SILENT: f32 = 1e-10;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const EXCITER: usize = 0;
    pub const MATERIAL: usize = 1;
    pub const SIZE: usize = 2;
    pub const HARDNESS: usize = 3;
    pub const POSITION: usize = 4;
    pub const PRESSURE: usize = 5;
    pub const BREATH: usize = 6;
    pub const DECAY: usize = 7;
    pub const DAMP: usize = 8;
    pub const INHARM: usize = 9;
    pub const MODES: usize = 10;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "hollow",
    name: "Hollow",
    blurb: "Struck, bowed or blown objects whose material morphs from wood to glass to metal",
    macros: &[
        MacroSpec::new("exciter", "Exciter", (0.0, 2.0, 0.0), "", MacroScale::Choice(EXCITERS)).with_blurb("How the object is played: struck, bowed or blown"),
        MacroSpec::new("material", "Material", (0.0, 1.0, 0.3), "", MacroScale::Linear).with_blurb("Wood, glass or metal, and everything between: which partials ring, and how long"),
        MacroSpec::new("size", "Size", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Small, short and bright to big, long and deep"),
        MacroSpec::new("hardness", "Hardness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The mallet: a soft thud to a bright click"),
        MacroSpec::new("position", "Position", (0.0, 1.0, 0.3), "", MacroScale::Linear).with_blurb("Where it is struck or bowed: the edge is bright, the centre hollow"),
        MacroSpec::new("pressure", "Bow pressure", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The bow: light and airy to scratchy and loud"),
        MacroSpec::new("breath", "Breath", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Blown: how much air you hear against the tone"),
        MacroSpec::new("decay", "Decay", (0.1, 10.0, 1.0), "×", MacroScale::Log).with_blurb("Scales how long every mode rings"),
        MacroSpec::new("damp", "Release damp", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much letting go of the key stops the ringing"),
        MacroSpec::new("inharm", "Inharmonic", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Pushes the modes further from harmonic, toward a gong"),
        MacroSpec::new("modes", "Modes", (4.0, 24.0, 16.0), "", MacroScale::Int).with_blurb("How many modes ring: fewer is simpler, and cheaper"),
    ],
};

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// Each mode's phasor (re, im): the real part is the mode's velocity, the imaginary
    /// part its displacement (what is heard).
    z: [(f32, f32); MODES],
    /// The mallet: samples left, and its length.
    hammer_left: u32,
    hammer_len: u32,
    vel: f32,
    released: bool,
    /// The bow's or the breath's envelope, 0..1.
    excite: f32,
    /// The output gain reached at the end of the last call (ramped across the next).
    out: f32,
    /// How many modes may still hold energy (the rest are skipped).
    live: usize,
    breath_bp: Svf,
    air_hp: Svf,
    rng: u32,
    done: bool,
    /// The Material at the last call (for the live backdrop's tint).
    material: f32,
}

impl Voice {
    fn white(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

#[derive(Default)]
pub struct Hollow {
    sample_rate: f32,
    voices: Vec<Voice>,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

fn exciter(ctx: &VoiceCtx) -> usize {
    mac(ctx, m::EXCITER).round().clamp(0.0, 2.0) as usize
}

/// The position weighting of mode `k` (0-based): `|cos(π k p)|`, so the fundamental
/// is always there and the centre (0.5) cancels every second mode, as on a bar struck
/// in its middle.
pub fn position_weight(k: usize, position: f32) -> f32 {
    (PI * k as f32 * position).cos().abs()
}

/// The fundamental's ring time at this note and material, before Size and Decay.
fn base_t60(note: f32, material: f32) -> f32 {
    let x = 2.0 * material.clamp(0.0, 1.0);
    let i = (x.floor() as usize).min(1);
    let t60 = T60_C4[i] * (T60_C4[i + 1] / T60_C4[i]).powf(x - i as f32);
    t60 * (-(note - 60.0) / 24.0).exp2()
}

/// Everything about the modes for one call: each one's rotation and decay per sample,
/// its input weight, and how many are in use.
struct Bank {
    p: [(f32, f32); MODES],
    r: [f32; MODES],
    w: [f32; MODES],
    count: usize,
}

fn bank(ctx: &VoiceCtx, sr: f32, released: bool) -> Bank {
    let material = mac(ctx, m::MATERIAL);
    let size = mac(ctx, m::SIZE);
    let position = mac(ctx, m::POSITION);
    let stretch = 1.0 + 0.25 * mac(ctx, m::INHARM);
    let count = (mac(ctx, m::MODES).round() as usize).clamp(4, MODES);
    let damp = mac(ctx, m::DAMP);
    let f0 = note_hz(ctx.note);
    let t60 = base_t60(ctx.note, material) * (4.0f32).powf(2.0 * (size - 0.5)) * mac(ctx, m::DECAY);
    let fade = (-1.0 / (FADE * sr)).exp();
    let mut b = Bank { p: [(0.0, 0.0); MODES], r: [0.0; MODES], w: [0.0; MODES], count };
    for k in 0..MODES {
        let md = mode(material, k);
        let ratio = md.ratio.powf(stretch);
        let hz = f0 * ratio;
        let mut rad;
        if k < count && hz < 0.45 * sr {
            let mut t = t60 * md.decay;
            if released {
                t = t.powf(1.0 - damp) * DAMPED.powf(damp);
            }
            rad = (-6.907_755 / (t.max(1e-3) * sr)).exp();
            // big objects lean on their low modes
            b.w[k] = md.level * ratio.powf(-0.6 * (size - 0.5)) * position_weight(k, position);
        } else {
            rad = fade;
        }
        rad = rad.min(1.0 - 1e-7);
        let w = TAU * (hz / sr).min(0.49);
        b.p[k] = (rad * w.cos(), rad * w.sin());
        b.r[k] = rad;
    }
    b
}

/// A raised-cosine pulse's spectrum (1 at DC) at `x` = frequency × width.
fn pulse_spectrum(x: f32) -> f32 {
    if x.abs() < 1e-4 {
        return 1.0;
    }
    if (x.abs() - 1.0).abs() < 1e-4 {
        return 0.5;
    }
    ((PI * x).sin() / (PI * x) / (1.0 - x * x)).abs()
}

impl Instrument for Hollow {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    /// The Material (0..1), then each mode's amplitude as heard, lowest first.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        out[0] = v.material;
        for (o, &(re, im)) in out[1..=MODES].iter_mut().zip(&v.z) {
            *o = (re * re + im * im).sqrt() * v.out;
        }
        MODES + 1
    }


    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = (0..SLOTS).map(|i| Voice { rng: 0x2545_F491 ^ (i as u32 + 1).wrapping_mul(0x9E37_79B9), done: true, ..Voice::default() }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let vel = ctx.velocity.clamp(0.0, 1.0);
        let v = &mut self.voices[voice];
        let strike = exciter(ctx) == 0;
        let keep = if strike { Voice { rng: v.rng, ..Voice::default() } } else { Voice { z: v.z, live: v.live, rng: v.rng, out: v.out, ..Voice::default() } };
        *v = Voice { vel, ..keep };
        if strike {
            // harder mallets and harder hits are shorter, but never so long that they
            // would muffle the fundamental
            let f0 = note_hz(ctx.note);
            let hard = mac(ctx, m::HARDNESS) * (0.5 + 0.5 * vel);
            let width = (MALLET_SOFT * MALLET_HARD.powf(hard)).min(0.45 / f0).max(2.0 / sr);
            let len = (width * sr).round().max(2.0) as u32;
            v.hammer_left = len;
            v.hammer_len = len;
            v.live = MODES;
        }
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn finished(&self, voice: usize) -> bool {
        self.voices[voice].done
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let exc = exciter(ctx);
        let v = &mut self.voices[voice];
        let b = bank(ctx, sr, v.released);
        v.material = mac(ctx, m::MATERIAL);
        let power: f32 = b.w.iter().map(|w| w * w).sum::<f32>().max(1e-6);
        // the exciter for this call
        let f0 = note_hz(ctx.note);
        let held = !v.released;
        let attack = if exc == 1 { BOW_ATTACK } else { BLOW_ATTACK };
        let (rise, fall) = (1.0 - (-1.0 / (attack * sr)).exp(), (-1.0 / (EXCITE_OFF * sr)).exp());
        let pressure = mac(ctx, m::PRESSURE);
        let bow_speed = 0.3 + 0.7 * v.vel;
        let bow_w = bow_speed / (1.0 + 0.5 * pressure);
        let bow_gain = BOW_GAIN * (0.4 + 2.0 * pressure) / power;
        // rosin: the bow's speed jitters, more under pressure
        let rosin = 0.15 * pressure * bow_speed;
        let coupling = 1.0 - (-1.0 / (BOW_COUPLING * sr)).exp();
        let mut drive = [0.0f32; MODES];
        for ((d, &w), &r) in drive.iter_mut().zip(&b.w).zip(&b.r) {
            *d = match exc {
                0 => w,
                1 => w * (1.0 - r).max(coupling),
                _ => w * (1.0 - r * r).sqrt(),
            };
        }
        // the mallet's own spectrum would dull the fundamental a little: give it back
        let strike_gain = if v.hammer_len > 0 { 1.0 / pulse_spectrum(f0 * v.hammer_len as f32 / sr) } else { 1.0 };
        let breath = mac(ctx, m::BREATH);
        let (bp_g, air_g) = (prewarp(f0.min(0.45 * sr), sr), prewarp(2000.0f32.min(0.45 * sr), sr));
        let blow_gain = BLOW_GAIN * (0.3 + 0.7 * v.vel) / power.sqrt();
        let out_to = match exc {
            0 => OUT_STRIKE / power.sqrt(),
            1 => OUT_BOW / power.sqrt(),
            _ => OUT_BLOW,
        };
        let out_step = (out_to - v.out) / n as f32;
        let mut out = v.out;
        let live = if exc == 0 { v.live.max(b.count) } else { MODES };
        for x in l[..n].iter_mut() {
            let mut input = 0.0;
            let mut air = 0.0;
            match exc {
                0 => {
                    if v.hammer_left > 0 {
                        let i = (v.hammer_len - v.hammer_left) as f32 + 0.5;
                        v.hammer_left -= 1;
                        input = strike_gain * (1.0 - (TAU * i / v.hammer_len as f32).cos()) / v.hammer_len as f32;
                    }
                }
                1 => {
                    v.excite = if held { v.excite + rise * (1.0 - v.excite) } else { v.excite * fall };
                    let u: f32 = (0..live).map(|k| b.w[k] * v.z[k].0).sum();
                    let dv = (bow_speed + rosin * v.white()) * v.excite - u;
                    let q = dv / bow_w;
                    input = bow_gain * dv * (-q * q).exp() * v.excite;
                }
                _ => {
                    v.excite = if held { v.excite + rise * (1.0 - v.excite) } else { v.excite * fall };
                    let w = v.white();
                    input = blow_gain * v.excite * v.breath_bp.tick_g(w, bp_g, 0.3).bp;
                    air = breath * v.excite * v.air_hp.tick_g(w, air_g, std::f32::consts::SQRT_2).hp;
                }
            }
            let mut sum = 0.0;
            for ((z, &(pr, pi)), &d) in v.z[..live].iter_mut().zip(&b.p[..live]).zip(&drive[..live]) {
                let (re, im) = *z;
                *z = (re * pr - im * pi + input * d, re * pi + im * pr);
                sum += z.1;
            }
            out += out_step;
            *x = soft_limit(out * sum + 0.15 * air);
        }
        v.out = out_to;
        // drop the modes that have died away from the end of the list
        let mut energy = 0.0;
        for k in 0..live {
            let (re, im) = v.z[k];
            let e = re * re + im * im;
            if e < 1e-14 {
                v.z[k] = (0.0, 0.0);
            } else {
                v.z[k] = (flush(re), flush(im));
            }
            energy += e;
        }
        while v.live > b.count && v.z[v.live - 1] == (0.0, 0.0) {
            v.live -= 1;
        }
        let exciting = v.hammer_left > 0 || (exc != 0 && (held || v.excite > 1e-4));
        if !exciting && energy * out_to * out_to < SILENT {
            v.done = true;
        }
        r[..n].copy_from_slice(&l[..n]);
    }
}
