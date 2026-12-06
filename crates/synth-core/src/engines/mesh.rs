//! "Mesh": a small vibrating sheet, struck or rubbed. Each note is a grid of masses on
//! springs with clamped edges, simulated by an explicit finite-difference scheme
//! (`mesh_tuning` holds the maths):
//! `u⁺ = [2u − (1 − a)u⁻ + λ² c² ⊙ Lu − μ² L(Lu) + b L(u − u⁻)] / (1 + a)`,
//! L the 5-point Laplacian (zero on the edges, so the plate term is simply supported).
//! λ and μ put mode (1, 1) exactly on the note, Stiffness sharing the restoring force
//! between tension and bending; c² is Warp's uneven tension, its pitch corrected from a
//! table. `a` sets the fundamental's ring time (Decay) and `b` makes the upper modes die
//! faster (Damp highs). Each note picks 1, 2, 4 or 8 substeps a sample so the scheme
//! stays within its stability bound for the note + 12 semitones; beyond that λ is
//! clamped, never the grid let loose. Substeps are decimated by a 4th-order low-pass.
//!
//! A Strike is a raised-cosine force pulse (5 ms soft to 0.2 ms hard); Rub is seeded noise
//! low-passed by Hardness, pushed in while the key is held. Both enter bilinearly at the
//! Hit point, and the sound is read bilinearly at the Listen point (left) and its mirror
//! (right, by Width), both on a path from the centre to near a corner. Pitch drop raises
//! the tension with the sheet's energy, so a hard hit starts sharp and settles.

use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::engines::mesh_tuning::{self as tuning, MAX_NODES};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

pub const SHAPES: &[&str] = &["Square", "Oblong", "Long"];
pub const EXCITERS: &[&str] = &["Strike", "Rub"];
/// A padded layer: (Nx + 2) × (Ny + 2), at most 11 × 19.
const PAD: usize = 224;
/// The strike's width (s): soft, hard.
const STRIKE: (f32, f32) = (0.005, 0.0002);
/// Rub's noise low-pass (Hz): soft cloth, rough.
const RUB_HZ: (f32, f32) = (500.0, 8000.0);
/// Rub fades this fast after release (s).
const RUB_FADE: f32 = 0.02;
/// Damp highs at 1: a mode's loss grows by this share per unit of s / s₁₁ above the
/// fundamental's.
const DAMP_SLOPE: f32 = 0.5;
/// The frequency-dependent loss is kept to b × max(s) ≤ this, inside the stability margin.
const DAMP_MAX: f32 = 0.1;
/// Pitch drop at 1, velocity 1, full energy: λ² this much higher (about a semitone).
const DROP: f32 = 0.12;
/// Output gains, per (Nx + 1)(Ny + 1) / 81, for a strike and for Rub.
const STRIKE_GAIN: f32 = 14.0;
const RUB_GAIN: f32 = 18.0;
/// The path from the centre (0) to near a corner (1), as a share of the half-sides.
const PATH: (f32, f32) = (0.8, 0.55);
const SILENT: f32 = 1.6e-5;
/// Values a side of the backdrop's sampled surface.
const SCOPE_CELLS: usize = 58;

