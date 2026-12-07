//! Hammer: an acoustic piano from partials. Each note is one to three stiff strings,
//! each string a bank of decaying complex rotators (partial n at n·f1·√((1+Bn²)/(1+B))),
//! struck by a felt hammer whose brightness follows Hardness and velocity, with a
//! raised-cosine contact so the strike never clicks. Multi-string notes decay fast then
//! slow (the prompt sound and the aftersound) and beat at their Unison detune. Dampers
//! act on notes up to 88 at key-up (or pedal-up: the part holds the release). A short
//! knock rings three body peaks (the soundboard), and eight quiet rotators answer as the
//! open strings below would (Resonance), louder with the sustain pedal down. The soft
//! pedal strikes one string fewer, and softer. Then the lid (a low-pass), a key pan
//! and `soft_limit`.
//!
//! A re-struck key carries its ring over (D59): `start` copies the still-sounding voice's
//! partials on the same key and adds the new strike to them, so the part's short fade
//! of the old voice crossfades two identical rings instead of cutting one.
//!
//! Cost: each partial's rotation and decay are cached and recomputed only when the pitch
//! or a decay changes; per call a partial costs a few multiplies, one divide and one
//! square root (its level is pinned to the exact two-rate envelope at every call's end,
//! so float rounding never builds up over a 25 s bass note).

use crate::dsp::svf::{damping, Svf};
use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_4, PI, TAU};

