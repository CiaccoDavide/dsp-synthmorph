//! "Snap": a clavinet (a struck string read by pickups, on [`crate::dsp::string`]).
//! A metal tangent strikes the string near one end: a short one-sided pulse, narrower
//! for harder notes, loaded into a waveguide tuned exactly to the note. Two pickups
//! read it as combs (Upper notches the 9th harmonic, Lower the 5th; Both adds them,
//! Thin subtracts them). Mute is the felt strip, Damp the yarn that catches the string
//! at key-up, where the tangent leaving the string adds a dull thump (Thump). A small
//! amp clip (Drive), four tone switches (Tone) and a wah (Wah, Wah amt) follow.
//!
//! The part brings the amp envelope, velocity, level, pan and pitch (D6). Snap
//! presets hold the amp envelope at sustain 1 with a release of about 0.25 s, so the
//! engine shapes the end of each note.

use crate::dsp::string::{Comb, Tune, Waveguide};
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{SQRT_2, TAU};

/// The lowest note the string is sized for; lower notes (bent down) stop at it.
const LOWEST_NOTE: f32 = 24.0;
/// Extra loss for higher harmonics, in dB/s per Hz^2: a clav's string stays bright.
const BASE_LOSS: f32 = 4e-6;
/// The felt strip at full adds this much loss...
const MUTE_LOSS: f32 = 300e-6;
/// ...and pulls the T60 to this (s).
const MUTE_T60: f32 = 0.15;
/// The yarn adds this much loss once it has caught the string.
const DAMP_LOSS: f32 = 150e-6;
/// How long the yarn takes to catch the string (s).
const DAMP_TIME: f32 = 0.004;
/// The tangent's pulse at Hardness 0 and 1 (s).
const WIDE: f32 = 0.0015;
const NARROW: f32 = 0.0003;
/// The strike's low-pass at Hardness 0 (Hz); each unit of hardness opens it 5 octaves.
const STRIKE_HZ: f32 = 600.0;
/// The pickups, as a fraction of the period from the tangent end.
const UPPER: f32 = 1.0 / 9.0;
const LOWER: f32 = 1.0 / 5.0;
/// Each pickup setting's level: Upper, Lower, Both, Thin.
const PICKUP_GAIN: [f32; 4] = [1.0, 1.0, 0.85, 1.0];
/// The Upper pickup's peak right after the strike.
const LEVEL: f32 = 1.0;
/// The tangent leaving the string: a negative pulse this long (s), this loud at Thump 1,
/// low-passed at THUMP_HZ.
const THUMP_TIME: f32 = 0.003;
const THUMP_PULSE: f32 = 0.5;
const THUMP_HZ: f32 = 500.0;
/// The key-up knock: a noise burst this long (s), this loud, low-passed at KNOCK_HZ.
const KNOCK_TIME: f32 = 0.015;
const KNOCK: f32 = 1.5;
const KNOCK_HZ: f32 = 400.0;
/// The wah's band-pass: 350 Hz at heel, 7 x that at toe, Q 4.
const WAH_LOW: f32 = 350.0;
const WAH_SPAN: f32 = 7.0;
const WAH_K: f32 = 0.25;
/// Each tone switch's level: Soft, Medium, Treble, Bright.
const TONE_GAIN: [f32; 4] = [2.0, 1.0, 1.0, 0.7];
/// The DC blocker after the asymmetric clip (Hz).
const DC_HZ: f32 = 15.0;

