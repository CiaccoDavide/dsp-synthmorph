//! "Fern": fractal waveforms, played additively (up to 64 sines a voice, so nothing
//! aliases). What's fractal is how the partials are worked out, in two modes:
//! - **Fronds:** the seed's first 6 harmonics, copied up at Ratio^n × the note, each copy
//!   g^n quieter (Roughness), every other one flipped by Twist (a Weierstrass-style sum).
//!   Generations sit at positions p = n + Zoom under a raised-cosine window, so Zoom 1
//!   sounds as Zoom 0 one generation on, and a saw on Zoom rises for ever.
//! - **Leaf:** the exact harmonics of a cycle drawn by a fractal interpolation function:
//!   Branches squashed copies of the whole cycle, scaled by Roughness, on the seed
//!   ([`super::fern_math`]). Zoom blends the drawing from Depth to Depth + 1.
//!
//! Depth is fractional inside the voice: Unfurl grows it from 1 at the note's start, and
//! later Depth changes slew, so new levels fade in. The output is normalised by the
//! partials' RMS, so Depth and Roughness change the colour more than the level.

use super::fern_math::{Tables, C, HARMONICS, LEVELS, SEEDS};
use crate::dsp::partials::{Bank, MAX_PARTIALS};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const MODES: &[&str] = &["Fronds", "Leaf"];
const FRONDS: usize = 0;
/// Fronds: the seed harmonics per generation, and the generations (one below the note
/// for Zoom's fade-in, then up to Depth 8).
pub const SEED_HARMONICS: usize = 6;
const GENERATIONS: usize = 9;
/// Roughness to the copies' level: g = ROUGH.0 + ROUGH.1 × Roughness.
const ROUGH: (f32, f32) = (0.05, 0.9);
/// Partials above this share of the rate are silent, never folded.
const TOP: f32 = 0.45;
/// The output's RMS (before the part's level).
const LEVEL: f32 = 0.3;
/// Roughness and Twist are smoothed (s), and Depth slews at this many levels a second
/// once the note has unfurled.
const SMOOTH: f32 = 0.015;
const DEPTH_RATE: f32 = 50.0;
/// An Unfurl this short (s) is instant: the note starts at its full depth.
const INSTANT: f32 = 0.002;
/// Width pans the generations (Fronds) or odd and even harmonics (Leaf) this far apart.
const SPREAD: f32 = 0.8;

