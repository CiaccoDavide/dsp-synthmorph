//! A stereo delay with feedback, a damping low-pass in the loop, an optional ping-pong
//! (the mono input bounces left, right, left, …) and a time in seconds or synced to the
//! tempo. Changing the time glides the read position, like tape, instead of jumping.

use super::Line;
use crate::modulation::Sync;

/// The longest delay, seconds.
pub const MAX: f32 = 4.0;
/// Highest feedback (below 1, so the repeats always die away).
pub const MAX_FEEDBACK: f32 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayParams {
    pub on: bool,
    /// Seconds, when not synced.
    pub time: f32,
    pub sync: Sync,
    /// 0..MAX_FEEDBACK.
    pub feedback: f32,
    /// 0 bright .. 1 dark repeats.
    pub damp: f32,
    pub pingpong: bool,
    /// Output level, 0..1.
    pub level: f32,
}

impl Default for DelayParams {
    fn default() -> Self {
        Self { on: true, time: 0.375, sync: Sync::Off, feedback: 0.35, damp: 0.3, pingpong: false, level: 0.5 }
    }
}

impl DelayParams {
    /// The delay time at `tempo`, seconds.
    pub fn seconds(&self, tempo: f32) -> f32 {
        let s = match self.sync.beats() {
            Some(b) => b * 60.0 / tempo.clamp(20.0, 999.0),
            None => self.time,
        };
        s.clamp(0.001, MAX)
    }

    /// Until the repeats are 60 dB down.
    pub fn tail(&self, tempo: f32) -> f32 {
        let fb = self.feedback.clamp(0.0, MAX_FEEDBACK);
        let repeats = if fb > 0.001 { (0.001f32).ln() / fb.ln() } else { 0.0 };
        self.seconds(tempo) * (1.0 + repeats)
    }
}

pub struct Delay {
    lines: [Line; 2],
    /// The current delay, samples (glides to the target).
    delay: f32,
    lp: [f32; 2],
    sample_rate: f32,
    primed: bool,
}

impl Delay {
    pub fn new(sample_rate: f32) -> Self {
        let n = (MAX * sample_rate) as usize + 4;
        Self { lines: [Line::new(n), Line::new(n)], delay: 1.0, lp: [0.0; 2], sample_rate, primed: false }
    }

    pub fn reset(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.lp = [0.0; 2];
        self.primed = false;
    }

    pub fn process(&mut self, in_l: &[f32], in_r: &[f32], out_l: &mut [f32], out_r: &mut [f32], p: &DelayParams, tempo: f32) {
        let target = (p.seconds(tempo) * self.sample_rate).max(1.0);
        if !self.primed {
            self.delay = target;
            self.primed = true;
        }
        // glide over about 50 ms
        let k = 1.0 - (-1.0 / (0.05 * self.sample_rate)).exp();
        let fb = p.feedback.clamp(0.0, MAX_FEEDBACK);
        let a = 1.0 - 0.9 * p.damp.clamp(0.0, 1.0);
        for i in 0..out_l.len() {
            self.delay += (target - self.delay) * k;
            if (target - self.delay).abs() < 1e-3 {
                self.delay = target;
            }
            let y = [self.lines[0].read(self.delay), self.lines[1].read(self.delay)];
            for (lp, y) in self.lp.iter_mut().zip(y) {
                *lp = crate::dsp::flush(*lp + a * (y - *lp));
            }
            let (wl, wr) = if p.pingpong {
                (0.5 * (in_l[i] + in_r[i]) + fb * self.lp[1], fb * self.lp[0])
            } else {
                (in_l[i] + fb * self.lp[0], in_r[i] + fb * self.lp[1])
            };
            self.lines[0].write(wl);
            self.lines[1].write(wr);
            out_l[i] = y[0];
            out_r[i] = y[1];
        }
    }
}
