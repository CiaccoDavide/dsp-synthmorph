//! Band-limited steps and corners from a table, for oscillators whose edges fall
//! anywhere inside a sample and must stay clean far up the spectrum (Rip's hard sync
//! first). A jump or a change of slope is smeared over 16 samples by the integral of a
//! Kaiser-windowed sinc (and its integral again for a slope), looked up at 512 positions
//! between two samples. The output comes 8 samples late.
//!
//! The two-sample polyBLEPs in `dsp::blep` are cheaper, but near the Nyquist frequency
//! they let through aliases about 30 dB down: enough for a free-running saw, not for a
//! synced one whose resets land on every cycle.
//!
//! The table is built once, outside the audio thread ([`tables`] in `reset` or `new`),
//! and shared.

use std::f64::consts::PI;
use std::sync::OnceLock;

/// The corrections' length, in samples; the output is half of it late.
pub const TAPS: usize = 16;
pub const DELAY: usize = TAPS / 2;
const MASK: usize = TAPS - 1;
/// Positions between two samples in the table (interpolated linearly).
const PHASES: usize = 512;
/// The kernel's cutoff (a fraction of the sample rate) and window: the stopband begins
/// at about half the sample rate, so nothing folds back above -70 dB.
const CUTOFF: f64 = 0.36;
const BETA: f64 = 7.0;

pub struct Tables {
    /// The residual (band-limited step minus the hard step) for a jump of +1, and
    /// (band-limited ramp minus the hard ramp) for a slope change of +1 a sample, each
    /// as `PHASES + 1` rows of `TAPS`.
    step: Vec<[f32; TAPS]>,
    ramp: Vec<[f32; TAPS]>,
}

/// The shared tables, built on first use (allocates: call it from `reset`).
pub fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(build)
}

/// The modified Bessel function I0, by its series.
fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..64 {
        term *= (x / (2.0 * k as f64)).powi(2);
        sum += term;
        if term < 1e-17 * sum {
            break;
        }
    }
    sum
}

fn build() -> Tables {
    let d = DELAY as f64;
    // the kernel on a grid of 1 / PHASES samples across [-DELAY, DELAY]
    let n = TAPS * PHASES + 1;
    let at = |i: usize| i as f64 / PHASES as f64 - d;
    let kernel: Vec<f64> = (0..n)
        .map(|i| {
            let t = at(i);
            let r = (t / d).clamp(-1.0, 1.0);
            let window = bessel_i0(BETA * (1.0 - r * r).sqrt()) / bessel_i0(BETA);
            let x = 2.0 * CUTOFF * t;
            let sinc = if x.abs() < 1e-12 { 1.0 } else { (PI * x).sin() / (PI * x) };
            2.0 * CUTOFF * sinc * window
        })
        .collect();
    let h = 1.0 / PHASES as f64;
    let integrate = |f: &[f64]| {
        let mut out = vec![0.0; f.len()];
        for i in 1..f.len() {
            out[i] = out[i - 1] + 0.5 * h * (f[i] + f[i - 1]);
        }
        out
    };
    let mut step = integrate(&kernel);
    let total = step[n - 1];
    step.iter_mut().for_each(|v| *v /= total);
    let mut ramp = integrate(&step);
    // the band-limited ramp meets the hard one at DELAY: take out what the numerics leave
    let err = ramp[n - 1] - d;
    for i in 0..n {
        ramp[i] -= err * step[i];
    }
    let mut rows = (Vec::with_capacity(PHASES + 1), Vec::with_capacity(PHASES + 1));
    for p in 0..=PHASES {
        let (mut s, mut r) = ([0.0f32; TAPS], [0.0f32; TAPS]);
        for j in 0..TAPS {
            // the tap j samples after the earliest one, an event p / PHASES of a sample
            // before tap DELAY
            let i = j * PHASES + p;
            let t = at(i);
            // the event lies after the sample before tap DELAY and no later than tap
            // DELAY (the sample being made, whose naive value already holds the jump), so
            // the hard step starts at tap DELAY at either end of the table
            s[j] = (step[i] - if j >= DELAY { 1.0 } else { 0.0 }) as f32;
            r[j] = (ramp[i] - t.max(0.0)) as f32;
        }
        rows.0.push(s);
        rows.1.push(r);
    }
    Tables { step: rows.0, ramp: rows.1 }
}

