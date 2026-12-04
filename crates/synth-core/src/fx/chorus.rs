//! A stereo chorus: each side is a copy of its input through a short delay that a slow
//! sine sweeps (the right side a quarter cycle behind), so the copy drifts in pitch
//! against the dry sound. Wet only: the dry path never passes through it.

use super::Line;
use std::f32::consts::TAU;

/// The shortest delay, and how far the sweep reaches past it at full depth: seconds.
const BASE: f32 = 0.007;
const SWING: f32 = 0.008;
/// The chorus rings on no longer than its longest delay.
pub const TAIL: f32 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChorusParams {
    pub on: bool,
    /// Sweep rate, Hz.
    pub rate: f32,
    /// 0..1.
    pub depth: f32,
    /// Output level, 0..1.
    pub level: f32,
}

impl Default for ChorusParams {
    fn default() -> Self {
        Self { on: true, rate: 0.6, depth: 0.5, level: 0.5 }
    }
}

pub struct Chorus {
    lines: [Line; 2],
    phase: f32,
    sample_rate: f32,
}

impl Chorus {
    pub fn new(sample_rate: f32) -> Self {
        let n = ((BASE + SWING) * sample_rate) as usize + 4;
        Self { lines: [Line::new(n), Line::new(n)], phase: 0.0, sample_rate }
    }

    pub fn reset(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.phase = 0.0;
    }

    pub fn process(&mut self, in_l: &[f32], in_r: &[f32], out_l: &mut [f32], out_r: &mut [f32], p: &ChorusParams) {
        let sr = self.sample_rate;
        let inc = p.rate.clamp(0.01, 20.0) / sr;
        let swing = p.depth.clamp(0.0, 1.0) * SWING * sr;
        let base = BASE * sr;
        for i in 0..out_l.len() {
            let (a, b) = ((TAU * self.phase).sin(), (TAU * (self.phase + 0.25)).sin());
            self.lines[0].write(in_l[i]);
            self.lines[1].write(in_r[i]);
            out_l[i] = self.lines[0].read(base + swing * (0.5 + 0.5 * a));
            out_r[i] = self.lines[1].read(base + swing * (0.5 + 0.5 * b));
            self.phase += inc;
            self.phase -= self.phase.floor();
        }
    }
}
