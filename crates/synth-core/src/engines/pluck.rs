//! "Strand": a plucked string (extended Karplus-Strong on [`crate::dsp::string`]).
//! Each note loads one period of a pick burst (noise or a soft pulse, shaped by the
//! pluck position and the pick's hardness) into a waveguide tuned exactly to the note,
//! which then rings for Sustain, losing its highs by Damping, its overtones pulled
//! sharp by Stiffness. Key-up mutes it (Mute). A second string a few cents up can
//! double it (Detune), and a fixed three-peak body colours the output (Body).
//!
//! The part brings the amp envelope, velocity, level, pan and pitch (D6). Strand
//! presets hold the amp envelope at sustain 1 and let the string decay on its own.

use crate::dsp::string::{Comb, Tune, Waveguide};
use crate::dsp::svf::Svf;
use crate::dsp::prewarp;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The lowest note the strings are sized for; lower notes (bent down) stop at it.
const LOWEST_NOTE: f32 = 21.0;
/// Damping at full: extra loss for higher harmonics, in dB/s per Hz^2 (200 dB/s at 1 kHz).
const MAX_LOSS: f32 = 200e-6;
/// The body: three fixed resonances of a guitar-sized box (Hz, damping, gain).
const BODY: [(f32, f32, f32); 3] = [(100.0, 0.30, 1.2), (220.0, 0.25, 0.9), (420.0, 0.20, 0.7)];
/// The pick's low-pass at Hardness 0 (Hz); each unit of Hardness opens it 7 octaves.
const PICK_HZ: f32 = 300.0;
/// Below this Detune (cents) at note start the second string stays off.
const DETUNE_ON: f32 = 0.05;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const PICK: usize = 0;
    pub const POSITION: usize = 1;
    pub const HARDNESS: usize = 2;
    pub const DAMPING: usize = 3;
    pub const SUSTAIN: usize = 4;
    pub const MUTE: usize = 5;
    pub const STIFFNESS: usize = 6;
    pub const BODY: usize = 7;
    pub const DETUNE: usize = 8;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "pluck",
    name: "Strand",
    blurb: "A plucked string: guitar, harp, koto and kalimba-like tones from a delay-line model",
    macros: &[
        MacroSpec::new("pick", "Pick", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("What plucks the string: a scratchy noise burst (0) to a soft, round pulse (1)"),
        MacroSpec::new("position", "Position", (0.05, 0.5, 0.15), "", MacroScale::Linear)
            .with_blurb("Where the string is plucked: near the bridge (low) is bright and thin, the middle (0.5) is round and hollow"),
        MacroSpec::new("hardness", "Hardness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How bright the pluck is; harder notes (velocity) are brighter still"),
        MacroSpec::new("damping", "Damping", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How much faster the high harmonics die than the fundamental: 0 rings bright, 1 is dull"),
        MacroSpec::new("sustain", "Sustain", (0.1, 20.0, 3.0), "s", MacroScale::Log).with_blurb("How long a held note rings: the time its fundamental takes to fall 60 dB"),
        MacroSpec::new("release", "Mute", (0.01, 1.0, 0.08), "s", MacroScale::Log).with_blurb("How fast a released note is muted, like a finger lifted onto the string"),
        MacroSpec::new("stiffness", "Stiffness", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Pulls the overtones sharp: from a soft string to a metallic, bell-like tine"),
        MacroSpec::new("body", "Body", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("The wooden box: resonances around 100, 220 and 420 Hz that warm the low end"),
        MacroSpec::new("detune", "Detune", (0.0, 10.0, 0.0), "ct", MacroScale::Linear)
            .with_blurb("Doubles the string with a second one this many cents sharp: a 12-string or koto course (set before the note)"),
    ],
};

/// The engine-side controls of one string pair, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    tune: [Tune; 2],
    /// The pluck position as a delay on each string's output, in samples.
    position: [f32; 2],
    body: f32,
}

#[derive(Clone, Debug)]
struct Voice {
    strings: [Waveguide; 2],
    /// The pluck-position combs on the strings' outputs.
    combs: [Comb; 2],
    /// The second string sounds (Detune was above zero when the note started).
    double: bool,
    released: bool,
    body: [Svf; 3],
    last: Ramp,
    /// The pick noise.
    seed: u32,
}

pub struct Strand {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Scratch for building a pick burst (one period at the lowest note).
    burst: Vec<f32>,
}

impl Default for Strand {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), burst: Vec::new() }
    }
}

