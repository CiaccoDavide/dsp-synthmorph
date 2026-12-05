//! "Quill": a harpsichord (plucked waveguide strings on [`crate::dsp::string`]).
//! Each key plucks up to three strings, chosen by Registers: two 8' choirs a few cents
//! apart (Spread) and a 4' an octave up. A plectrum pulls each string aside and lets
//! go: the bridge feels the slope of that triangle, a two-level wave whose corners
//! Quill rounds and whose pluck point (Lute) puts a notch at every 1/point-th
//! harmonic. The registers' jacks pluck one after another (Stagger), Buff mutes the
//! strings with felt, three fixed peaks colour the case (Soundboard), and at key-up
//! the jack falls back: the cloth dampers stop the strings (Damper) with a low "tock"
//! and a brush of the quill (Jack thump).
//!
//! The part brings the amp envelope, level, pan and pitch (D6); Quill presets use the
//! Flat velocity curve (D38) and hold the amp envelope at sustain 1.

use crate::dsp::string::{Tune, Waveguide};
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The lowest note the 8' strings are sized for; lower notes (bent down) stop at it.
const LOWEST_NOTE: f32 = 24.0;
/// Strings per key: 8' I, 8' II, 4'.
const STRINGS: usize = 3;
/// Which strings each Registers setting plucks.
const REGISTERS: [[bool; STRINGS]; 5] = [[true, false, false], [true, true, false], [false, false, true], [true, false, true], [true, true, true]];
/// Brightness decay at full: extra loss for higher harmonics, in dB/s per Hz^2.
const MAX_LOSS: f32 = 100e-6;
/// Buff at full: the T60 divided by this, and this much extra loss.
const BUFF_DIV: f32 = 8.0;
const BUFF_LOSS: f32 = 300e-6;
/// How long the dampers take to settle on the strings (s).
const DAMP_TIME: f32 = 0.003;
/// The pluck point at Lute 0 and 1, as a fraction of the string.
const POINT_OPEN: f32 = 1.0 / 8.0;
const POINT_LUTE: f32 = 1.0 / 40.0;
/// The 8' II jack plucks this much nearer the end than 8' I.
const FRONT: f32 = 0.85;
/// The plectrum's corner: a low-pass at this (Hz) for Quill 0, opening 5.5 octaves.
const QUILL_HZ: f32 = 400.0;
/// Samples of the corner's low-pass fed in after the pluck (its tail).
const PICK_TAIL: usize = 256;
/// One string's level (they add: full registration is fuller and louder).
const STRING_LEVEL: f32 = 0.65;
/// The pluck noise: this long (s), this loud, high-passed at NOISE_HZ.
const NOISE_TIME: f32 = 0.003;
const NOISE: f32 = 0.5;
const NOISE_HZ: f32 = 2000.0;
/// The jack's tock: a noise burst this long (s), this loud, low-passed at THUMP_HZ...
const THUMP_TIME: f32 = 0.02;
const THUMP: f32 = 1.6;
const THUMP_HZ: f32 = 600.0;
/// ...and the quill brushing past on the way down, re-plucking at this level.
const BRUSH: f32 = 0.05;
/// The soundboard: three fixed peaks (Hz, damping, gain).
const BOARD: [(f32, f32, f32); 3] = [(200.0, 0.5, 1.0), (520.0, 0.5, 0.8), (1500.0, 0.6, 0.6)];