mod m {
    pub const MODE: usize = 0;
    pub const SEED: usize = 1;
    pub const DEPTH: usize = 2;
    pub const ROUGH: usize = 3;
    pub const RATIO: usize = 4;
    pub const BRANCHES: usize = 5;
    pub const TWIST: usize = 6;
    pub const ZOOM: usize = 7;
    pub const UNFURL: usize = 8;
    pub const TONE: usize = 9;
    pub const WIDTH: usize = 10;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "fern",
    name: "Fern",
    blurb: "Fractal waveforms: a shape made of smaller copies of itself, down to the finest detail",
    macros: &[
        MacroSpec::new("mode", "Mode", (0.0, 1.0, 0.0), "", MacroScale::Choice(MODES)).with_blurb("Fronds: stacked copies of a spectrum. Leaf: a cycle drawn from copies of itself"),
        MacroSpec::new("seed", "Seed", (0.0, 3.0, 0.0), "", MacroScale::Choice(SEEDS)).with_blurb("The simple shape the fractal grows from"),
        MacroSpec::new("depth", "Depth", (1.0, 8.0, 4.0), "", MacroScale::Int).with_blurb("How many levels of smaller copies: plain to intricate"),
        MacroSpec::new("rough", "Roughness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How strong each smaller copy is: smooth to fizzing"),
        MacroSpec::new("ratio", "Ratio", (1.25, 4.0, 2.0), "x", MacroScale::Log).with_blurb("Fronds: the frequency step between copies. 2 and 3 stay harmonic, others ring like bells"),
        MacroSpec::new("branches", "Branches", (2.0, 5.0, 3.0), "", MacroScale::Int).with_blurb("Leaf: how many smaller copies make up the cycle"),
        MacroSpec::new("twist", "Twist", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Flips every other copy upside down: a hollower, more nasal colour"),
        MacroSpec::new("zoom", "Zoom", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Fronds: slides the copies upward (a saw LFO rises for ever). Leaf: blends toward one more level of detail"),
        MacroSpec::new("unfurl", "Unfurl", (0.001, 10.0, 0.001), "s", MacroScale::Log).with_blurb("How long the detail takes to grow in at the start of a note"),
        MacroSpec::new("tone", "Tone", (500.0, 20_000.0, 16_000.0), "Hz", MacroScale::Log).with_blurb("Softens the highest partials"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("Spreads the copies across the stereo field"),
    ],
};

/// The window over generation positions: in on (−1, 0), out on (depth − 1, depth).
fn window(p: f32, depth: f32) -> f32 {
    if p <= -1.0 || p >= depth {
        0.0
    } else if p < 0.0 {
        0.5 - 0.5 * (PI * (p + 1.0)).cos()
    } else if p <= depth - 1.0 {
        1.0
    } else {
        0.5 + 0.5 * (PI * (p - (depth - 1.0))).cos()
    }
}

/// One voice's partials for a render call.
#[derive(Clone, Copy)]
struct Partials {
    /// Frequency over the note's, complex amplitude (peak, cosine phase), pan (−1..1).
    rel: [f32; MAX_PARTIALS],
    amp: [C; MAX_PARTIALS],
    pan: [f32; MAX_PARTIALS],
}

impl Default for Partials {
    fn default() -> Self {
        Self { rel: [0.0; MAX_PARTIALS], amp: [(0.0, 0.0); MAX_PARTIALS], pan: [0.0; MAX_PARTIALS] }
    }
}

#[derive(Clone, Copy)]
struct Voice {
    bank: Bank,
    /// The fractional depth reached, the time since the note started (s).
    depth: f32,
    age: f32,
    rough: f32,
    twist: f32,
    /// Fronds: the generation → oscillator rotation (moves when Zoom wraps), last Zoom.
    turn: i32,
    zoom: f32,
    /// The last partials (for the scope): frequency ratio, level, sine phase.
    rel: [f32; MAX_PARTIALS],
    level: [f32; MAX_PARTIALS],
    phase: [f32; MAX_PARTIALS],
}

impl Default for Voice {
    fn default() -> Self {
        Self { bank: Bank::default(), depth: 1.0, age: 0.0, rough: 0.0, twist: 0.0, turn: 0, zoom: 0.0, rel: [0.0; MAX_PARTIALS], level: [0.0; MAX_PARTIALS], phase: [0.0; MAX_PARTIALS] }
    }
}

pub struct Fern {
    sample_rate: f32,
    tables: Tables,
    voices: Vec<Voice>,
}

impl Default for Fern {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, tables: Tables::new(), voices: Vec::new() }
    }
}

/// The macros a call needs, mapped.
struct Shape {
    mode: usize,
    seed: usize,
    target: f32,
    ratio: f32,
    branches: usize,
    zoom: f32,
    unfurl: f32,
    tone: f32,
    width: f32,
}

fn shape(ctx: &VoiceCtx) -> (Shape, f32, f32) {
    let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
    let pick = |i: usize, n: usize| (mac(i).round().max(0.0) as usize).min(n - 1);
    (
        Shape {
            mode: pick(m::MODE, MODES.len()),
            seed: pick(m::SEED, SEEDS.len()),
            target: mac(m::DEPTH).round().clamp(1.0, 8.0),
            ratio: mac(m::RATIO),
            branches: mac(m::BRANCHES).round() as usize,
            zoom: mac(m::ZOOM).clamp(0.0, 1.0),
            unfurl: mac(m::UNFURL),
            tone: mac(m::TONE),
            width: mac(m::WIDTH),
        },
        mac(m::ROUGH),
        mac(m::TWIST),
    )
}

impl Fern {
    /// The partials of one voice's current state.
    fn partials(&self, v: &Voice, s: &Shape, out: &mut Partials) {
        *out = Partials::default();
        let d = ROUGH.0 + ROUGH.1 * v.rough;
        let table = self.tables.get(s.seed, s.branches);
        if s.mode == FRONDS {
            // a whole power of Ratio times one shared Ratio^Zoom: partials that coincide
            // (Ratio 2 or 3) come out bit-identical, so they stay locked in phase
            let lift = s.ratio.powf(s.zoom);
            for n in 0..GENERATIONS {
                let p = n as f32 - 1.0 + s.zoom;
                let w = window(p, v.depth) * d.powf(p.max(0.0));
                // Twist: a sign that flips every other generation, smooth in p so Zoom
                // can slide it
                let sign = 1.0 - v.twist * (1.0 - (PI * p).cos());
                let slot = (n as i32 + v.turn).rem_euclid(GENERATIONS as i32) as usize;
                let pan = SPREAD * s.width * (PI * p).cos();
                for k in 0..SEED_HARMONICS {
                    let i = slot * SEED_HARMONICS + k;
                    let c = table.seed(k);
                    let g = 2.0 * w * sign;
                    out.rel[i] = (k + 1) as f32 * s.ratio.powi(n as i32 - 1) * lift;
                    out.amp[i] = (g * c.0, g * c.1);
                    out.pan[i] = pan;
                }
            }
        } else {
            // Zoom blends toward one more level
            let depth = (v.depth + s.zoom).min(LEVELS as f32);
            let lo = depth.floor() as usize;
            let frac = depth - lo as f32;
            let odd = 1.0 - 2.0 * v.twist;
            for k in 0..HARMONICS {
                let a = table.leaf(k, lo, d, odd);
                let b = if frac > 0.0 { table.leaf(k, lo + 1, d, odd) } else { a };
                out.rel[k] = (k + 1) as f32;
                out.amp[k] = (2.0 * (a.0 + (b.0 - a.0) * frac), 2.0 * (a.1 + (b.1 - a.1) * frac));
                out.pan[k] = SPREAD * s.width * if k % 2 == 0 { -1.0 } else { 1.0 };
            }
        }
    }

