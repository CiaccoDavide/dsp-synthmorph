//! "Corona": a drone machine. Each note is one voice of the kind Voice picks:
//!
//! - **Drone:** five oscillators, the first on the note and the other four at Tune 2–5
//!   semitones from it (continuous, so clusters a few cents wide are as easy as
//!   fifths). Each wanders on its own slow random walk, and the whole voice sways with
//!   a slower one (Drift). FM chains them in a ring, each bending the next one's pitch.
//! - **Siren:** two squares, as in a noise box built from Schmitt triggers: a clock at
//!   Clock Hz bends (Bend), gates (Chop) and, on each tick, randomly retunes (Random)
//!   a tone at the note.
//! - **Melodic:** two tracked oscillators, A on the note and B at Tune 2, B modulating
//!   A by FM, with a square sub-oscillator an octave under A at a fixed −6 dB; mono.
//!
//! Wave morphs every Drone and Melodic oscillator from triangle to saw to square to a
//! narrowing pulse. Every voice then goes through a rough 12 dB state-variable filter
//! (its band-pass state saturates, so the resonance buzzes and self-oscillates
//! bounded), blended from low-pass to band-pass by Peak, and a distortion blended in by
//! Drive.
//!
//! Every random value comes from a hash of the note's seed (the engine's note count and
//! the key), and every walk advances a sample at a time, so a render is deterministic
//! and the call size changes nothing.

use crate::dsp::{blep, flush, prewarp};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_4, PI, SQRT_2};

pub const VOICES: &[&str] = &["Drone", "Siren", "Melodic"];
pub const WAVES: &[&str] = &["Tri", "Saw", "Square", "Pulse"];