mod m {
    pub const SIZE: usize = 0;
    pub const SHAPE: usize = 1;
    pub const EXCITE: usize = 2;
    pub const HARDNESS: usize = 3;
    pub const HIT: usize = 4;
    pub const LISTEN: usize = 5;
    pub const DECAY: usize = 6;
    pub const DAMPHI: usize = 7;
    pub const STIFF: usize = 8;
    pub const WARP: usize = 9;
    pub const PDROP: usize = 10;
    pub const WIDTH: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "mesh",
    name: "Mesh",
    blurb: "A small vibrating sheet, struck or rubbed: from drumhead to sheet metal",
    macros: &[
        MacroSpec::new("size", "Size", (4.0, 12.0, 8.0), "", MacroScale::Int).with_blurb("Nodes per side: few, clear modes, or many, dense ones (read at note start)"),
        MacroSpec::new("shape", "Shape", (0.0, 2.0, 0.0), "", MacroScale::Choice(SHAPES)).with_blurb("The sheet's proportions, which space its modes differently (read at note start)"),
        MacroSpec::new("excite", "Excite", (0.0, 1.0, 0.0), "", MacroScale::Choice(EXCITERS)).with_blurb("Hit it once, or rub it for as long as the key is held"),
        MacroSpec::new("hardness", "Hardness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("A soft beater or a hard stick; for Rub, a soft cloth or a rough one"),
        MacroSpec::new("hit", "Hit point", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("Where it's struck: 0 is the centre (fewer modes), 1 near a corner (all modes)"),
        MacroSpec::new("listen", "Listen point", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("Where it's heard from, like moving a microphone"),
        MacroSpec::new("decay", "Decay", (0.05, 20.0, 1.5), "s", MacroScale::Log).with_blurb("How long the fundamental rings"),
        MacroSpec::new("damphi", "Damp highs", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How much faster the upper modes die: dull skin or bright metal"),
        MacroSpec::new("stiff", "Stiffness", (0.0, 0.9, 0.0), "", MacroScale::Linear).with_blurb("From a drumhead to a metal plate: the upper modes spread apart"),
        MacroSpec::new("warp", "Warp", (-1.0, 1.0, 0.0), "", MacroScale::Linear).with_blurb("Uneven tension: a tighter centre, or tighter edges; irregular, bell-like modes"),
        MacroSpec::new("pdrop", "Pitch drop", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How far a hard hit starts sharp and settles, like a tom"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Listens at two mirrored points, for stereo"),
    ],
};

/// A biquad's coefficients (b0, b1, b2, a1, a2) and its state per channel.
#[derive(Clone, Copy, Default)]
struct Biquad {
    k: [f32; 5],
    z: [[f32; 2]; 2],
}

impl Biquad {
    fn lowpass(fc: f32, fs: f32, q: f32) -> [f32; 5] {
        let w = TAU * fc / fs;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let a0 = 1.0 + alpha;
        [(1.0 - c) / 2.0 / a0, (1.0 - c) / a0, (1.0 - c) / 2.0 / a0, -2.0 * c / a0, (1.0 - alpha) / a0]
    }

    #[inline]
    fn tick(&mut self, ch: usize, x: f32) -> f32 {
        let [b0, b1, b2, a1, a2] = self.k;
        let [z1, z2] = self.z[ch];
        let y = b0 * x + z1;
        self.z[ch] = [b1 * x - a1 * y + z2, b2 * x - a2 * y];
        y
    }
}

#[derive(Clone, Copy)]
struct Voice {
    size: usize,
    shape: usize,
    nx: usize,
    ny: usize,
    os: usize,
    stiff: f32,
    /// Three time layers, padded with clamped (zero) edges; `now` names the current one.
    u: [f32; 3 * PAD],
    now: usize,
    /// Lu of the current and the previous layer (edges zero): reused by the next step as
    /// Lu⁻, and by the plate term. `lap_now` names the current half.
    lap: [f32; 2 * PAD],
    lap_now: usize,
    /// L(Lu), for the plate term.
    ll: [f32; PAD],
    /// The relative tension at each node, for `warp`.
    c2: [f32; PAD],
    warp: f32,
    rho: f32,
    /// λ² and μ² the last call ended on.
    l2: f32,
    m2: f32,
    fresh: bool,
    /// The strike: substeps since it began, its width (substeps); done past the width.
    strike: f32,
    width: f32,
    rubbing: bool,
    rub: f32,
    lp: f32,
    noise: u32,
    dec: [Biquad; 2],
    dc: [[f32; 2]; 2],
    peak: f32,
    velocity: f32,
    /// The Hit and Listen points the last call ended on.
    hit: f32,
    listen: f32,
    quiet: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            size: 8,
            shape: 0,
            nx: 8,
            ny: 8,
            os: 1,
            stiff: 0.0,
            u: [0.0; 3 * PAD],
            now: 0,
            lap: [0.0; 2 * PAD],
            lap_now: 0,
            ll: [0.0; PAD],
            c2: [1.0; PAD],
            warp: f32::NAN,
            rho: 1.0,
            l2: 0.0,
            m2: 0.0,
            fresh: true,
            strike: f32::MAX,
            width: 1.0,
            rubbing: false,
            rub: 0.0,
            lp: 0.0,
            noise: 1,
            dec: [Biquad::default(); 2],
            dc: [[0.0; 2]; 2],
            peak: 0.0,
            velocity: 1.0,
            hit: 0.0,
            listen: 0.0,
            quiet: true,
        }
    }
}

/// A point on the path (0 centre, 1 near a corner) in grid units (nodes 1..N).
fn point(t: f32, nx: usize, ny: usize) -> (f32, f32) {
    let (cx, cy) = ((nx + 1) as f32 / 2.0, (ny + 1) as f32 / 2.0);
    (cx * (1.0 + PATH.0 * t), cy * (1.0 + PATH.1 * t))
}

/// The 4 padded indices and bilinear weights around (x, y); weights on the clamped edge
/// are zeroed so nothing is pushed into it.
fn bilinear(x: f32, y: f32, nx: usize, ny: usize) -> ([usize; 4], [f32; 4]) {
    let stride = nx + 2;
    let x = x.clamp(0.0, (nx + 1) as f32 - 1e-4);
    let y = y.clamp(0.0, (ny + 1) as f32 - 1e-4);
    let (i, j) = (x.floor() as usize, y.floor() as usize);
    let (fx, fy) = (x - i as f32, y - j as f32);
    let idx = [j * stride + i, j * stride + i + 1, (j + 1) * stride + i, (j + 1) * stride + i + 1];
    let mut w = [(1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy];
    let inside = |i: usize, j: usize| i >= 1 && i <= nx && j >= 1 && j <= ny;
    for (k, &(a, b)) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].iter().enumerate() {
        if !inside(a, b) {
            w[k] = 0.0;
        }
    }
    (idx, w)
}

/// The 5-point Laplacian of the interior nodes of `u` into `out` (its edges untouched,
/// so they stay zero), over row slices the compiler can vectorise.
fn laplacian(u: &[f32], out: &mut [f32], nx: usize, ny: usize) {
    let stride = nx + 2;
    for y in 1..=ny {
        let row = y * stride;
        let (l, c, r) = (&u[row..row + nx], &u[row + 1..row + 1 + nx], &u[row + 2..row + 2 + nx]);
        let (up, dn) = (&u[row - stride + 1..row - stride + 1 + nx], &u[row + stride + 1..row + stride + 1 + nx]);
        for ((((o, &l), &c), &r), (&a, &b)) in out[row + 1..row + 1 + nx].iter_mut().zip(l).zip(c).zip(r).zip(up.iter().zip(dn)) {
            *o = l + r + a + b - 4.0 * c;
        }
    }
}

fn read(u: &[f32], p: &([usize; 4], [f32; 4])) -> f32 {
    p.1[0] * u[p.0[0]] + p.1[1] * u[p.0[1]] + p.1[2] * u[p.0[2]] + p.1[3] * u[p.0[3]]
}

/// The current, previous and next layers.
fn layers(u: &mut [f32; 3 * PAD], now: usize) -> (&[f32], &[f32], &mut [f32]) {
    let (a, rest) = u.split_at_mut(PAD);
    let (b, c) = rest.split_at_mut(PAD);
    let mut slots = [Some(a), Some(b), Some(c)];
    let next = slots[(now + 1) % 3].take().unwrap_or_default();
    let cur = slots[now].take().unwrap_or_default();
    let prev = slots[(now + 2) % 3].take().unwrap_or_default();
    (cur, prev, next)
}

#[derive(Default)]
pub struct Mesh {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Mesh {
    /// The substeps a sample `voice` runs at (for tests).
    pub fn oversampling(&self, voice: usize) -> usize {
        self.voices[voice].os
    }
}

impl Instrument for Mesh {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        tuning::prepare();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let (size, shape) = (mac(m::SIZE) as usize, (mac(m::SHAPE) as usize).min(2));
        let (nx, ny) = tuning::geometry(size, shape);
        debug_assert!(nx * ny <= MAX_NODES && (nx + 2) * (ny + 2) <= PAD);
        let (os, stiff) = tuning::choose(note_hz(ctx.note) as f64, sr as f64, size, shape, mac(m::STIFF) as f64, mac(m::WARP) as f64);
        let rate = sr * os as f32;
        let mut dec = [Biquad::default(); 2];
        if os > 1 {
            for (b, q) in dec.iter_mut().zip([0.541_196_1, 1.306_563]) {
                b.k = Biquad::lowpass(0.45 * sr, rate, q);
            }
        }
        // a pulse longer than the note's period would barely move mode (1, 1): soft high notes
        // would vanish, so it never lasts more than 0.6 periods
        let secs = (STRIKE.0 * (STRIKE.1 / STRIKE.0).powf(mac(m::HARDNESS).clamp(0.0, 1.0))).min(0.6 / note_hz(ctx.note));
        let width = (secs * rate).max(2.0);
        let key = u32::from(ctx.key);
        self.voices[voice] = Voice {
            size,
            shape,
            nx,
            ny,
            os,
            stiff: stiff as f32,
            strike: if mac(m::EXCITE) > 0.5 { f32::MAX } else { 0.0 },
            width,
            rubbing: mac(m::EXCITE) > 0.5,
            rub: if mac(m::EXCITE) > 0.5 { 1.0 } else { 0.0 },
            noise: (0x9E37_79B9 ^ (voice as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ key.wrapping_mul(0xC2B2_AE35)) | 1,
            dec,
            velocity: ctx.velocity.clamp(0.0, 1.0),
            hit: mac(m::HIT),
            listen: mac(m::LISTEN),
            quiet: false,
            ..Voice::default()
        };
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].rubbing = false;
    }

    fn finished(&self, voice: usize) -> bool {
        let v = &self.voices[voice];
        v.quiet && v.rub <= 0.0 && v.strike >= v.width
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        let (nx, ny, os) = (v.nx, v.ny, v.os);
        let stride = nx + 2;
        let rate = sr * os as f32;
        // Warp: the tension field and its tuning correction, when it moves
        let warp = mac(m::WARP).clamp(-1.0, 1.0);
        if warp != v.warp {
            v.warp = warp;
            for j in 1..=ny {
                for i in 1..=nx {
                    v.c2[j * stride + i] = tuning::tension(i, j, nx, ny, warp as f64) as f32;
                }
            }
            v.rho = tuning::rho(v.size, v.shape, warp as f64) as f32;
        }
        // the energy, for Pitch drop: Σu² + Σ(u − u⁻)² / R, about the squared amplitude
        let s11 = tuning::s(1, 1, nx, ny) as f32;
        let f0 = note_hz(ctx.note);
        let rr = tuning::r(f0 as f64, rate as f64) as f32;
        let (cur, prev, _) = layers(&mut v.u, v.now);
        let mut energy = 0.0;
        for k in 0..(ny + 2) * stride {
            let d = cur[k] - prev[k];
            energy += cur[k] * cur[k] + d * d / rr.max(1e-9);
        }
        v.peak = v.peak.max(energy);
        let ratio = if v.peak > 0.0 { energy / v.peak } else { 0.0 };
        let drop = 1.0 + DROP * mac(m::PDROP).clamp(0.0, 1.0) * v.velocity * ratio;
        let (l2, m2) = tuning::solve(rr as f64, v.stiff as f64, s11 as f64, v.rho as f64);
        let (mut l2, mut m2) = (l2 as f32 * drop, m2 as f32);
        let c = tuning::cfl(l2 as f64, m2 as f64, tuning::cmax(warp as f64)) as f32;
        if c > tuning::CFL as f32 {
            let k = tuning::CFL as f32 / c;
            l2 *= k;
            m2 *= k;
        }
        let (mut l2a, mut m2a) = if v.fresh { (l2, m2) } else { (v.l2, v.m2) };
        v.fresh = false;
        // the ramp starts where the last call ended, but under this call's tension field:
        // a Warp that raised the peak tension must not start the ramp past the bound
        let ca = tuning::cfl(l2a as f64, m2a as f64, tuning::cmax(warp as f64)) as f32;
        if ca > tuning::CFL as f32 {
            let k = tuning::CFL as f32 / ca;
            l2a *= k;
            m2a *= k;
        }
        // losses: the fundamental rings for Decay; Damp highs tilts toward the top
        let loss = 6.91 / (mac(m::DECAY) * rate);
        let dk = mac(m::DAMPHI).clamp(0.0, 1.0) * DAMP_SLOPE;
        let b = (2.0 * loss * dk / s11).min(DAMP_MAX / 16.0);
        let a0 = loss * (1.0 - dk);
        let (ia, ka) = (1.0 / (1.0 + a0), 1.0 - a0);
        // the exciters scale with mode (1, 1)'s phase step as played (clamped), so their
        // loudness doesn't follow pitch
        let theta = tuning::theta(s11 as f64, (l2 * v.rho) as f64, m2 as f64) as f32;
        let rub_a = 1.0 - (-TAU * (RUB_HZ.0 * (RUB_HZ.1 / RUB_HZ.0).powf(mac(m::HARDNESS).clamp(0.0, 1.0))).min(0.45 * rate) / rate).exp();
        let rub_drive = theta * (2.0 * loss).sqrt();
        let rub_step = 1.0 / (RUB_FADE * sr * os as f32);
        // the points, crossfaded across the call
        let (hit1, listen1) = (mac(m::HIT).clamp(0.0, 1.0), mac(m::LISTEN).clamp(0.0, 1.0));
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let pts = |t: f32| {
            let (x, y) = point(t, nx, ny);
            (bilinear(x, y, nx, ny), bilinear((nx + 1) as f32 - x, y, nx, ny))
        };
        let (hit_a, _) = pts(v.hit);
        let (hit_b, _) = pts(hit1);
        let (lis_a, mir_a) = pts(v.listen);
        let (lis_b, mir_b) = pts(listen1);
        let gain = (nx + 1) as f32 * (ny + 1) as f32 / 81.0 * if v.rubbing || v.rub > 0.0 { RUB_GAIN } else { STRIKE_GAIN };
        let dc_r = 1.0 - TAU * 20.0 / sr;
        let total = (n * os) as f32;
        let stiff = m2a > 0.0 || m2 > 0.0;
        let mut loud = 0.0f32;
        for j in 0..n {
            let mut pick = [0.0f32; 2];
            for sub in 0..os {
                let t = (j * os + sub + 1) as f32 / total;
                let (lt, mt) = (l2a + (l2 - l2a) * t, m2a + (m2 - m2a) * t);
                // the drive into the hit point this substep
                let mut f = 0.0;
                if v.strike < v.width {
                    f += (1.0 - (TAU * v.strike / v.width).cos()) / v.width * theta;
                    v.strike += 1.0;
                }
                if v.rub > 0.0 {
                    v.noise ^= v.noise << 13;
                    v.noise ^= v.noise >> 17;
                    v.noise ^= v.noise << 5;
                    let x = (v.noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
                    v.lp += rub_a * (x - v.lp);
                    f += v.lp * rub_drive * v.rub;
                    if !v.rubbing {
                        v.rub = (v.rub - rub_step).max(0.0);
                    }
                }
                let now = v.now;
                let (cur, prev, next) = layers(&mut v.u, now);
                // Lu now; the last step left L(u⁻) in the other half
                v.lap_now ^= 1;
                let (h0, h1) = v.lap.split_at_mut(PAD);
                let (lap, lapp) = if v.lap_now == 0 { (h0, &*h1) } else { (h1, &*h0) };
                laplacian(cur, lap, nx, ny);
                let lap = &*lap;
                // every row from the first to the last, edge columns included: their u and
                // Lu are zero, so they stay zero and the loop runs flat
                let span = stride..(ny + 1) * stride;
                let (nx_, cu, pr, lu, lp, c2) = (&mut next[span.clone()], &cur[span.clone()], &prev[span.clone()], &lap[span.clone()], &lapp[span.clone()], &v.c2[span.clone()]);
                if stiff {
                    laplacian(lap, &mut v.ll, nx, ny);
                    let ll = &v.ll[span];
                    for (((((o, &u), &p), &l), &q), (&c, &z)) in nx_.iter_mut().zip(cu).zip(pr).zip(lu).zip(lp).zip(c2.iter().zip(ll)) {
                        *o = (2.0 * u - ka * p + lt * c * l + b * (l - q) - mt * z) * ia;
                    }
                } else {
                    for (((((o, &u), &p), &l), &q), &c) in nx_.iter_mut().zip(cu).zip(pr).zip(lu).zip(lp).zip(c2) {
                        *o = (2.0 * u - ka * p + lt * c * l + b * (l - q)) * ia;
                    }
                }
                if f != 0.0 {
                    let w = t;
                    for q in 0..4 {
                        next[hit_a.0[q]] += f * (1.0 - w) * hit_a.1[q];
                        next[hit_b.0[q]] += f * w * hit_b.1[q];
                    }
                }
                let ls = read(next, &lis_a) * (1.0 - t) + read(next, &lis_b) * t;
                let ms = read(next, &mir_a) * (1.0 - t) + read(next, &mir_b) * t;
                let pair = [ls, ls + (ms - ls) * width];
                v.now = (now + 1) % 3;
                if os > 1 {
                    for (ch, &x) in pair.iter().enumerate() {
                        let y = v.dec[0].tick(ch, x);
                        pick[ch] = v.dec[1].tick(ch, y);
                    }
                } else {
                    pick = pair;
                }
            }
            for (ch, o) in [&mut l[j], &mut r[j]].into_iter().enumerate() {
                let [x1, y1] = v.dc[ch];
                let y = pick[ch] - x1 + dc_r * y1;
                v.dc[ch] = [pick[ch], y];
                // f32::max skips a NaN, so a NaN counts as infinitely loud for the guard
                loud = if y.is_finite() { loud.max(y.abs()) } else { f32::INFINITY };
                *o = soft_limit(gain * y);
            }
        }
        // guard: a sheet that ever went non-finite is cleared rather than left screaming
        if !loud.is_finite() {
            v.u = [0.0; 3 * PAD];
            v.lap = [0.0; 2 * PAD];
            v.ll = [0.0; PAD];
            v.lp = 0.0;
            v.dc = [[0.0; 2]; 2];
            for d in &mut v.dec {
                d.z = [[0.0; 2]; 2];
            }
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            loud = 0.0;
        }
        v.l2 = l2;
        v.m2 = m2;
        v.hit = hit1;
        v.listen = listen1;
        v.quiet = loud * gain < SILENT;
    }

    /// The sheet: [cols, rows, hit x, hit y, listen x, listen y] (points 0..1 across the
    /// sheet), then the displacement at cols × rows points, row by row, scaled to ±1.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let (nx, ny) = (v.nx, v.ny);
        let f = ((SCOPE_CELLS as f32) / (nx * ny) as f32).sqrt().min(1.0);
        let cols = ((nx as f32 * f) as usize).max(2);
        let rows = ((ny as f32 * f) as usize).max(2);
        let (hx, hy) = point(v.hit, nx, ny);
        let (lx, ly) = point(v.listen, nx, ny);
        out[0] = cols as f32;
        out[1] = rows as f32;
        out[2] = hx / (nx + 1) as f32;
        out[3] = hy / (ny + 1) as f32;
        out[4] = lx / (nx + 1) as f32;
        out[5] = ly / (ny + 1) as f32;
        let cur = &v.u[v.now * PAD..(v.now + 1) * PAD];
        let mut top = 1e-9f32;
        for j in 0..rows {
            for i in 0..cols {
                let x = (i as f32 + 0.5) / cols as f32 * (nx + 1) as f32;
                let y = (j as f32 + 0.5) / rows as f32 * (ny + 1) as f32;
                let val = read(cur, &bilinear(x, y, nx, ny));
                out[6 + j * cols + i] = val;
                top = top.max(val.abs());
            }
        }
        for o in &mut out[6..6 + rows * cols] {
            *o /= top;
        }
        6 + rows * cols
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scope_fits() {
        for size in 4..=12 {
            for shape in 0..3 {
                let (nx, ny) = tuning::geometry(size, shape);
                let f = ((SCOPE_CELLS as f32) / (nx * ny) as f32).sqrt().min(1.0);
                let cells = ((nx as f32 * f) as usize).max(2) * ((ny as f32 * f) as usize).max(2);
                assert!(6 + cells <= SCOPE, "{size}/{shape}: {cells}");
                assert!((nx + 2) * (ny + 2) <= PAD);
            }
        }
    }

    #[test]
    fn the_centre_is_between_nodes_on_even_grids() {
        let (x, y) = point(0.0, 8, 8);
        assert_eq!((x, y), (4.5, 4.5));
    }
}