/// The pickup choices.
pub const PICKUPS: &[&str] = &["Upper", "Lower", "Both", "Thin"];
/// The tone switches.
pub const TONES: &[&str] = &["Soft", "Medium", "Treble", "Bright"];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const PICKUP: usize = 0;
    pub const TONE: usize = 1;
    pub const MUTE: usize = 2;
    pub const SUSTAIN: usize = 3;
    pub const HARDNESS: usize = 4;
    pub const THUMP: usize = 5;
    pub const DAMP: usize = 6;
    pub const DRIVE: usize = 7;
    pub const WAH: usize = 8;
    pub const WAH_AMT: usize = 9;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "clav",
    name: "Snap",
    blurb: "A struck-string keyboard with pickups: bright funk clav, muted plucks and a thump on key-up",
    macros: &[
        MacroSpec::new("pickup", "Pickup", (0.0, 3.0, 0.0), "", MacroScale::Choice(PICKUPS)).with_blurb("Which pickup you hear: bright (Upper), round (Lower), full (Both) or hollow (Thin, out of phase)"),
        MacroSpec::new("tone", "Tone", (0.0, 3.0, 2.0), "", MacroScale::Choice(TONES)).with_blurb("The tone switches, from dark (Soft) to cutting (Bright)"),
        MacroSpec::new("mute", "Mute", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("The felt strip: from a ringing string to a short, dead pluck"),
        MacroSpec::new("sustain", "Sustain", (0.3, 8.0, 2.5), "s", MacroScale::Log).with_blurb("How long a held note rings with Mute at 0: the time it takes to fall 60 dB"),
        MacroSpec::new("hardness", "Hardness", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How sharp the tangent's strike is; harder notes (velocity) are sharper still"),
        MacroSpec::new("thump", "Thump", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The dull knock when a key is let go"),
        MacroSpec::new("release", "Damp", (0.01, 0.3, 0.04), "s", MacroScale::Log).with_blurb("How fast the yarn stops a released note"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Amp grit: a small amp pushed a little, or a lot"),
        MacroSpec::new("wah", "Wah", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The wah pedal, heel (350 Hz) to toe (2.45 kHz). Route the wheel or an envelope here"),
        MacroSpec::new("wahamt", "Wah amt", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("How much wah: 0 is off"),
    ],
};

/// The engine-side controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    tune: Tune,
    /// The pickups as delays on the string's output, in samples.
    upper: f32,
    lower: f32,
    drive: f32,
    wah_g: f32,
    wah_amt: f32,
}

#[derive(Clone, Debug)]
struct Voice {
    string: Waveguide,
    upper: Comb,
    lower: Comb,
    released: bool,
    /// How far the yarn has caught the string, 0..1.
    damp: f32,
    /// Samples since key-up (the thump and knock run while it is short).
    since: u32,
    thump_lp: f32,
    knock_lp: [f32; 2],
    seed: u32,
    tone: [Svf; 2],
    wah: Svf,
    /// The DC blocker's last input and output.
    dc: (f32, f32),
    last: Ramp,
}

pub struct Snap {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Scratch for building a strike (one period at the lowest note).
    strike: Vec<f32>,
}

impl Default for Snap {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), strike: Vec::new() }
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

/// A choice macro's index.
fn choice(ctx: &VoiceCtx, i: usize) -> usize {
    INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize
}

/// The asymmetric amp clip, unit slope at zero; `drive` 0 is a straight wire.
#[inline]
fn clip(x: f32, drive: f32) -> f32 {
    if drive <= 0.0 {
        return x;
    }
    let g = 1.0 + 7.0 * drive;
    let b = 0.35 * drive;
    let tb = b.tanh();
    let shaped = ((g * x + b).tanh() - tb) / (g * (1.0 - tb * tb));
    x + drive * (shaped - x)
}

impl Snap {
    /// The loop and the controls for this context.
    fn ramp(&self, v: &Voice, ctx: &VoiceCtx) -> Ramp {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let mute = mac(m::MUTE);
        let held = (mac(m::SUSTAIN).ln() + (MUTE_T60.ln() - mac(m::SUSTAIN).ln()) * mute).exp();
        let damp = mac(m::DAMP).min(held);
        let t60 = (held.ln() + (damp.ln() - held.ln()) * v.damp).exp();
        let loss = BASE_LOSS + MUTE_LOSS * mute * mute + DAMP_LOSS * v.damp;
        let hz = note_hz(ctx.note.max(LOWEST_NOTE)).min(0.45 * sr);
        let tune = Tune::new(hz, sr, t60, loss, 0.0);
        let period = TAU / tune.w;
        let wah = mac(m::WAH);
        Ramp {
            tune,
            upper: UPPER * period,
            lower: LOWER * period,
            drive: mac(m::DRIVE),
            wah_g: prewarp(WAH_LOW * WAH_SPAN.powf(wah), sr),
            wah_amt: mac(m::WAH_AMT),
        }
    }
}

impl Instrument for Snap {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let longest = (sample_rate / note_hz(LOWEST_NOTE)).ceil() as usize + 2;
        self.voices = (0..SLOTS)
            .map(|i| Voice {
                string: Waveguide::new(longest),
                upper: Comb::new(longest / 4 + 2),
                lower: Comb::new(longest / 4 + 2),
                released: false,
                damp: 0.0,
                since: u32::MAX,
                thump_lp: 0.0,
                knock_lp: [0.0; 2],
                seed: 0x2545_F491u32.wrapping_mul(i as u32 + 1),
                tone: [Svf::default(); 2],
                wah: Svf::default(),
                dc: (0.0, 0.0),
                last: Ramp::default(),
            })
            .collect();
        self.strike = vec![0.0; longest];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        {
            let v = &mut self.voices[voice];
            v.released = false;
            v.damp = 0.0;
            v.since = u32::MAX;
            v.thump_lp = 0.0;
            v.knock_lp = [0.0; 2];
        }
        let ramp = self.ramp(&self.voices[voice], ctx);
        let (len, _) = ramp.tune.split();
        let n = len.min(self.strike.len());
        let period = TAU / ramp.tune.w;

        // the tangent: a one-sided pulse, narrower and brighter for harder notes
        let hard = ((mac(m::HARDNESS) + 0.4) * (0.4 + 0.6 * ctx.velocity)).clamp(0.0, 1.0);
        let width = (WIDE * (NARROW / WIDE).powf(hard) * sr).clamp(1.0, (0.5 * n as f32).max(1.0));
        let strike = &mut self.strike[..n];
        for (i, s) in strike.iter_mut().enumerate() {
            let x = i as f32 + 0.5;
            *s = if x < width { (std::f32::consts::PI * x / width).sin() } else { 0.0 };
        }
        // the strike's low-pass, run round the period twice so the shape stays periodic
        let cut = STRIKE_HZ * (5.0 * hard).exp2();
        if cut < 0.45 * sr {
            let c = (-TAU * cut / sr).exp();
            let mut z = 0.0;
            for _ in 0..2 {
                for s in strike.iter_mut() {
                    z = (1.0 - c) * *s + c * z;
                    *s = z;
                }
            }
        }
        // no DC in the loop
        let mean = strike.iter().sum::<f32>() / n.max(1) as f32;
        for s in strike.iter_mut() {
            *s -= mean;
        }
        // scale so the Upper pickup peaks at LEVEL; the others keep their level against
        // it (Both is fuller, Thin's lost low end is the point)
        let d = UPPER * period;
        let (di, df) = (d.floor() as usize, d - d.floor());
        let mut top = 0.0f32;
        for i in 0..n {
            let a = strike[(i + 2 * n - di % n) % n];
            let b = strike[(i + 2 * n - (di + 1) % n) % n];
            top = top.max((strike[i] - (a + (b - a) * df)).abs());
        }
        let scale = LEVEL / top.max(1e-9);
        for s in strike.iter_mut() {
            *s *= scale;
        }
        // start where the shape is nearest zero, so the note has no step
        let quiet = (0..n).min_by(|&a, &b| strike[a].abs().total_cmp(&strike[b].abs())).unwrap_or(0);
        strike.rotate_left(quiet);
        let v = &mut self.voices[voice];
        v.string.pluck(strike, len);
        v.upper.clear();
        v.lower.clear();
        v.last = ramp;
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
        let pick = choice(ctx, m::PICKUP).min(3);
        let tone = choice(ctx, m::TONE).min(3);
        let thump = mac(m::THUMP);
        let v = &mut self.voices[voice];
        let from = v.last;
        v.last = to;

        let lp = |hz: f32| prewarp(hz, sr);
        let (g1, g2) = match tone {
            0 => (lp(1500.0), 0.0),
            1 => (lp(3000.0), 0.0),
            2 => (lp(200.0), lp(6000.0)),
            _ => (lp(400.0), lp(3000.0)),
        };
        let gain = PICKUP_GAIN[pick];
        let dc = (-TAU * DC_HZ / sr).exp();
        let thump_c = (-TAU * THUMP_HZ / sr).exp();
        let knock_c = (-TAU * KNOCK_HZ / sr).exp();
        let thump_n = (THUMP_TIME * sr) as u32;
        let knock_n = (KNOCK_TIME * sr) as u32;
        let steady = from.tune.delay == to.tune.delay && from.tune.w == to.tune.w;
        let split = to.tune.split();
        let wah_on = from.wah_amt > 0.0 || to.wah_amt > 0.0;
        let step = 1.0 / l.len().max(1) as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let tune = from.tune.lerp(&to.tune, t);
            let (len, frac) = if steady { split } else { tune.split() };
            let mut knock = 0.0;
            if v.since < knock_n.max(thump_n) {
                let s = v.since;
                if s < thump_n {
                    // the tangent leaving the string pushes it the other way
                    let x = std::f32::consts::PI * (s as f32 + 0.5) / thump_n as f32;
                    v.thump_lp = (1.0 - thump_c) * (-THUMP_PULSE * thump * x.sin()) + thump_c * v.thump_lp;
                    v.string.excite(v.thump_lp * (1.0 - thump_c), len);
                }
                if s < knock_n {
                    let e = 1.0 - s as f32 / knock_n as f32;
                    let z = KNOCK * thump * e * e * noise(&mut v.seed);
                    v.knock_lp[0] = (1.0 - knock_c) * z + knock_c * v.knock_lp[0];
                    v.knock_lp[1] = (1.0 - knock_c) * v.knock_lp[0] + knock_c * v.knock_lp[1];
                    knock = v.knock_lp[1];
                }
                v.since += 1;
            }
            let s = v.string.tick(len, frac, &tune);
            let u = v.upper.tick(s, from.upper + (to.upper - from.upper) * t);
            let lo = v.lower.tick(s, from.lower + (to.lower - from.lower) * t);
            let picked = match pick {
                0 => u,
                1 => lo,
                2 => u + lo,
                _ => lo - u,
            };
            let x = gain * picked + knock;
            // the amp: an asymmetric clip, then the DC it leaves taken out
            let y = clip(x, from.drive + (to.drive - from.drive) * t);
            let y0 = y - v.dc.0 + dc * v.dc.1;
            v.dc = (y, flush(y0));
            let y = y0;
            // the tone switches
            let y = match tone {
                0 => {
                    let lp = v.tone[0].tick_g(y, g1, SQRT_2).lp;
                    v.tone[1].tick_g(lp, g1, SQRT_2).lp
                }
                1 => v.tone[0].tick_g(y, g1, SQRT_2).lp,
                2 => {
                    let h = v.tone[0].tick_g(y, g1, SQRT_2).hp;
                    v.tone[1].tick_g(h, g2, SQRT_2).lp
                }
                _ => {
                    let h = v.tone[0].tick_g(y, g1, SQRT_2).hp;
                    h + v.tone[1].tick_g(h, g2, 1.0).bp
                }
            };
            // the wah, out of the path at Wah amt 0
            let y = if wah_on {
                let amt = from.wah_amt + (to.wah_amt - from.wah_amt) * t;
                let g = from.wah_g + (to.wah_g - from.wah_g) * t;
                let bp = v.wah.tick_g(y, g, WAH_K).bp;
                y + amt * (1.5 * bp - y)
            } else {
                y
            };
            let out = soft_limit(TONE_GAIN[tone] * y);
            *a = out;
            *b = out;
        }
        v.string.settle();
        v.thump_lp = flush(v.thump_lp);
        v.knock_lp = v.knock_lp.map(flush);
    }
}