/// One oscillator's pending corrections: a ring of the next `TAPS` output samples.
#[derive(Clone, Copy, Debug, Default)]
pub struct Corrector {
    buf: [f32; TAPS],
    pos: usize,
}

impl Corrector {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    fn add(&mut self, rows: &[[f32; TAPS]], x: f32, amount: f32) {
        let f = x.clamp(0.0, 1.0) * PHASES as f32;
        let p = (f as usize).min(PHASES - 1);
        let w = f - p as f32;
        let (a, b) = (&rows[p], &rows[p + 1]);
        for j in 0..TAPS {
            self.buf[(self.pos + j) & MASK] += amount * (a[j] + (b[j] - a[j]) * w);
        }
    }

    /// A jump of `h` (after minus before), `x` samples (0..1) before the sample being made.
    #[inline]
    pub fn step(&mut self, t: &Tables, x: f32, h: f32) {
        self.add(&t.step, x, h);
    }

    /// A change of slope of `c` a sample, `x` samples before the sample being made.
    #[inline]
    pub fn ramp(&mut self, t: &Tables, x: f32, c: f32) {
        self.add(&t.ramp, x, c);
    }

    /// Adds the naive value of the sample being made and returns the corrected output
    /// from `DELAY` samples ago.
    #[inline]
    pub fn push(&mut self, naive: f32) -> f32 {
        self.buf[(self.pos + DELAY) & MASK] += naive;
        let out = self.buf[self.pos];
        self.buf[self.pos] = 0.0;
        self.pos = (self.pos + 1) & MASK;
        out
    }

    /// Flush tiny leftovers to zero (once per block).
    pub fn settle(&mut self) {
        for v in &mut self.buf {
            *v = super::flush(*v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_residuals_vanish_at_both_ends() {
        let t = tables();
        for rows in [&t.step, &t.ramp] {
            for row in rows.iter() {
                assert!(row[0].abs() < 1e-3 && row[TAPS - 1].abs() < 1e-3, "{row:?}");
            }
        }
    }

    #[test]
    fn a_step_right_on_a_sample_is_as_smooth_as_one_just_after_it() {
        // jumps of 2 at x just above 0 (the first table row) and a little later: their
        // outputs differ only by the tiny shift, and none steps further than the middle one
        let t = tables();
        let run = |x: f32| {
            let mut c = Corrector::default();
            (0..40)
                .map(|n| {
                    if n == 20 {
                        c.step(t, x, -2.0);
                    }
                    c.push(if n >= 20 { -1.0 } else { 1.0 })
                })
                .collect::<Vec<f32>>()
        };
        let worst = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        let middle = worst(&run(0.5));
        for x in [0.0, 0.0005, 0.001, 0.003, 0.9995, 1.0] {
            let out = run(x);
            assert!(worst(&out) <= middle + 1e-3, "x {x}: steps {:.3}, x 0.5 steps {middle:.3}", worst(&out));
        }
        let (a, b) = (run(0.0005), run(0.003));
        let diff = a.iter().zip(&b).map(|(p, q)| (p - q).abs()).fold(0.0f32, f32::max);
        assert!(diff < 0.01, "x 0.0005 and 0.003 differ by {diff}");
    }

    #[test]
    fn a_step_lands_on_its_value_and_its_middle_at_the_event() {
        // a jump of 1 halfway between two samples: the corrected output crosses 0.5 there
        let t = tables();
        let mut c = Corrector::default();
        let mut out = Vec::new();
        for n in 0..40 {
            if n == 20 {
                c.step(t, 0.5, 1.0);
            }
            out.push(c.push(if n >= 20 { 1.0 } else { 0.0 }));
        }
        assert!(out[..20 + DELAY - TAPS / 2].iter().all(|v| v.abs() < 1e-3));
        assert!(out[20 + DELAY + TAPS / 2..].iter().all(|v| (v - 1.0).abs() < 1e-3));
        let (a, b) = (out[20 + DELAY - 1], out[20 + DELAY]);
        assert!(((a + b) / 2.0 - 0.5).abs() < 0.02, "{a} {b}");
    }
}
