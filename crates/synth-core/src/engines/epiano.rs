//! "Tine": an electric piano, a small modal model per voice. A hammer (a raised-cosine
//! force pulse, shorter and so brighter on harder notes) strikes four resonators, the
//! tine's or the reed's modes; their sum goes through an asymmetric pickup that growls
//! on loud notes (Bark), then a DC blocker, the Tone low-pass and `soft_limit`.
//!
//! - **The resonators** are complex one-poles (a phasor that rotates and decays each
//!   sample): retuning one per call (pitch bend) or switching it to the damper never
//!   changes its amplitude, so neither clicks.
//! - **Tine** modes: the fundamental, a bell near 7× (5× at the top of the keyboard)
//!   decaying eight times faster, and weak 2nd and 3rd modes detuned by Beating against
//!   the harmonics the pickup makes, for a slow beat.
//! - **Reed** modes: 1, 2.01, 3.03 and 4.1 with a strong, nasal 2nd, decaying faster,
//!   and a pickup that is always driven a little.
//! - **Velocity** shortens the hammer (a brighter attack, more with Hardness), raises
//!   the bell and drives the pickup harder. The drive's makeup gain keeps the note's
//!   peak level, so the part's velocity alone sets the loudness.
//! - **Key-up** (or pedal-up, D12) switches every mode to the damper's decay.
//! - **Tremolo** is not here: presets route LFO 1 to Pan or Level (D48).

use crate::dsp::svf::{damping, Svf};
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};

const MODELS: &[&str] = &["Tine", "Reed"];
const MODES: usize = 4;
/// The fundamental's ring time (to -60 dB) at C2 at Decay 1, halving every 18 semitones up.
const T60_LOW: f32 = 14.0;
const T60_NOTE: f32 = 36.0;
const T60_HALVING: f32 = 18.0;
/// The hammer's contact time: the softest blow, and the hardest one's share of it.
const HAMMER_SOFT: f32 = 0.004;
const HAMMER_HARD: f32 = 0.05;
/// The high-pass after the pickup (12 dB an octave): it takes what the DC prediction
/// leaves (see [`pickup_dc`]) and the slow wobble the reed's 2.01x mode makes with the
/// 2nd harmonic, and costs E1 (41 Hz) half a dB.
const DC_HZ: f32 = 20.0;
/// How often (in samples) the pickup's DC is predicted.
const DC_EVERY: u32 = 8;
/// One voice at full velocity peaks a little under 1.
const OUT: f32 = 0.7;

/// One model's modes: frequency ratios (Tine's 2nd is the bell, set per key), levels,
/// ring times as a share of the fundamental's, and which get Beating's detune (+1 up,
/// -1 down, 0 none).
struct Model {
    ratio: [f32; MODES],
    level: [f32; MODES],
    t60: [f32; MODES],
    detune: [f32; MODES],
    /// The pickup's drive before Bark.
    drive: f32,
    /// The fundamental's ring time against the tine's.
    ring: f32,
}

