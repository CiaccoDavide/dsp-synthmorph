//! "Opal": four-operator FM (phase modulation). Four sine operators in one of eight
//! algorithms, op 4 with self-feedback. The modulators share one envelope (Mod decay
//! and Mod sustain, the decay also setting the release); the carriers other than op 1
//! can fade on their own (Carrier decay). Op 4 can leave the keyboard and sit at a
//! fixed frequency for metallic noise.
//!
//! The part brings the amp envelope, velocity, level, pan and pitch (D6). Velocity and
//! key scaling of the brightness are Mod matrix routes onto the levels (D26).

use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::envelope::{Adsr, Envelope};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

const ALGOS: &[&str] = &["1", "2", "3", "4", "5", "6", "7", "8"];
const RATIO_NAMES: &[&str] = &["0.5×", "1×", "1.41×", "2×", "2.82×", "3×", "3.5×", "4×", "5×", "6×", "7×", "8×", "9×", "10×", "11×", "12×", "14×", "16×"];
const RATIOS: [f32; 18] = [0.5, 1.0, 1.41, 2.0, 2.82, 3.0, 3.5, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0];
const ONOFF: &[&str] = &["Off", "On"];
/// With op 4 fixed, its ratio reads as a multiple of this many Hz.
const FIXED_HZ: f32 = 400.0;
/// A modulator at full level: an index of 4 pi radians, in cycles.
const MAX_INDEX: f32 = 2.0;
/// Op 4's self-modulation at full feedback, in cycles.
const MAX_FEEDBACK: f32 = 0.6;
/// The DC blocker on the output, in Hz.
const DC_HZ: f32 = 10.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const ALGO: usize = 0;
    pub const RATIO1: usize = 1;
    pub const LEVEL2: usize = 5;
    pub const FEEDBACK: usize = 8;
    pub const FINE2: usize = 9;
    pub const MDECAY: usize = 12;
    pub const MSUSTAIN: usize = 13;
    pub const CDECAY: usize = 14;
    pub const FIXED: usize = 15;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "fm",
    name: "Opal",
    blurb: "Four-operator FM: bells, electric pianos, glassy pads and punchy basses",
    macros: &[
        MacroSpec::new("algo", "Algorithm", (0.0, 7.0, 0.0), "", MacroScale::Choice(ALGOS))
            .with_blurb("Which operators modulate which: 1 is one stack 4>3>2>1, 5 two pairs, 8 four sines side by side"),
        MacroSpec::new("ratio1", "Ratio 1", (0.0, 17.0, 1.0), "", MacroScale::Choice(RATIO_NAMES)).with_blurb("Operator 1's frequency as a multiple of the note"),
        MacroSpec::new("ratio2", "Ratio 2", (0.0, 17.0, 1.0), "", MacroScale::Choice(RATIO_NAMES)).with_blurb("Operator 2's frequency as a multiple of the note"),
        MacroSpec::new("ratio3", "Ratio 3", (0.0, 17.0, 3.0), "", MacroScale::Choice(RATIO_NAMES)).with_blurb("Operator 3's frequency as a multiple of the note"),
        MacroSpec::new("ratio4", "Ratio 4", (0.0, 17.0, 1.0), "", MacroScale::Choice(RATIO_NAMES))
            .with_blurb("Operator 4's frequency as a multiple of the note (with Op 4 fixed: a multiple of 400 Hz)"),
        MacroSpec::new("level2", "Level 2", (0.0, 1.0, 0.5), "%", MacroScale::Linear)
            .with_blurb("Operator 2's output: brightness when it modulates, loudness when it's heard"),
        MacroSpec::new("level3", "Level 3", (0.0, 1.0, 0.5), "%", MacroScale::Linear)
            .with_blurb("Operator 3's output: brightness when it modulates, loudness when it's heard"),
        MacroSpec::new("level4", "Level 4", (0.0, 1.0, 0.3), "%", MacroScale::Linear)
            .with_blurb("Operator 4's output: brightness when it modulates, loudness when it's heard"),
        MacroSpec::new("feedback", "Feedback", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Operator 4 modulates itself: from a sine to a saw-like buzz to noise"),
        MacroSpec::new("fine2", "Fine 2", (-50.0, 50.0, 0.0), "ct", MacroScale::Linear).with_blurb("Operator 2's fine tuning, in cents: small values beat and shimmer"),
        MacroSpec::new("fine3", "Fine 3", (-50.0, 50.0, 0.0), "ct", MacroScale::Linear).with_blurb("Operator 3's fine tuning, in cents"),
        MacroSpec::new("fine4", "Fine 4", (-50.0, 50.0, 0.0), "ct", MacroScale::Linear).with_blurb("Operator 4's fine tuning, in cents"),
        MacroSpec::new("mdecay", "M.Decay", (0.01, 10.0, 0.6), "s", MacroScale::Log)
            .with_blurb("How fast the modulators fade after the attack (and after key-up): the bright attack dulls to the tail"),
        MacroSpec::new("msustain", "M.Sustain", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("The modulators' level while the key is held: how bright the tail stays"),
        MacroSpec::new("cdecay", "C.Decay", (0.05, 30.0, 30.0), "s", MacroScale::Log)
            .with_blurb("How fast the carriers other than operator 1 die away (at the top they hold): bell partials that fade before the body"),
        MacroSpec::new("fixed", "Op 4 fixed", (0.0, 1.0, 0.0), "", MacroScale::Choice(ONOFF))
            .with_blurb("Operator 4 leaves the keyboard and plays Ratio 4 x 400 Hz on every key: metallic, drum-like FM"),
    ],
};

/// One algorithm: `mods[k]` is the set of operators (bit i = op i+1) that modulate
/// operator k+1; `carriers` the ones heard. Every edge runs from a higher operator to
/// a lower one, so rendering op 4, 3, 2, 1 in that order sees every input.
struct Algo {
    mods: [u8; 4],
    carriers: u8,
}

const ALGORITHMS: [Algo; 8] = [
    // 1: 4 > 3 > 2 > 1
    Algo { mods: [0b0010, 0b0100, 0b1000, 0], carriers: 0b0001 },
    // 2: (3 + 4) > 2 > 1
    Algo { mods: [0b0010, 0b1100, 0, 0], carriers: 0b0001 },
    // 3: (2 + (4 > 3)) > 1
    Algo { mods: [0b0110, 0, 0b1000, 0], carriers: 0b0001 },
    // 4: ((4 > 2) + 3) > 1
    Algo { mods: [0b0110, 0b1000, 0, 0], carriers: 0b0001 },
    // 5: (4 > 3) + (2 > 1)
    Algo { mods: [0b0010, 0, 0b1000, 0], carriers: 0b0101 },
    // 6: 4 > (1 + 2 + 3)
    Algo { mods: [0b1000, 0b1000, 0b1000, 0], carriers: 0b0111 },
    // 7: (4 > 3) + 2 + 1
    Algo { mods: [0, 0, 0b1000, 0], carriers: 0b0111 },
    // 8: 1 + 2 + 3 + 4
    Algo { mods: [0, 0, 0, 0], carriers: 0b1111 },
];

/// The continuous controls, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// Operator levels; op 1 is always 1.
    level: [f32; 4],
    feedback: f32,
}

