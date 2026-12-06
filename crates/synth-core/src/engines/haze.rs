//! "Haze": harmonics made of filtered noise. Each note is up to 32 narrow bands of noise
//! centred exactly on its harmonics, and Bandwidth moves the whole row from pure sine
//! partials (0) through a living flutter and breath to coloured wind (1), where the bands
//! touch and the spectrum fills in.
//!
//! Each band is an I/Q pair, not a resonant filter: two low-passed noises i and q (two
//! cascaded one-poles each, fed so their output has unit RMS at any cutoff) modulate the
//! partial's carrier, `(c + n·i)·cos φ − n·q·sin φ`. That is a band-pass on noise with an
//! exact centre and a width down to a fraction of a hertz. The carrier weight `c = cos x`
//! and the noise weight `n = sin x / √2`, with `x = π/2 · min(b / 0.6, 1)`, keep the
//! band's power the same at every Bandwidth, so the move from tone to noise never jumps
//! in level. Focus spotlights some partials, louder and clearer; Onset haze adds breath
//! at the start that clears over Settle. The right channel crossfades with Width to the
//! quadrature form `(c + n·i)·sin φ + n·q·cos φ`, whose noise is independent of the left.

use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_2, SQRT_2, TAU};

/// The most partials a note has.
pub const MAX: usize = 32;
/// Partials the backdrop shows.
const SHOWN: usize = 31;
/// The output gain: one partial at Bandwidth 1 is near-Gaussian noise, whose peaks
/// reach 4 to 4.5 times its RMS.
const OUT: f32 = 0.3;
/// The note's fade-in (samples): its noise starts mid-swing.
const FADE: u64 = 64;

