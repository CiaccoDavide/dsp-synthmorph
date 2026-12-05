//! "Vibe": struck metal bars (modal synthesis). Each note is five decaying resonators
//! tuned by the Bar's mode table (a tuned vibraphone bar, or a plain steel glockenspiel
//! bar), struck by a raised-cosine mallet pulse whose width sets the brightness, and
//! weighted by where the bar is hit (the centre is a node of the antisymmetric modes).
//! On the vibraphone a tube resonator, driven by the bar's fundamental, warms and
//! lengthens it, and a motor opens and closes the tube: a tremolo with its own phase
//! and a slightly different rate on every note, so chords shimmer. Key-up brings the
//! damper bar down (the part holds `release` while the sustain pedal is down).
//!
//! The part brings the amp envelope, velocity, level, pan and pitch (D6). Vibe presets
//! hold the amp envelope at sustain 1 and let the bars decay on their own.

use crate::dsp::{flush, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// Modes per bar.
const MODES: usize = 5;

/// One bar: mode ratios, T60 factors against the fundamental, levels, and whether a
/// mode is antisymmetric (a node at the centre of the bar).
struct Bar {
    ratio: [f32; MODES],
    decay: [f32; MODES],
    level: [f32; MODES],
    centre_node: [bool; MODES],
    /// The bar has tube resonators.
    tube: bool,
    /// Its output level.
    gain: f32,
}

/// An undercut aluminium bar, tuned 1 : 4 : 10, with two untuned leftovers that die fast.
const VIBES: Bar = Bar {
    ratio: [1.0, 4.0, 10.0, 2.76, 5.4],
    decay: [1.0, 0.35, 0.15, 0.05, 0.08],
    level: [1.0, 0.5, 0.3, 0.2, 0.15],
    centre_node: [false, true, false, true, false],
    tube: true,
    gain: 1.0,
};

/// A plain steel bar, free at both ends: inharmonic, every mode rings long.
const GLOCK: Bar = Bar {
    ratio: [1.0, 2.756, 5.404, 8.933, 13.34],
    decay: [1.0, 0.6, 0.4, 0.3, 0.2],
    level: [1.0, 0.7, 0.5, 0.35, 0.25],
    centre_node: [false, true, false, true, false],
    tube: false,
    gain: 1.3,
};

const BARS: [&Bar; 2] = [&VIBES, &GLOCK];

/// The mallet's pulse at Mallet 0 (soft yarn) and 1 (hard plastic), in seconds.
const SOFT: f32 = 0.004;
const HARD: f32 = 0.0003;
/// How far Vel to mallet moves the mallet's hardness, from velocity 0.7.
const VEL_HARD: f32 = 0.6;
/// The longest contact, in periods of the fundamental.
const MAX_CONTACT: f32 = 0.7;
/// The click: this long (s), this loud at Click 1, high-passed at CLICK_HZ.
const CLICK_TIME: f32 = 0.001;
const CLICK: f32 = 0.3;
const CLICK_HZ: f32 = 3000.0;
/// The tube: its own T60 (s) and its level at Tube 1 against the bar's fundamental.
const TUBE_T60: f32 = 0.3;
const TUBE_GAIN: f32 = 1.8;
/// How fast the motor changes speed (s, time constant), and the speed (Hz) below which
/// its depth fades to nothing as it spins down.
const MOTOR_GLIDE: f32 = 0.4;
const MOTOR_FADE: f32 = 0.5;
/// How fast the damper settles on the bar (s).
const DAMP_TIME: f32 = 0.003;
/// The output level at middle C; it rises 1 dB an octave up the keyboard, where
/// the mallet and the shorter ring leave less of the bar.
const GAIN: f32 = 0.44;
const TILT_DB: f32 = 1.0;

/// The Bar choices.
pub const BAR_NAMES: &[&str] = &["Vibes", "Glock"];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const BAR: usize = 0;
    pub const MALLET: usize = 1;
    pub const VELMALLET: usize = 2;
    pub const POSITION: usize = 3;
    pub const CLICK: usize = 4;
    pub const OVERTONES: usize = 5;
    pub const RING: usize = 6;
    pub const TUBE: usize = 7;
    pub const MOTOR: usize = 8;
    pub const DEPTH: usize = 9;
    pub const MSPREAD: usize = 10;
    pub const DAMPER: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "vibes",
    name: "Vibe",
    blurb: "Struck metal bars: vibraphone with tube resonators and motor tremolo, and glockenspiel",
    macros: &[
        MacroSpec::new("bar", "Bar", (0.0, 1.0, 0.0), "", MacroScale::Choice(BAR_NAMES)).with_blurb("Which bar: tuned aluminium with tubes (Vibes), or a bright steel bell bar (Glock)"),
        MacroSpec::new("mallet", "Mallet", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("Soft yarn (round) to hard plastic (bright)"),
        MacroSpec::new("velmallet", "Vel mallet", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Harder hits get brighter, not just louder"),
        MacroSpec::new("position", "Strike", (0.0, 1.0, 0.2), "", MacroScale::Linear).with_blurb("Where the bar is hit: the edge (full) to the centre (hollow, fewer overtones)"),
        MacroSpec::new("click", "Click", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("The mallet's contact sound"),
        MacroSpec::new("overtones", "Overtones", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The upper partials against the fundamental"),
        MacroSpec::new("ring", "Ring", (0.3, 20.0, 6.0), "s", MacroScale::Log).with_blurb("How long a held note rings at middle C (half as long two octaves up)"),
        MacroSpec::new("tube", "Tube", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("The resonator tube under each Vibes bar: a warmer, longer fundamental"),
        MacroSpec::new("motor", "Motor", (0.0, 10.0, 0.0), "Hz", MacroScale::Linear).with_blurb("Tremolo speed; 0 spins the motor down to a stop"),
        MacroSpec::new("depth", "Depth", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How deep the motor's tremolo is"),
        MacroSpec::new("mspread", "Spread", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much each note's motor speed differs from the others"),
        MacroSpec::new("damper", "Damper", (0.03, 2.0, 0.15), "s", MacroScale::Log).with_blurb("How fast key-up stops the bar (the sustain pedal holds it)"),
    ],
};

/// One resonator's per-sample rotation: cos, sin and the decay per sample.
#[derive(Clone, Copy, Debug, Default)]
struct Coef {
    c: f32,
    s: f32,
    r: f32,
    /// Its output level (0 above Nyquist's safe range).
    g: f32,
}

impl Coef {
    fn new(hz: f32, t60: f32, g: f32, sr: f32) -> Self {
        let (s, c) = (TAU * hz / sr).sin_cos();
        let g = if hz < 0.45 * sr { g } else { 0.0 };
        Coef { c, s, r: 10f32.powf(-3.0 / (t60 * sr)), g }
    }

    fn lerp(&self, to: &Coef, t: f32) -> Coef {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Coef { c: m(self.c, to.c), s: m(self.s, to.s), r: m(self.r, to.r), g: m(self.g, to.g) }
    }
}

/// The controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    modes: [Coef; MODES],
    tube: Coef,
    depth: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// The resonators' complex states (bar modes, then the tube).
    re: [f32; MODES + 1],
    im: [f32; MODES + 1],
    /// What the strike gives each mode (its weight at the strike point).
    drive: [f32; MODES],
    /// The mallet pulse: samples into it, and its width.
    hit: u32,
    width: u32,
    click: f32,
    click_hp: f32,
    released: bool,
    damp: f32,
    /// The motor: phase (cycles), current speed (Hz) and this note's speed factor.
    phase: f32,
    rate: f32,
    offset: f32,
    last: Ramp,
    seed: u32,
}

pub struct Vibe {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Draws the motor's phase and speed offset at each note.
    rng: u32,
}

impl Default for Vibe {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), rng: 1 }
    }
}

/// xorshift32, uniform in 0..1.
fn uniform(seed: &mut u32) -> f32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    x as f32 / u32::MAX as f32
}

fn bar(ctx: &VoiceCtx) -> &'static Bar {
    let i = INFO.macros[m::BAR].map(ctx.macros[m::BAR]).round().max(0.0) as usize;
    BARS[i.min(BARS.len() - 1)]
}

impl Vibe {
    fn ramp(&self, v: &Voice, ctx: &VoiceCtx) -> Ramp {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let b = bar(ctx);
        let f0 = note_hz(ctx.note);
        let ring = mac(m::RING) * (-(ctx.note - 60.0) / 24.0).exp2();
        let damper = mac(m::DAMPER);
        let t60 = |t: f32, damper: f32| {
            let held = t.clamp(0.005, 60.0);
            let d = damper.min(held);
            (held.ln() + (d.ln() - held.ln()) * v.damp).exp()
        };
        let over = 2.0 * mac(m::OVERTONES);
        let modes = std::array::from_fn(|k| {
            let g = b.level[k] * if k == 0 { 1.0 } else { over };
            Coef::new(f0 * b.ratio[k], t60(ring * b.decay[k], damper), g, sr)
        });
        let tube = if b.tube { mac(m::TUBE) * TUBE_GAIN } else { 0.0 };
        // the tube is driven at its own pitch: damped as fast as the bar, the two decays
        // would compound, so its damper is twice as quick
        Ramp { modes, tube: Coef::new(f0, t60(TUBE_T60, 0.5 * damper), tube, sr), depth: mac(m::DEPTH) }
    }
}

impl Instrument for Vibe {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.rng = 0x1234_5679;
        self.voices = (0..SLOTS).map(|i| Voice { seed: 0x2F6B_3A1Du32.wrapping_mul(i as u32 + 1), ..Voice::default() }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let phase = uniform(&mut self.rng);
        let offset = 1.0 + 0.05 * mac(m::MSPREAD) * (2.0 * uniform(&mut self.rng) - 1.0);
        let b = bar(ctx);
        let position = mac(m::POSITION);
        let hard = (mac(m::MALLET) + VEL_HARD * mac(m::VELMALLET) * (ctx.velocity - 0.7)).clamp(0.0, 1.0);
        // stiffer, higher bars throw the mallet off sooner: never longer than 0.7 of a
        // period, so the fundamental stays in the pulse's main lobe
        let contact = (SOFT * (HARD / SOFT).powf(hard)).min(MAX_CONTACT / note_hz(ctx.note));
        let width = (contact * sr).round().max(2.0) as u32;
        {
            let v = &mut self.voices[voice];
            v.re = [0.0; MODES + 1];
            v.im = [0.0; MODES + 1];
            // a centre strike sits on the antisymmetric modes' node; the others lose a little
            v.drive = std::array::from_fn(|k| if b.centre_node[k] { (0.5 * std::f32::consts::PI * position).cos() } else { 1.0 - 0.3 * position * (k > 0) as u8 as f32 });
            v.hit = 0;
            v.width = width;
            v.click = CLICK * mac(m::CLICK);
            v.click_hp = 0.0;
            v.released = false;
            v.damp = 0.0;
            v.phase = phase;
            v.offset = offset;
            // the motor is already turning at its speed
            v.rate = mac(m::MOTOR) * offset;
        }
        let ramp = self.ramp(&self.voices[voice], ctx);
        self.voices[voice].last = ramp;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let n = l.len();
        if self.voices[voice].released {
            let v = &mut self.voices[voice];
            v.damp = (v.damp + n as f32 / (DAMP_TIME * sr)).min(1.0);
        }
        let to = self.ramp(&self.voices[voice], ctx);
        let gain = GAIN * bar(ctx).gain * 10f32.powf(TILT_DB * (ctx.note - 60.0) / 240.0);
        let v = &mut self.voices[voice];
        let from = v.last;
        v.last = to;
        // the motor glides toward its speed across the call
        let target = mac(m::MOTOR) * v.offset;
        let glide = 1.0 - (-1.0 / (MOTOR_GLIDE * sr)).exp();
        let click_n = (CLICK_TIME * sr) as u32;
        let click_c = (-TAU * CLICK_HZ / sr).exp();
        let step = 1.0 / n.max(1) as f32;
        let width = v.width;
        let norm = 2.0 / width as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            // the mallet: a raised-cosine force of unit area
            let force = if v.hit < width {
                let x = (v.hit as f32 + 0.5) / width as f32;
                0.5 * norm * (1.0 - (TAU * x).cos())
            } else {
                0.0
            };
            let mut bar_out = 0.0;
            for k in 0..MODES {
                let c = from.modes[k].lerp(&to.modes[k], t);
                let (re, im) = (v.re[k], v.im[k]);
                v.re[k] = c.r * (re * c.c - im * c.s) + force * v.drive[k];
                v.im[k] = c.r * (re * c.s + im * c.c);
                bar_out += c.g * v.im[k];
            }
            // the tube, driven by the bar's fundamental: unity gain at its pitch once it
            // has filled, read in phase with the drive
            let tc = from.tube.lerp(&to.tube, t);
            let drive = from.modes[0].g * v.im[0];
            let (re, im) = (v.re[MODES], v.im[MODES]);
            v.re[MODES] = tc.r * (re * tc.c - im * tc.s) + (1.0 - tc.r) * 2.0 * drive;
            v.im[MODES] = tc.r * (re * tc.s + im * tc.c);
            let tube_out = tc.g * v.re[MODES];
            // the motor opens and closes the tube fully, the bar by a third
            v.rate += (target - v.rate) * glide;
            v.phase += v.rate / sr;
            v.phase -= v.phase.floor();
            let depth = (from.depth + (to.depth - from.depth) * t) * (v.rate.abs() / MOTOR_FADE).min(1.0);
            let open = 0.5 + 0.5 * (TAU * v.phase).sin();
            let out = (1.0 - depth / 3.0 * open) * bar_out + (1.0 - depth * open) * tube_out;
            // the mallet's contact: a short burst of high-passed noise
            let mut click = 0.0;
            if v.hit < click_n && v.click > 0.0 {
                let z = 2.0 * uniform(&mut v.seed) - 1.0;
                let hp = z - v.click_hp;
                v.click_hp = (1.0 - click_c) * z + click_c * v.click_hp;
                let x = (v.hit as f32 + 0.5) / click_n as f32;
                click = v.click * 0.5 * (1.0 - (TAU * x).cos()) * hp;
            }
            if v.hit < width.max(click_n) {
                v.hit += 1;
            }
            let y = soft_limit(gain * (out + click));
            *a = y;
            *b = y;
        }
        for k in 0..=MODES {
            v.re[k] = flush(v.re[k]);
            v.im[k] = flush(v.im[k]);
        }
    }
}
