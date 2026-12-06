//! "Huddle": oscillators that start apart and pull each other into one tone, like
//! fireflies falling into step. Each note is 2 to 16 oscillators at natural frequencies
//! spread across ±Spread cents around the note, coupled through their mean field (the
//! Kuramoto model):
//!
//! dθᵢ/dt = ωᵢ + K · r · sin(ψ − θᵢ) + noise, where r e^{iψ} = mean e^{iθⱼ}.
//!
//! A group locks only once K passes its threshold K_L, which this engine computes
//! exactly for each note's own frequencies (from the locked state's self-consistency,
//! r = mean √(1 − (Δωᵢ / K r)²)). A fixed K would lock any wide cluster within a few of
//! its own beat periods, so the coupling grows instead, geometrically, from a weak pull
//! to a strong one: on the way up, neighbours clump into groups, and when K crosses
//! K_L the groups snap into one tone. Sync sets the journey: below half the coupling
//! settles under K_L (they never lock, and beat more slowly the higher it is); above
//! half it crosses K_L at a lock time from 10 s down to 50 ms, the same in seconds on
//! every note.
//!
//! The offsets are laid out evenly in cents, jittered, then scaled so their mean
//! *frequency* is the note: a locked group runs at its members' mean frequency, so the
//! lock lands on the note at any Spread.

