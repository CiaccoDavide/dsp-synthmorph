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

#[cfg(test)]
mod tests {
    use super::*;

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
