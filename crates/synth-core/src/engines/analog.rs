//! "Analog": the reference virtual-analog engine. Two band-limited oscillators (saw,
//! pulse with width, triangle), a square sub an octave below and white noise, into a
//! per-voice filter (12 dB state-variable LP / BP / HP, or a 24 dB ladder LP) with
//! its own ADSR and key tracking.
//!
//! The part around it brings the amp envelope, velocity, level, pan, pitch and the
//! mod matrix (D6, D26). Every continuous macro ramps across each render call, so
//! modulation never steps.

use crate::dsp::{blep, ladder::Ladder, soft_limit, svf, svf::Svf};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::envelope::{Adsr, Envelope};
use crate::note_hz;
use crate::voice::SLOTS;

const WAVES: &[&str] = &["Saw", "Square", "Triangle"];
const FILTERS: &[&str] = &["LP 12", "BP", "HP", "LP 24"];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const WAVE1: usize = 0;
    pub const WAVE2: usize = 1;
    pub const PW: usize = 2;
    pub const DETUNE: usize = 3;
    pub const MIX: usize = 4;
    pub const SUB: usize = 5;
    pub const NOISE: usize = 6;
    pub const FILTER: usize = 7;
    pub const CUTOFF: usize = 8;
    pub const RESO: usize = 9;
    pub const ENV: usize = 10;
    pub const KEYTRACK: usize = 11;
    pub const FATTACK: usize = 12;
    pub const FDECAY: usize = 13;
    pub const FSUSTAIN: usize = 14;
    pub const FRELEASE: usize = 15;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "analog",
    name: "Analog",
    blurb: "Two oscillators, sub and noise into a resonant filter with its own envelope",
    macros: &[
        MacroSpec::new("wave1", "Wave 1", (0.0, 2.0, 0.0), "", MacroScale::Choice(WAVES)).with_blurb("Oscillator 1's waveform: saw, square (shaped by PW) or triangle"),
        MacroSpec::new("wave2", "Wave 2", (0.0, 2.0, 0.0), "", MacroScale::Choice(WAVES)).with_blurb("Oscillator 2's waveform: saw, square (shaped by PW) or triangle"),
        MacroSpec::new("pw", "PW", (0.05, 0.95, 0.5), "%", MacroScale::Linear).with_blurb("Pulse width of the square waves: 50% is hollow, narrow is thin and nasal"),
        MacroSpec::new("detune", "Detune", (-24.0, 24.0, 0.07), "st", MacroScale::Linear)
            .with_blurb("Oscillator 2's pitch against oscillator 1, in semitones. Small values beat and thicken; Shift-drag for cents"),
        MacroSpec::new("mix", "Mix", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The balance of the oscillators: 0% is only oscillator 1, 100% only oscillator 2"),
        MacroSpec::new("sub", "Sub", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("A square wave an octave below oscillator 1"),
        MacroSpec::new("noise", "Noise", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("White noise into the filter: breath, air and percussion"),
        MacroSpec::new("filter", "Filter", (0.0, 3.0, 3.0), "", MacroScale::Choice(FILTERS))
            .with_blurb("LP 12, BP and HP are a 12 dB state-variable filter; LP 24 is a steeper ladder"),
        MacroSpec::new("cutoff", "Cutoff", (20.0, 20_000.0, 3_000.0), "Hz", MacroScale::Log).with_blurb("Where the filter starts to cut, at C4 (key tracking moves it with the note)"),
        MacroSpec::new("reso", "Reso", (0.0, 1.0, 0.15), "%", MacroScale::Linear).with_blurb("Resonance: a peak at the cutoff, up to a whistle"),
        MacroSpec::new("env", "Env amt", (-8.0, 8.0, 2.0), "oct", MacroScale::Linear).with_blurb("How far the filter envelope moves the cutoff, in octaves (negative closes it)"),
        MacroSpec::new("keytrack", "Keytrack", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much the cutoff follows the note: 100% keeps the tone the same on every key"),
        MacroSpec::new("fattack", "F.Attack", (0.001, 10.0, 0.005), "s", MacroScale::Log).with_blurb("Filter envelope attack"),
        MacroSpec::new("fdecay", "F.Decay", (0.01, 20.0, 0.4), "s", MacroScale::Log).with_blurb("Filter envelope decay, to the sustain level"),
        MacroSpec::new("fsustain", "F.Sustain", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Filter envelope level while the key is held"),
        MacroSpec::new("frelease", "F.Release", (0.005, 20.0, 0.3), "s", MacroScale::Log).with_blurb("Filter envelope release, after the key is let go"),
    ],
};

/// The continuous controls, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    pw: f32,
    mix: f32,
    sub: f32,
    noise: f32,
    /// log2 Hz
    cutoff: f32,
    reso: f32,
    env: f32,
    keytrack: f32,
}

impl Ramp {
    fn from(ctx: &VoiceCtx) -> Self {
        let v = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        Self {
            pw: v(m::PW),
            mix: v(m::MIX),
            sub: v(m::SUB),
            noise: v(m::NOISE),
            cutoff: v(m::CUTOFF).log2(),
            reso: v(m::RESO),
            env: v(m::ENV),
            keytrack: v(m::KEYTRACK),
        }
    }

    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        let l = |x: f32, y: f32| x + (y - x) * t;
        Self {
            pw: l(a.pw, b.pw),
            mix: l(a.mix, b.mix),
            sub: l(a.sub, b.sub),
            noise: l(a.noise, b.noise),
            cutoff: l(a.cutoff, b.cutoff),
            reso: l(a.reso, b.reso),
            env: l(a.env, b.env),
            keytrack: l(a.keytrack, b.keytrack),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    /// Phases in cycles (0..1): oscillator 1, 2 and the sub.
    ph: [f32; 3],
    env: Envelope,
    svf: Svf,
    ladder: Ladder,
    /// The controls at the end of the last render call.
    last: Ramp,
    rng: u32,
}

pub struct Analog {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Analog {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

#[inline]
fn osc(wave: usize, t: f32, dt: f32, pw: f32) -> f32 {
    match wave {
        0 => blep::saw(t, dt),
        1 => blep::pulse(t, dt, pw),
        _ => blep::triangle(t, dt),
    }
}

#[inline]
fn advance(t: &mut f32, dt: f32) {
    *t += dt;
    *t -= t.floor();
}

impl Instrument for Analog {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let blank = Voice { ph: [0.0; 3], env: Envelope::new(sample_rate), svf: Svf::default(), ladder: Ladder::default(), last: Ramp::default(), rng: 1 };
        self.voices = (0..SLOTS).map(|i| Voice { rng: 0x9E37_79B9 ^ (i as u32 + 1).wrapping_mul(0x85EB_CA6B), ..blank }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let v = &mut self.voices[voice];
        v.ph = [0.0; 3];
        v.env = Envelope::new(self.sample_rate);
        v.env.gate_on();
        v.svf.reset();
        v.ladder.reset();
        v.last = Ramp::from(ctx);
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].env.gate_off();
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let (wave1, wave2) = (mac(m::WAVE1) as usize, mac(m::WAVE2) as usize);
        let filter = mac(m::FILTER) as usize;
        let adsr = Adsr { attack: mac(m::FATTACK), decay: mac(m::FDECAY), sustain: mac(m::FSUSTAIN), release: mac(m::FRELEASE) };
        let dt1 = note_hz(ctx.note) / sr;
        let dt2 = note_hz(ctx.note + mac(m::DETUNE)) / sr;
        let dts = 0.5 * dt1;
        let key = (ctx.note - 60.0) / 12.0;
        let (from, to) = (v.last, Ramp::from(ctx));
        v.last = to;
        let step = 1.0 / l.len().max(1) as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let c = Ramp::lerp(&from, &to, (i + 1) as f32 * step);
            let o1 = osc(wave1, v.ph[0], dt1, c.pw);
            let o2 = osc(wave2, v.ph[1], dt2, c.pw);
            let sub = blep::pulse(v.ph[2], dts, 0.5);
            // xorshift32 white noise, -1..1
            v.rng ^= v.rng << 13;
            v.rng ^= v.rng >> 17;
            v.rng ^= v.rng << 5;
            let noise = v.rng as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let x = ((1.0 - c.mix) * o1 + c.mix * o2 + c.sub * sub + c.noise * noise) / (1.0 + 0.5 * (c.sub + c.noise));
            let e = v.env.next(&adsr);
            let hz = (c.cutoff + c.env * e + c.keytrack * key).clamp(3.0, 15.0).exp2();
            let y = match filter {
                0..=2 => {
                    let o = v.svf.tick(x, hz, svf::damping(c.reso), sr);
                    [o.lp, o.bp, o.hp][filter]
                }
                _ => v.ladder.tick(x, hz, c.reso, sr),
            };
            // transparent up to +-2, bent above, so a screaming resonance stays bounded
            let out = 2.0 * soft_limit(0.5 * y);
            *a = out;
            *b = out;
            advance(&mut v.ph[0], dt1);
            advance(&mut v.ph[1], dt2);
            advance(&mut v.ph[2], dts);
        }
    }
}
