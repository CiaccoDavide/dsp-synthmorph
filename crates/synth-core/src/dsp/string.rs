//! A digital waveguide string: one delay line closed through a fractional-delay
//! all-pass (exact tuning at every note), a chain of dispersion all-passes (stiffness:
//! overtones run sharp) and a one-pole loss filter (high harmonics die first), scaled
//! so the fundamental decays in a set T60.
//!
//! [`Tune`] works out the loop for a frequency; [`Waveguide`] runs it. Strand and Snap
//! use it, and the later string engines (Quill, Jawari, Bow, Bloom) are meant to reuse
//! it. The buffer is sized in [`Waveguide::new`]; nothing here allocates afterwards.

use super::flush;
use std::f32::consts::{PI, TAU};

/// Dispersion all-passes in the loop. At zero stiffness each is a plain one-sample
/// delay, so the loop always holds them.
pub const STAGES: usize = 4;
/// The loop gain never reaches 1, so nothing in the loop can grow, DC included.
const MAX_GAIN: f32 = 0.99999;

/// A first-order all-pass `(a + z^-1) / (1 + a z^-1)`, transposed direct form II.
#[derive(Clone, Copy, Debug, Default)]
pub struct Allpass1 {
    s: f32,
}

impl Allpass1 {
    #[inline]
    pub fn tick(&mut self, x: f32, a: f32) -> f32 {
        let y = a * x + self.s;
        self.s = x - a * y;
        y
    }

    pub fn reset(&mut self) {
        self.s = 0.0;
    }

    /// The output the next [`tick`](Self::tick) with input `x` and coefficient `a` would
    /// give without `a * x`: what the state alone contributes.
    #[inline]
    pub fn state(&self) -> f32 {
        self.s
    }

    /// Set the state so the next tick with input `x` and coefficient `a` gives exactly
    /// `y`: bridges a jump in the delay before the all-pass (Bow's neck segment).
    #[inline]
    pub fn hold(&mut self, y: f32, x: f32, a: f32) {
        self.s = y - a * x;
    }

    pub fn flush(&mut self) {
        self.s = flush(self.s);
    }
}

/// The phase delay, in samples, of [`Allpass1`] with coefficient `a` at `w` rad/sample.
pub fn allpass_delay(a: f32, w: f32) -> f32 {
    let (s, c) = w.sin_cos();
    ((s).atan2(a + c) - (a * s).atan2(1.0 + a * c)) / w
}

/// The coefficient that gives [`Allpass1`] a phase delay of exactly `d` samples at
/// `w` rad/sample (Thiran's first-order design, made exact at `w`). Use `d` in 0.5..1.5.
pub fn fractional(d: f32, w: f32) -> f32 {
    ((1.0 - d) * 0.5 * w).sin() / ((1.0 + d) * 0.5 * w).sin()
}

/// The phase delay of the one-pole low-pass `(1 - p) / (1 - p z^-1)` at `w`.
pub fn lowpass_delay(p: f32, w: f32) -> f32 {
    let (s, c) = w.sin_cos();
    (p * s).atan2(1.0 - p * c) / w
}

/// The magnitude of that low-pass at `w`.
pub fn lowpass_gain(p: f32, w: f32) -> f32 {
    (1.0 - p) / (1.0 - 2.0 * p * w.cos() + p * p).sqrt()
}

/// One string's loop settings for one frequency, as continuous values a render call
/// can ramp between.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tune {
    /// What the delay line and the fractional all-pass must add up to, in samples.
    pub delay: f32,
    /// The fundamental, in rad/sample.
    pub w: f32,
    /// The dispersion all-passes' coefficient (0 = none, toward -1 = stiffer).
    pub disp: f32,
    /// The loss filter's pole (0 = no extra loss for high harmonics).
    pub pole: f32,
    /// The loop gain.
    pub gain: f32,
}

