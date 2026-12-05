//! "Prism": additive synthesis, made to be watched on the spectrogram. Up to 64 sine
//! partials per voice ([`crate::dsp::partials`]); partial k sits at `f0 k^(1+stretch)`
//! and its level is the product of Tilt, Odd/Even, a comb of notches over
//! log-frequency that Comb shift slides through the partials, and a fixed formant
//! peak. A brightness decay closes the top partials during the note; Drift lets each
//! partial wander in pitch; Spread pans odd and even partials apart.
//!
//! Levels are worked out once per render call and ramped across it. The output is
//! scaled from the parts of the spectrum that hold still (tilt, odd/even, formant and
//! the partial count), so a moving comb or the brightness decay never pump the level.
//! Velocity reaches the timbre through the Mod matrix (Velocity -> Tilt), not here.

use crate::dsp::partials::{Bank, MAX_PARTIALS};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{LOG2_E, TAU};

/// The comb's notches are placed relative to A4: with no shift, one sits on 440 Hz.
const COMB_REF_HZ: f32 = 440.0;
/// The formant's width (a Gaussian over log-frequency, in octaves) and its peak gain
/// at full amount (x4, +12 dB).
const FORMANT_OCT: f32 = 0.3;
const FORMANT_GAIN: f32 = 3.0;
/// A partial at or above this fraction of the sample rate is silent (never folded).
const NYQUIST: f32 = 0.49;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const PARTIALS: usize = 0;
    pub const TILT: usize = 1;
    pub const ODDEVEN: usize = 2;
    pub const STRETCH: usize = 3;
    pub const COMBDEPTH: usize = 4;
    pub const COMBDENS: usize = 5;
    pub const COMBSHIFT: usize = 6;
    pub const FORMANT: usize = 7;
    pub const FORMANTAMT: usize = 8;
    pub const BRIGHTDECAY: usize = 9;
    pub const DRIFT: usize = 10;
    pub const DRIFTRATE: usize = 11;
    pub const SPREAD: usize = 12;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "prism",
    name: "Prism",
    blurb: "Additive: 64 partials shaped by tilt, odd/even, a sweeping comb and stretch",
    macros: &[
        MacroSpec::new("partials", "Partials", (1.0, 64.0, 32.0), "", MacroScale::Int).with_blurb("How many partials sound (those above the top of hearing are left out)"),
        MacroSpec::new("tilt", "Tilt", (0.0, 3.0, 1.0), "", MacroScale::Linear).with_blurb("The slope of the spectrum: 0 is buzzy, 1 saw-like, 2 and up dark"),
        MacroSpec::new("oddeven", "Odd/Even", (-1.0, 1.0, 0.0), "", MacroScale::Linear).with_blurb("Odd partials only (-1, hollow like a clarinet), both (0), or even only (+1)"),
        MacroSpec::new("stretch", "Stretch", (-0.1, 0.1, 0.0), "", MacroScale::Linear).with_blurb("Spreads the partials apart (above 0, bell-like) or squeezes them (below 0, gong-like)"),
        MacroSpec::new("combdepth", "Comb", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("How deep the comb's notches cut into the partials"),
        MacroSpec::new("combdens", "Density", (0.5, 8.0, 2.0), "/oct", MacroScale::Log).with_blurb("How many comb notches per octave"),
        MacroSpec::new("combshift", "Shift", (0.0, 1.0, 0.0), "", MacroScale::Linear)
            .with_blurb("Slides the notches through the partials: route an LFO here for a phaser-like sweep"),
        MacroSpec::new("formant", "Formant", (200.0, 5000.0, 1200.0), "Hz", MacroScale::Log).with_blurb("Where the fixed resonance peak sits: the same on every note, like a body"),
        MacroSpec::new("formantq", "Fmt amt", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("How strong the formant peak is (up to +12 dB)"),
        MacroSpec::new("brightdecay", "B.Decay", (0.05, 20.0, 20.0), "s", MacroScale::Log)
            .with_blurb("How long the upper partials take to close down to the fundamental during the note (short is a pluck; at the top they hold)"),
        MacroSpec::new("drift", "Drift", (0.0, 30.0, 0.0), "ct", MacroScale::Linear).with_blurb("Each partial wanders this many cents in pitch: shimmer"),
        MacroSpec::new("driftrate", "Drift rate", (0.05, 5.0, 0.5), "Hz", MacroScale::Log).with_blurb("How fast the partials wander"),
        MacroSpec::new("spread", "Spread", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Odd partials to the left, even to the right (the fundamental stays centred)"),
    ],
};

#[derive(Clone, Copy, Debug)]
struct Drift {
    /// Where the wander came from and where it goes next (-1..1), and how far along.
    from: f32,
    to: f32,
    phase: f32,
    /// This partial's rate, as a multiple of Drift rate, so partials don't move together.
    rate: f32,
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    bank: Bank,
    drift: [Drift; MAX_PARTIALS],
    /// Seconds since the note started, for the brightness decay.
    age: f32,
    seed: u32,
}

pub struct Prism {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Prism {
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

/// One call's targets: each partial's frequency (rad/sample, 0 = keep the last) and
/// its left and right amplitudes.
struct Targets {
    w: [f32; MAX_PARTIALS],
    gl: [f32; MAX_PARTIALS],
    gr: [f32; MAX_PARTIALS],
}

/// The partials' targets for `ctx` on voice `v`, `age` seconds into the note.
fn targets(v: &Voice, ctx: &VoiceCtx, sample_rate: f32) -> Targets {
    let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
    let count = mac(m::PARTIALS) as usize;
    let tilt = mac(m::TILT);
    let oe = mac(m::ODDEVEN);
    let (odd, even) = ((1.0 - oe).clamp(0.0, 1.0), (1.0 + oe).clamp(0.0, 1.0));
    let stretch = 1.0 + mac(m::STRETCH);
    let (depth, dens, shift) = (mac(m::COMBDEPTH), mac(m::COMBDENS), mac(m::COMBSHIFT));
    let (formant, famt) = (mac(m::FORMANT).log2(), mac(m::FORMANTAMT));
    let decay = mac(m::BRIGHTDECAY);
    // the partials still open: the top one falls at a steady rate in octaves and
    // reaches the fundamental after `decay` (the top of the range holds); the highest
    // open partial fades out fractionally
    let top = if decay >= INFO.macros[m::BRIGHTDECAY].max * 0.999 { count as f32 } else { (count as f32).powf((1.0 - v.age / decay).max(0.0)) };
    let drift = mac(m::DRIFT) / 1200.0;
    let spread = mac(m::SPREAD);
    let base = note_hz(ctx.note).log2();
    let nyquist = (NYQUIST * sample_rate).log2();
    let comb_ref = COMB_REF_HZ.log2();
    let mut t = Targets { w: [0.0; MAX_PARTIALS], gl: [0.0; MAX_PARTIALS], gr: [0.0; MAX_PARTIALS] };
    let mut amp = [0.0f32; MAX_PARTIALS];
    let (mut l1, mut l2) = (0.0f32, 0.0f32);
    for (k, a) in amp.iter_mut().enumerate().take(count.min(MAX_PARTIALS)) {
        let n = (k + 1) as f32;
        let ln = n.ln();
        let oct = base + stretch * ln * LOG2_E + drift * v.drift[k].value();
        if oct >= nyquist {
            continue;
        }
        t.w[k] = TAU * oct.exp2() / sample_rate;
        // the parts that hold still: they also set the output's scale
        let df = (oct - formant) / FORMANT_OCT;
        let still = (-tilt * ln).exp() * if k % 2 == 0 { odd } else { even } * (1.0 + famt * FORMANT_GAIN * (-0.5 * df * df).exp());
        l1 += still;
        l2 += still * still;
        // the parts that move
        let notch = 0.5 + 0.5 * (TAU * (dens * (oct - comb_ref) + shift)).cos();
        let comb = 1.0 - depth * notch * notch;
        let bright = (top + 1.0 - n).clamp(0.0, 1.0);
        *a = still * comb * bright;
    }
    let norm = 1.0 / (1.45 * l2.sqrt()).max(0.75 * l1).max(1e-9);
    for (k, &a) in amp.iter().enumerate() {
        let a = a * norm;
        let (pl, pr) = match k {
            0 => (1.0, 1.0),
            _ if k % 2 == 0 => (1.0, 1.0 - spread),
            _ => (1.0 - spread, 1.0),
        };
        t.gl[k] = a * pl;
        t.gr[k] = a * pr;
    }
    t
}

impl Drift {
    fn value(&self) -> f32 {
        self.from + (self.to - self.from) * (0.5 - 0.5 * (std::f32::consts::PI * self.phase).cos())
    }
}

impl Instrument for Prism {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    /// 32 bars: the louder of each pair of partials, lowest first.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let b = &self.voices[voice].bank;
        for (k, o) in out.iter_mut().take(MAX_PARTIALS / 2).enumerate() {
            *o = b.amplitude(2 * k).max(b.amplitude(2 * k + 1));
        }
        MAX_PARTIALS / 2
    }


    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let still = Drift { from: 0.0, to: 0.0, phase: 0.0, rate: 1.0 };
        self.voices = (0..SLOTS).map(|_| Voice { bank: Bank::default(), drift: [still; MAX_PARTIALS], age: 0.0, seed: 1 }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        // each note shimmers its own way, but the same note on the same slot repeats
        v.seed = (0x9E37_79B9u32.wrapping_mul(voice as u32 + 1) ^ (ctx.note.to_bits())).max(1);
        for d in &mut v.drift {
            d.from = noise(&mut v.seed);
            d.to = noise(&mut v.seed);
            d.phase = 0.5 + 0.5 * noise(&mut v.seed);
            d.rate = 1.0 + 0.3 * noise(&mut v.seed);
        }
        v.age = 0.0;
        let t = targets(v, ctx, sr);
        v.bank.start(&t.gl, &t.gr);
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        let secs = l.len() as f32 / sr;
        v.age += secs;
        let rate = INFO.macros[m::DRIFTRATE].map(ctx.macros[m::DRIFTRATE]);
        if ctx.macros[m::DRIFT] > 0.0 {
            for d in &mut v.drift {
                d.phase += rate * d.rate * secs;
                if d.phase >= 1.0 {
                    d.phase -= d.phase.floor();
                    d.from = d.to;
                    d.to = noise(&mut v.seed);
                }
            }
        }
        let t = targets(v, ctx, sr);
        l.fill(0.0);
        r.fill(0.0);
        v.bank.render(&t.w, &t.gl, &t.gr, l, r);
    }
}