use crate::dsp::{blep, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The most oscillators a note.
pub const MAX: usize = 16;
/// The coupling's climb: it doubles every `RISE` × T, crossing K_L at `CROSS` × T, from
/// a weak start to at most `TOP` × K_L.
const RISE: f32 = 0.2;
pub const CROSS: f32 = 0.85;
const TOP: f32 = 6.0;
/// The excess past the crossing, × 1/T (rad/s).
const EXCESS: f32 = 800.0;
/// Below half, the coupling settles at 2 × Sync × this × K_L over `SETTLE` s.
const UNDER: f32 = 0.95;
const SETTLE: f32 = 1.0;
/// Lock times at Sync 0.5 and 1 (s).
const SLOWEST: f32 = 10.0;
const FASTEST: f32 = 0.05;
/// Phase noise: a diffusion of Noise × this × K_L (rad²/s): set by the group's own
/// threshold, not the growing coupling, so a locked group's pitch never wanders.
const NOISE: f32 = 0.2;
/// Let go weakens the coupling over this long after release (s).
const LET_GO: f32 = 0.05;
/// The output gain.
const OUT: f32 = 0.8;
/// A scattered start's r, drawn again outside this.
const SCATTER: (f32, f32) = (0.2, 0.4);

pub const SHAPES: &[&str] = &["Sine", "Triangle", "Saw", "Pulse"];
pub const STARTS: &[&str] = &["Scattered", "Together"];

mod m {
    pub const SHAPE: usize = 0;
    pub const COUNT: usize = 1;
    pub const SPREAD: usize = 2;
    pub const SYNC: usize = 3;
    pub const START: usize = 4;
    pub const JITTER: usize = 5;
    pub const NOISE: usize = 6;
    pub const LET_GO: usize = 7;
    pub const SWELL: usize = 8;
    pub const WIDTH: usize = 9;
    pub const TONE: usize = 10;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "huddle",
    name: "Huddle",
    blurb: "Oscillators that start apart and pull each other into one tone, like fireflies falling into step",
    macros: &[
        MacroSpec::new("shape", "Shape", (0.0, 3.0, 2.0), "", MacroScale::Choice(SHAPES)).with_blurb("Each oscillator's waveform"),
        MacroSpec::new("count", "Oscillators", (2.0, 16.0, 8.0), "", MacroScale::Int).with_blurb("How many oscillators huddle per note (read at note start)"),
        MacroSpec::new("spread", "Spread", (1.0, 1200.0, 150.0), "ct", MacroScale::Log).with_blurb("How far apart they start in pitch (read at note start)"),
        MacroSpec::new("sync", "Sync", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("Below half they keep beating; above half they lock, faster as you turn it up"),
        MacroSpec::new("start", "Start", (0.0, 1.0, 0.0), "", MacroScale::Choice(STARTS)).with_blurb("Random start phases, or all in step (read at note start)"),
        MacroSpec::new("jitter", "Jitter", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How unevenly they are spread: an even comb or a random cluster (read at note start)"),
        MacroSpec::new("noise", "Noise", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("Restlessness that keeps the lock alive or breaks it"),
        MacroSpec::new("let_go", "Let go", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("How much they drift apart once the key is released"),
        MacroSpec::new("swell", "Swell", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much louder the tone gets as it locks"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How far the oscillators spread in stereo before they lock"),
        MacroSpec::new("tone", "Tone", (200.0, 16_000.0, 8000.0), "Hz", MacroScale::Log).with_blurb("A gentle low-pass on the output"),
    ],
};

/// sin(2πx) for x in cycles, to about 1e-6 (a 9th-order odd polynomial on a quarter).
#[inline]
fn sin_cycles(x: f32) -> f32 {
    let mut x = x - x.round();
    if x > 0.25 {
        x = 0.5 - x;
    } else if x < -0.25 {
        x = -0.5 - x;
    }
    let y = TAU * x;
    let y2 = y * y;
    y * (1.0 + y2 * (-1.0 / 6.0 + y2 * (1.0 / 120.0 + y2 * (-1.0 / 5040.0 + y2 / 362_880.0))))
}

/// The lock threshold K_L (in units of the largest |Δω|) of offsets `d` (mean zero, the
/// largest |d| is 1): the least K with a locked state, min over u ≥ 1 of u / R(u), where
/// R(u) = mean √(1 − (dᵢ / u)²). A golden-section search on u in [1, 4].
pub fn threshold(d: &[f32]) -> f32 {
    let f = |u: f32| u / (d.iter().map(|&x| (1.0 - (x / u).powi(2)).max(0.0).sqrt()).sum::<f32>() / d.len() as f32).max(1e-6);
    let g = 0.618_034_f32;
    let (mut a, mut b) = (1.0f32, 4.0f32);
    let (mut c, mut e) = (b - g * (b - a), a + g * (b - a));
    let (mut fc, mut fe) = (f(c), f(e));
    for _ in 0..40 {
        if fc < fe {
            b = e;
            e = c;
            fe = fc;
            c = b - g * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = e;
            fc = fe;
            e = a + g * (b - a);
            fe = f(e);
        }
    }
    f(0.5 * (a + b)).min(f(1.0))
}

#[derive(Clone, Copy)]
struct Voice {
    n: usize,
    shape: usize,
    /// Each oscillator's frequency over the note's (mean 1), its phase (cycles) and its
    /// phase advance over the last call (cycles).
    ratio: [f32; MAX],
    phase: [f32; MAX],
    advance: [f32; MAX],
    /// The largest |ratio − 1| and the threshold in units of it.
    half: f32,
    kl: f32,
    rng: u32,
    /// Seconds since the note started, and since release.
    t: f32,
    released: bool,
    since: f32,
    /// The order parameter now and smoothed (for Swell), and the last call's K (rad/s).
    r: f32,
    r_smooth: f32,
    k: f32,
    width: f32,
    fresh: bool,
    tone: [f32; 2],
    /// The last call's frequency range across the oscillators (Hz).
    range: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            n: 2,
            shape: 0,
            ratio: [1.0; MAX],
            phase: [0.0; MAX],
            advance: [0.0; MAX],
            half: 0.0,
            kl: 1.0,
            rng: 1,
            t: 0.0,
            released: false,
            since: 0.0,
            r: 0.0,
            r_smooth: 0.0,
            k: 0.0,
            width: 0.0,
            fresh: true,
            tone: [0.0; 2],
            range: 0.0,
        }
    }
}

impl Voice {
    fn next(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Uniform in [0, 1).
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }

    /// Uniform in [−1, 1).
    fn bipolar(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// The order parameter r of `phases` (cycles).
fn order(phases: &[f32]) -> f32 {
    let (c, s) = phases.iter().fold((0.0f32, 0.0f32), |(c, s), &p| (c + sin_cycles(p + 0.25), s + sin_cycles(p)));
    (c * c + s * s).sqrt() / phases.len() as f32
}

/// The lock time (s) at Sync `sync` (0.5 to 1).
pub fn lock_time(sync: f32) -> f32 {
    SLOWEST * (FASTEST / SLOWEST).powf(((sync - 0.5) / 0.5).clamp(0.0, 1.0))
}

/// The coupling K (rad/s) at `t` s into the note, for Sync `sync`, a threshold `kl` (rad/s).
/// Below half it settles under K_L. Above, it climbs geometrically to cross K_L at
/// `CROSS` × T; past that, an absolute excess grows too. A wide group locks as K crosses
/// K_L, but a narrow one (a slow beat) would take many of its own beat periods: the
/// excess, `EXCESS` / T, pulls any group in by about T.
fn coupling(sync: f32, t: f32, kl: f32) -> f32 {
    if sync < 0.5 {
        let target = 2.0 * sync * UNDER;
        return kl * target * (1.0 - (-t / (0.25 * SETTLE)).exp());
    }
    let lock = lock_time(sync);
    let x = (t - CROSS * lock) / (RISE * lock);
    let grown = kl * x.min(TOP.log2()).exp2();
    if x <= 0.0 {
        grown
    } else {
        grown + EXCESS / lock * (x.min(6.0).exp2() - 1.0)
    }
}

pub struct Huddle {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Huddle {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

impl Huddle {
    /// `voice`'s order parameter r (0: scattered, 1: one phase) after the last call.
    pub fn order(&self, voice: usize) -> f32 {
        self.voices[voice].r
    }

    /// The spread of `voice`'s oscillators' frequencies over the last call (Hz): 0 once
    /// they are locked.
    pub fn range_hz(&self, voice: usize) -> f32 {
        self.voices[voice].range
    }

    /// `voice`'s natural frequencies (Hz) at `f0`.
    pub fn naturals(&self, voice: usize, f0: f32) -> Vec<f32> {
        let v = &self.voices[voice];
        v.ratio[..v.n].iter().map(|&q| q * f0).collect()
    }
}

impl Instrument for Huddle {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let n = (mac(m::COUNT).round() as usize).clamp(2, MAX);
        let spread = mac(m::SPREAD).clamp(0.1, 2400.0);
        let jitter = mac(m::JITTER).clamp(0.0, 1.0);
        let together = mac(m::START) >= 0.5;
        let mut v = Voice {
            n,
            shape: (mac(m::SHAPE).round() as usize).min(SHAPES.len() - 1),
            rng: (0x9E37_79B9 ^ (voice as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ (u32::from(ctx.key) + 1).wrapping_mul(0xC2B2_AE35)) | 1,
            ..Voice::default()
        };
        // even in cents across ±Spread/2, jittered by up to half a step
        let step = spread / (n - 1) as f32;
        for i in 0..n {
            let c = -0.5 * spread + step * i as f32 + jitter * 0.5 * step * v.bipolar();
            v.ratio[i] = (c / 1200.0).exp2();
        }
        // the mean frequency is the note: a locked group runs at it
        let mean = v.ratio[..n].iter().sum::<f32>() / n as f32;
        for q in &mut v.ratio[..n] {
            *q /= mean;
        }
        v.half = v.ratio[..n].iter().fold(0.0f32, |m, &q| m.max((q - 1.0).abs())).max(1e-6);
        let mut d = [0.0f32; MAX];
        for (x, &q) in d.iter_mut().zip(&v.ratio[..n]) {
            *x = (q - 1.0) / v.half;
        }
        v.kl = threshold(&d[..n]);
        // Scattered: random phases, drawn again (a few times at most) until r is a
        // typical scatter, neither clumped by chance nor cancelling into a quiet start
        for _ in 0..16 {
            for i in 0..n {
                v.phase[i] = if together { 0.0 } else { v.unit() };
            }
            let r = order(&v.phase[..n]);
            if together || (SCATTER.0..=SCATTER.1).contains(&r) {
                break;
            }
        }
        v.r = order(&v.phase[..n]);
        v.r_smooth = v.r;
        self.voices[voice] = v;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let len = l.len().min(r.len());
        if len == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let dt = 1.0 / sr;
        let sync = mac(m::SYNC).clamp(0.0, 1.0);
        let noise = mac(m::NOISE).clamp(0.0, 1.0);
        let let_go = mac(m::LET_GO).clamp(0.0, 1.0);
        let swell = mac(m::SWELL).clamp(0.0, 1.0);
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let tone_a = 1.0 - (-TAU * mac(m::TONE).min(0.45 * sr) / sr).exp();
        let f0 = note_hz(ctx.note);
        let v = &mut self.voices[voice];
        let n = v.n;
        // the coupling at the end of this call, in rad/s (K Δt stays under a half)
        let t_end = v.t + len as f32 * dt;
        let s = TAU * f0 * v.half;
        let mut k1 = coupling(sync, t_end, v.kl * s);
        if v.released {
            k1 *= 1.0 - let_go * (v.since / LET_GO).min(1.0);
        }
        let k1 = k1.min(0.5 * sr);
        let kl = v.kl * s;
        if v.fresh {
            v.k = coupling(sync, 0.0, v.kl * s);
            v.width = width;
        }
        let (k0, w0) = (v.k, v.width);
        v.fresh = false;
        // pan gains (equal power, from their place in the spread), ramped with Width
        let place = |i: usize| 2.0 * i as f32 / (n - 1) as f32 - 1.0;
        let r_c = 1.0 - (-dt / 0.02).exp();
        let n_inv = 1.0 / n as f32;
        let floor = n_inv.sqrt();
        for a in &mut v.advance[..n] {
            *a = 0.0;
        }
        for j in 0..len {
            let u = (j + 1) as f32 / len as f32;
            let k = k0 + (k1 - k0) * u;
            let wd = w0 + (width - w0) * u;
            // the mean field
            let (mut cs, mut sn) = (0.0f32, 0.0f32);
            let mut sins = [0.0f32; MAX];
            let mut coss = [0.0f32; MAX];
            for i in 0..n {
                sins[i] = sin_cycles(v.phase[i]);
                coss[i] = sin_cycles(v.phase[i] + 0.25);
                cs += coss[i];
                sn += sins[i];
            }
            cs *= n_inv;
            sn *= n_inv;
            v.r = (cs * cs + sn * sn).sqrt();
            v.r_smooth += r_c * (v.r - v.r_smooth);
            let pull = k / TAU * dt;
            let jolt = (noise * NOISE * kl * dt).sqrt() * 3f32.sqrt() / TAU;
            let (mut ol, mut or) = (0.0f32, 0.0f32);
            for i in 0..n {
                // r sin(ψ − θ) = S cos θ − C sin θ
                let step = (f0 * v.ratio[i] * dt + pull * (sn * coss[i] - cs * sins[i]) + jolt * v.bipolar()).clamp(-0.49, 0.49);
                let ph = v.phase[i];
                let wave = match v.shape {
                    0 => sins[i],
                    1 => {
                        let x = (ph + 0.25).fract();
                        1.0 - 4.0 * (x - 0.5).abs()
                    }
                    2 => blep::saw(ph, step.abs().max(1e-6)),
                    _ => blep::pulse(ph, step.abs().max(1e-6), 0.3),
                };
                let p = place(i) * wd;
                let (gl, gr) = ((0.5 * (1.0 - p)).sqrt(), (0.5 * (1.0 + p)).sqrt());
                ol += wave * gl;
                or += wave * gr;
                let next = ph + step;
                v.phase[i] = next - next.floor();
                v.advance[i] += step;
            }
            // Swell 1 keeps the lock's natural rise; Swell 0 holds the level even
            let norm = n as f32 * ((1.0 - swell) * v.r_smooth.max(floor) + swell);
            let g = OUT * std::f32::consts::SQRT_2 / norm;
            v.tone[0] += tone_a * (ol * g - v.tone[0]);
            v.tone[1] += tone_a * (or * g - v.tone[1]);
            l[j] = soft_limit(v.tone[0]);
            r[j] = soft_limit(v.tone[1]);
        }
        let (lo, hi) = v.advance[..n].iter().fold((f32::MAX, f32::MIN), |(lo, hi), &a| (lo.min(a), hi.max(a)));
        v.range = (hi - lo) * sr / len as f32;
        v.t = t_end;
        if v.released {
            v.since += len as f32 * dt;
        }
        v.k = k1;
        v.width = width;
        for t in &mut v.tone {
            if t.abs() < 1e-20 {
                *t = 0.0;
            }
        }
    }

    /// The group: [r, count], then each oscillator's phase (0..1).
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        out[0] = v.r;
        out[1] = v.n as f32;
        out[2..2 + v.n].copy_from_slice(&v.phase[..v.n]);
        2 + v.n
    }
}