/// The Registers choices.
pub const REGISTER_NAMES: &[&str] = &["8'", "8' + 8'", "4'", "8' + 4'", "8' + 8' + 4'"];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const REGISTERS: usize = 0;
    pub const FOUR: usize = 1;
    pub const SPREAD: usize = 2;
    pub const QUILL: usize = 3;
    pub const PNOISE: usize = 4;
    pub const LUTE: usize = 5;
    pub const BUFF: usize = 6;
    pub const SUSTAIN: usize = 7;
    pub const DAMPING: usize = 8;
    pub const DAMPER: usize = 9;
    pub const THUMP: usize = 10;
    pub const STAGGER: usize = 11;
    pub const BOARD: usize = 12;
    pub const TOUCH: usize = 13;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "harpsi",
    name: "Quill",
    blurb: "A harpsichord: plucked strings with 8' and 4' registers, lute and buff stops, and the jack's thump on key-up",
    macros: &[
        MacroSpec::new("registers", "Registers", (0.0, 4.0, 1.0), "", MacroScale::Choice(REGISTER_NAMES)).with_blurb("Which strings each key plucks: one or two 8' choirs, the 4' an octave up, or all three"),
        MacroSpec::new("four", "4' level", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How loud the octave string is against the 8' strings"),
        MacroSpec::new("spread", "Spread", (0.0, 10.0, 2.5), "ct", MacroScale::Linear).with_blurb("Detune between the choirs: from dead in tune to a wide shimmer"),
        MacroSpec::new("quill", "Quill", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("The plectrum: soft leather (dark) to hard quill (bright)"),
        MacroSpec::new("pnoise", "Pluck noise", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("The scratch of the quill passing the string"),
        MacroSpec::new("lute", "Lute", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Moves the pluck toward the end of the string: thin and nasal"),
        MacroSpec::new("buff", "Buff", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Felt on the strings: duller and shorter, like pizzicato"),
        MacroSpec::new("sustain", "Sustain", (0.5, 30.0, 8.0), "s", MacroScale::Log).with_blurb("How long a held note rings at middle C (half as long two octaves up)"),
        MacroSpec::new("damping", "Bright decay", (0.0, 1.0, 0.35), "%", MacroScale::Linear).with_blurb("How fast the high harmonics fade against the fundamental"),
        MacroSpec::new("damper", "Damper", (0.02, 0.5, 0.08), "s", MacroScale::Log).with_blurb("How fast key-up silences the strings"),
        MacroSpec::new("thump", "Jack thump", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("The \"tock\" of the jack falling back on key-up"),
        MacroSpec::new("stagger", "Stagger", (0.0, 12.0, 3.0), "ms", MacroScale::Linear).with_blurb("The gap between the registers' plucks"),
        MacroSpec::new("board", "Soundboard", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The wooden case and soundboard resonance"),
        MacroSpec::new("touch", "Touch", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("How much velocity brightens the pluck (a real harpsichord: none)"),
    ],
};

/// The engine-side controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    tune: [Tune; STRINGS],
    level: [f32; STRINGS],
    board: f32,
}

#[derive(Clone, Debug)]
struct Voice {
    strings: [Waveguide; STRINGS],
    /// Each string's pluck: one period of the bridge force, and its length.
    shapes: [Vec<f32>; STRINGS],
    lens: [usize; STRINGS],
    /// How far each pluck has been fed into its string (done at `lens`).
    feed: [usize; STRINGS],
    /// The plectrum's corner: each pluck's low-pass, and its coefficient.
    pick_lp: [f32; STRINGS],
    pick_c: f32,
    /// The strings this note plucks.
    active: [bool; STRINGS],
    /// Samples until each string is plucked (u32::MAX: done, or not active).
    wait: [u32; STRINGS],
    /// Samples into the current pluck noise, and the pluck noise level.
    noise_at: u32,
    noise_level: f32,
    noise_hp: f32,
    released: bool,
    /// How far the dampers have settled, 0..1.
    damp: f32,
    /// Samples since key-up (the tock and the brush run while it is short).
    since: u32,
    thump_lp: [f32; 2],
    board: [Svf; 3],
    last: Ramp,
    seed: u32,
}

pub struct Quill {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Quill {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

/// xorshift32, uniform in -1..1.
fn noise(seed: &mut u32) -> f32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// The bridge force of a string plucked at `point` (a fraction of its length), over
/// one period of `period` samples written into `out`: the slope of the plucked
/// triangle, `+a` from the pluck point to the end and back, `-b` across the rest,
/// area-sampled at the edges so the notches land at any length. Zero mean.
fn pluck_shape(out: &mut [f32], period: f32, point: f32) {
    let edge = point * 0.5 * period;
    let (e1, e2) = (edge, period - edge);
    let a = 1.0;
    let b = 2.0 * edge / (period - 2.0 * edge);
    // the integral of the shape from 0 to x
    let integral = |x: f32| {
        let x = x.clamp(0.0, period);
        let up = x.min(e1) + (x - e2).max(0.0);
        up * a - (x - up) * b
    };
    for (i, o) in out.iter_mut().enumerate() {
        *o = integral(i as f32 + 1.0) - integral(i as f32);
    }
}

impl Quill {
    /// The strings' loops and levels for this context.
    fn ramp(&self, v: &Voice, ctx: &VoiceCtx) -> Ramp {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let buff = mac(m::BUFF);
        let held = (mac(m::SUSTAIN) * (-(ctx.note - 60.0) / 24.0).exp2() / (1.0 + (BUFF_DIV - 1.0) * buff)).clamp(0.02, 120.0);
        let damper = mac(m::DAMPER).min(held);
        let t60 = (held.ln() + (damper.ln() - held.ln()) * v.damp).exp();
        let d = mac(m::DAMPING);
        let loss = MAX_LOSS * d * d + BUFF_LOSS * buff;
        let spread = mac(m::SPREAD);
        let note = ctx.note.max(LOWEST_NOTE);
        let hz = |semis: f32| note_hz(note + semis).min(0.45 * sr);
        let tune = [
            Tune::new(hz(0.0), sr, t60, loss, 0.0),
            Tune::new(hz(spread / 100.0), sr, t60, loss, 0.0),
            Tune::new(hz(12.0 - spread / 200.0), sr, t60, loss, 0.0),
        ];
        // 4' level sets the octave string against the 8's; alone it plays at full level
        let four = if v.active[0] || v.active[1] { mac(m::FOUR) } else { 1.0 };
        Ramp { tune, level: [STRING_LEVEL, STRING_LEVEL, STRING_LEVEL * four], board: mac(m::BOARD) }
    }
}

impl Instrument for Quill {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let longest = (sample_rate / note_hz(LOWEST_NOTE)).ceil() as usize + 2;
        self.voices = (0..SLOTS)
            .map(|i| Voice {
                strings: std::array::from_fn(|_| Waveguide::new(longest)),
                shapes: std::array::from_fn(|_| vec![0.0; longest]),
                lens: [0; STRINGS],
                feed: [usize::MAX; STRINGS],
                pick_lp: [0.0; STRINGS],
                pick_c: 0.0,
                active: [false; STRINGS],
                wait: [u32::MAX; STRINGS],
                noise_at: u32::MAX,
                noise_level: 0.0,
                noise_hp: 0.0,
                released: false,
                damp: 0.0,
                since: u32::MAX,
                thump_lp: [0.0; 2],
                board: [Svf::default(); 3],
                last: Ramp::default(),
                seed: 0x6C07_8965u32.wrapping_mul(i as u32 + 1),
            })
            .collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        {
            let v = &mut self.voices[voice];
            v.released = false;
            v.damp = 0.0;
            v.since = u32::MAX;
            v.thump_lp = [0.0; 2];
            v.noise_at = u32::MAX;
            v.noise_hp = 0.0;
        }
        let ramp = self.ramp(&self.voices[voice], ctx);
        let registers = REGISTERS[(mac(m::REGISTERS).round().max(0.0) as usize).min(REGISTERS.len() - 1)];
        let lute = mac(m::LUTE);
        let point = 1.0 / (1.0 / POINT_OPEN + (1.0 / POINT_LUTE - 1.0 / POINT_OPEN) * lute);
        let points = [point, FRONT * point, point];
        let quill = (mac(m::QUILL) - mac(m::TOUCH) * (1.0 - ctx.velocity)).clamp(0.0, 1.0);
        let cut = QUILL_HZ * (5.5 * quill).exp2();
        let stagger = (mac(m::STAGGER) * 0.001 * sr).round() as u32;
        let v = &mut self.voices[voice];
        v.noise_level = NOISE * mac(m::PNOISE);
        v.pick_c = if cut < 0.45 * sr { (-TAU * cut / sr).exp() } else { 0.0 };
        v.last = ramp;
        let mut order = 0u32;
        for k in 0..STRINGS {
            v.active[k] = registers[k];
            v.wait[k] = u32::MAX;
            if !registers[k] {
                continue;
            }
            let period = TAU / ramp.tune[k].w;
            let len = (period.ceil() as usize).clamp(1, v.shapes[k].len());
            v.lens[k] = len;
            let shape = &mut v.shapes[k][..len];
            pluck_shape(shape, period, points[k]);
            let rms = (shape.iter().map(|s| s * s).sum::<f32>() / len.max(1) as f32).sqrt();
            let scale = if rms > 1e-9 { 0.5 / rms } else { 0.0 };
            for s in shape.iter_mut() {
                *s *= scale;
            }
            // silence the string now; it sounds when its jack reaches it
            v.strings[k].pluck(&[], 0);
            v.feed[k] = usize::MAX;
            v.pick_lp[k] = 0.0;
            v.wait[k] = order * stagger;
            order += 1;
        }
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        v.released = true;
        v.since = 0;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        if self.voices[voice].released {
            let v = &mut self.voices[voice];
            v.damp = (v.damp + l.len() as f32 / (DAMP_TIME * sr)).min(1.0);
        }
        let to = self.ramp(&self.voices[voice], ctx);
        let thump = mac(m::THUMP);
        let v = &mut self.voices[voice];
        let from = v.last;
        v.last = to;
        let board_g: [f32; 3] = std::array::from_fn(|k| prewarp(BOARD[k].0, sr));
        let noise_n = (NOISE_TIME * sr) as u32;
        let noise_c = (-TAU * NOISE_HZ / sr).exp();
        let thump_n = (THUMP_TIME * sr) as u32;
        let thump_c = (-TAU * THUMP_HZ / sr).exp();
        let steady: [bool; STRINGS] = std::array::from_fn(|k| from.tune[k].delay == to.tune[k].delay && from.tune[k].w == to.tune[k].w);
        let split: [(usize, f32); STRINGS] = std::array::from_fn(|k| to.tune[k].split());
        let step = 1.0 / l.len().max(1) as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let mut sum = 0.0;
            for k in 0..STRINGS {
                if !v.active[k] {
                    continue;
                }
                if v.wait[k] == 0 {
                    // this register's jack reaches the string
                    v.feed[k] = 0;
                    v.wait[k] = u32::MAX;
                    v.noise_at = 0;
                } else if v.wait[k] != u32::MAX {
                    v.wait[k] -= 1;
                }
                let tune = from.tune[k].lerp(&to.tune[k], t);
                let (len, frac) = if steady[k] { split[k] } else { tune.split() };
                // the pluck: one period of the bridge force through the plectrum's corner,
                // fed in sample by sample (and the low-pass's tail after it), so the
                // loop holds exactly that shape at any fractional period
                if v.feed[k] < v.lens[k] + PICK_TAIL {
                    let x = if v.feed[k] < v.lens[k] { v.shapes[k][v.feed[k]] } else { 0.0 };
                    v.pick_lp[k] = (1.0 - v.pick_c) * x + v.pick_c * v.pick_lp[k];
                    v.strings[k].excite(v.pick_lp[k], len);
                    v.feed[k] += 1;
                }
                if v.since < v.lens[k] as u32 {
                    // the quill brushing past on its way down: a faint second pluck
                    let x = v.shapes[k][v.since as usize];
                    v.strings[k].excite(BRUSH * thump * x, len);
                }
                let level = from.level[k] + (to.level[k] - from.level[k]) * t;
                sum += level * v.strings[k].tick(len, frac, &tune);
            }
            let mut extra = 0.0;
            if v.noise_at < noise_n {
                // the scratch of the quill passing the string
                let z = noise(&mut v.seed);
                let hp = z - v.noise_hp;
                v.noise_hp = (1.0 - noise_c) * z + noise_c * v.noise_hp;
                let e = 1.0 - v.noise_at as f32 / noise_n as f32;
                extra += v.noise_level * e * hp;
                v.noise_at += 1;
            }
            if v.since < thump_n {
                let e = 1.0 - v.since as f32 / thump_n as f32;
                let z = THUMP * thump * e * e * noise(&mut v.seed);
                v.thump_lp[0] = (1.0 - thump_c) * z + thump_c * v.thump_lp[0];
                v.thump_lp[1] = (1.0 - thump_c) * v.thump_lp[0] + thump_c * v.thump_lp[1];
                extra += v.thump_lp[1];
            }
            if v.since != u32::MAX {
                v.since = v.since.saturating_add(1).min(u32::MAX - 1);
            }
            let dry = sum + extra;
            let mut res = 0.0;
            for (k, f) in v.board.iter_mut().enumerate() {
                res += BOARD[k].2 * f.tick_g(dry, board_g[k], BOARD[k].1).bp;
            }
            let board = from.board + (to.board - from.board) * t;
            let out = soft_limit((1.0 - 0.4 * board) * dry + board * res);
            *a = out;
            *b = out;
        }
        for s in &mut v.strings {
            s.settle();
        }
        v.noise_hp = flush(v.noise_hp);
        v.thump_lp = v.thump_lp.map(flush);
    }
}
