//! "Spiral": an additive engine whose partials sit on a number series instead of the
//! harmonic series. Every series starts at 1, so the note is always the lowest partial:
//! Harmonic (k), Prime (1 then the primes), Fibonacci (F(k + 1)), Golden (φ^((k − 1)/2))
//! and Root (√k). Morph slides every partial in log frequency from Series A to Series B,
//! Fold drops partials by octaves into a span above the note, and each partial decays on
//! its own, the higher ones faster, as in a struck bell.
//!
//! Each partial is a pair of recursive sine oscillators (left and right, apart by its
//! seeded Shimmer detune), started at a seeded phase so 32 partials don't all peak at once.

use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_4, TAU};

/// The most partials.
pub const MAX: usize = 32;
/// Partials the backdrop shows.
const SHOWN: usize = 31;
/// The note's fade-in (samples): the partials start at random phases.
const FADE: u64 = 64;
const OUT: f32 = 0.4;

pub const SERIES: &[&str] = &["Harmonic", "Prime", "Fibonacci", "Golden", "Root"];

/// The five series, 32 ratios each (checked against their definitions in the tests).
#[allow(clippy::excessive_precision, clippy::approx_constant)] // the series' own values, √2 among them
pub const TABLES: [[f32; MAX]; 5] = [
    [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0, 21.0, 22.0, 23.0, 24.0, 25.0, 26.0, 27.0, 28.0, 29.0, 30.0, 31.0, 32.0],
    [1.0, 2.0, 3.0, 5.0, 7.0, 11.0, 13.0, 17.0, 19.0, 23.0, 29.0, 31.0, 37.0, 41.0, 43.0, 47.0, 53.0, 59.0, 61.0, 67.0, 71.0, 73.0, 79.0, 83.0, 89.0, 97.0, 101.0, 103.0, 107.0, 109.0, 113.0, 127.0],
    [
        1.0, 2.0, 3.0, 5.0, 8.0, 13.0, 21.0, 34.0, 55.0, 89.0, 144.0, 233.0, 377.0, 610.0, 987.0, 1597.0, 2584.0, 4181.0, 6765.0, 10946.0, 17711.0, 28657.0, 46368.0, 75025.0, 121_393.0, 196_418.0, 317_811.0, 514_229.0, 832_040.0, 1_346_269.0, 2_178_309.0,
        3_524_578.0,
    ],
    [
        1.0, 1.272_019_6, 1.618_034, 2.058_171, 2.618_034, 3.330_190_7, 4.236_068, 5.388_361_7, 6.854_102, 8.718_552, 11.090_17, 14.106_914, 17.944_272, 22.825_466, 29.034_442, 36.932_38, 46.978_714, 59.757_847, 76.013_16, 96.690_23, 122.991_87, 156.448_08, 199.005_02, 253.138_3, 321.996_9, 409.586_38, 521.001_9, 662.724_7, 842.998_8, 1072.311, 1364.0007,
        1735.0357,
    ],
    [
        1.0, 1.414_213_6, 1.732_050_8, 2.0, 2.236_068, 2.449_489_8, 2.645_751_3, 2.828_427_1, 3.0, 3.162_277_7, 3.316_624_8, 3.464_101_6, 3.605_551_3, 3.741_657_4, 3.872_983_3, 4.0, 4.123_105_6, 4.242_640_7, 4.358_899, 4.472_136, 4.582_576, 4.690_416, 4.795_831_5, 4.898_979_5, 5.0, 5.099_02, 5.196_152_4, 5.291_502_6, 5.385_164_8, 5.477_225_6, 5.567_764_4,
        5.656_854_2,
    ],
];