const TINE: Model = Model { ratio: [1.0, 7.0, 2.0, 3.0], level: [1.0, 1.6, 0.02, 0.015], t60: [1.0, 0.125, 0.4, 0.3], detune: [0.0, 0.0, 1.0, -1.0], drive: 0.6, ring: 1.0 };
const REED: Model = Model { ratio: [1.0, 2.01, 3.03, 4.1], level: [1.0, 0.7, 0.22, 0.1], t60: [1.0, 0.5, 0.35, 0.25], detune: [0.0, 1.0, -1.0, 1.0], drive: 1.8, ring: 0.6 };

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const MODEL: usize = 0;
    pub const HARDNESS: usize = 1;
    pub const BELL: usize = 2;
    pub const BARK: usize = 3;
    pub const PICKUP: usize = 4;
    pub const DECAY: usize = 5;
    pub const DAMPER: usize = 6;
    pub const BEATING: usize = 7;
    pub const TONE: usize = 8;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "epiano",
    name: "Tine",
    blurb: "An electric piano: struck tines or reeds, with bell, bark and pickup tone",
    macros: &[
        MacroSpec::new("model", "Model", (0.0, 1.0, 0.0), "", MacroScale::Choice(MODELS)).with_blurb("Rhodes-like tines or Wurlitzer-like reeds"),
        MacroSpec::new("hardness", "Hardness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How hard the hammer is: a brighter attack, more so on hard notes"),
        MacroSpec::new("bell", "Bell", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("The bright, bell-like ring at the start of a tine note"),
        MacroSpec::new("bark", "Bark", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("The growl: the pickup overdrives on loud notes"),
        MacroSpec::new("pickup", "Pickup", (-1.0, 1.0, 0.2), "", MacroScale::Linear).with_blurb("Pickup position: centred is hollow, off-centre adds the 2nd harmonic"),
        MacroSpec::new("decay", "Decay", (0.2, 3.0, 1.0), "×", MacroScale::Log).with_blurb("How long notes ring while held"),
        MacroSpec::new("release", "Damper", (0.02, 1.0, 0.12), "s", MacroScale::Log).with_blurb("How fast the damper stops a note after key-up (or pedal-up)"),
        MacroSpec::new("detune", "Beating", (0.0, 10.0, 2.0), "ct", MacroScale::Linear).with_blurb("Detunes the upper modes against the fundamental: a slow beat"),
        MacroSpec::new("tone", "Tone", (500.0, 12000.0, 5000.0), "Hz", MacroScale::Log).with_blurb("A gentle low-pass, like the instrument's tone control"),
    ],
};

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// Each mode's phasor (re, im); the sound is the imaginary part.
    z: [(f32, f32); MODES],
    /// Each mode's input gain for this note (level, bell and velocity).
    gain: [f32; MODES],
    /// The hammer pulse: samples left, and its length.
    hammer_left: u32,
    hammer_len: u32,
    /// The note's velocity (the vibration's size) and the pickup's drive and makeup.
    vel: f32,
    released: bool,
    /// The pickup's DC as predicted from the modes' size, and how far it moves per
    /// sample until the next prediction (every `DC_EVERY` samples).
    dc: f32,
    dc_step: f32,
    dc_count: u32,
    /// The Tone low-pass's coefficient at the end of the last call, and its state.
    tone: f32,
    lp: f32,
    hp: Svf,
}

#[derive(Default)]
pub struct Epiano {
    sample_rate: f32,
    voices: Vec<Voice>,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

fn model(ctx: &VoiceCtx) -> &'static Model {
    if mac(ctx, m::MODEL) >= 0.5 {
        &REED
    } else {
        &TINE
    }
}

/// The bell's ratio: 7 at the bottom of the keyboard, 5 at the top.
pub fn bell_ratio(note: f32) -> f32 {
    7.0 - 2.0 * ((note - 24.0) / 84.0).clamp(0.0, 1.0)
}

/// Mode `k`'s frequency in Hz for this call.
fn mode_hz(md: &Model, k: usize, ctx: &VoiceCtx) -> f32 {
    let ratio = if std::ptr::eq(md, &TINE) && k == 1 { bell_ratio(ctx.note) } else { md.ratio[k] };
    note_hz(ctx.note) * ratio * (md.detune[k] * mac(ctx, m::BEATING) / 1200.0).exp2()
}

/// The fundamental's ring time (to -60 dB) at this note, at Decay 1.
pub fn ring_time(note: f32) -> f32 {
    T60_LOW * (-(note - T60_NOTE) / T60_HALVING).exp2()
}

/// A raised-cosine pulse's spectrum (1 at DC) at `x` = frequency × width.
fn pulse_spectrum(x: f32) -> f32 {
    if x.abs() < 1e-4 {
        return 1.0;
    }
    if (x.abs() - 1.0).abs() < 1e-4 {
        return 0.5;
    }
    let s = (PI * x).sin() / (PI * x);
    (s / (1.0 - x * x)).abs()
}

/// The pickup: a saturation offset by `bias` (Pickup, scaled by the drive, so the
/// harder it is driven the more lopsided it clips: the 2nd harmonic grows with Bark).
fn pickup(x: f32, bias: f32) -> f32 {
    (x + bias).tanh() - bias.tanh()
}

/// The pickup's DC for a sine of amplitude `a` (already driven): its mean over a cycle,
/// from 16 points. The lopsided pickup makes DC that grows with the note; subtracting
/// it as the hammer builds the note keeps the DC step from arriving as a thump.
fn pickup_dc(a: f32, bias: f32) -> f32 {
    const S: [f32; 4] = [0.195_090, 0.555_570, 0.831_470, 0.980_785];
    S.iter().map(|&s| pickup(a * s, bias) + pickup(-a * s, bias)).sum::<f32>() / 8.0
}