    /// The bank's inputs for these partials at `hz`: frequencies (rad/sample), left and
    /// right levels, sine phases. Tone rolls the levels off, partials past the top are
    /// silent, and the whole is normalised by its RMS.
    #[allow(clippy::type_complexity)]
    fn levels(&self, p: &Partials, hz: f32, tone: f32, v: &mut Voice) -> ([f32; MAX_PARTIALS], [f32; MAX_PARTIALS], [f32; MAX_PARTIALS], [f32; MAX_PARTIALS]) {
        let sr = self.sample_rate;
        let (mut w, mut gl, mut gr, mut ph) = ([0.0; MAX_PARTIALS], [0.0; MAX_PARTIALS], [0.0; MAX_PARTIALS], [0.0; MAX_PARTIALS]);
        let mut power = 0.0;
        let mut level = [0.0f32; MAX_PARTIALS];
        for i in 0..MAX_PARTIALS {
            let f = p.rel[i] * hz;
            let (re, im) = p.amp[i];
            let a = (re * re + im * im).sqrt();
            ph[i] = im.atan2(re) + FRAC_PI_2;
            if f <= 0.0 || f >= TOP * sr || a < 1e-9 {
                continue;
            }
            let a = a / (1.0 + (f / tone) * (f / tone)).sqrt();
            level[i] = a;
            w[i] = TAU * f / sr;
            power += 0.5 * a * a;
        }
        let norm = if power > 1e-12 { LEVEL / power.sqrt() } else { 0.0 };
        for i in 0..MAX_PARTIALS {
            let a = level[i] * norm;
            let angle = (p.pan[i].clamp(-1.0, 1.0) + 1.0) * 0.25 * PI;
            gl[i] = a * angle.cos() * std::f32::consts::SQRT_2;
            gr[i] = a * angle.sin() * std::f32::consts::SQRT_2;
            v.rel[i] = p.rel[i];
            v.level[i] = a;
            v.phase[i] = ph[i];
        }
        (w, gl, gr, ph)
    }
}

impl Instrument for Fern {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let (s, rough, twist) = shape(ctx);
        let mut v = Voice { rough, twist, zoom: s.zoom, ..Voice::default() };
        // the partials' phases are the drawn shape: they keep turning while silent
        v.bank.free_run = true;
        v.depth = if s.unfurl <= INSTANT { s.target } else { 1.0 };
        let mut p = Partials::default();
        self.partials(&v, &s, &mut p);
        let (_, gl, gr, ph) = self.levels(&p, note_hz(ctx.note), s.tone, &mut v);
        // the cycle starts as drawn: every partial at its own phase
        v.bank.start_at(&ph, &gl, &gr);
        self.voices[voice] = v;
    }

    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        // one cycle of the note, drawn from the partials
        let v = &self.voices[voice];
        *out = [0.0; SCOPE];
        for i in 0..MAX_PARTIALS {
            if v.level[i] <= 0.0 {
                continue;
            }
            let (s0, c0) = v.phase[i].sin_cos();
            let (sd, cd) = (TAU * v.rel[i] / SCOPE as f32).sin_cos();
            let (mut s, mut c) = (s0, c0);
            for o in out.iter_mut() {
                *o += v.level[i] * s;
                let s1 = s * cd + c * sd;
                c = c * cd - s * sd;
                s = s1;
            }
        }
        let top = out.iter().fold(1e-9_f32, |m, x| m.max(x.abs()));
        for o in out.iter_mut() {
            *o /= top;
        }
        SCOPE
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let dt = n as f32 / self.sample_rate;
        let (s, rough, twist) = shape(ctx);
        let mut v = self.voices[voice];
        // the smoothed shape and the depth
        let a = 1.0 - (-dt / SMOOTH).exp();
        v.rough += a * (rough - v.rough);
        v.twist += a * (twist - v.twist);
        v.age += dt;
        if s.unfurl > INSTANT && v.age < s.unfurl {
            v.depth = 1.0 + (s.target - 1.0) * (v.age / s.unfurl);
        } else {
            let step = DEPTH_RATE * dt;
            v.depth += (s.target - v.depth).clamp(-step, step);
        }
        // a Zoom that wraps (a saw) hands each generation to the next oscillator
        if s.zoom - v.zoom < -0.5 {
            v.turn -= 1;
        } else if s.zoom - v.zoom > 0.5 {
            v.turn += 1;
        }
        v.turn = v.turn.rem_euclid(GENERATIONS as i32);
        v.zoom = s.zoom;
        let mut p = Partials::default();
        self.partials(&v, &s, &mut p);
        let (w, gl, gr, _) = self.levels(&p, note_hz(ctx.note), s.tone, &mut v);
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        v.bank.render(&w, &gl, &gr, &mut l[..n], &mut r[..n]);
        self.voices[voice] = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_fades_one_generation_in_as_the_top_one_fades_out() {
        for z in [0.0, 0.3, 0.7] {
            let sum: f32 = (0..GENERATIONS).map(|n| window(n as f32 - 1.0 + z, 4.0)).sum();
            assert!((sum - 4.0).abs() < 1e-5, "Zoom {z}: the window sums to {sum}");
        }
        assert_eq!(window(-1.0, 4.0), 0.0);
        assert_eq!(window(3.0, 4.0), 1.0);
        assert_eq!(window(4.0, 4.0), 0.0);
    }
}