impl Ramp {
    fn from(ctx: &VoiceCtx) -> Self {
        let v = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        Self { level: [1.0, v(m::LEVEL2), v(m::LEVEL2 + 1), v(m::LEVEL2 + 2)], feedback: v(m::FEEDBACK) }
    }
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    /// Operator phases in cycles (0..1).
    ph: [f32; 4],
    /// Op 4's last two outputs, for the averaged feedback.
    fb: [f32; 2],
    /// The output's two-pole DC blocker: each pole's last input and output.
    dc: [f32; 4],
    menv: Envelope,
    /// The carrier-decay gain (1 at note start).
    cgain: f32,
    last: Ramp,
}

pub struct Fm {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Fm {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

impl Instrument for Fm {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let blank = Voice { ph: [0.0; 4], fb: [0.0; 2], dc: [0.0; 4], menv: Envelope::new(sample_rate), cgain: 1.0, last: Ramp::default() };
        self.voices = vec![blank; SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let v = &mut self.voices[voice];
        v.ph = [0.0; 4];
        v.fb = [0.0; 2];
        v.dc = [0.0; 4];
        v.menv = Envelope::new(self.sample_rate);
        v.menv.gate_on();
        v.cgain = 1.0;
        v.last = Ramp::from(ctx);
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].menv.gate_off();
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let algo = &ALGORITHMS[(mac(m::ALGO) as usize).min(7)];
        let ratio = |k: usize| RATIOS[(mac(m::RATIO1 + k) as usize).min(RATIOS.len() - 1)];
        let fixed = mac(m::FIXED) >= 0.5;
        let mut dt = [0.0f32; 4];
        for (k, d) in dt.iter_mut().enumerate() {
            let fine = if k == 0 { 0.0 } else { mac(m::FINE2 + k - 1) };
            let hz = if k == 3 && fixed { ratio(3) * FIXED_HZ * (fine / 1200.0).exp2() } else { note_hz(ctx.note + fine / 100.0) * ratio(k) };
            // an operator above Nyquist is silent rather than folded
            *d = if hz < 0.5 * sr { hz / sr } else { 0.0 };
        }
        let audible: [f32; 4] = std::array::from_fn(|k| if dt[k] > 0.0 { 1.0 } else { 0.0 });
        let decay = mac(m::MDECAY);
        let adsr = Adsr { attack: 0.0, decay, sustain: mac(m::MSUSTAIN), release: decay };
        let cdecay = mac(m::CDECAY);
        // the top of the range holds; below it, -60 dB in `cdecay` seconds
        let ccoef = if cdecay >= INFO.macros[m::CDECAY].max * 0.999 { 1.0 } else { (-6.907_755 / (cdecay * sr)).exp() };
        let (from, to) = (v.last, Ramp::from(ctx));
        v.last = to;
        // the carriers' sum never exceeds 1: louder carriers share the headroom
        let carrier_sum: f32 = (0..4).filter(|k| algo.carriers & (1 << k) != 0).map(|k| from.level[k].max(to.level[k])).sum();
        let norm = 1.0 / carrier_sum.max(1.0);
        let step = 1.0 / l.len().max(1) as f32;
        let dc_coef = (-TAU * DC_HZ / sr).exp();
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let lv: [f32; 4] = std::array::from_fn(|k| (from.level[k] + (to.level[k] - from.level[k]) * t) * audible[k]);
            let fbk = from.feedback + (to.feedback - from.feedback) * t;
            let menv = v.menv.next(&adsr);
            let mut out = [0.0f32; 4];
            let mut sum = 0.0;
            for k in (0..4).rev() {
                let mut pm = 0.0;
                for (j, &o) in out.iter().enumerate().skip(k + 1) {
                    if algo.mods[k] & (1 << j) != 0 {
                        pm += o * lv[j] * MAX_INDEX * menv;
                    }
                }
                if k == 3 {
                    pm += fbk * MAX_FEEDBACK * 0.5 * (v.fb[0] + v.fb[1]);
                }
                out[k] = (TAU * (v.ph[k] + pm)).sin();
                if algo.carriers & (1 << k) != 0 {
                    let g = if k == 0 { 1.0 } else { v.cgain };
                    sum += out[k] * lv[k] * g;
                }
            }
            v.fb = [out[3], v.fb[0]];
            v.cgain *= ccoef;
            // one-pole high-pass, y = a (y + x - x_prev): a 1:1 pair puts a sideband at
            // 0 Hz, and feedback pushes op 4 off centre
            let x = sum * norm;
            v.dc[1] = dc_coef * (v.dc[1] + x - v.dc[0]);
            v.dc[0] = x;
            // a second pole: a detuned 1:1 pair wobbles below hearing, not at 0 Hz
            v.dc[3] = dc_coef * (v.dc[3] + v.dc[1] - v.dc[2]);
            v.dc[2] = v.dc[1];
            let s = v.dc[3];
            *a = s;
            *b = s;
            for (p, &d) in v.ph.iter_mut().zip(&dt) {
                *p += d;
                *p -= p.floor();
            }
        }
        if v.cgain < 1e-20 {
            v.cgain = 0.0;
        }
        v.dc[1] = crate::dsp::flush(v.dc[1]);
        v.dc[3] = crate::dsp::flush(v.dc[3]);
    }
}
