//! Compass: vector synthesis. Four single-cycle sources sit at the points of a diamond
//! (North, East, South, West) and an X/Y position blends them, so the four weights
//! always add to 1. The position can travel a path during the note (Circle, Eight,
//! Diamond, N to S, W to E, or a seeded Wander), once, looping or bouncing, from a
//! Phase along it; it runs on through the release. East and West play Interval
//! semitones from the note, and Detune pulls each pair apart in cents.
//!
//! The waves are one mipmapped table (`dsp::wavetable`, shared with Scan's builder) of
//! 11 frames, built once per process (D36). Noise is not a table: white noise through a
//! 4-pole low-pass at 8 × the source's pitch. The position is smoothed over a few
//! milliseconds (so a looping sweep's jump back is a quick glide, not a click), the
//! weights ramped across each call, then a 12 dB low-pass and a gentle limiter (D58).

use crate::dsp::svf::{damping, Svf};
use crate::dsp::wavetable::{level_mix, Spectrum, Wavetable};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::engines::wavetable::{saw_c, sine_c, square_c, triangle_c, FORMANT_REF, VOWELS};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// The source waves: Off, the 11 table frames (from index 1), then Noise. Append only.
pub const WAVES: &[&str] = &["Off", "Sine", "Triangle", "Saw", "Square", "Pulse", "Organ", "Reed", "Vowel A", "Vowel E", "Vowel O", "Bright", "Noise"];
/// The table frames: every wave but Off and Noise.
const FRAMES: usize = 11;
const NOISE: usize = 12;
pub const PATHS: &[&str] = &["Hold", "Circle", "Eight", "Diamond", "N to S", "W to E", "Wander"];
pub const LOOPS: &[&str] = &["Once", "Loop", "Bounce"];
/// Output gain: the corners are unlike waves, and a blend of them peaks lower than any
/// one (D58), so the engine runs a little hot, with a limiter that stays linear to 1.
const GAIN: f32 = 1.2;

/// Linear up to ±1, then bends toward ±1.6 (so with `GAIN` the engine never reaches ±2).
fn limiter(x: f32) -> f32 {
    let a = x.abs();
    if a <= 1.0 { x } else { x.signum() * (1.0 + 0.6 * ((a - 1.0) / 0.6).tanh()) }
}