mod m {
    pub const BANDWIDTH: usize = 0;
    pub const PARTIALS: usize = 1;
    pub const TILT: usize = 2;
    pub const ODDEVEN: usize = 3;
    pub const FOCUS_AT: usize = 4;
    pub const FOCUS_WIDTH: usize = 5;
    pub const FOCUS_AMT: usize = 6;
    pub const ONSET: usize = 7;
    pub const SETTLE: usize = 8;
    pub const WIDTH: usize = 9;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "haze",
    name: "Haze",
    blurb: "Harmonics made of filtered noise: one knob goes from pure tone to breath to wind",
    macros: &[
        MacroSpec::new("bandwidth", "Bandwidth", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Pure tone, then breath, then wind"),
        MacroSpec::new("partials", "Partials", (1.0, 32.0, 16.0), "", MacroScale::Int).with_blurb("How many harmonics"),
        MacroSpec::new("tilt", "Tilt", (0.0, 3.0, 1.0), "", MacroScale::Linear).with_blurb("The slope of the spectrum: bright to dark"),
        MacroSpec::new("oddeven", "Odd/Even", (-1.0, 1.0, 0.0), "", MacroScale::Linear).with_blurb("Odd harmonics only (hollow), both, or even only"),
        MacroSpec::new("focusat", "Focus at", (1.0, 32.0, 1.0), "", MacroScale::Linear).with_blurb("Which harmonic the spotlight is on"),
        MacroSpec::new("focuswidth", "Focus width", (0.5, 16.0, 2.0), "", MacroScale::Log).with_blurb("How many harmonics the spotlight covers"),
        MacroSpec::new("focusamt", "Focus amt", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("How much the spotlight stands out, clear and loud, from the haze"),
        MacroSpec::new("onset", "Onset haze", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Extra breath at the start of each note"),
        MacroSpec::new("settle", "Settle", (0.01, 5.0, 0.3), "s", MacroScale::Log).with_blurb("How long the onset breath takes to clear"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Stereo: the noise in left and right becomes independent"),
    ],
};

/// The carrier and noise weights for bandwidth `b`: equal power at every `b`.
pub fn mix(b: f32) -> (f32, f32) {
    let x = FRAC_PI_2 * (b / 0.6).clamp(0.0, 1.0);
    (x.cos(), x.sin() / SQRT_2)
}

/// A band's −3 dB width in Hz, at bandwidth `b`, on note `f0`.
pub fn band_width(b: f32, f0: f32) -> f32 {
    f0 * 10f32.powf(-3.0 + 3.0 * b.clamp(0.0, 1.0))
}

/// The one-pole coefficient whose two-pole cascade, as the I/Q low-pass, gives a band
/// `w` Hz wide at −3 dB, and the input gain that keeps its output at unit RMS for
/// unit-variance input.
fn lowpass(w: f32, sr: f32) -> (f32, f32) {
    // the cascade is −3 dB where each one-pole is −1.5 dB: at √(√2 − 1) of its corner;
    // the band is twice the low-pass's width
    // (floored: a note far below the keyboard makes a band too narrow for f32)
    let corner = (0.5 * w / (SQRT_2 - 1.0).sqrt()).clamp(1e-3, 0.2 * sr);
    let a = -(-TAU * corner / sr).exp_m1();
    let p = 1.0 - a;
    // a⁴(1 + p²)/(1 − p²)³ with 1 − p² = a(2 − a), which doesn't cancel when a is tiny
    let var = a * (1.0 + p * p) / (2.0 - a).powi(3);
    (a, 1.0 / var.sqrt())
}

#[derive(Clone, Copy)]
struct Band {
    /// The carrier's phase as a unit vector, rotated per sample. It starts at −90°, so
    /// the left carrier `cos φ` starts at 0 and the note doesn't click.
    c: f32,
    s: f32,
    i1: f32,
    i2: f32,
    q1: f32,
    q2: f32,
    rng: u32,
    /// Carrier and noise amplitudes at the end of the last call (ramped from).
    cw: f32,
    nw: f32,
    /// For the backdrop: its level and its bandwidth (0..1).
    level: f32,
    b: f32,
}

impl Default for Band {
    fn default() -> Self {
        Self { c: 0.0, s: -1.0, i1: 0.0, i2: 0.0, q1: 0.0, q2: 0.0, rng: 1, cw: 0.0, nw: 0.0, level: 0.0, b: 0.0 }
    }
}

#[derive(Clone, Copy)]
struct Voice {
    bands: [Band; MAX],
    /// Samples since the note started (the onset haze clears from it).
    age: u64,
    width: f32,
    count: usize,
    fresh: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self { bands: [Band::default(); MAX], age: 0, width: 0.0, count: 0, fresh: true }
    }
}

#[inline]
fn noise(rng: &mut u32) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    // uniform in −1..1 is variance 1/3: scaled to unit variance
    ((*rng >> 8) as f32 / 8_388_608.0 - 1.0) * 1.732_050_8
}

pub struct Haze {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Haze {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

impl Instrument for Haze {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mut v = Voice::default();
        for (k, band) in v.bands.iter_mut().enumerate() {
            let seed = 0x9E37_79B9u32 ^ (voice as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ (u32::from(ctx.key) + 1).wrapping_mul(0xC2B2_AE35) ^ (k as u32 + 1).wrapping_mul(0x27D4_EB2F);
            band.rng = seed | 1;
            // the noise starts at its steady level, not from rest: a narrow band's filters
            // would take seconds to fill (the note fades in over FADE instead)
            let mut draw = || 0.5 * (noise(&mut band.rng) + noise(&mut band.rng) + noise(&mut band.rng) + noise(&mut band.rng));
            let (i, q) = (draw(), draw());
            band.i1 = i;
            band.i2 = i;
            band.q1 = q;
            band.q2 = q;
        }
        self.voices[voice] = v;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let f0 = note_hz(ctx.note);
        let b0 = mac(m::BANDWIDTH).clamp(0.0, 1.0);
        let count = (mac(m::PARTIALS).round() as usize).clamp(1, MAX);
        let tilt = mac(m::TILT).max(0.0);
        let oe = mac(m::ODDEVEN).clamp(-1.0, 1.0);
        let (at, fw, fa) = (mac(m::FOCUS_AT), mac(m::FOCUS_WIDTH).max(0.1), mac(m::FOCUS_AMT).clamp(0.0, 1.0));
        let v = &mut self.voices[voice];
        let onset = mac(m::ONSET).clamp(0.0, 1.0) * 0.5 * (-(v.age as f32 / sr) / mac(m::SETTLE).max(0.001)).exp();
        let width_to = mac(m::WIDTH).clamp(0.0, 1.0);
        // the right side's quadrature carrier starts at its peak: Width grows in over 10 ms
        // at the note's start so it doesn't click
        let width_to = if width_to > v.width { (v.width + n as f32 / (0.01 * sr)).min(width_to) } else { width_to };
        // the levels, and their normalisation over the audible partials
        let mut level = [0.0f32; MAX];
        let mut bw = [0.0f32; MAX];
        let mut power = 0.0;
        for k in 0..count {
            let h = (k + 1) as f32;
            let s = (-0.5 * ((h - at) / fw).powi(2)).exp();
            let b = ((b0 + onset) * (1.0 - fa * s)).clamp(0.0, 1.0);
            let w = band_width(b, f0);
            if h * f0 + 0.5 * w > 0.45 * sr {
                break;
            }
            let parity = if (k + 1) % 2 == 1 { (1.0 - oe).min(1.0) } else { (1.0 + oe).min(1.0) };
            let lv = h.powf(-tilt) * parity * ((1.0 - fa) + fa * s);
            if lv > 1.6e-5 {
                level[k] = lv;
                bw[k] = b;
                power += lv * lv;
            }
        }
        let norm = if power > 0.0 { OUT / power.sqrt() } else { 0.0 };
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        let inv = 1.0 / n as f32;
        let (w0, w1) = (v.width, width_to);
        let fresh = v.fresh;
        // per band, this call's targets
        let mut cw = [0.0f32; MAX];
        let mut nw = [0.0f32; MAX];
        let mut live = 0;
        for k in 0..MAX {
            let band = &mut v.bands[k];
            let lv = level[k] * norm;
            if lv > 0.0 {
                let (c, nn) = mix(bw[k]);
                cw[k] = c * lv;
                nw[k] = nn * lv;
            }
            band.level = level[k];
            band.b = bw[k];
            if fresh {
                band.cw = cw[k];
                band.nw = nw[k];
            }
            if cw[k] != 0.0 || nw[k] != 0.0 || band.cw != 0.0 || band.nw != 0.0 {
                live = k + 1;
            }
        }
        // the bands run eight at a time, side by side, so the sample loop vectorises
        const LANES: usize = 8;
        let blocks = live.div_ceil(LANES);
        for blk in 0..blocks {
            let base = blk * LANES;
            let mut st = [[0.0f32; LANES]; 6];
            let mut rng = [0u32; LANES];
            let (mut a, mut g, mut rc, mut rs) = ([0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES]);
            let (mut c_, mut n_, mut dc, mut dn) = ([0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES]);
            for t in 0..LANES {
                let k = base + t;
                let band = &v.bands[k];
                st[0][t] = band.c;
                st[1][t] = band.s;
                st[2][t] = band.i1;
                st[3][t] = band.i2;
                st[4][t] = band.q1;
                st[5][t] = band.q2;
                rng[t] = band.rng;
                let (aa, gg) = lowpass(band_width(bw[k], f0), sr);
                a[t] = aa;
                g[t] = gg * 1.732_050_8 / 8_388_608.0;
                let th = TAU * (k + 1) as f32 * f0 / sr;
                let (sn, cs) = th.min(std::f32::consts::PI).sin_cos();
                rc[t] = cs;
                rs[t] = sn;
                c_[t] = band.cw;
                n_[t] = band.nw;
                dc[t] = (cw[k] - band.cw) * inv;
                dn[t] = (nw[k] - band.nw) * inv;
            }
            let [mut pc, mut ps, mut i1, mut i2, mut q1, mut q2] = st;
            let dw = (w1 - w0) * inv;
            let mut wd = w0;
            for j in 0..n {
                wd += dw;
                let mut left = [0.0f32; LANES];
                let mut quad = [0.0f32; LANES];
                for t in 0..LANES {
                    c_[t] += dc[t];
                    n_[t] += dn[t];
                    // two noises from one draw: the high and the low 16 bits
                    let mut x = rng[t];
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    rng[t] = x;
                    let xi = ((x >> 16) as f32 - 32_767.5) * 256.0 * g[t];
                    let xq = ((x & 0xffff) as f32 - 32_767.5) * 256.0 * g[t];
                    i1[t] += a[t] * (xi - i1[t]);
                    i2[t] += a[t] * (i1[t] - i2[t]);
                    q1[t] += a[t] * (xq - q1[t]);
                    q2[t] += a[t] * (q1[t] - q2[t]);
                    let ii = c_[t] + n_[t] * i2[t];
                    let qq = n_[t] * q2[t];
                    left[t] = ii * pc[t] - qq * ps[t];
                    quad[t] = ii * ps[t] + qq * pc[t];
                    let (c, s) = (pc[t] * rc[t] - ps[t] * rs[t], ps[t] * rc[t] + pc[t] * rs[t]);
                    pc[t] = c;
                    ps[t] = s;
                }
                let lsum: f32 = left.iter().sum();
                let qsum: f32 = quad.iter().sum();
                l[j] += lsum;
                r[j] += lsum + wd * (qsum - lsum);
            }
            for t in 0..LANES {
                let k = base + t;
                let band = &mut v.bands[k];
                // keep the rotation on the unit circle
                let gn = (1.5 - 0.5 * (pc[t] * pc[t] + ps[t] * ps[t])).clamp(0.5, 1.5);
                band.c = pc[t] * gn;
                band.s = ps[t] * gn;
                let flush = |x: f32| if x.abs() < 1e-20 { 0.0 } else { x };
                band.i1 = flush(i1[t]);
                band.i2 = flush(i2[t]);
                band.q1 = flush(q1[t]);
                band.q2 = flush(q2[t]);
                band.rng = rng[t];
                band.cw = cw[k];
                band.nw = nw[k];
            }
        }
        // the silent bands above keep turning, so they come back in step
        for k in blocks * LANES..MAX {
            let band = &mut v.bands[k];
            let th = TAU * (k + 1) as f32 * f0 / sr * n as f32;
            let (sn, cs) = th.sin_cos();
            let (c, s) = (band.c * cs - band.s * sn, band.s * cs + band.c * sn);
            band.c = c;
            band.s = s;
            band.cw = 0.0;
            band.nw = 0.0;
        }
        for j in 0..n {
            let t = v.age + j as u64;
            let g = if t < FADE { t as f32 / FADE as f32 } else { 1.0 };
            l[j] = soft_limit(g * l[j]);
            r[j] = soft_limit(g * r[j]);
        }
        v.width = w1;
        v.count = count;
        v.fresh = false;
        v.age += n as u64;
    }

    /// The bands: [count], then per partial (its level, 0..1 relative to the loudest; its
    /// bandwidth 0..1).
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let shown = v.count.min(SHOWN);
        let top = v.bands[..shown].iter().fold(1e-9f32, |m, b| m.max(b.level));
        out[0] = shown as f32;
        for (k, b) in v.bands[..shown].iter().enumerate() {
            out[1 + 2 * k] = b.level / top;
            out[2 + 2 * k] = b.b;
        }
        1 + 2 * shown
    }
}