impl Strand {
    /// Both strings' loops for this context.
    fn ramp(&self, v: &Voice, ctx: &VoiceCtx) -> Ramp {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sustain = mac(m::SUSTAIN);
        let t60 = if v.released { mac(m::MUTE).min(sustain) } else { sustain };
        let damping = mac(m::DAMPING);
        let loss = MAX_LOSS * damping * damping * damping;
        let stiff = mac(m::STIFFNESS);
        let note = ctx.note.max(LOWEST_NOTE);
        let hz = |cents: f32| note_hz(note + cents / 100.0).min(0.45 * sr);
        let tune = [Tune::new(hz(0.0), sr, t60, loss, stiff), Tune::new(hz(mac(m::DETUNE)), sr, t60, loss, stiff)];
        let position = mac(m::POSITION);
        Ramp { tune, position: tune.map(|t| position * TAU / t.w), body: mac(m::BODY) }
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

impl Instrument for Strand {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let longest = (sample_rate / note_hz(LOWEST_NOTE)).ceil() as usize + 2;
        self.voices = (0..SLOTS)
            .map(|i| Voice {
                strings: [Waveguide::new(longest), Waveguide::new(longest)],
                combs: [Comb::new(longest / 2 + 2), Comb::new(longest / 2 + 2)],
                double: false,
                released: false,
                body: [Svf::default(); 3],
                last: Ramp::default(),
                seed: 0x9E37_79B9u32.wrapping_mul(i as u32 + 1),
            })
            .collect();
        self.burst = vec![0.0; longest];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        self.voices[voice].released = false;
        let ramp = self.ramp(&self.voices[voice], ctx);
        let (len, _) = ramp.tune[0].split();
        let n = len.min(self.burst.len());
        let v = &mut self.voices[voice];
        v.double = mac(m::DETUNE) >= DETUNE_ON;
        v.last = ramp;

        // the burst: noise blended into a soft pulse a third of a period wide
        let pick = mac(m::PICK);
        let width = (n / 3).max(2) as f32;
        let burst = &mut self.burst[..n];
        for (i, b) in burst.iter_mut().enumerate() {
            let pulse = if (i as f32) < width { 0.5 - 0.5 * (TAU * i as f32 / width).cos() } else { 0.0 };
            *b = (1.0 - pick) * noise(&mut v.seed) + pick * 1.6 * pulse;
        }
        // the pick's hardness: a one-pole low-pass, run round the period twice so the
        // burst stays periodic; harder notes open it further
        let hard = (mac(m::HARDNESS) - 0.35 * (1.0 - ctx.velocity)).clamp(0.0, 1.0);
        let cut = (PICK_HZ * (7.0 * hard).exp2()).max(2.0 * note_hz(ctx.note.max(LOWEST_NOTE)));
        if cut < 0.45 * sr {
            let c = (-TAU * cut / sr).exp();
            let mut z = 0.0;
            for _ in 0..2 {
                for b in burst.iter_mut() {
                    z = (1.0 - c) * *b + c * z;
                    *b = z;
                }
            }
        }
        // no DC in the loop
        let mean = burst.iter().sum::<f32>() / n.max(1) as f32;
        for b in burst.iter_mut() {
            *b -= mean;
        }
        // the pluck position combs the output (see render); one voice peaks near 1 after
        // it, so scale the burst by its combed peak, worked out round one period
        let d = mac(m::POSITION) * n as f32;
        let (di, df) = (d.floor() as usize, d - d.floor());
        let mut top = 0.0f32;
        for i in 0..n {
            let a = burst[(i + 2 * n - di) % n];
            let b = burst[(i + 2 * n - di - 1) % n];
            top = top.max((burst[i] - (a + (b - a) * df)).abs());
        }
        let scale = if top > 1e-9 { 1.0 / top } else { 0.0 };
        for b in burst.iter_mut() {
            *b *= scale;
        }
        // start the period where the burst is nearest zero, so the note has no step
        let quiet = (0..n).min_by(|&a, &b| burst[a].abs().total_cmp(&burst[b].abs())).unwrap_or(0);
        burst.rotate_left(quiet);
        let (len2, _) = ramp.tune[1].split();
        v.strings[0].pluck(burst, len);
        v.strings[1].pluck(burst, len2);
        for c in &mut v.combs {
            c.clear();
        }
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let to = self.ramp(&self.voices[voice], ctx);
        let v = &mut self.voices[voice];
        let from = v.last;
        v.last = to;
        let body_g: [f32; 3] = std::array::from_fn(|k| prewarp(BODY[k].0, sr));
        let strings = if v.double { 2 } else { 1 };
        // a steady pitch keeps the delay lengths; a moving one recomputes them per sample
        let steady: [bool; 2] = std::array::from_fn(|k| from.tune[k].delay == to.tune[k].delay && from.tune[k].w == to.tune[k].w);
        let split = [to.tune[0].split(), to.tune[1].split()];
        let step = 1.0 / l.len().max(1) as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let mut out = [0.0f32; 2];
            for k in 0..strings {
                let tune = from.tune[k].lerp(&to.tune[k], t);
                let (len, frac) = if steady[k] { split[k] } else { tune.split() };
                let pos = from.position[k] + (to.position[k] - from.position[k]) * t;
                out[k] = v.combs[k].tick(v.strings[k].tick(len, frac, &tune), pos);
            }
            let body = from.body + (to.body - from.body) * t;
            let (sl, sr_) = if v.double { (0.55 * out[0] + 0.45 * out[1], 0.45 * out[0] + 0.55 * out[1]) } else { (out[0], out[0]) };
            let mono = 0.5 * (sl + sr_);
            let mut res = 0.0;
            for (k, f) in v.body.iter_mut().enumerate() {
                res += BODY[k].2 * f.tick_g(mono, body_g[k], BODY[k].1).bp;
            }
            let dry = 1.0 - 0.4 * body;
            *a = dry * sl + body * res;
            *b = dry * sr_ + body * res;
        }
        for s in &mut v.strings {
            s.settle();
        }
    }
}