/// The position's glide time (s): fast enough to follow the quickest path, slow enough
/// that a jump (a looping sweep starting over) never clicks.
const GLIDE: f32 = 0.003;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
pub mod m {
    pub const NORTH: usize = 0;
    pub const EAST: usize = 1;
    pub const SOUTH: usize = 2;
    pub const WEST: usize = 3;
    pub const INTERVAL: usize = 4;
    pub const DETUNE: usize = 5;
    pub const X: usize = 6;
    pub const Y: usize = 7;
    pub const PATH: usize = 8;
    pub const PATHTIME: usize = 9;
    pub const SIZE: usize = 10;
    pub const LOOP: usize = 11;
    pub const CUTOFF: usize = 12;
    pub const RESO: usize = 13;
    pub const VELCUT: usize = 14;
    pub const PHASE: usize = 15;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "vector",
    name: "Compass",
    blurb: "Vector synthesis: four waves at the points of a compass, blended by a position that travels during the note",
    macros: &[
        MacroSpec::new("north", "North", (0.0, 12.0, 3.0), "", MacroScale::Choice(WAVES)).with_blurb("The wave at the top corner"),
        MacroSpec::new("east", "East", (0.0, 12.0, 8.0), "", MacroScale::Choice(WAVES)).with_blurb("The wave at the right corner (plays at Interval)"),
        MacroSpec::new("south", "South", (0.0, 12.0, 6.0), "", MacroScale::Choice(WAVES)).with_blurb("The wave at the bottom corner"),
        MacroSpec::new("west", "West", (0.0, 12.0, 11.0), "", MacroScale::Choice(WAVES)).with_blurb("The wave at the left corner (plays at Interval)"),
        MacroSpec::new("interval", "Interval", (-24.0, 24.0, 12.0), "st", MacroScale::Int).with_blurb("East and West play this many semitones from the note"),
        MacroSpec::new("detune", "Detune", (0.0, 25.0, 5.0), "ct", MacroScale::Linear).with_blurb("Pulls North from South and East from West: beating and width"),
        MacroSpec::new("x", "X", (-1.0, 1.0, 0.0), "", MacroScale::Linear).with_blurb("The position, West to East. Route an LFO or envelope here to move it"),
        MacroSpec::new("y", "Y", (-1.0, 1.0, 0.0), "", MacroScale::Linear).with_blurb("The position, South to North"),
        MacroSpec::new("path", "Path", (0.0, 6.0, 0.0), "", MacroScale::Choice(PATHS)).with_blurb("The shape the position travels during the note"),
        MacroSpec::new("pathtime", "Path time", (0.05, 30.0, 4.0), "s", MacroScale::Log).with_blurb("How long one trip along the path takes"),
        MacroSpec::new("size", "Size", (0.0, 1.0, 1.0), "%", MacroScale::Linear).with_blurb("How far the path reaches from X and Y"),
        MacroSpec::new("loop", "Loop", (0.0, 2.0, 1.0), "", MacroScale::Choice(LOOPS)).with_blurb("At the path's end: stop (Once), start again (Loop) or come back (Bounce). Wander never repeats"),
        MacroSpec::new("cutoff", "Cutoff", (50.0, 20_000.0, 10_000.0), "Hz", MacroScale::Log).with_blurb("The low-pass filter's cutoff"),
        MacroSpec::new("reso", "Reso", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("The low-pass filter's resonance"),
        MacroSpec::new("velcut", "Vel cutoff", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Velocity to cutoff: harder notes open the filter, up to 3 octaves"),
        MacroSpec::new("phase", "Phase", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Where along the path each note starts: offset two layers on the same path"),
    ],
};

/// The four corners' weights at (x, y), North, East, South, West. A position outside
/// the diamond |x| + |y| <= 1 is pulled back to its edge. They are in 0..1 and add to 1.
pub fn weights(x: f32, y: f32) -> [f32; 4] {
    let (x, y) = clamp_diamond(x, y);
    // on the edge, rounding can leave u or v a hair outside 0..1
    let u = (0.5 * (1.0 + x + y)).clamp(0.0, 1.0);
    let v = (0.5 * (1.0 + y - x)).clamp(0.0, 1.0);
    [u * v, u * (1.0 - v), (1.0 - u) * (1.0 - v), (1.0 - u) * v]
}

/// (x, y) pulled back onto the diamond if it lies outside.
pub fn clamp_diamond(x: f32, y: f32) -> (f32, f32) {
    let r = x.abs() + y.abs();
    if r > 1.0 { (x / r, y / r) } else { (x, y) }
}

const N: (f32, f32) = (0.0, 1.0);
const E: (f32, f32) = (1.0, 0.0);
const S: (f32, f32) = (0.0, -1.0);
const W: (f32, f32) = (-1.0, 0.0);

/// A closed polyline through `pts` (back to the first), walked at constant speed, at t in 0..1.
fn polyline(pts: &[(f32, f32)], t: f32) -> (f32, f32) {
    let seg = |i: usize| (pts[i], pts[(i + 1) % pts.len()]);
    let len = |(a, b): ((f32, f32), (f32, f32))| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let total: f32 = (0..pts.len()).map(|i| len(seg(i))).sum();
    let mut d = t.clamp(0.0, 1.0) * total;
    for i in 0..pts.len() {
        let (a, b) = seg(i);
        let l = len((a, b));
        if d <= l || i == pts.len() - 1 {
            let f = (d / l).min(1.0);
            return (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
        }
        d -= l;
    }
    pts[0]
}

/// The path's point at t (0..1 along one trip) on the unit diamond (Wander is per voice:
/// see [`wander`]). Circle runs clockwise from North and is pulled onto the diamond's
/// edge; Eight goes N, E, W, S (crossing the centre twice); Diamond N, E, S, W.
pub fn path(shape: usize, t: f32) -> (f32, f32) {
    match shape {
        1 => clamp_diamond((TAU * t).sin(), (TAU * t).cos()),
        2 => polyline(&[N, E, W, S], t),
        3 => polyline(&[N, E, S, W], t),
        4 => (0.0, 1.0 - 2.0 * t.clamp(0.0, 1.0)),
        5 => (-1.0 + 2.0 * t.clamp(0.0, 1.0), 0.0),
        _ => (0.0, 0.0),
    }
}

/// Where a path is after `u` trips (from the Phase on) for a loop mode: Once stops at
/// the end, Loop starts over, Bounce runs back.
pub fn travel(loop_mode: usize, u: f32) -> f32 {
    match loop_mode {
        0 => u.min(1.0),
        1 => u - u.floor(),
        _ => {
            let w = u.rem_euclid(2.0);
            if w <= 1.0 { w } else { 2.0 - w }
        }
    }
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// A random point in the diamond for Wander's step `k`.
fn wander_point(seed: u32, k: u32) -> (f32, f32) {
    let h1 = hash(seed ^ k.wrapping_mul(0x9e37_79b9));
    let h2 = hash(h1 ^ 0x68e3_1da4);
    let a = h1 as f32 / u32::MAX as f32 * 2.0 - 1.0;
    let b = h2 as f32 / u32::MAX as f32 * 2.0 - 1.0;
    // the square [-1, 1]² turned 45° and halved fits the diamond exactly
    (0.5 * (a - b), 0.5 * (a + b))
}

/// Wander after `u` trips: four smoothed steps a trip between random points.
pub fn wander(seed: u32, u: f32) -> (f32, f32) {
    let q = 4.0 * u.max(0.0);
    let k = q.floor();
    let f = q - k;
    let f = f * f * (3.0 - 2.0 * f);
    let (a, b) = (wander_point(seed, k as u32), wander_point(seed, k as u32 + 1));
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}

/// The shared table of the 11 waves, built once per process.
static TABLE: OnceLock<Wavetable> = OnceLock::new();

pub fn table() -> &'static Wavetable {
    TABLE.get_or_init(|| Wavetable::build(FRAMES, wave_spectrum))
}

/// Frame `f` (wave `f + 1` in [`WAVES`]).
fn wave_spectrum(f: usize, out: &mut Spectrum) {
    let formant = |vowel: usize, out: &mut Spectrum| {
        let (f1, f2) = (VOWELS[vowel].0 / FORMANT_REF, VOWELS[vowel].1 / FORMANT_REF);
        for (n, o) in out.iter_mut().enumerate().skip(1) {
            let h = n as f32;
            let bump = |c: f32| {
                let d = (h - c) / (0.3 * c + 1.0);
                (-d * d).exp()
            };
            o.1 = saw_c(n) * (0.08 + bump(f1) + 0.7 * bump(f2));
        }
    };
    match f {
        0 => out[1].1 = sine_c(1),
        1 => out.iter_mut().enumerate().skip(1).for_each(|(n, o)| o.1 = triangle_c(n)),
        2 => out.iter_mut().enumerate().skip(1).for_each(|(n, o)| o.1 = saw_c(n)),
        3 => out.iter_mut().enumerate().skip(1).for_each(|(n, o)| o.1 = square_c(n)),
        // a 25 % pulse
        4 => out.iter_mut().enumerate().skip(1).for_each(|(n, o)| o.0 = 2.0 / (PI * n as f32) * (PI * n as f32 * 0.25).sin()),
        // drawbar-like: 8', 4', 2 2/3', 2', 1 3/5'... as sines
        5 => {
            for (n, a) in [(1, 1.0), (2, 0.7), (3, 0.5), (4, 0.5), (6, 0.35), (8, 0.3)] {
                out[n].1 = a;
            }
        }
        // odd harmonics with a nasal 3rd
        6 => {
            for n in (1..out.len()).step_by(2) {
                out[n].1 = if n == 3 { 0.9 } else { 1.0 / n as f32 };
            }
        }
        7 => formant(0, out),
        8 => formant(1, out),
        9 => formant(3, out),
        // Bright: sparse harmonics 7 to 24 over a soft fundamental, a glassy edge
        _ => {
            out[1].1 = 0.25;
            for (n, a) in [(7, 0.6), (9, 0.5), (12, 0.45), (15, 0.35), (19, 0.3), (24, 0.25)] {
                out[n].1 = a;
            }
        }
    }
    out[0] = (0.0, 0.0);
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// N, E, S, W phases, in cycles.
    phase: [f32; 4],
    /// Each source's noise filter (used when it plays Noise).
    noise_lp: [[Svf; 2]; 4],
    noise: u32,
    /// Trips along the path since the note started, from the Phase.
    trips: f32,
    seed: u32,
    /// The smoothed position at the end of the last call.
    pos: (f32, f32),
    /// log2 cutoff and resonance at the end of the last call.
    cutoff: f32,
    reso: f32,
    filter: Svf,
    running: bool,
}

#[derive(Default)]
pub struct Compass {
    sample_rate: f32,
    table: Option<&'static Wavetable>,
    voices: Vec<Voice>,
    notes: u32,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

fn choice(ctx: &VoiceCtx, i: usize, len: usize) -> usize {
    (mac(ctx, i).round().max(0.0) as usize).min(len - 1)
}

/// Where the position wants to be after `trips`: X and Y plus Size × the path, clamped.
fn target(ctx: &VoiceCtx, trips: f32, seed: u32) -> (f32, f32) {
    let shape = choice(ctx, m::PATH, PATHS.len());
    let p = if shape == 6 { wander(seed, trips) } else { path(shape, travel(choice(ctx, m::LOOP, LOOPS.len()), trips)) };
    let size = mac(ctx, m::SIZE);
    clamp_diamond(mac(ctx, m::X) + size * p.0, mac(ctx, m::Y) + size * p.1)
}

impl Compass {
    fn cutoff_target(&self, ctx: &VoiceCtx) -> f32 {
        let top = (0.45 * self.sample_rate).log2();
        (mac(ctx, m::CUTOFF).log2() + 3.0 * mac(ctx, m::VELCUT) * ctx.velocity).clamp(20f32.log2(), top)
    }
}

impl Instrument for Compass {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.table = Some(table());
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        self.notes = self.notes.wrapping_add(1);
        let seed = hash(self.notes.wrapping_mul(0x2545_f491) ^ (ctx.note.to_bits()));
        let trips = mac(ctx, m::PHASE);
        let cutoff = self.cutoff_target(ctx);
        self.voices[voice] = Voice { trips, seed, pos: target(ctx, trips, seed), cutoff, reso: mac(ctx, m::RESO), noise: seed | 1, ..Voice::default() };
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let Some(table) = self.table else { return };
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let cut_to = self.cutoff_target(ctx);
        let v = &mut self.voices[voice];
        let reso_to = mac(ctx, m::RESO);
        let (cut_from, reso_from) = if v.running { (v.cutoff, v.reso) } else { (cut_to, reso_to) };
        v.running = true;
        v.cutoff = cut_to;
        v.reso = reso_to;

        // the path moves on by this call's length; the position glides toward it
        let pos_from = v.pos;
        v.trips += n as f32 / (mac(ctx, m::PATHTIME) * sr);
        if v.trips > 1.0e6 {
            v.trips -= 1.0e6; // only Wander and Loop read this far; both are periodic or random
        }
        let want = target(ctx, v.trips, v.seed);
        let a = 1.0 - (-(n as f32) / (GLIDE * sr)).exp();
        v.pos = (pos_from.0 + (want.0 - pos_from.0) * a, pos_from.1 + (want.1 - pos_from.1) * a);
        let (w_from, w_to) = (weights(pos_from.0, pos_from.1), weights(v.pos.0, v.pos.1));

        let waves = [choice(ctx, m::NORTH, WAVES.len()), choice(ctx, m::EAST, WAVES.len()), choice(ctx, m::SOUTH, WAVES.len()), choice(ctx, m::WEST, WAVES.len())];
        let interval = mac(ctx, m::INTERVAL).round();
        let half = 0.5 * mac(ctx, m::DETUNE) / 100.0;
        let offsets = [half, interval + half, -half, interval - half];
        let limit = 0.45 * sr;
        let mut dt = [0.0; 4];
        let mut levels = [(0, 0, 0.0); 4];
        let mut noise_g = [0.0; 4];
        let mut noise_gain = [0.0; 4];
        for s in 0..4 {
            let hz = note_hz(ctx.note + offsets[s]);
            dt[s] = hz / sr;
            levels[s] = level_mix(hz, limit);
            if waves[s] == NOISE {
                let fc = (8.0 * hz).min(limit);
                noise_g[s] = crate::dsp::prewarp(fc, sr);
                // keeps the filtered noise near 0.35 RMS whatever its bandwidth
                noise_gain[s] = 0.35 / (0.555 * fc / sr).sqrt();
            }
        }
        let k_noise = damping(0.0);
        let step = 1.0 / n as f32;

        for i in 0..n {
            let t = (i + 1) as f32 * step;
            let mut x = 0.0;
            for s in 0..4 {
                let wave = waves[s];
                if wave == 0 {
                    continue;
                }
                let w = w_from[s] + (w_to[s] - w_from[s]) * t;
                let y = if wave == NOISE {
                    v.noise ^= v.noise << 13;
                    v.noise ^= v.noise >> 17;
                    v.noise ^= v.noise << 5;
                    let white = v.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
                    let [a, b] = &mut v.noise_lp[s];
                    noise_gain[s] * b.tick_g(a.tick_g(white, noise_g[s], k_noise).lp, noise_g[s], k_noise).lp
                } else {
                    let (k1, k2, f) = levels[s];
                    let ph = v.phase[s];
                    let a = table.read(wave - 1, k1, ph);
                    let y = if f > 0.0 { a + (table.read(wave - 1, k2, ph) - a) * f } else { a };
                    let next = ph + dt[s];
                    v.phase[s] = next - next.floor();
                    y
                };
                x += w * y;
            }
            let cut = (cut_from + (cut_to - cut_from) * t).exp2();
            let k = damping(reso_from + (reso_to - reso_from) * t);
            let y = v.filter.tick(x, cut, k, sr).lp;
            let out = GAIN * limiter(y);
            l[i] = out;
            r[i] = out;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weights_lie_in_0_to_1_and_add_to_1_everywhere() {
        for i in 0..=100 {
            for j in 0..=100 {
                let (x, y) = (-1.0 + 0.02 * i as f32, -1.0 + 0.02 * j as f32);
                let w = weights(x, y);
                assert!(w.iter().all(|&v| (0.0..=1.0).contains(&v)), "{w:?} at ({x}, {y})");
                assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-6, "{w:?} at ({x}, {y})");
            }
        }
    }

    #[test]
    fn each_corner_is_one_source_and_outside_maps_to_the_edge() {
        for (i, (x, y)) in [N, E, S, W].into_iter().enumerate() {
            let w = weights(x, y);
            for (j, v) in w.iter().enumerate() {
                assert!((v - if i == j { 1.0 } else { 0.0 }).abs() < 1e-6, "corner {i}: {w:?}");
            }
        }
        assert_eq!(weights(1.0, 1.0), weights(0.5, 0.5));
        assert_eq!(weights(0.0, 3.0), weights(0.0, 1.0));
    }

    #[test]
    fn every_path_stays_inside_the_diamond_and_circle_starts_north() {
        for shape in 0..6 {
            for i in 0..=1000 {
                let (x, y) = path(shape, i as f32 / 1000.0);
                assert!(x.abs() + y.abs() <= 1.0 + 1e-5, "path {shape} at {i}: ({x}, {y})");
            }
        }
        for seed in 0..20 {
            for i in 0..1000 {
                let (x, y) = wander(seed, i as f32 / 37.0);
                assert!(x.abs() + y.abs() <= 1.0 + 1e-5, "wander {seed}: ({x}, {y})");
            }
        }
        let (x, y) = path(1, 0.0);
        assert!(x.abs() < 1e-6 && (y - 1.0).abs() < 1e-6);
        let (x, y) = path(1, 0.25);
        assert!((x - 1.0).abs() < 1e-5 && y.abs() < 1e-5, "Circle is clockwise: East at a quarter");
    }

    #[test]
    fn bounce_returns_to_the_start_at_two_trips() {
        assert!(travel(2, 2.0).abs() < 1e-6);
        assert!((travel(2, 1.0) - 1.0).abs() < 1e-6);
        assert!((travel(0, 5.0) - 1.0).abs() < 1e-6);
        assert!((travel(1, 1.25) - 0.25).abs() < 1e-6);
    }
}