impl Tune {
    /// The loop for `hz`, ringing for `t60` seconds at the fundamental, with
    /// `loss` dB/s per Hz² more for higher harmonics (the f² law of real strings) and
    /// `stiff` in 0..1.
    pub fn new(hz: f32, sample_rate: f32, t60: f32, loss: f32, stiff: f32) -> Self {
        let w = TAU * hz / sample_rate;
        let period = sample_rate / hz;
        // the loss filter: per loop it takes about 4.34 K w^2 dB at w, K = p / (1 - p)^2
        let k = loss / (hz * 4.342_945 * (TAU / sample_rate).powi(2));
        let pole = if k > 1e-9 { ((2.0 * k + 1.0) - (4.0 * k + 1.0).sqrt()) / (2.0 * k) } else { 0.0 };
        // stiffness: the all-passes' corner moves from far above the note down to 4 x f0
        let disp = if stiff <= 0.0 {
            0.0
        } else {
            let corner = (4.0 * hz * (6.0 * (1.0 - stiff.min(1.0))).exp2()).min(0.25 * sample_rate);
            let t = (PI * corner / sample_rate).tan();
            (t - 1.0) / (t + 1.0)
        };
        let mut disp = disp;
        let mut pole = pole;
        let mut delay = period - lowpass_delay(pole, w) - STAGES as f32 * allpass_delay(disp, w);
        if delay < 1.5 {
            // very high notes: give up stiffness and damping before tuning
            disp = 0.0;
            pole = 0.0;
            delay = (period - STAGES as f32).max(1.5);
        }
        let gain = (10f32.powf(-3.0 / (t60 * hz)) / lowpass_gain(pole, w)).min(MAX_GAIN);
        Self { delay, w, disp, pole, gain }
    }

    /// Straight-line blend toward `to` (t in 0..1).
    pub fn lerp(&self, to: &Tune, t: f32) -> Tune {
        let m = |a: f32, b: f32| a + (b - a) * t;
        Tune { delay: m(self.delay, to.delay), w: m(self.w, to.w), disp: m(self.disp, to.disp), pole: m(self.pole, to.pole), gain: m(self.gain, to.gain) }
    }

    /// The integer delay-line length and the fractional all-pass coefficient.
    pub fn split(&self) -> (usize, f32) {
        let len = (self.delay - 0.5).floor().max(1.0);
        (len as usize, fractional(self.delay - len, self.w))
    }
}

/// One string loop.
#[derive(Clone, Debug)]
pub struct Waveguide {
    buf: Vec<f32>,
    mask: usize,
    pos: usize,
    frac: Allpass1,
    disp: [Allpass1; STAGES],
    lp: f32,
    /// The last sample's length and fractional coefficient, to bridge a change.
    len: usize,
    coef: f32,
}

impl Waveguide {
    /// A string that can hold `max_delay` samples. Allocates.
    pub fn new(max_delay: usize) -> Self {
        let cap = (max_delay + 2).next_power_of_two();
        Self { buf: vec![0.0; cap], mask: cap - 1, pos: 0, frac: Allpass1::default(), disp: [Allpass1::default(); STAGES], lp: 0.0, len: 0, coef: 0.0 }
    }

    /// The longest delay this string holds.
    pub fn max_delay(&self) -> usize {
        self.buf.len() - 2
    }

    /// Silence the string, then load `shape` so it is read out from the next sample on,
    /// one period of `len` samples (repeated if `shape` is shorter).
    pub fn pluck(&mut self, shape: &[f32], len: usize) {
        self.buf.fill(0.0);
        self.frac.reset();
        for d in &mut self.disp {
            d.reset();
        }
        self.lp = 0.0;
        let len = len.min(self.max_delay());
        self.len = 0;
        if shape.is_empty() {
            return;
        }
        let start = self.pos + self.buf.len() - len;
        for i in 0..len {
            self.buf[(start + i) & self.mask] = shape[i % shape.len()];
        }
    }

