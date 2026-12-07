//! A 4-pole (24 dB/octave) low-pass ladder: four TPT one-pole stages with global
//! feedback, solved without a unit delay (Zavalishin, "The Art of VA Filter Design").
//! Linear, so it stays stable for any feedback below 4; resonance stops short of that.
//!
//! The cutoff is the -3 dB point with no resonance: the poles sit higher, by
//! [`POLE_SPREAD`] in prewarped units, and come down to the cutoff as resonance rises
//! so the resonant peak lands where the knob says.

use super::{flush, prewarp};

/// Each of four equal one-poles is -0.75 dB where the cascade is -3 dB:
/// 1 / sqrt(2^(1/4) - 1).
pub const POLE_SPREAD: f32 = 2.299_174;
/// Feedback at full resonance (4 would self-oscillate forever).
pub const MAX_FEEDBACK: f32 = 3.9;

#[derive(Clone, Copy, Debug, Default)]
pub struct Ladder {
    s: [f32; 4],
}

impl Ladder {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Filter one sample: cutoff `hz`, resonance 0..1.
    #[inline]
    pub fn tick(&mut self, x: f32, hz: f32, reso: f32, sample_rate: f32) -> f32 {
        let r = reso.clamp(0.0, 1.0);
        let g = prewarp(hz, sample_rate) * POLE_SPREAD.powf(1.0 - r);
        self.tick_g(x, g, r * MAX_FEEDBACK)
    }

    /// The same with the pole gain `g` and feedback `k` computed.
    #[inline]
    pub fn tick_g(&mut self, x: f32, g: f32, k: f32) -> f32 {
        // resonance takes level from the pass band: give some back (before the loop,
        // so the zero-delay solution below stays exact)
        let x = x * (1.0 + 0.6 * k);
        let big_g = g / (1.0 + g);
        let beta = 1.0 / (1.0 + g);
        // the output if the input were zero, through all four stages
        let sum = big_g * big_g * big_g * beta * self.s[0] + big_g * big_g * beta * self.s[1] + big_g * beta * self.s[2] + beta * self.s[3];
        let g4 = big_g * big_g * big_g * big_g;
        let y4 = (g4 * x + sum) / (1.0 + k * g4);
        let mut u = x - k * y4;
        for s in &mut self.s {
            let v = (u - *s) * big_g;
            let y = v + *s;
            *s = flush(y + v);
            u = y;
        }
        u
    }
}

/// `tanh`, from its 7/6 Padé approximant: within 1e-4 everywhere (1.5e-5 over ±4),
/// with one division. Odd, monotonic, and exactly ±1 bound.
#[inline]
pub fn fast_tanh(x: f32) -> f32 {
    x * tanh_ratio(x)
}

/// `tanh(x) / x` (1 at 0), the secant slope the nonlinear ladder linearises with.
#[inline]
pub fn tanh_ratio(x: f32) -> f32 {
    let c = x.clamp(-4.97, 4.97);
    let x2 = c * c;
    let r = (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2))) / (135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + 28.0 * x2)));
    // past the clamp, tanh is 1: the ratio falls as 1 / |x|
    if x.abs() > 4.97 { r * c / x } else { r }
}

/// A transistor ladder: the same four TPT stages, but each stage moves by the
/// difference of `tanh` of its input and of its output, `y' = g (tanh u − tanh y)`, and
/// the input pair saturates the feedback sum, `u = tanh(x − k y4)`. Driven harder, it
/// compresses, grows odd harmonics and growls; past `k = 4` it self-oscillates, and
/// the `tanh` holds the oscillation to a near sine.
///
/// Solved without a unit delay: each `tanh` is replaced by its secant through 0 at the
/// previous sample's value (`tanh v ≈ v · tanh(v₀)/v₀`), which keeps the loop linear in
/// this sample's input, so it is solved exactly like [`Ladder`]. The slopes are then
/// worked out again from the solution for the next sample. Every slope is between 0
/// and 1, so each stage stays passive at any drive. At small signals it is the linear
/// ladder (with the same pole gain `g` and no pass-band make-up).
///
/// Each stage has its own capacitor factor (`caps`, 1 = nominal), for component
/// mismatch.
#[derive(Clone, Copy, Debug)]
pub struct NonlinearLadder {
    s: [f32; 4],
    /// The secant slopes of the input pair and of the four stage outputs.
    slope: [f32; 5],
}

impl Default for NonlinearLadder {
    fn default() -> Self {
        Self { s: [0.0; 4], slope: [1.0; 5] }
    }
}

