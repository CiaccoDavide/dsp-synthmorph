//! "Helix": tones that spin around your head. Each strand is a left and a right
//! oscillator at the same pitch whose phase difference θ keeps turning (Spin) or swings
//! to anti-phase and back (Swing): `L = w(φ + θ/2)`, `R = w(φ − θ/2)`. Turning θ at Twist
//! Hz puts L Twist/2 above the note and R as far below, a binaural beat, while each ear
//! alone stays steady. Up to 6 strands sit on harmonics and turn at rates a Twist ratio
//! apart.
//!
//! The mono guard is one mid/side matrix on the sum: `M' = M + Guard·S`, `S' = Width·S`,
//! scaled by `1 / max(1, Guard + Width)`. For any component, the mono sum's amplitude is
//! `√(cos²(θ/2) + Guard² sin²(θ/2))`, never below Guard and never flipping sign. θ is
//! integrated (Swing too, through its derivative), so a jump of Twist, Direction or
//! Motion never clicks. Fan starts each new note further round by the golden angle.

use crate::dsp::{blep, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The most strands a note has.
pub const STRANDS: usize = 6;
/// The golden angle, in degrees.
const GOLDEN: f32 = 137.507_77;
/// The note's fade-in (samples).
const FADE: u64 = 64;
/// Points of the vectorscope figure.
const FIGURE: usize = 32;
const OUT: f32 = 0.6;

pub const MOTIONS: &[&str] = &["Spin", "Swing"];
pub const DIRECTIONS: &[&str] = &["Clockwise", "Counter", "Alternate"];
pub const HARMONICS: &[&str] = &["Unison", "Octaves", "Harmonics", "Odd"];
pub const WAVES: &[&str] = &["Sine", "Triangle", "Saw"];

mod m {
    pub const TWIST: usize = 0;
    pub const MOTION: usize = 1;
    pub const DIRECTION: usize = 2;
    pub const STRANDS: usize = 3;
    pub const HARMONICS: usize = 4;
    pub const RATIO: usize = 5;
    pub const TILT: usize = 6;
    pub const WAVE: usize = 7;
    pub const WIDTH: usize = 8;
    pub const GUARD: usize = 9;
    pub const START: usize = 10;
    pub const FAN: usize = 11;
    pub const TRACK: usize = 12;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "helix",
    name: "Helix",
    blurb: "Tones that spin around your head: left and right drift in phase, with a guard so mono never cancels",
    macros: &[
        MacroSpec::new("twist", "Twist", (0.01, 20.0, 0.5), "Hz", MacroScale::Log).with_blurb("How fast left and right turn against each other"),
        MacroSpec::new("motion", "Motion", (0.0, 1.0, 0.0), "", MacroScale::Choice(MOTIONS)).with_blurb("Turn all the way round, or swing to the far side and back"),
        MacroSpec::new("direction", "Direction", (0.0, 2.0, 0.0), "", MacroScale::Choice(DIRECTIONS)).with_blurb("Which way it turns; Alternate turns every other strand backwards"),
        MacroSpec::new("strands", "Strands", (1.0, 6.0, 1.0), "", MacroScale::Int).with_blurb("How many spinning pairs a note has"),
        MacroSpec::new("harmonics", "Harmonics", (0.0, 3.0, 1.0), "", MacroScale::Choice(HARMONICS)).with_blurb("Which harmonics the strands sit on"),
        MacroSpec::new("ratio", "Twist ratio", (0.25, 4.0, 1.5), "×", MacroScale::Log).with_blurb("Each strand turns this much faster than the one before"),
        MacroSpec::new("tilt", "Tilt", (0.0, 2.0, 1.0), "", MacroScale::Linear).with_blurb("How much quieter each higher strand is"),
        MacroSpec::new("wave", "Wave", (0.0, 2.0, 0.0), "", MacroScale::Choice(WAVES)).with_blurb("The oscillator shape"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 1.0), "%", MacroScale::Linear).with_blurb("How much of the spin reaches the stereo field (0 is mono)"),
        MacroSpec::new("guard", "Guard", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("The least the mono sum can fall to: keeps it alive in mono"),
        MacroSpec::new("start", "Start", (0.0, 360.0, 0.0), "°", MacroScale::Linear).with_blurb("The angle every note starts at"),
        MacroSpec::new("fan", "Fan", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Each new note starts further round, so chords don't spin together"),
        MacroSpec::new("track", "Twist track", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Higher notes spin faster"),
    ],
};

/// Strand `j`'s harmonic (0-based `j`) for the Harmonics choice `mode`.
pub fn harmonic(mode: usize, j: usize) -> f32 {
    match mode {
        0 => 1.0,
        1 => (1u32 << j) as f32,
        2 => (j + 1) as f32,
        _ => (2 * j + 1) as f32,
    }
}

/// sin(2π x) by a 9th-order polynomial.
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

#[derive(Clone, Copy, Default)]
struct Strand {
    /// The centre phase (cycles, 0..1), the twist angle θ (cycles, wrapped mod 2),
    /// and Swing's own phase (cycles).
    phi: f32,
    theta: f32,
    psi: f32,
}

#[derive(Clone, Copy)]
struct Voice {
    strands: [Strand; STRANDS],
    guard: f32,
    width: f32,
    age: u64,
    fresh: bool,
    /// The vectorscope figure: one note cycle of (L, R) at FIGURE points.
    figure: [(f32, f32); FIGURE],
    fig_at: usize,
    fig_count: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self { strands: [Strand::default(); STRANDS], guard: 0.0, width: 0.0, age: 0, fresh: true, figure: [(0.0, 0.0); FIGURE], fig_at: 0, fig_count: 0.0 }
    }
}

pub struct Helix {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Fan's angle (degrees, 0..360), advanced by the golden angle at every note.
    fan: f32,
}

impl Default for Helix {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), fan: 0.0 }
    }
}