/// Drone oscillators per voice.
pub const OSCS: usize = 5;
/// Drift at full: each oscillator's own walk, and the voice's shared sway (cents).
pub const DRIFT_CENTS: f32 = 25.0;
pub const SWAY_CENTS: f32 = 8.0;
/// FM at full bends a pitch by up to this many octaves either way.
const FM_OCTAVES: f32 = 2.0;
/// Random at full: each tick retunes by up to ± this (octaves), and white noise moves
/// the tone's pitch by ± this share of it (grit).
const RANDOM_OCTAVES: f32 = 2.0;
const GRIT: f32 = 0.3;
/// A square's level beside a saw's.
const SQUARE: f32 = 0.7;
/// The narrowest pulse, at Wave's end.
const NARROW: f32 = 0.1;
/// The melodic sub-oscillator's level (−6 dB).
const SUB: f32 = 0.5;
/// The drive's gain (+18 dB), its bias (lopsided) and the level that matches its
/// output to the dry signal's.
const DRIVE_GAIN: f32 = 7.94;
const DRIVE_BIAS: f32 = 0.3;
const DRIVE_MAKEUP: f32 = 0.42;
/// Where the filter's band-pass state saturates.
const SAT: f32 = 4.0;
/// The siren's tone level.
const TONE: f32 = 0.8;
/// The output's scale.
const OUT: f32 = 0.42;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const VOICE: usize = 0;
    pub const WAVE: usize = 1;
    pub const TUNE2: usize = 2;
    pub const DRIFT: usize = 6;
    pub const FM: usize = 7;
    pub const CLOCK: usize = 8;
    pub const BEND: usize = 9;
    pub const CHOP: usize = 10;
    pub const RANDOM: usize = 11;
    pub const CUTOFF: usize = 12;
    pub const RESO: usize = 13;
    pub const PEAK: usize = 14;
    pub const DRIVE: usize = 15;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "corona",
    name: "Corona",
    blurb: "A drone machine: five drifting oscillators a note, a chaotic siren or a melodic pair, through a rough, buzzing filter",
    macros: &[
        MacroSpec::new("voice", "Voice", (0.0, 2.0, 0.0), "", MacroScale::Choice(VOICES)).with_blurb("Five drifting oscillators (Drone), a clocked chaos box (Siren), or two tracked oscillators with a sub (Melodic)"),
        MacroSpec::new("wave", "Wave", (0.0, 3.0, 1.0), "", MacroScale::Morph(WAVES)).with_blurb("Triangle to saw to square to a narrow pulse (Drone and Melodic)"),
        MacroSpec::new("tune2", "Tune 2", (-24.0, 24.0, -12.0), "st", MacroScale::Linear).with_blurb("Oscillator 2's pitch from the note (Drone), or oscillator B's (Melodic)"),
        MacroSpec::new("tune3", "Tune 3", (-24.0, 24.0, 7.0), "st", MacroScale::Linear).with_blurb("Oscillator 3's pitch from the note (Drone)"),
        MacroSpec::new("tune4", "Tune 4", (-24.0, 24.0, 12.0), "st", MacroScale::Linear).with_blurb("Oscillator 4's pitch from the note (Drone)"),
        MacroSpec::new("tune5", "Tune 5", (-24.0, 24.0, 19.0), "st", MacroScale::Linear).with_blurb("Oscillator 5's pitch from the note (Drone)"),
        MacroSpec::new("drift", "Drift", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Each oscillator wanders slowly on its own, and the voice sways (Drone and Melodic)"),
        MacroSpec::new("fm", "FM", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Oscillators bend each other's pitch: a ring in Drone, B into A in Melodic"),
        MacroSpec::new("clock", "Clock", (0.1, 40.0, 4.0), "Hz", MacroScale::Log).with_blurb("The rate of the square that drives the tone (Siren)"),
        MacroSpec::new("bend", "Bend", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How far each clock tick bends the tone's pitch (Siren)"),
        MacroSpec::new("chop", "Chop", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("The clock cuts the tone on and off (Siren)"),
        MacroSpec::new("random", "Random", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("A random pitch on every tick, and noise in the tone (Siren)"),
        MacroSpec::new("cutoff", "Cutoff", (40.0, 16_000.0, 2_500.0), "Hz", MacroScale::Log).with_blurb("The filter's frequency"),
        MacroSpec::new("reso", "Resonance", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("The filter's peak: rough and buzzy, singing on its own at the top"),
        MacroSpec::new("peak", "Peak", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Low-pass (0%) to band-pass (100%)"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Blends in a hard, lopsided distortion"),
    ],
};

/// A hash of a seed and an index, uniform in -1..1.
fn hash(seed: u32, i: u32) -> f32 {
    let mut x = seed ^ i.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// A fast tanh (a rational fit, exact at 0 and ±3, flat beyond).
#[inline]
fn tanh(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// The filter's damping for Resonance `r`: Butterworth at 0, falling exponentially to
/// a Q of 100 and then just below zero at 1, where the filter sings on its own (the
/// saturating state keeps it bounded).
pub fn damping(r: f32) -> f32 {
    let r = r.clamp(0.0, 1.0);
    SQRT_2 * (0.01 / SQRT_2).powf(r) - 0.09 * r.powi(24)
}

/// One sample of the Wave morph at phase `t`, step `dt`: triangle (0), saw (1),
/// square (2), a pulse narrowing to 10% (3).
#[inline]
pub fn shape(t: f32, dt: f32, w: f32) -> f32 {
    let w = w.clamp(0.0, 3.0);
    if w < 1.0 {
        let tri = blep::triangle(t, dt);
        tri + w * (blep::saw(t, dt) - tri)
    } else if w < 2.0 {
        let saw = blep::saw(t, dt);
        saw + (w - 1.0) * (SQUARE * blep::pulse(t, dt, 0.5) - saw)
    } else {
        SQUARE * blep::pulse(t, dt, 0.5 + (NARROW - 0.5) * (w - 2.0))
    }
}

/// `2^(cents / 1200)` for a few dozen cents, by its Taylor series to the cube (exact to
/// 1e-7 within ±40 cents).
#[inline]
fn cents_ratio(cents: f32) -> f32 {
    let a = cents * (std::f32::consts::LN_2 / 1200.0);
    1.0 + a * (1.0 + a * (0.5 + a / 6.0))
}

#[inline]
fn advance(t: &mut f32, dt: f32) {
    *t += dt;
    *t -= t.floor();
}

/// Left and right gains for pan `p` (-1..1), 1 at the centre.
fn pan(p: f32) -> (f32, f32) {
    let a = (p + 1.0) * FRAC_PI_4;
    (a.cos() * SQRT_2, a.sin() * SQRT_2)
}

/// A slow random walk: from one random target (-1..1) to the next along a smoothstep,
/// each leg lasting `lo..hi` seconds.
#[derive(Clone, Copy, Debug, Default)]
struct Walk {
    from: f32,
    to: f32,
    t: f32,
    step: f32,
    leg: u32,
    seed: u32,
}

impl Walk {
    fn new(seed: u32, sr: f32, (lo, hi): (f32, f32)) -> Self {
        let mut w = Self { from: hash(seed, 0), to: hash(seed, 1), t: 0.5 + 0.5 * hash(seed, 2), step: 0.0, leg: 1, seed };
        w.step = Self::step_for(seed, 1, sr, lo, hi);
        w
    }

    fn step_for(seed: u32, leg: u32, sr: f32, lo: f32, hi: f32) -> f32 {
        let len = lo + (hi - lo) * (0.5 + 0.5 * hash(seed ^ 0x5bd1_e995, leg));
        1.0 / (len * sr)
    }

    #[inline]
    fn next(&mut self, sr: f32, (lo, hi): (f32, f32)) -> f32 {
        let s = self.t * self.t * (3.0 - 2.0 * self.t);
        let v = self.from + (self.to - self.from) * s;
        self.t += self.step;
        if self.t >= 1.0 {
            self.t -= 1.0;
            self.leg = self.leg.wrapping_add(1);
            self.from = self.to;
            self.to = hash(self.seed, self.leg.wrapping_add(1));
            self.step = Self::step_for(self.seed, self.leg, sr, lo, hi);
        }
        v
    }
}

/// Each oscillator's walk, and the voice's slower sway (seconds a leg).
const WALK: (f32, f32) = (2.0, 8.0);
const SWAY: (f32, f32) = (6.0, 20.0);

/// The rough state-variable filter: the TPT form, with its band-pass state saturating.
#[derive(Clone, Copy, Debug, Default)]
struct Rough {
    ic1: f32,
    ic2: f32,
}

impl Rough {
    /// One sample: (low-pass, band-pass), the band-pass at unity at its centre when
    /// the damping is Butterworth.
    #[inline]
    fn tick(&mut self, x: f32, g: f32, k: f32) -> (f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = flush(SAT * tanh((2.0 * v1 - self.ic1) / SAT));
        self.ic2 = flush(2.0 * v2 - self.ic2);
        (v2, SQRT_2 * v1)
    }
}

/// The continuous controls, ramped across each render call. Clock and Cutoff are in
/// log2 Hz.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    wave: f32,
    tune: [f32; OSCS],
    drift: f32,
    fm: f32,
    clock: f32,
    bend: f32,
    chop: f32,
    random: f32,
    cutoff: f32,
    reso: f32,
    peak: f32,
    drive: f32,
}

impl Ramp {
    fn from(ctx: &VoiceCtx) -> Self {
        let v = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let mut tune = [0.0; OSCS];
        for (i, t) in tune.iter_mut().enumerate().skip(1) {
            *t = v(m::TUNE2 + i - 1);
        }
        Self {
            wave: v(m::WAVE),
            tune,
            drift: v(m::DRIFT),
            fm: v(m::FM),
            clock: v(m::CLOCK).log2(),
            bend: v(m::BEND),
            chop: v(m::CHOP),
            random: v(m::RANDOM),
            cutoff: v(m::CUTOFF).log2(),
            reso: v(m::RESO),
            peak: v(m::PEAK),
            drive: v(m::DRIVE),
        }
    }

    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        let l = |x: f32, y: f32| x + (y - x) * t;
        let mut tune = [0.0; OSCS];
        for (i, v) in tune.iter_mut().enumerate() {
            *v = l(a.tune[i], b.tune[i]);
        }
        Self {
            wave: l(a.wave, b.wave),
            tune,
            drift: l(a.drift, b.drift),
            fm: l(a.fm, b.fm),
            clock: l(a.clock, b.clock),
            bend: l(a.bend, b.bend),
            chop: l(a.chop, b.chop),
            random: l(a.random, b.random),
            cutoff: l(a.cutoff, b.cutoff),
            reso: l(a.reso, b.reso),
            peak: l(a.peak, b.peak),
            drive: l(a.drive, b.drive),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Kind {
    #[default]
    Drone,
    Siren,
    Melodic,
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    kind: Kind,
    seed: u32,
    /// Oscillator phases (cycles): the five drones, or A and B; and their last outputs
    /// (FM reads them a sample late).
    ph: [f32; OSCS],
    prev: [f32; OSCS],
    walks: [Walk; OSCS],
    sway: Walk,
    /// Siren: the clock's and the tone's phase, the held random offset (-1..1), the
    /// tick count, the slewed bend (octaves) and gate.
    clock: f32,
    tone: f32,
    held: f32,
    ticks: u32,
    bend: f32,
    gate: f32,
    /// Melodic: the sub-oscillator's phase.
    sub: f32,
    /// White-noise sample count.
    noise: u32,
    filter: [Rough; 2],
    /// The drive's DC blocker: last input and output, per side.
    dc: [[f32; 2]; 2],
    last: Ramp,
}

pub struct Corona {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Notes started since `reset`: seeds each note.
    notes: u32,
}

impl Default for Corona {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), notes: 0 }
    }
}

impl Instrument for Corona {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.notes = 0;
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        self.notes = self.notes.wrapping_add(1);
        let seed = (self.notes.wrapping_mul(0x85EB_CA6B) ^ (ctx.key as u32).wrapping_mul(0xC2B2_AE35)).wrapping_add(0x27d4_eb2f);
        let r = Ramp::from(ctx);
        let kind = match INFO.macros[m::VOICE].map(ctx.macros[m::VOICE]).round() as i32 {
            1 => Kind::Siren,
            2 => Kind::Melodic,
            _ => Kind::Drone,
        };
        let v = &mut self.voices[voice];
        *v = Voice { kind, seed, gate: 1.0, bend: r.bend, held: hash(seed ^ 0x68e3_1da4, 0), last: r, ..Voice::default() };
        for i in 0..OSCS {
            v.ph[i] = 0.5 + 0.5 * hash(seed, 100 + i as u32);
            v.walks[i] = Walk::new(seed ^ (0x1000 + i as u32).wrapping_mul(0x9E37_79B9), sr, WALK);
        }
        v.sway = Walk::new(seed ^ 0x7777_7777, sr, SWAY);
        v.tone = 0.5 + 0.5 * hash(seed, 200);
        v.sub = 0.5 * v.ph[0];
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        let base = note_hz(ctx.note) / sr;
        let (from, to) = (v.last, Ramp::from(ctx));
        v.last = to;
        let step = 1.0 / l.len().max(1) as f32;
        // the filter's gain and damping at both ends of the call, ramped between
        let (g0, g1) = (prewarp(from.cutoff.exp2(), sr), prewarp(to.cutoff.exp2(), sr));
        let (k0, k1) = (damping(from.reso), damping(to.reso));
        // each oscillator's tuning as a frequency ratio, likewise
        let (mut q0, mut q1) = ([1.0f32; OSCS], [1.0f32; OSCS]);
        for o in 1..OSCS {
            q0[o] = (from.tune[o] / 12.0).exp2();
            q1[o] = (to.tune[o] / 12.0).exp2();
        }
        let slew_bend = 1.0 - (-1.0 / (0.003 * sr)).exp();
        let slew_gate = 1.0 - (-1.0 / (0.001 * sr)).exp();
        let dc = 1.0 - 2.0 * PI * 10.0 / sr;
        let drone_pans: [(f32, f32); OSCS] = [pan(0.0), pan(-0.3), pan(0.3), pan(-0.15), pan(0.15)];
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let c = Ramp::lerp(&from, &to, t);
            let (mut x, mut y) = (0.0, 0.0);
            match v.kind {
                Kind::Drone => {
                    let sway = SWAY_CENTS * v.sway.next(sr, SWAY);
                    let mut out = [0.0; OSCS];
                    for (o, out) in out.iter_mut().enumerate() {
                        let cents = c.drift * (DRIFT_CENTS * v.walks[o].next(sr, WALK) + sway);
                        let mut dt = base * (q0[o] + (q1[o] - q0[o]) * t) * cents_ratio(cents);
                        if c.fm > 0.0 {
                            dt *= (FM_OCTAVES * c.fm * v.prev[(o + OSCS - 1) % OSCS]).exp2();
                        }
                        let dt = dt.min(0.45);
                        *out = shape(v.ph[o], dt, c.wave);
                        advance(&mut v.ph[o], dt);
                        x += *out * drone_pans[o].0;
                        y += *out * drone_pans[o].1;
                    }
                    v.prev = out;
                    let norm = 1.0 / (OSCS as f32).sqrt();
                    x *= norm;
                    y *= norm;
                }
                Kind::Melodic => {
                    let sway = SWAY_CENTS * v.sway.next(sr, SWAY);
                    let ca = c.drift * (DRIFT_CENTS * v.walks[0].next(sr, WALK) + sway);
                    let cb = c.drift * (DRIFT_CENTS * v.walks[1].next(sr, WALK) + sway);
                    let mut dta = base * cents_ratio(ca);
                    if c.fm > 0.0 {
                        dta *= (FM_OCTAVES * c.fm * v.prev[1]).exp2();
                    }
                    let dta = dta.min(0.45);
                    let dtb = (base * (q0[1] + (q1[1] - q0[1]) * t) * cents_ratio(cb)).min(0.45);
                    let oa = shape(v.ph[0], dta, c.wave);
                    let ob = shape(v.ph[1], dtb, c.wave);
                    let sub = SUB * SQUARE * blep::pulse(v.sub, 0.5 * dta, 0.5);
                    advance(&mut v.ph[0], dta);
                    advance(&mut v.ph[1], dtb);
                    advance(&mut v.sub, 0.5 * dta);
                    v.prev[0] = oa;
                    v.prev[1] = ob;
                    x = (oa + ob + sub) / 2.0;
                    y = x;
                }
                Kind::Siren => {
                    let dtc = c.clock.exp2() / sr;
                    let q = blep::pulse(v.clock, dtc, 0.5);
                    v.clock += dtc;
                    if v.clock >= 1.0 {
                        v.clock -= v.clock.floor();
                        v.ticks = v.ticks.wrapping_add(1);
                        v.held = hash(v.seed ^ 0x68e3_1da4, v.ticks);
                    }
                    v.bend += (c.bend * q - v.bend) * slew_bend;
                    let gate = 1.0 - c.chop * 0.5 * (1.0 - q);
                    v.gate += (gate - v.gate) * slew_gate;
                    v.noise = v.noise.wrapping_add(1);
                    let white = hash(v.seed ^ 0x2545_f491, v.noise);
                    let oct = v.bend + c.random * (RANDOM_OCTAVES * v.held + GRIT * white);
                    let dt = (base * oct.exp2()).min(0.45);
                    let tone = TONE * blep::pulse(v.tone, dt, 0.5) * v.gate;
                    advance(&mut v.tone, dt);
                    x = tone;
                    y = tone;
                }
            }
            let g = g0 + (g1 - g0) * t;
            let k = k0 + (k1 - k0) * t;
            let siren = v.kind == Kind::Siren;
            let v_mono = v.kind == Kind::Melodic;
            let mut side = |s: usize, input: f32| {
                let (lp, bp) = v.filter[s].tick(input, g, k);
                let f = lp + c.peak * (bp - lp);
                if c.drive <= 0.0 {
                    // no distortion: its DC blocker rests, and starts afresh with Drive
                    v.dc[s] = [0.0, 0.0];
                    return ceiling(OUT * f);
                }
                let wet = tanh(DRIVE_GAIN * f + DRIVE_BIAS) - tanh(DRIVE_BIAS);
                let [x1, y1] = v.dc[s];
                let w = flush(wet - x1 + dc * y1);
                v.dc[s] = [wet, w];
                let out = f + c.drive * (DRIVE_MAKEUP * w - f);
                ceiling(OUT * out)
            };
            if siren || v_mono {
                *a = side(0, x);
                *b = *a;
            } else {
                *a = side(0, x);
                *b = side(1, y);
            }
        }
    }
}

/// Linear to 0.7, then a tanh knee to 1: one loud voice never reaches full scale.
#[inline]
fn ceiling(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.7 { x } else { x.signum() * (0.7 + 0.3 * ((a - 0.7) / 0.3).tanh()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fast_tanh_is_close_and_flat_beyond_three() {
        for i in -400..=400 {
            let x = i as f32 / 100.0;
            assert!((tanh(x) - x.clamp(-3.0, 3.0).tanh()).abs() < 0.025, "{x}");
        }
        assert_eq!(tanh(10.0), 1.0);
    }

    #[test]
    fn damping_falls_from_butterworth_to_just_below_zero() {
        assert!((damping(0.0) - SQRT_2).abs() < 1e-6);
        assert!(damping(0.5) > 0.05 && damping(0.9) > 0.0);
        assert!(damping(1.0) < -0.05 && damping(1.0) > -0.1);
        for i in 0..100 {
            assert!(damping(i as f32 / 100.0) > damping((i + 1) as f32 / 100.0));
        }
    }

    #[test]
    fn cents_ratio_matches_exp2_over_the_drift_range() {
        for c in -40..=40 {
            let c = c as f32;
            assert!((cents_ratio(c) - (c / 1200.0).exp2()).abs() < 1e-6, "{c}");
        }
    }

    #[test]
    fn a_walk_stays_in_range_and_moves_slowly() {
        let sr = 48_000.0;
        let mut w = Walk::new(42, sr, WALK);
        let mut last = w.next(sr, WALK);
        for _ in 0..sr as usize * 20 {
            let v = w.next(sr, WALK);
            assert!((-1.0..=1.0).contains(&v));
            assert!((v - last).abs() < 1e-3);
            last = v;
        }
    }
}