impl NonlinearLadder {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// One sample: the input `x` (already scaled by the drive), the prewarped pole gain
    /// `g`, each stage's capacitor factor and the feedback `k` (4 is the edge of
    /// self-oscillation). Returns the fourth stage's output.
    #[inline]
    pub fn tick(&mut self, x: f32, g: f32, caps: [f32; 4], k: f32) -> f32 {
        // each stage: y = a u + b, from y = s + g (t_in u − t_out y)
        let mut a = [0.0f32; 4];
        let mut b = [0.0f32; 4];
        let (mut big_a, mut big_b) = (1.0f32, 0.0f32);
        for i in 0..4 {
            let gi = g / caps[i];
            let d = 1.0 / (1.0 + gi * self.slope[i + 1]);
            a[i] = gi * self.slope[i] * d;
            b[i] = self.s[i] * d;
            big_a *= a[i];
            big_b = a[i] * big_b + b[i];
        }
        // y4 = A u0 + B, u0 = x − k y4
        let u0 = (x - k * big_b) / (1.0 + k * big_a);
        let mut u = u0;
        let mut ys = [0.0f32; 4];
        for i in 0..4 {
            let y = a[i] * u + b[i];
            self.s[i] = flush(2.0 * y - self.s[i]);
            ys[i] = y;
            u = y;
        }
        self.slope[0] = tanh_ratio(u0);
        for (slope, &y) in self.slope[1..].iter_mut().zip(&ys) {
            *slope = tanh_ratio(y);
        }
        u
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_tanh_is_within_1e_4_of_tanh() {
        for i in -60_000..=60_000 {
            let x = i as f32 * 1e-4;
            assert!((fast_tanh(x) - x.tanh()).abs() < 1e-4, "{x}: {} against {}", fast_tanh(x), x.tanh());
        }
        assert!(fast_tanh(100.0) <= 1.0 && fast_tanh(-100.0) >= -1.0);
        assert_eq!(tanh_ratio(0.0), 1.0);
    }

    /// The gain at `hz` of a ladder fed a sine at `amp`, in dB (after it settles).
    fn gain(hz: f32, amp: f32, k: f32, nonlinear: bool) -> f32 {
        let sr = 96_000.0;
        let g = prewarp(1_000.0, sr) * POLE_SPREAD;
        let (mut lin, mut nl) = (Ladder::default(), NonlinearLadder::default());
        let n = 96_000;
        let mut peak = 0.0f32;
        for i in 0..n {
            // the phase in cycles, wrapped in f64 (an f32 argument of 1e5 rad is noisy)
            let ph = (hz as f64 * i as f64 / sr as f64).fract() as f32;
            let x = amp * (2.0 * std::f32::consts::PI * ph).sin();
            let y = if nonlinear { nl.tick(x, g, [1.0; 4], k) } else { lin.tick_g(x / (1.0 + 0.6 * k), g, k) };
            if i > n / 2 {
                peak = peak.max(y.abs());
            }
        }
        20.0 * (peak / amp).log10()
    }

    #[test]
    fn at_small_signals_it_is_the_linear_ladder() {
        for hz in [100.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0] {
            for k in [0.0, 2.0] {
                let (a, b) = (gain(hz, 1e-3, k, false), gain(hz, 1e-3, k, true));
                assert!((a - b).abs() < 0.5, "{hz} Hz, k {k}: linear {a:.2} dB, nonlinear {b:.2} dB");
            }
        }
    }

    #[test]
    fn it_falls_24_db_an_octave_and_slews_when_driven_near_its_cutoff() {
        let slope = gain(8_000.0, 1e-3, 0.0, true) - gain(16_000.0, 1e-3, 0.0, true);
        assert!((21.0..27.0).contains(&slope), "{slope:.1} dB an octave");
        // each stage moves at most 2g a sample: a loud tone near the cutoff can't keep up
        let soft = gain(2_000.0, 0.1, 0.0, true);
        let hard = gain(2_000.0, 3.0, 0.0, true);
        assert!(hard < soft - 3.0, "{soft:.1} dB at 0.1, {hard:.1} dB at 3");
    }

    #[test]
    fn past_4_it_sings_a_bounded_sine_at_the_cutoff() {
        let sr = 96_000.0;
        let g = prewarp(1_000.0, sr);
        let mut f = NonlinearLadder::default();
        let n = 96_000 * 2;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            out.push(f.tick(if i == 0 { 0.1 } else { 0.0 }, g, [1.0; 4], 4.4));
        }
        let tail = &out[n / 2..];
        let peak = tail.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.1 && peak < 3.0, "it sings, bounded: {peak}");
        // upward zero crossings give the frequency
        let ups: Vec<usize> = (1..tail.len()).filter(|&i| tail[i - 1] < 0.0 && tail[i] >= 0.0).collect();
        let hz = (ups.len() - 1) as f32 * sr / (ups[ups.len() - 1] - ups[0]) as f32;
        assert!((hz / 1_000.0 - 1.0).abs() < 0.03, "{hz:.1} Hz");
    }

    #[test]
    fn it_stays_finite_at_any_drive_and_rate() {
        for sr in [88_200.0, 96_000.0, 192_000.0] {
            let mut f = NonlinearLadder::default();
            let g = prewarp(5_000.0, sr);
            let mut rng = 1u32;
            for i in 0..(sr as usize * 10) {
                rng ^= rng << 13;
                rng ^= rng >> 17;
                rng ^= rng << 5;
                let x = 40.0 * (rng as f32 / u32::MAX as f32 - 0.5) + if i % 1000 < 500 { 20.0 } else { -20.0 };
                let y = f.tick(x, g, [1.0, 0.98, 1.02, 1.0], 4.5);
                assert!(y.is_finite() && y.abs() < 100.0, "{sr}: {y} at {i}");
            }
        }
    }

    #[test]
    fn a_tail_flushes_to_exact_zero() {
        let mut f = Ladder::default();
        f.tick(1.0, 50.0, 1.0, 48_000.0);
        let mut last = 1.0;
        for _ in 0..48_000 * 20 {
            last = f.tick(0.0, 50.0, 1.0, 48_000.0);
        }
        assert_eq!(last, 0.0);
        assert_eq!(f.s, [0.0; 4]);
    }
}
