//! "Undertow": pitched surf. Each held note is a sea that sings at its pitch, wave after
//! wave: a dark swell grows, peaks at the crest where the pitch rings out, breaks into a
//! hiss of foam, and drags back over the pebbles with its pitch sinking, then calm.
//!
//! Per voice a wave clock runs a phase φ from 0 to 1 over one wave period (each wave
//! drawing its own length and height under Variance). From φ come four envelopes: the
//! height h, the foam, the backwash and the drag. Noise × h goes through a low-pass whose
//! cutoff follows h from Swell bright to Crest bright, then into 1 to 3 comb filters tuned
//! to the note (Voicing), whose feedback is Pitch × h, so the pitch rings out most at the
//! crest. The backwash's band-passed noise feeds the combs too, so its pitch sinks with
//! Drag. Foam is sparse impulses through a high-pass, scattered across Width.
//!
//! A released note jumps to the backwash, if it hasn't reached it, and no new wave
//! starts: it ends on a receding hiss, then reports finished once silent (D34). Voices
//! never interact; Stagger sets how far apart the notes of a chord break.

use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};

pub const VOICINGS: &[&str] = &["Root", "Octave", "Fifth", "Triad"];
/// Each voicing's combs, in semitones from the note.
const INTERVALS: [&[f32]; 4] = [&[0.0], &[0.0, 12.0], &[0.0, 7.0], &[0.0, 4.0, 7.0]];
const COMBS: usize = 3;