impl Helix {
    /// `voice`'s first strand's twist angle, in degrees (for tests).
    pub fn angle(&self, voice: usize) -> f32 {
        self.voices[voice].strands[0].theta.rem_euclid(1.0) * 360.0
    }
}

impl Instrument for Helix {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.fan = 0.0;
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let angle = mac(m::START) + mac(m::FAN).clamp(0.0, 1.0) * self.fan;
        self.fan = (self.fan + GOLDEN).rem_euclid(360.0);
        let mut v = Voice::default();
        for s in &mut v.strands {
            s.theta = angle / 360.0;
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
        let swing = mac(m::MOTION) >= 0.5;
        let direction = (mac(m::DIRECTION).round() as usize).min(2);
        let count = (mac(m::STRANDS).round() as usize).clamp(1, STRANDS);
        let mode = (mac(m::HARMONICS).round() as usize).min(3);
        let ratio = mac(m::RATIO).max(0.01);
        let tilt = mac(m::TILT).max(0.0);
        let wave = (mac(m::WAVE).round() as usize).min(2);
        let twist = mac(m::TWIST).max(0.0) * (f0 / 261.6).powf(mac(m::TRACK).clamp(0.0, 1.0));
        let (guard, width) = (mac(m::GUARD).clamp(0.0, 1.0), mac(m::WIDTH).clamp(0.0, 1.0));
        let v = &mut self.voices[voice];
        if v.fresh {
            v.guard = guard;
            v.width = width;
        }
        // the strands that sound, and their normalisation
        let mut level = [0.0f32; STRANDS];
        let mut power = 0.0;
        for (j, lv) in level.iter_mut().enumerate().take(count) {
            if harmonic(mode, j) * f0 < 0.45 * sr {
                *lv = ((j + 1) as f32).powf(-tilt);
                power += *lv * *lv;
            }
        }
        let norm = if power > 0.0 { 1.0 / power.sqrt() } else { 0.0 };
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        for (j, s) in v.strands.iter_mut().enumerate() {
            let h = harmonic(mode, j);
            let sign = match direction {
                0 => 1.0,
                1 => -1.0,
                _ => if j % 2 == 0 { 1.0 } else { -1.0 },
            };
            let rate = twist * ratio.powi(j as i32) / sr;
            let dphi = h * f0 / sr;
            let lv = level[j] * norm;
            if lv == 0.0 {
                // silent: keep it turning so it comes back in step
                s.phi = (s.phi + dphi * n as f32).rem_euclid(1.0);
                if swing {
                    let next = s.psi + rate * n as f32;
                    s.theta += sign * 0.5 * (sin_cycles(next) - sin_cycles(s.psi));
                    s.psi = next.rem_euclid(1.0);
                } else {
                    s.theta += sign * rate * n as f32;
                }
                // L and R use θ/2: wrapping at 2 cycles keeps both continuous
                s.theta = s.theta.rem_euclid(2.0);
                continue;
            }
            for j2 in 0..n {
                // θ shifts the whole waveform, so harmonic h of it turns h times as fast:
                // the strand's own θ is in cycles of its own frequency
                let (pl, pr) = ((s.phi + 0.5 * s.theta).rem_euclid(1.0), (s.phi - 0.5 * s.theta).rem_euclid(1.0));
                let (yl, yr) = match wave {
                    0 => (sin_cycles(pl), sin_cycles(pr)),
                    1 => (blep::triangle(pl, dphi), blep::triangle(pr, dphi)),
                    _ => (blep::saw(pl, dphi), blep::saw(pr, dphi)),
                };
                l[j2] += lv * yl;
                r[j2] += lv * yr;
                s.phi += dphi;
                s.phi -= s.phi.floor();
                if swing {
                    let next = s.psi + rate;
                    s.theta += sign * 0.5 * (sin_cycles(next) - sin_cycles(s.psi));
                    s.psi = next - next.floor();
                } else {
                    s.theta += sign * rate;
                }
            }
            s.theta = s.theta.rem_euclid(2.0);
        }
        // the guard, ramped across the call
        let inv = 1.0 / n as f32;
        let (g0, w0) = (v.guard, v.width);
        let (dg, dw) = ((guard - g0) * inv, (width - w0) * inv);
        let fig_step = (sr / f0 / FIGURE as f32).max(1.0);
        for j in 0..n {
            let g = g0 + dg * (j + 1) as f32;
            let w = w0 + dw * (j + 1) as f32;
            let (mid, side) = (0.5 * (l[j] + r[j]), 0.5 * (l[j] - r[j]));
            let mid = mid + g * side;
            let side = w * side;
            let scale = OUT / (g + w).max(1.0);
            let t = v.age + j as u64;
            let fade = if t < FADE { t as f32 / FADE as f32 } else { 1.0 };
            let (a, b) = ((mid + side) * scale * fade, (mid - side) * scale * fade);
            l[j] = soft_limit(a);
            r[j] = soft_limit(b);
            v.fig_count += 1.0;
            if v.fig_count >= fig_step {
                v.fig_count -= fig_step;
                v.figure[v.fig_at] = (l[j], r[j]);
                v.fig_at = (v.fig_at + 1) % FIGURE;
            }
        }
        v.guard = guard;
        v.width = width;
        v.age += n as u64;
        v.fresh = false;
    }

    /// The vectorscope: one note cycle as 32 (L, R) points, oldest first.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        for k in 0..FIGURE {
            let (a, b) = v.figure[(v.fig_at + k) % FIGURE];
            out[2 * k] = a;
            out[2 * k + 1] = b;
        }
        2 * FIGURE
    }
}