mod m {
    pub const SERIES_A: usize = 0;
    pub const SERIES_B: usize = 1;
    pub const MORPH: usize = 2;
    pub const COUNT: usize = 3;
    pub const TILT: usize = 4;
    pub const FOLD: usize = 5;
    pub const DECAY: usize = 6;
    pub const DECAY_TILT: usize = 7;
    pub const SHIMMER: usize = 8;
    pub const SPREAD: usize = 9;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "spiral",
    name: "Spiral",
    blurb: "Partials placed by number series: primes, Fibonacci, golden ratio, square roots, and morphs between them",
    macros: &[
        MacroSpec::new("seriesa", "Series A", (0.0, 4.0, 1.0), "", MacroScale::Choice(SERIES)).with_blurb("The series at Morph 0"),
        MacroSpec::new("seriesb", "Series B", (0.0, 4.0, 3.0), "", MacroScale::Choice(SERIES)).with_blurb("The series at Morph 1"),
        MacroSpec::new("morph", "Morph", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Slides every partial from Series A to Series B"),
        MacroSpec::new("count", "Partials", (1.0, 32.0, 16.0), "", MacroScale::Int).with_blurb("How many partials"),
        MacroSpec::new("tilt", "Tilt", (0.0, 3.0, 1.0), "", MacroScale::Linear).with_blurb("The slope of the spectrum: bright to dark"),
        MacroSpec::new("fold", "Fold", (0.0, 6.0, 0.0), "oct", MacroScale::Int).with_blurb("Folds the partials down into this many octaves (0 is off)"),
        MacroSpec::new("decay", "Decay", (0.05, 60.0, 60.0), "s", MacroScale::Log).with_blurb("How long the lowest partial rings (60 sustains)"),
        MacroSpec::new("decaytilt", "Decay tilt", (0.0, 2.0, 0.5), "", MacroScale::Linear).with_blurb("How much faster the higher partials die"),
        MacroSpec::new("shimmer", "Shimmer", (0.0, 20.0, 0.0), "ct", MacroScale::Linear).with_blurb("Each partial is detuned a little, opposite in left and right"),
        MacroSpec::new("spread", "Spread", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Odd partials go left, even go right"),
    ],
};

/// Partial `k`'s ratio (0-based) between series `a` and `b` at `morph`, folded into
/// `fold` octaves above the note (0: no fold).
pub fn ratio(a: usize, b: usize, morph: f32, k: usize, fold: u32) -> f32 {
    let (ra, rb) = (TABLES[a.min(4)][k], TABLES[b.min(4)][k]);
    let mut r = ((1.0 - morph) * ra.ln() + morph * rb.ln()).exp();
    if fold > 0 {
        let top = (1u32 << fold) as f32;
        while r > top {
            r *= 0.5;
        }
    }
    r
}

#[derive(Clone, Copy, Default)]
struct Partial {
    /// Left and right oscillators: (cos, sin) of their phases.
    lc: f32,
    ls: f32,
    rc: f32,
    rs: f32,
    /// Its decay envelope, and its total gain at the end of the last call (ramped from).
    env: f32,
    gl: f32,
    gr: f32,
    /// Its shimmer detune, as a fraction of Shimmer (−1..1, at least ½ in size).
    shimmer: f32,
    /// For the backdrop: its ratio and level.
    ratio: f32,
    level: f32,
}

#[derive(Clone, Copy)]
struct Voice {
    partials: [Partial; MAX],
    age: u64,
    count: usize,
    fresh: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self { partials: [Partial::default(); MAX], age: 0, count: 0, fresh: true }
    }
}

pub struct Spiral {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Spiral {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

fn unit(rng: &mut u32) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    (*rng >> 8) as f32 / 16_777_216.0
}

impl Instrument for Spiral {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mut v = Voice::default();
        for (k, p) in v.partials.iter_mut().enumerate() {
            let mut rng = (0x9E37_79B9u32 ^ (voice as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ (u32::from(ctx.key) + 1).wrapping_mul(0xC2B2_AE35) ^ (k as u32 + 1).wrapping_mul(0x27D4_EB2F)) | 1;
            for _ in 0..2 {
                unit(&mut rng);
            }
            let ph = TAU * unit(&mut rng);
            let (s, c) = ph.sin_cos();
            *p = Partial { lc: c, ls: s, rc: c, rs: s, env: 1.0, ..Partial::default() };
            let u = unit(&mut rng);
            p.shimmer = if u < 0.5 { -(0.5 + u) } else { 0.5 + (u - 0.5) };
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
        let (a, b) = (mac(m::SERIES_A).round() as usize, mac(m::SERIES_B).round() as usize);
        let morph = mac(m::MORPH).clamp(0.0, 1.0);
        let count = (mac(m::COUNT).round() as usize).clamp(1, MAX);
        let tilt = mac(m::TILT).max(0.0);
        let fold = mac(m::FOLD).round().clamp(0.0, 6.0) as u32;
        let decay = mac(m::DECAY);
        let dtilt = mac(m::DECAY_TILT).max(0.0);
        let shimmer = mac(m::SHIMMER).max(0.0);
        let spread = mac(m::SPREAD).clamp(0.0, 1.0);
        let v = &mut self.voices[voice];
        // the levels, normalised over the partials that sound
        let mut level = [0.0f32; MAX];
        let mut ratios = [0.0f32; MAX];
        let mut power = 0.0;
        for k in 0..count {
            let rk = ratio(a, b, morph, k, fold);
            ratios[k] = rk;
            if rk * f0 * (shimmer / 1200.0).exp2() < 0.45 * sr {
                level[k] = ((k + 1) as f32).powf(-tilt);
                if level[k] > 1.6e-5 {
                    power += level[k] * level[k];
                } else {
                    level[k] = 0.0;
                }
            }
        }
        let norm = if power > 0.0 { OUT / power.sqrt() } else { 0.0 };
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        let inv = 1.0 / n as f32;
        let fresh = v.fresh;
        // per partial, this call's gains and rotation steps
        let mut gain = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); MAX];
        let mut step = [(0.0f32, 0.0f32); MAX];
        let mut live = 0;
        for (k, p) in v.partials.iter_mut().enumerate() {
            let rk = if k < count { ratios[k] } else { ratio(a, b, morph, k, fold) };
            p.ratio = rk;
            // the decay: T60 = Decay × r^(−decay tilt); 60 s sustains
            if decay < 59.5 {
                let t60 = (decay * rk.powf(-dtilt)).max(0.005);
                p.env *= 10f32.powf(-3.0 * n as f32 / (t60 * sr));
                if p.env < 1e-6 {
                    p.env = 0.0;
                }
            }
            let lv = level[k] * norm * p.env;
            p.level = level[k] * p.env;
            let pan = if k % 2 == 0 { -spread } else { spread };
            let ang = (pan + 1.0) * FRAC_PI_4;
            let (gl, gr) = if pan == 0.0 { (lv, lv) } else { (lv * ang.cos() * std::f32::consts::SQRT_2, lv * ang.sin() * std::f32::consts::SQRT_2) };
            let (gl0, gr0) = if fresh { (gl, gr) } else { (p.gl, p.gr) };
            p.gl = gl;
            p.gr = gr;
            gain[k] = (gl0, gr0, gl, gr);
            let d = p.shimmer * shimmer / 1200.0;
            step[k] = (TAU * rk * f0 * d.exp2() / sr, TAU * rk * f0 * (-d).exp2() / sr);
            if gl0 != 0.0 || gl != 0.0 || gr0 != 0.0 || gr != 0.0 {
                live = k + 1;
            }
        }
        // the partials run eight at a time, side by side, so the sample loop vectorises
        const LANES: usize = 8;
        let blocks = live.div_ceil(LANES);
        for blk in 0..blocks {
            let base = blk * LANES;
            let (mut lc, mut ls, mut rc, mut rs) = ([0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES]);
            let (mut cl, mut sl, mut cr, mut sr_) = ([0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES]);
            let (mut al, mut ar, mut dl, mut dr) = ([0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES], [0.0f32; LANES]);
            for t in 0..LANES {
                let k = base + t;
                let p = &v.partials[k];
                (lc[t], ls[t], rc[t], rs[t]) = (p.lc, p.ls, p.rc, p.rs);
                let (wl, wr) = step[k];
                (sl[t], cl[t]) = wl.min(std::f32::consts::PI).sin_cos();
                (sr_[t], cr[t]) = wr.min(std::f32::consts::PI).sin_cos();
                let (gl0, gr0, gl, gr) = gain[k];
                (al[t], ar[t]) = (gl0, gr0);
                (dl[t], dr[t]) = ((gl - gl0) * inv, (gr - gr0) * inv);
            }
            for j in 0..n {
                let mut sum_l = [0.0f32; LANES];
                let mut sum_r = [0.0f32; LANES];
                for t in 0..LANES {
                    al[t] += dl[t];
                    ar[t] += dr[t];
                    sum_l[t] = al[t] * ls[t];
                    sum_r[t] = ar[t] * rs[t];
                    let (c, s) = (lc[t] * cl[t] - ls[t] * sl[t], ls[t] * cl[t] + lc[t] * sl[t]);
                    lc[t] = c;
                    ls[t] = s;
                    let (c, s) = (rc[t] * cr[t] - rs[t] * sr_[t], rs[t] * cr[t] + rc[t] * sr_[t]);
                    rc[t] = c;
                    rs[t] = s;
                }
                l[j] += sum_l.iter().sum::<f32>();
                r[j] += sum_r.iter().sum::<f32>();
            }
            for t in 0..LANES {
                let p = &mut v.partials[base + t];
                // keep both on the unit circle
                let g = (1.5 - 0.5 * (lc[t] * lc[t] + ls[t] * ls[t])).clamp(0.5, 1.5);
                (p.lc, p.ls) = (lc[t] * g, ls[t] * g);
                let g = (1.5 - 0.5 * (rc[t] * rc[t] + rs[t] * rs[t])).clamp(0.5, 1.5);
                (p.rc, p.rs) = (rc[t] * g, rs[t] * g);
            }
        }
        // the silent partials above turn their phases on by the call, so they come back in step
        for (p, &(wl, wr)) in v.partials.iter_mut().zip(&step).skip(blocks * LANES) {
            for (c, s, w) in [(&mut p.lc, &mut p.ls, wl), (&mut p.rc, &mut p.rs, wr)] {
                let (sn, cs) = (w * n as f32).sin_cos();
                let (nc, ns) = (*c * cs - *s * sn, *s * cs + *c * sn);
                *c = nc;
                *s = ns;
            }
        }
        for j in 0..n {
            let t = v.age + j as u64;
            let g = if t < FADE { t as f32 / FADE as f32 } else { 1.0 };
            l[j] = soft_limit(g * l[j]);
            r[j] = soft_limit(g * r[j]);
        }
        v.count = count;
        v.age += n as u64;
        v.fresh = false;
    }

    /// The spiral: [count], then per partial (its ratio over the note, its level now,
    /// 0..1).
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let shown = v.count.min(SHOWN);
        out[0] = shown as f32;
        for (k, p) in v.partials[..shown].iter().enumerate() {
            out[1 + 2 * k] = p.ratio;
            out[2 + 2 * k] = p.level.clamp(0.0, 1.0);
        }
        1 + 2 * shown
    }
}