impl Instrument for Epiano {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let md = model(ctx);
        let vel = ctx.velocity.clamp(0.0, 1.0);
        let f0 = note_hz(ctx.note);
        // harder blows (and harder hammers, more so on loud notes) are shorter, but
        // never so long that they would muffle the fundamental
        let hard = vel * (0.4 + 0.6 * mac(ctx, m::HARDNESS));
        let width = (HAMMER_SOFT * HAMMER_HARD.powf(hard)).min(0.45 / f0).max(2.0 / sr);
        let len = (width * sr).round().max(2.0) as u32;
        let bell = mac(ctx, m::BELL) * (0.1 + 0.9 * vel * vel.sqrt());
        let v = &mut self.voices[voice];
        *v = Voice { hammer_left: len, hammer_len: len, vel, tone: v.tone, ..Voice::default() };
        for k in 0..MODES {
            let hz = mode_hz(md, k, ctx);
            let level = if std::ptr::eq(md, &TINE) && k == 1 { md.level[k] * bell } else { md.level[k] };
            // the hammer's own spectrum shapes the modes; nothing above 0.45 × the rate
            let alias = (1.0 - (hz / sr - 0.4) / 0.05).clamp(0.0, 1.0);
            v.gain[k] = level * pulse_spectrum(hz * width) * alias / pulse_spectrum(f0 * width);
        }
        v.tone = tone_coef(mac(ctx, m::TONE), sr);
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let md = model(ctx);
        let ring = ring_time(ctx.note) * md.ring * mac(ctx, m::DECAY);
        let damper = (-1.0 / (mac(ctx, m::DAMPER) * sr)).exp();
        let v = &mut self.voices[voice];
        // each mode's rotation and decay per sample, for this call
        let mut p = [(0.0f32, 0.0f32); MODES];
        for (k, pk) in p.iter_mut().enumerate() {
            let w = TAU * (mode_hz(md, k, ctx) / sr).min(0.49);
            let mut rad = (-6.907_755 / (ring * md.t60[k] * sr)).exp();
            if v.released {
                rad = rad.min(damper);
            }
            *pk = (rad * w.cos(), rad * w.sin());
        }
        // the pickup: Bark drives it harder the harder the note was played; the makeup
        // keeps a note's peak where it would be undriven
        let drive = md.drive + 8.0 * mac(ctx, m::BARK) * v.vel * v.vel * v.vel;
        let offset = drive * mac(ctx, m::PICKUP);
        let swing = (drive * v.vel.max(0.05)).max(1e-3);
        let makeup = 2.0 / (pickup(swing, offset) - pickup(-swing, offset));
        let scale = OUT * makeup / v.vel.max(0.05);
        let tone_to = tone_coef(mac(ctx, m::TONE), sr);
        let tone_step = (tone_to - v.tone) / n as f32;
        let mut tone = v.tone;
        let (hp_g, hp_k) = (prewarp(DC_HZ, sr), damping(0.0));
        for x in l[..n].iter_mut() {
            let force = if v.hammer_left > 0 {
                let i = (v.hammer_len - v.hammer_left) as f32 + 0.5;
                v.hammer_left -= 1;
                (1.0 - (TAU * i / v.hammer_len as f32).cos()) / v.hammer_len as f32
            } else {
                0.0
            };
            let mut sum = 0.0;
            for ((z, &(pr, pi)), &gain) in v.z.iter_mut().zip(&p).zip(&v.gain) {
                let (re, im) = *z;
                *z = (re * pr - im * pi + force * gain, re * pi + im * pr);
                sum += z.1;
            }
            if v.dc_count == 0 {
                // the modes' combined size, as one sine's amplitude
                let power: f32 = v.z.iter().map(|&(re, im)| re * re + im * im).sum();
                let target = pickup_dc(drive * v.vel * power.sqrt(), offset);
                v.dc_step = (target - v.dc) / DC_EVERY as f32;
                v.dc_count = DC_EVERY;
            }
            v.dc_count -= 1;
            v.dc += v.dc_step;
            let y = pickup(drive * v.vel * sum, offset) - v.dc;
            let ac = v.hp.tick_g(y, hp_g, hp_k).hp;
            tone += tone_step;
            v.lp += tone * (ac - v.lp);
            v.lp = flush(v.lp);
            *x = soft_limit(scale * v.lp);
        }
        v.tone = tone_to;
        for z in v.z.iter_mut() {
            if z.0.abs() + z.1.abs() < 1e-12 {
                *z = (0.0, 0.0);
            }
        }
        r[..n].copy_from_slice(&l[..n]);
    }
}

/// The Tone one-pole's coefficient.
fn tone_coef(hz: f32, sr: f32) -> f32 {
    1.0 - (-TAU * hz.min(0.45 * sr) / sr).exp()
}