pub const MODELS: &[&str] = &["Grand", "Upright"];
/// Partials on the first string; the extra strings carry only the first `EXTRA`.
pub const PARTIALS: usize = 40;
pub const EXTRA: usize = 12;
/// Sympathetic rotators per voice.
pub const RES: usize = 8;
const ROT: usize = PARTIALS + 2 * EXTRA + RES;
const RES0: usize = PARTIALS + 2 * EXTRA;
/// The open strings that answer: (semitones below the note, their partial), each landing
/// on the note's partial `m / ratio`: an octave (1–4), a twelfth (1, 2), two octaves (1, 2).
const ANSWER: [(f32, f32, usize); RES] = [(12.0, 2.0, 1), (12.0, 4.0, 2), (12.0, 6.0, 3), (12.0, 8.0, 4), (19.0, 3.0, 1), (19.0, 6.0, 2), (24.0, 4.0, 1), (24.0, 8.0, 2)];
/// Share of a multi-string note's energy in the fast decay (the prompt sound).
const PROMPT: f32 = 0.85;
/// The prompt sound's T60 is this fraction of the aftersound's.
const PROMPT_T60: f32 = 0.2;
/// Partials quieter than this are dropped for the rest of the note (about -90 dB).
const FLOOR: f32 = 2.0e-5;
/// Each open string's answer at Resonance 1, against the struck partial it lands on
/// (three land on the fundamental, and they ring twice as long).
const ANSWER_LEVEL: f32 = 0.08;
/// Overall level of the strings.
const GAIN: f32 = 0.9;
/// The knock's level, and its time constant (s).
const KNOCK: f32 = 1.6;
const KNOCK_TAU: f32 = 0.007;
/// Notes above this have no dampers.
const LAST_DAMPER: u8 = 88;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
pub mod m {
    pub const MODEL: usize = 0;
    pub const HARDNESS: usize = 1;
    pub const VELBRIGHT: usize = 2;
    pub const STIFFNESS: usize = 3;
    pub const UNISON: usize = 4;
    pub const DECAY: usize = 5;
    pub const DAMPER: usize = 6;
    pub const BOARD: usize = 7;
    pub const RESONANCE: usize = 8;
    pub const STRETCH: usize = 9;
    pub const TONE: usize = 10;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "piano",
    name: "Hammer",
    blurb: "An acoustic piano from partials: felt hammers, stiff strings in pairs and threes, soundboard and pedal shimmer",
    macros: &[
        MacroSpec::new("model", "Piano", (0.0, 1.0, 0.0), "", MacroScale::Choice(MODELS)).with_blurb("A grand, or an upright: stiffer strings, shorter notes, a smaller body"),
        MacroSpec::new("hardness", "Hardness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The hammer's felt: soft and round to hard and bright"),
        MacroSpec::new("velbright", "Vel bright", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("How much harder playing brightens the tone"),
        MacroSpec::new("stiffness", "Stiffness", (0.0, 2.0, 1.0), "x", MacroScale::Linear).with_blurb("The strings' stiffness: 0 is perfectly harmonic, 2 is clangy"),
        MacroSpec::new("unison", "Unison", (0.0, 20.0, 1.0), "ct", MacroScale::Linear).with_blurb("Detune between a note's strings: gentle beating up to honky-tonk"),
        MacroSpec::new("decay", "Decay", (0.3, 3.0, 1.0), "x", MacroScale::Log).with_blurb("How long notes ring while held"),
        MacroSpec::new("release", "Damper", (0.02, 1.0, 0.08), "s", MacroScale::Log).with_blurb("How fast the damper stops a note after key-up (notes above E6 have none)"),
        MacroSpec::new("board", "Soundboard", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The woody knock and body at each note's start"),
        MacroSpec::new("resonance", "Resonance", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("The open strings answering the note; louder with the sustain pedal down"),
        MacroSpec::new("stretch", "Stretch", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("A tuner's stretch: low notes a little flat, high notes sharp"),
        MacroSpec::new("tone", "Tone", (1000.0, 16_000.0, 9000.0), "Hz", MacroScale::Log).with_blurb("The lid: dark to open"),
    ],
};

/// Linear interpolation in a (key, value) table, clamped at its ends.
fn lerp_table(t: &[(f32, f32)], key: f32) -> f32 {
    if key <= t[0].0 {
        return t[0].1;
    }
    for w in t.windows(2) {
        if key <= w[1].0 {
            let f = (key - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + (w[1].1 - w[0].1) * f;
        }
    }
    t[t.len() - 1].1
}

/// The same, geometric (for values spanning decades).
fn geo_table(t: &[(f32, f32)], key: f32) -> f32 {
    if key <= t[0].0 {
        return t[0].1;
    }
    for w in t.windows(2) {
        if key <= w[1].0 {
            let f = (key - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 * (w[1].1 / w[0].1).powf(f);
        }
    }
    t[t.len() - 1].1
}

/// Inharmonicity B of a grand's strings by key (the upright's are 1.6× stiffer).
const B_GRAND: [(f32, f32); 10] = [(21.0, 2.4e-4), (28.0, 1.8e-4), (36.0, 1.6e-4), (45.0, 2.2e-4), (57.0, 4.5e-4), (69.0, 9.0e-4), (81.0, 2.2e-3), (93.0, 6.0e-3), (100.0, 1.1e-2), (108.0, 2.0e-2)];
/// The aftersound's T60 (s) of a grand by key (the upright's are 0.7×).
const T60_GRAND: [(f32, f32); 9] = [(21.0, 25.0), (36.0, 18.0), (48.0, 13.0), (60.0, 10.0), (72.0, 6.0), (84.0, 3.0), (96.0, 1.4), (100.0, 1.0), (108.0, 0.6)];
/// A tuner's stretch at Stretch 1, in cents.
const STRETCH: [(f32, f32); 11] = [(21.0, -22.0), (24.0, -15.0), (36.0, -7.0), (48.0, -3.0), (60.0, -0.8), (69.0, 0.0), (76.0, 3.0), (84.0, 8.0), (92.0, 15.0), (100.0, 25.0), (108.0, 36.0)];
/// The soundboard's three body peaks (Hz), grand and upright.
const BODY: [[f32; 3]; 2] = [[100.0, 250.0, 600.0], [140.0, 330.0, 800.0]];

/// Inharmonicity for a key on model `model` (0 grand, 1 upright), before Stiffness.
pub fn inharmonicity(model: usize, key: f32) -> f32 {
    geo_table(&B_GRAND, key) * if model == 1 { 1.6 } else { 1.0 }
}

/// The aftersound's T60 (s) of the fundamental, before Decay.
pub fn t60(model: usize, key: f32) -> f32 {
    geo_table(&T60_GRAND, key) * if model == 1 { 0.7 } else { 1.0 }
}

/// The stretch at Stretch 1, in cents.
pub fn stretch_cents(key: f32) -> f32 {
    lerp_table(&STRETCH, key)
}

/// Strings per key: one in the bass, two in the tenor, three above.
pub fn strings(key: u8) -> usize {
    match key {
        0..=31 => 1,
        32..=46 => 2,
        _ => 3,
    }
}

/// Partial `n`'s frequency ratio to the fundamental for inharmonicity `b`.
pub fn partial_ratio(n: f32, b: f32) -> f32 {
    n * ((1.0 + b * n * n) / (1.0 + b)).sqrt()
}

/// The hammer's weighting of partial `n` with brightness `h` (0..1): the strike point at
/// 1/8 of the string, a slope that flattens as the felt hardens (n^-2 soft to n^-0.5
/// hard), and a steep roll-off above 1 + 40·h² partials (D59).
pub fn hammer(n: f32, h: f32) -> f32 {
    let corner = 1.0 + 40.0 * h * h;
    let slope = (2.0 - 2.0 * h).max(0.5);
    let x = n / corner;
    (PI * n / 8.0).sin().abs() / n.powf(slope) / (1.0 + x * x * x * x)
}

/// The hammer's gain at brightness `h`: the same energy over the partials as at `h` 0.5,
/// so Hardness and velocity change the timbre and the part's velocity sets the loudness.
pub fn hammer_gain(h: f32) -> f32 {
    let energy = |h: f32| (1..=PARTIALS).map(|n| hammer(n as f32, h).powi(2)).sum::<f32>();
    (energy(0.5) / energy(h)).sqrt()
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Which string and partial number rotator `i` is (string 3 for the sympathetic ones).
fn layout(i: usize) -> (usize, usize) {
    if i < PARTIALS {
        (0, i + 1)
    } else if i < PARTIALS + EXTRA {
        (1, i - PARTIALS + 1)
    } else if i < RES0 {
        (2, i - PARTIALS - EXTRA + 1)
    } else {
        (3, i - RES0)
    }
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    zr: [f32; ROT],
    zi: [f32; ROT],
    /// The envelope's fast and slow parts, and the level `z` is pinned to.
    ef: [f32; ROT],
    es: [f32; ROT],
    mag: [f32; ROT],
    /// Cached: the frequency the rotation was computed for, its cos and sin.
    hz: [f32; ROT],
    cos: [f32; ROT],
    sin: [f32; ROT],
    /// Cached: per-sample decay of each part, and over a call of `n_cached` samples.
    df: [f32; ROT],
    ds: [f32; ROT],
    df_n: [f32; ROT],
    ds_n: [f32; ROT],
    alive: [bool; ROT],
    /// What the decay cache was built for: (Decay, Damper, damped, call length).
    decay_key: (f32, f32, bool, usize),
    key: u8,
    /// The key the tables are read at (the note when struck).
    at: f32,
    model: usize,
    strings: usize,
    damped: bool,
    /// The velocity the part scales this voice by (to carry a ring at the right level).
    velocity: f32,
    /// Samples since the strike, and the contact's length in samples.
    t: u32,
    contact: f32,
    knock: f32,
    noise: u32,
    body: [Svf; 3],
    tone: Svf,
    tone_last: f32,
    res_gain: f32,
    pan: [f32; 2],
    active: bool,
    order: u32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            zr: [0.0; ROT],
            zi: [0.0; ROT],
            ef: [0.0; ROT],
            es: [0.0; ROT],
            mag: [0.0; ROT],
            hz: [0.0; ROT],
            cos: [1.0; ROT],
            sin: [0.0; ROT],
            df: [1.0; ROT],
            ds: [1.0; ROT],
            df_n: [1.0; ROT],
            ds_n: [1.0; ROT],
            alive: [false; ROT],
            decay_key: (0.0, 0.0, false, 0),
            key: 60,
            at: 60.0,
            model: 0,
            strings: 1,
            damped: false,
            velocity: 1.0,
            t: 0,
            contact: 1.0,
            knock: 0.0,
            noise: 1,
            body: [Svf::default(); 3],
            tone: Svf::default(),
            tone_last: 0.0,
            res_gain: 1.0,
            pan: [1.0, 1.0],
            active: false,
            order: 0,
        }
    }
}

#[derive(Default)]
pub struct Hammer {
    sample_rate: f32,
    voices: Vec<Voice>,
    order: u32,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

impl Voice {
    /// The frequency of rotator `i` for this call.
    fn freq(&self, i: usize, ctx: &VoiceCtx) -> f32 {
        let stretch = mac(ctx, m::STRETCH);
        let stiff = mac(ctx, m::STIFFNESS);
        let (s, n) = layout(i);
        if s == 3 {
            let (below, partial, _) = ANSWER[n];
            let at = self.at - below;
            let f1 = note_hz(ctx.note - below + stretch * stretch_cents(at) / 100.0);
            return f1 * partial_ratio(partial, stiff * inharmonicity(self.model, at));
        }
        let u = mac(ctx, m::UNISON);
        let detune = match (self.strings, s) {
            (2, 0) => -0.5 * u,
            (2, _) => 0.5 * u,
            (3, 0) => 0.0,
            (3, 1) => -u,
            (3, _) => u,
            _ => 0.0,
        };
        let f1 = note_hz(ctx.note + (stretch * stretch_cents(self.at) + detune) / 100.0);
        f1 * partial_ratio(n as f32, stiff * inharmonicity(self.model, self.at))
    }

    /// Rebuild the decay cache for Decay `decay`, Damper `damper` and calls of `n` samples.
    fn decays(&mut self, decay: f32, damper: f32, n: usize, sr: f32) {
        let t60_1 = t60(self.model, self.at) * decay;
        for i in 0..ROT {
            let (s, k) = layout(i);
            let partial = if s == 3 { ANSWER[k].2 as f32 } else { k as f32 };
            let slow = t60_1 / (1.0 + 0.02 * partial * partial) * if s == 3 { 2.0 } else { 1.0 };
            // nepers per sample: a T60 is 6.91 time constants
            let (kf, ks) = if self.damped { (1.0 / (damper * sr), 1.0 / (damper * sr)) } else { (6.907_755 / (PROMPT_T60 * slow * sr), 6.907_755 / (slow * sr)) };
            self.df[i] = (-kf).exp();
            self.ds[i] = (-ks).exp();
            self.df_n[i] = (-kf * n as f32).exp();
            self.ds_n[i] = (-ks * n as f32).exp();
        }
    }
}

impl Hammer {
    /// The newest other voice still sounding on `key` (its ring carries into a re-strike).
    fn ringing(&self, key: u8, except: usize) -> Option<usize> {
        (0..self.voices.len()).filter(|&u| u != except && self.voices[u].active && self.voices[u].key == key).max_by_key(|&u| self.voices[u].order)
    }
}

impl Instrument for Hammer {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.order = 0;
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        self.order = self.order.wrapping_add(1);
        let carry = self.ringing(ctx.key, voice);
        let v = &mut self.voices[voice];
        // the old ring (this slot's own, when the part reuses it for the same key)
        let (zr0, zi0, ef0, es0, vel0) = match carry {
            Some(u) => {
                let o = &self.voices[u];
                (o.zr, o.zi, o.ef, o.es, o.velocity)
            }
            None if v.active && v.key == ctx.key => (v.zr, v.zi, v.ef, v.es, v.velocity),
            None => ([0.0; ROT], [0.0; ROT], [0.0; ROT], [0.0; ROT], 0.0),
        };
        // the part scales each voice by its velocity: rescale the old ring to keep its level
        let velocity = ctx.velocity.max(0.05);
        let carry_gain = (vel0 / velocity).min(20.0);
        let v = &mut self.voices[voice];
        let body = v.body;
        let tone = v.tone;
        *v = Voice { body, tone, ..Voice::default() };
        v.order = self.order;
        v.active = true;
        v.velocity = velocity;
        v.key = ctx.key;
        v.at = ctx.note;
        v.model = (mac(ctx, m::MODEL).round() as usize).min(1);
        v.strings = strings(ctx.key);
        v.noise = (ctx.key as u32).wrapping_mul(0x9e37_79b9) ^ self.order.wrapping_mul(0x85eb_ca6b) | 1;
        v.tone_last = mac(ctx, m::TONE).log2();
        v.res_gain = if ctx.sustain { 2.0 } else { 1.0 };
        let p = ((ctx.note - 64.0) / 44.0).clamp(-1.0, 1.0) * 0.3;
        let a = (p + 1.0) * FRAC_PI_4;
        v.pan = [a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2];

        // the hammer: brightness from Hardness and velocity; una corda softens it
        let vb = mac(ctx, m::VELBRIGHT);
        let soft = if ctx.soft { 0.5 } else { 1.0 };
        let h = (mac(ctx, m::HARDNESS) * (1.0 - vb + vb * ctx.velocity) * soft).clamp(0.0, 1.0);
        v.contact = ((0.004 - 0.003 * h) * sr).max(1.0);
        v.knock = KNOCK * mac(ctx, m::BOARD) * ctx.velocity;
        // with the soft pedal down, the hammer misses one string of two or three
        let struck = if ctx.soft && v.strings > 1 { v.strings - 1 } else { v.strings };
        let level = GAIN * hammer_gain(h) * if ctx.soft { 0.8 } else { 1.0 };
        let resonance = mac(ctx, m::RESONANCE);
        for i in 0..ROT {
            let (s, n) = layout(i);
            let a = match s {
                3 => ANSWER_LEVEL * resonance * level * hammer(ANSWER[n].2 as f32, h),
                _ if s >= struck => 0.0,
                0 if n > EXTRA || struck == 1 => level * hammer(n as f32, h),
                _ => level * hammer(n as f32, h) / struck as f32,
            };
            let (fast, slow) = if s < 3 && v.strings > 1 { (PROMPT * a, (1.0 - PROMPT) * a) } else { (0.0, a) };
            // the new strike adds to whatever still rings on these strings; each partial
            // starts at its own phase (the contact ramp brings them all in from silence),
            // so a chord's partials don't all peak together
            // (a partial still ringing is struck in step with its motion, so the two add)
            let (cr, ci) = (carry_gain * zr0[i], carry_gain * zi0[i]);
            let held = (cr * cr + ci * ci).sqrt();
            let (pc, ps) = if held > FLOOR {
                (cr / held, ci / held)
            } else {
                let phase = TAU * (hash(i as u32 ^ (ctx.key as u32) << 8 ^ self.order.wrapping_mul(0x2545_f491)) as f32 / u32::MAX as f32);
                (phase.cos(), phase.sin())
            };
            v.zr[i] = cr + a * pc;
            v.zi[i] = ci + a * ps;
            v.ef[i] = carry_gain * ef0[i] + fast;
            v.es[i] = carry_gain * es0[i] + slow;
            v.mag[i] = (v.zr[i] * v.zr[i] + v.zi[i] * v.zi[i]).sqrt();
            v.alive[i] = v.mag[i] > FLOOR;
        }
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        if v.key <= LAST_DAMPER {
            v.damped = true;
        }
    }

    fn finished(&self, voice: usize) -> bool {
        let v = &self.voices[voice];
        !v.active
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        if !v.active {
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            return;
        }
        let decay = mac(ctx, m::DECAY);
        let damper = mac(ctx, m::DAMPER);
        let key = (decay, damper, v.damped, n);
        if key != v.decay_key {
            v.decays(decay, damper, n, sr);
            v.decay_key = key;
        }
        let limit = 0.45 * sr;
        let strings = &mut l[..n];
        let answers = &mut r[..n];
        strings.fill(0.0);
        answers.fill(0.0);
        let mut any = false;
        for i in 0..ROT {
            if !v.alive[i] {
                continue;
            }
            // the envelope moves on by this call; `z` follows it exactly
            let (ef, es) = (v.ef[i], v.es[i]);
            let (ef2, es2) = (ef * v.df_n[i], es * v.ds_n[i]);
            let total = ef + es;
            let ratio = if total > 0.0 { (ef2 + es2) / total } else { 0.0 };
            let d = if total > 0.0 { (ef * v.df[i] + es * v.ds[i]) / total } else { 0.0 };
            v.ef[i] = ef2;
            v.es[i] = es2;
            let target = v.mag[i] * ratio;
            v.mag[i] = target;
            if target < FLOOR {
                v.alive[i] = false;
                continue;
            }
            any = true;
            let f = v.freq(i, ctx);
            if f >= limit {
                continue;
            }
            if f != v.hz[i] {
                let w = TAU * f / sr;
                v.hz[i] = f;
                v.cos[i] = w.cos();
                v.sin[i] = w.sin();
            }
            let (cr, ci) = (d * v.cos[i], d * v.sin[i]);
            let (mut zr, mut zi) = (v.zr[i], v.zi[i]);
            let out = if i < RES0 { &mut *strings } else { &mut *answers };
            for o in out.iter_mut() {
                let t = zr * cr - zi * ci;
                zi = zr * ci + zi * cr;
                zr = t;
                *o += zi;
            }
            // pin the level to the envelope (rounding in the rotation would drift it)
            let m = (zr * zr + zi * zi).sqrt();
            let s = if m > 0.0 { target / m } else { 0.0 };
            v.zr[i] = zr * s;
            v.zi[i] = zi * s;
        }

        // the soundboard knock, the contact, the sympathetic strings, the lid, the pan
        let model = v.model;
        let k_body = damping(0.55);
        let res_to = if ctx.sustain { 2.0 } else { 1.0 };
        let res_from = v.res_gain;
        v.res_gain = res_to;
        let tone_to = mac(ctx, m::TONE).log2();
        let tone_from = v.tone_last;
        v.tone_last = tone_to;
        let k_tone = damping(0.0);
        let knock_step = (-1.0 / (KNOCK_TAU * sr)).exp();
        let step = 1.0 / n as f32;
        for i in 0..n {
            let t = (i + 1) as f32 * step;
            let contact = if (v.t as f32) < v.contact { 0.5 - 0.5 * (PI * (v.t + 1) as f32 / v.contact).min(PI).cos() } else { 1.0 };
            v.t = v.t.saturating_add(1);
            let mut x = contact * (strings[i] + (res_from + (res_to - res_from) * t) * answers[i]);
            // the knock: a short burst of noise into the body's three peaks
            if v.knock > 1.0e-6 {
                v.noise ^= v.noise << 13;
                v.noise ^= v.noise >> 17;
                v.noise ^= v.noise << 5;
                let white = (v.noise as f32 / u32::MAX as f32 * 2.0 - 1.0) * v.knock;
                v.knock *= knock_step;
                let [a, b, c] = &mut v.body;
                let w = BODY[model];
                x += a.tick(white, w[0], k_body, sr).bp + 0.7 * b.tick(white, w[1], k_body, sr).bp + 0.5 * c.tick(white, w[2], k_body, sr).bp;
            } else if v.knock > 0.0 {
                v.knock = 0.0;
            }
            let cut = (tone_from + (tone_to - tone_from) * t).exp2();
            // limit where the part's velocity has been applied (a carried ring may run hot)
            let y = soft_limit(v.velocity * v.tone.tick(x, cut, k_tone, sr).lp) / v.velocity;
            strings[i] = y * v.pan[0];
            answers[i] = y * v.pan[1];
        }
        if !any && v.knock == 0.0 {
            // every partial has died away: the voice is over (the lid's tail is inaudible)
            v.active = false;
            v.tone.reset();
            for b in &mut v.body {
                b.reset();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_move_smoothly_from_key_to_key() {
        for model in 0..2 {
            for k in 21..108 {
                let (a, b) = (k as f32, k as f32 + 1.0);
                let rb = inharmonicity(model, b) / inharmonicity(model, a);
                assert!((rb - 1.0).abs() <= 0.1, "B jumps {rb} from key {k}");
                let rt = t60(model, b) / t60(model, a);
                assert!((rt - 1.0).abs() <= 0.1, "T60 jumps {rt} from key {k}");
                let ds = stretch_cents(b) - stretch_cents(a);
                assert!(ds.abs() <= 2.5, "stretch jumps {ds} ct from key {k}");
            }
        }
    }

    #[test]
    fn strings_per_key_follow_a_real_piano() {
        assert_eq!(strings(21), 1);
        assert_eq!(strings(31), 1);
        assert_eq!(strings(32), 2);
        assert_eq!(strings(46), 2);
        assert_eq!(strings(47), 3);
        assert_eq!(strings(108), 3);
    }

    #[test]
    fn partial_1_sits_on_the_note_whatever_b() {
        for b in [0.0, 1e-4, 0.02] {
            assert!((partial_ratio(1.0, b) - 1.0).abs() < 1e-6);
        }
        assert!(partial_ratio(10.0, 1e-3) > 10.0);
    }

    #[test]
    fn the_strike_point_silences_the_8th_partial() {
        assert!(hammer(8.0, 0.5) < 1e-6);
        assert!(hammer(7.0, 0.5) > 0.01 && hammer(9.0, 0.5) > 0.01);
    }
}