    /// Add `x` to the string where the next [`tick`](Self::tick) with this `len` reads,
    /// so it sounds at once and then travels round the loop. Fed one sample a tick for
    /// a whole period, a shape fills the loop exactly, its all-passes included (Quill's
    /// plucks; Snap's key-up pulse into a ringing string).
    #[inline]
    pub fn excite(&mut self, x: f32, len: usize) {
        let l = len.clamp(1, self.max_delay());
        let i = (self.pos + self.buf.len() - l) & self.mask;
        self.buf[i] += x;
    }

    /// One sample: read the string (through the fractional all-pass, so a moving
    /// pitch reads smoothly), close the loop and return the string's output.
    #[inline]
    pub fn tick(&mut self, len: usize, frac: f32, t: &Tune) -> f32 {
        let len = len.min(self.max_delay());
        let read = |l: usize| self.buf[(self.pos + self.buf.len() - l) & self.mask];
        let x = read(len);
        if len != self.len && self.len != 0 {
            // the length moved (a bend): set the all-pass so this sample comes out where
            // the old length and coefficient would have put it, with no step
            let held = self.coef * read(self.len) + self.frac.s;
            self.frac.s = held - frac * x;
        }
        self.len = len;
        self.coef = frac;
        let out = self.frac.tick(x, frac);
        let mut y = out;
        for d in &mut self.disp {
            y = d.tick(y, t.disp);
        }
        self.lp = (1.0 - t.pole) * y + t.pole * self.lp;
        self.buf[self.pos] = flush(t.gain * self.lp);
        self.pos = (self.pos + 1) & self.mask;
        out
    }

    /// Flush the filter states to zero once they are tiny (call once per block).
    pub fn settle(&mut self) {
        self.frac.flush();
        for d in &mut self.disp {
            d.flush();
        }
        self.lp = flush(self.lp);
    }
}

/// A feedforward comb `x[n] - x[n - d]` with a fractional delay (linear
/// interpolation). On a string's output, `d` = position x period notches every
/// 1/position-th harmonic: where it was plucked, or where a pickup sits.
#[derive(Clone, Debug)]
pub struct Comb {
    buf: Vec<f32>,
    mask: usize,
    pos: usize,
}

impl Comb {
    /// A comb that can delay up to `max_delay` samples. Allocates.
    pub fn new(max_delay: usize) -> Self {
        let cap = (max_delay + 2).next_power_of_two();
        Self { buf: vec![0.0; cap], mask: cap - 1, pos: 0 }
    }

    pub fn clear(&mut self) {
        self.buf.fill(0.0);
    }

    #[inline]
    pub fn tick(&mut self, x: f32, d: f32) -> f32 {
        self.buf[self.pos] = x;
        let d = d.clamp(0.0, (self.buf.len() - 2) as f32);
        let (di, df) = (d as usize, d - d.floor());
        let a = self.buf[(self.pos + self.buf.len() - di) & self.mask];
        let b = self.buf[(self.pos + self.buf.len() - di - 1) & self.mask];
        self.pos = (self.pos + 1) & self.mask;
        x - (a + (b - a) * df)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fractional_allpass_has_the_asked_delay() {
        for w in [0.01, 0.3, 1.0] {
            for d in [0.5, 0.9, 1.4] {
                let got = allpass_delay(fractional(d, w), w);
                assert!((got - d).abs() < 1e-4, "w {w} d {d}: {got}");
            }
        }
    }

    #[test]
    fn a_tuned_loop_adds_up_to_one_period() {
        for (hz, stiff) in [(110.0, 0.0), (440.0, 1.0), (4186.0, 0.5)] {
            let t = Tune::new(hz, 48_000.0, 3.0, 13e-6, stiff);
            let (len, a) = t.split();
            let total = len as f32 + allpass_delay(a, t.w) + STAGES as f32 * allpass_delay(t.disp, t.w) + lowpass_delay(t.pole, t.w);
            assert!((total - 48_000.0 / hz).abs() < 1e-2, "{hz} Hz: {total}");
        }
    }
}