/// The crest sits at φ = CREST.0 + CREST.1 × Steepness.
const CREST: (f32, f32) = (0.35, 0.4);
/// After the crest, the height falls over this share of the rest of the wave at
/// Steepness 0, down to (1 − FALL_STEEP) of it at Steepness 1 (the crash).
const FALL_STEEP: f32 = 0.7;
/// The foam lasts this share of the period from the crest, rising over its first 5 %.
const FOAM_LEN: f32 = 0.15;
const FOAM_RISE: f32 = 0.05;
/// The backwash starts this far after the crest and runs to the end of the wave, rising
/// over its first 8 %. The drag eases in over its first 30 % and back over its last 30 %.
const BACK_AFTER: f32 = 0.05;
const BACK_RISE: f32 = 0.08;
const DRAG_EASE: f32 = 0.3;
/// The envelopes are smoothed (s): always, and on the jump to the backwash at release.
const SMOOTH: f32 = 0.01;
const RELEASE_SMOOTH: f32 = 0.05;
/// Variance 1: each wave's period is up to ±30 % off, its height up to 12 dB down.
const VAR_PERIOD: f32 = 0.3;
const VAR_HEIGHT_DB: f32 = 12.0;
/// Stagger 1 moves each key's first crest by this share of a period from the last key
/// (wrapped): every chord interval (3, 4, 5, 7, 8, 9 and 12 semitones) then breaks at
/// least 0.2 period apart; only neighbouring keys break close together.
const STAGGER_STEP: f32 = 0.0665;
/// The rush low-pass's damping, and how often (samples) the cutoffs are recomputed.
const RUSH_K: f32 = 1.3;
const SUB: usize = 8;
/// The combs: the highest feedback, the lowest tuning (lower notes ring an octave up),
/// and how much the backwash (at Backwash 1, while it drags) lifts the feedback where the
/// wave has fallen, so the sinking pitch is heard.
const COMB_MAX: f32 = 0.995;
const COMB_LOW_HZ: f32 = 20.0;
const BACK_RING: f32 = 0.85;
const LOOP_FLOOR: f32 = 3.0;
/// Foam: impulses per sample at Foam 1 and the foam envelope's peak (at 48 kHz), their
/// level, and the high-pass (Hz).
const FOAM_DENSITY: f32 = 0.15;
const FOAM_LEVEL: f32 = 1.0;
const FOAM_HZ: f32 = 3000.0;
/// Backwash: its band-pass falls from BACK_HZ.0 to BACK_HZ.1 (Hz) across the backwash.
const BACK_HZ: (f32, f32) = (2000.0, 500.0);
const BACK_K: f32 = 1.0;
const BACK_LEVEL: f32 = 1.4;
/// Output: the level, the DC blocker (Hz) and the silence a released voice ends under.
const OUT: f32 = 0.9;
const DC_HZ: f32 = 10.0;
const SILENT: f32 = 3.2e-5;
/// The scope: the wave's height, foam and backwash at this many points, then φ and the
/// smoothed height.
pub const SCOPE_POINTS: usize = 20;
pub const SCOPE_LEN: usize = 3 * SCOPE_POINTS + 2;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const PERIOD: usize = 0;
    pub const STEEP: usize = 1;
    pub const START: usize = 2;
    pub const VARIANCE: usize = 3;
    pub const STAGGER: usize = 4;
    pub const PITCH: usize = 5;
    pub const VOICING: usize = 6;
    pub const CREST: usize = 7;
    pub const SWELL: usize = 8;
    pub const FOAM: usize = 9;
    pub const BACKWASH: usize = 10;
    pub const DRAG: usize = 11;
    pub const CALM: usize = 12;
    pub const WIDTH: usize = 13;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "undertow",
    name: "Undertow",
    blurb: "Pitched surf: every note is a wave that swells, breaks into foam and drags back",
    macros: &[
        MacroSpec::new("period", "Wave period", (0.5, 20.0, 6.0), "s", MacroScale::Log).with_blurb("How long one wave takes, swell to calm"),
        MacroSpec::new("steep", "Steepness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("A gentle rolling swell, or a long rise and a sudden crash"),
        MacroSpec::new("start", "Start at", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Where in the wave a note begins: 0 is the swell, about 0.55 the crest"),
        MacroSpec::new("variance", "Variance", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much each wave's length and height differ from the last"),
        MacroSpec::new("stagger", "Stagger", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How far apart the notes of a chord break"),
        MacroSpec::new("pitch", "Pitch", (0.0, 1.0, 0.85), "%", MacroScale::Linear).with_blurb("How clearly the surf sings the note: just noise, or a ringing tone"),
        MacroSpec::new("voicing", "Voicing", (0.0, 3.0, 0.0), "", MacroScale::Choice(VOICINGS)).with_blurb("Which notes the surf rings at: the root, or with an octave, a fifth or a major triad"),
        MacroSpec::new("crest", "Crest bright", (500.0, 16_000.0, 7_000.0), "Hz", MacroScale::Log).with_blurb("How bright the wave is at its peak"),
        MacroSpec::new("swell", "Swell bright", (80.0, 4_000.0, 400.0), "Hz", MacroScale::Log).with_blurb("How dark the wave is when calm"),
        MacroSpec::new("foam", "Foam", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How much fine spray hisses when the wave breaks"),
        MacroSpec::new("backwash", "Backwash", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How loud the water dragging back is"),
        MacroSpec::new("drag", "Drag", (0.0, 100.0, 20.0), "ct", MacroScale::Linear).with_blurb("How far the pitch sinks while the water drags back"),
        MacroSpec::new("calm", "Calm level", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("How loud the sea is between waves: 0 is silence"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How far the spray and the rush spread in stereo"),
    ],
};

/// The wave's envelopes at phase `phi`: (height, foam, backwash, drag), for its
/// Steepness, Calm level and this wave's height.
pub fn shape(phi: f32, steep: f32, calm: f32, height: f32) -> [f32; 4] {
    let phi = phi.clamp(0.0, 1.0);
    let pc = CREST.0 + CREST.1 * steep;
    let rise = if phi < pc {
        let u = phi / pc;
        (0.5 - 0.5 * (PI * u).cos()).powf(1.0 + steep)
    } else {
        let fall = 1.0 - FALL_STEEP * steep;
        let v = ((phi - pc) / ((1.0 - pc) * fall)).min(1.0);
        0.5 + 0.5 * (PI * v).cos()
    };
    let h = calm + (height - calm) * rise;
    let foam = if phi >= pc && phi < pc + FOAM_LEN {
        let y = (phi - pc) / FOAM_LEN;
        (y / FOAM_RISE).min(1.0) * (1.0 - y) * (1.0 - y)
    } else {
        0.0
    };
    let (back, drag) = match backwash_progress(phi, steep) {
        Some(x) => {
            let ease = |t: f32| {
                let t = (t / DRAG_EASE).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            ((x / BACK_RISE).min(1.0) * (1.0 - x) * (1.0 - x), ease(x).min(ease(1.0 - x)))
        }
        None => (0.0, 0.0),
    };
    [h, foam, back, drag]
}

/// Where the backwash starts (φ).
fn backwash_start(steep: f32) -> f32 {
    CREST.0 + CREST.1 * steep + BACK_AFTER
}

/// How far through the backwash `phi` is (0..1), or `None` before it.
fn backwash_progress(phi: f32, steep: f32) -> Option<f32> {
    let bs = backwash_start(steep);
    (phi >= bs).then(|| ((phi - bs) / (1.0 - bs)).min(1.0))
}

fn xorshift(s: &mut u32) -> f32 {
    *s ^= *s << 13;
    *s ^= *s >> 17;
    *s ^= *s << 5;
    (*s as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// The phase delay (samples) of the one-pole low-pass `y += (1 − a)(x − y)` at `w` rad/sample.
fn one_pole_delay(a: f32, w: f32) -> f32 {
    (a * w.sin()).atan2(1.0 - a * w.cos()) / w
}

#[derive(Clone, Debug, Default)]
struct Voice {
    /// The wave phase, this wave's period factor and height, the waves started.
    phi: f32,
    period: f32,
    height: f32,
    waves: u32,
    released: bool,
    done: bool,
    /// The smoothed envelopes: height, foam, backwash, drag.
    env: [f32; 4],
    /// The last call's Steepness and Calm (for the scope), and the ramped note.
    steep: f32,
    calm: f32,
    note: f32,
    seed: u32,
    noise: [u32; 2],
    rush: [Svf; 2],
    back: [Svf; 2],
    foam: [Svf; 2],
    /// Per channel and comb: the loop low-pass state.
    loop_lp: [[f32; COMBS]; 2],
    write: usize,
    dc: [(f32, f32); 2],
    /// Recomputed every SUB samples: the rush and loop cutoffs, the comb delays.
    sub: usize,
    rush_g: f32,
    loop_a: f32,
    delay: [f32; COMBS],
    back_g: f32,
}

pub struct Undertow {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Comb lines: per slot, 2 channels × COMBS lines of `len` samples.
    lines: Vec<f32>,
    len: usize,
}

impl Default for Undertow {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), lines: Vec::new(), len: 0 }
    }
}

impl Undertow {
    /// A voice's wave phase (0..1) and its current wave's period (s), for tests.
    pub fn wave(&self, voice: usize, period: f32) -> (f32, f32) {
        let v = &self.voices[voice];
        (v.phi, period * v.period)
    }

    /// Draw the next wave's period factor and height.
    fn draw(v: &mut Voice, variance: f32) {
        let r1 = xorshift(&mut v.seed);
        let r2 = 0.5 + 0.5 * xorshift(&mut v.seed);
        v.period = 1.0 + VAR_PERIOD * variance * r1;
        v.height = 10f32.powf(-VAR_HEIGHT_DB * variance * r2 / 20.0);
        v.waves += 1;
    }
}

impl Instrument for Undertow {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.len = (sample_rate / COMB_LOW_HZ).ceil() as usize + 4;
        self.lines = vec![0.0; SLOTS * 2 * COMBS * self.len];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let steep = mac(m::STEEP);
        let calm = mac(m::CALM);
        let key = u32::from(ctx.key);
        let len = self.len;
        self.lines[voice * 2 * COMBS * len..(voice + 1) * 2 * COMBS * len].fill(0.0);
        let v = &mut self.voices[voice];
        *v = Voice {
            seed: 0x2545_F491 ^ (voice as u32 + 1).wrapping_mul(0x9E37_79B9) ^ key.wrapping_mul(0x85EB_CA6B) | 1,
            noise: [(0x1234_5677 ^ (voice as u32) << 8 ^ key).wrapping_mul(2_654_435_761) | 1, (0x7654_3211 ^ (voice as u32) << 8 ^ key).wrapping_mul(2_246_822_519) | 1],
            steep,
            calm,
            note: ctx.note,
            ..Voice::default()
        };
        // warm the seed up: nearby seeds give nearby first draws
        for _ in 0..4 {
            xorshift(&mut v.seed);
        }
        Self::draw(v, mac(m::VARIANCE));
        let stagger = mac(m::STAGGER) * (key as f32 * STAGGER_STEP).fract();
        v.phi = (mac(m::START) + stagger).fract();
        v.env = shape(v.phi, steep, calm, v.height);
        // the first call recomputes the cutoffs at once
        v.sub = 0;
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        if v.released {
            return;
        }
        v.released = true;
        let bs = backwash_start(v.steep);
        if v.phi < bs {
            v.phi = bs;
        }
    }

    fn finished(&self, voice: usize) -> bool {
        self.voices[voice].done
    }

    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        for k in 0..SCOPE_POINTS {
            let [h, foam, back, _] = shape(k as f32 / (SCOPE_POINTS - 1) as f32, v.steep, v.calm, v.height);
            out[k] = h;
            out[SCOPE_POINTS + k] = foam;
            out[2 * SCOPE_POINTS + k] = back;
        }
        out[3 * SCOPE_POINTS] = v.phi;
        out[3 * SCOPE_POINTS + 1] = v.env[0];
        SCOPE_LEN
    }

    #[allow(clippy::needless_range_loop)]
    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let n = l.len().min(r.len());
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let period = mac(m::PERIOD);
        let steep = mac(m::STEEP);
        let calm = mac(m::CALM);
        let variance = mac(m::VARIANCE);
        let pitch = mac(m::PITCH);
        let intervals = INTERVALS[(mac(m::VOICING).round().max(0.0) as usize).min(VOICINGS.len() - 1)];
        let combs = intervals.len();
        let crest = mac(m::CREST);
        let swell = mac(m::SWELL);
        let foam_amt = mac(m::FOAM);
        let back_amt = mac(m::BACKWASH);
        let drag_ct = mac(m::DRAG);
        let width = mac(m::WIDTH);
        let len = self.len;
        let lines = &mut self.lines[voice * 2 * COMBS * len..(voice + 1) * 2 * COMBS * len];
        let v = &mut self.voices[voice];
        v.steep = steep;
        v.calm = calm;
        let smooth = 1.0 - (-1.0 / (SMOOTH * sr)).exp();
        let smooth_rel = 1.0 - (-1.0 / (RELEASE_SMOOTH * sr)).exp();
        let dc = (-TAU * DC_HZ / sr).exp();
        let foam_p = FOAM_DENSITY * (48_000.0 / sr) * foam_amt;
        let foam_g = prewarp(FOAM_HZ.min(0.45 * sr), sr);
        let comb_norm = 1.0 / (combs as f32).sqrt();
        let (note0, note1) = (v.note, ctx.note);
        v.note = note1;
        let mut loudest = 0.0f32;
        for i in 0..n {
            // the wave clock
            if !v.released || v.phi < 1.0 {
                v.phi += 1.0 / (period * v.period * sr);
            }
            if v.phi >= 1.0 {
                if v.released {
                    v.phi = 1.0;
                } else {
                    v.phi -= 1.0;
                    Self::draw(v, variance);
                }
            }
            let mut target = shape(v.phi, steep, calm, v.height);
            if v.released {
                target[1] = 0.0;
                if v.phi >= 1.0 {
                    target = [0.0; 4];
                }
            }
            let a = if v.released { smooth_rel } else { smooth };
            for (e, t) in v.env.iter_mut().zip(target) {
                *e += a * (t - *e);
            }
            let [h, foam, back, drag] = v.env;
            // every SUB samples: the cutoffs and the comb tuning
            if v.sub == 0 {
                let t = (i as f32 + 0.5) / n as f32;
                let note = note0 + (note1 - note0) * t;
                let hn = ((h - calm) / (1.0 - calm).max(1e-3)).clamp(0.0, 1.0);
                let cutoff = (swell * (crest / swell).powf(hn)).min(0.45 * sr);
                v.rush_g = prewarp(cutoff, sr);
                let bx = backwash_progress(v.phi, steep).unwrap_or(0.0);
                v.back_g = prewarp(BACK_HZ.0 * (BACK_HZ.1 / BACK_HZ.0).powf(bx), sr);
                let sink = (-drag_ct * drag / 1200.0).exp2();
                // the loop low-pass follows the cutoff, but never below LOOP_FLOOR × the
                // note, so the pitch still rings while the sea is dark
                let loop_hz = cutoff.max(LOOP_FLOOR * note_hz(note)).min(0.45 * sr);
                v.loop_a = (-TAU * loop_hz / sr).exp();
                for (c, iv) in intervals.iter().enumerate() {
                    let mut hz = note_hz(note + iv) * sink;
                    while hz < COMB_LOW_HZ {
                        hz *= 2.0;
                    }
                    let hz = hz.min(0.45 * sr);
                    let w = TAU * hz / sr;
                    v.delay[c] = (sr / hz - one_pole_delay(v.loop_a, w)).clamp(1.0, (len - 3) as f32);
                }
            }
            v.sub = (v.sub + 1) % SUB;
            // the comb feedback: Pitch × the wave (plus the backwash's ring), through a
            // fourth root, so a high Pitch rings sharp at the crest and still faintly in
            // the calm
            let ring = (pitch * (h + BACK_RING * back_amt * drag * (1.0 - h))).clamp(0.0, 1.0);
            let g = ring.sqrt().sqrt().min(COMB_MAX);
            let norm = (1.0 - g * g).sqrt() * comb_norm;
            // foam: one impulse, panned within Width
            let mut spray = [0.0f32; 2];
            if foam > 0.0 && 0.5 + 0.5 * xorshift(&mut v.seed) < foam_p * foam {
                let amp = FOAM_LEVEL * v.height * (0.3 + 0.35 * (1.0 + xorshift(&mut v.seed)));
                let pan = (width * xorshift(&mut v.seed) + 1.0) * 0.25 * PI;
                let sign = if xorshift(&mut v.seed) < 0.0 { -1.0 } else { 1.0 };
                spray = [sign * amp * pan.cos(), sign * amp * pan.sin()];
            }
            let w = v.write;
            let mut out = [0.0f32; 2];
            for ch in 0..2 {
                let noise = xorshift(&mut v.noise[ch]);
                let noise2 = xorshift(&mut v.noise[ch]);
                let rush = v.rush[ch].tick_g(noise * h, v.rush_g, RUSH_K).lp;
                let wash = BACK_LEVEL * back_amt * v.back[ch].tick_g(noise2 * back, v.back_g, BACK_K).bp;
                let x = rush + wash;
                let mut sum = 0.0;
                for c in 0..combs {
                    let line = &mut lines[(ch * COMBS + c) * len..(ch * COMBS + c + 1) * len];
                    let pos = w as f32 - v.delay[c] + len as f32;
                    let i0 = pos as usize;
                    let frac = pos - i0 as f32;
                    let (s0, s1) = (line[i0 % len], line[(i0 + 1) % len]);
                    let read = s0 + (s1 - s0) * frac;
                    let lp = &mut v.loop_lp[ch][c];
                    *lp = read + v.loop_a * (*lp - read);
                    let y = x + g * *lp;
                    line[w] = y;
                    sum += y;
                }
                let y = sum * norm + v.foam[ch].tick_g(spray[ch], foam_g, 1.4).hp;
                let y = OUT * y;
                let blocked = y - v.dc[ch].0 + dc * v.dc[ch].1;
                v.dc[ch] = (y, flush(blocked));
                out[ch] = blocked;
            }
            v.write = (w + 1) % len;
            // Width: from mono (0) to the two decorrelated sides (1)
            let (mid, side) = (0.5 * (out[0] + out[1]), 0.5 * (out[0] - out[1]) * width);
            l[i] = soft_limit(mid + side);
            r[i] = soft_limit(mid - side);
            loudest = loudest.max(l[i].abs()).max(r[i].abs());
        }
        for ch in 0..2 {
            for c in 0..COMBS {
                v.loop_lp[ch][c] = flush(v.loop_lp[ch][c]);
            }
        }
        if v.released && v.phi >= 1.0 && loudest < SILENT {
            v.done = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wave_rises_to_its_crest_then_falls_back_to_calm() {
        for steep in [0.0, 0.5, 1.0] {
            let pc = CREST.0 + CREST.1 * steep;
            assert!((shape(0.0, steep, 0.1, 1.0)[0] - 0.1).abs() < 1e-6);
            assert!((shape(pc, steep, 0.1, 1.0)[0] - 1.0).abs() < 1e-6);
            assert!((shape(1.0, steep, 0.1, 1.0)[0] - 0.1).abs() < 1e-6);
        }
    }

    #[test]
    fn foam_follows_the_crest_and_backwash_follows_the_foam() {
        let s = shape(0.57, 0.5, 0.1, 1.0);
        assert!(s[1] > 0.5 && s[2] == 0.0, "{s:?}");
        let s = shape(0.8, 0.5, 0.1, 1.0);
        assert!(s[1] == 0.0 && s[2] > 0.1 && s[3] == 1.0, "{s:?}");
        let s = shape(0.3, 0.5, 0.1, 1.0);
        assert!(s[1] == 0.0 && s[2] == 0.0 && s[3] == 0.0, "{s:?}");
    }

    #[test]
    fn the_loop_filter_delay_is_small_at_low_frequencies() {
        let d = one_pole_delay(0.4, 0.01);
        assert!((d - 0.4 / 0.6).abs() < 1e-3, "{d}");
    }
}
