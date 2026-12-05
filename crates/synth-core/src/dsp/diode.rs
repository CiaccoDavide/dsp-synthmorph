//! A diode-style four-pole low-pass, for acid basslines: four TPT one-poles with
//! unequal corners (three at 1.2 × the cutoff, one at 4 ×), so it falls about 18 dB in
//! the octave above the cutoff instead of a ladder's 24, and a one-pole high-pass
//! (100 Hz) in the feedback path, so resonance thins the bass instead of booming. The
//! whole loop is linear and solved without a unit delay (as in [`super::ladder`]).
//!
//! Feedback is kept below the point of self-oscillation, which depends on how far the
//! fourth corner sits above the other three (it is pushed closer when the corners hit
//! Nyquist): the filter squeals at full resonance but always rings down.

use super::{flush, prewarp};

/// The corners of the four stages, as multiples of the cutoff.
pub const CORNERS: [f32; 4] = [1.2, 1.2, 1.2, 4.0];
/// The feedback path's high-pass corner.
pub const FEEDBACK_HP_HZ: f32 = 100.0;
/// Full resonance as a fraction of the feedback that would self-oscillate.
pub const MARGIN: f32 = 0.93;

#[derive(Clone, Copy, Debug, Default)]
pub struct Diode {
    s: [f32; 4],
    hp: f32,
}

/// The feedback at which three equal poles and a fourth `ratio` times higher start to
/// oscillate, from below (exact: 4 at ratio 1, 4.32 at 2, 4.87 at 3.33, 5.10 at 4).
#[inline]
fn critical(ratio: f32) -> f32 {
    3.7 + 0.3 * ratio.clamp(1.0, 4.0)
}

impl Diode {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Filter one sample: cutoff `hz`, resonance 0..1.
    #[inline]
    pub fn tick(&mut self, x: f32, hz: f32, reso: f32, sample_rate: f32) -> f32 {
        let g = prewarp(hz * CORNERS[0], sample_rate);
        let g4 = prewarp(hz * CORNERS[3], sample_rate);
        let gh = prewarp(FEEDBACK_HP_HZ, sample_rate);
        let k = reso.clamp(0.0, 1.0) * MARGIN * critical(g4 / g);
        self.tick_g(x, [g, g, g, g4], gh, k)
    }

    /// The same with the stages' prewarped gains, the high-pass's and the feedback.
    #[inline]
    pub fn tick_g(&mut self, x: f32, g: [f32; 4], gh: f32, k: f32) -> f32 {
        // resonance takes level from the pass band above 100 Hz: give a little back
        let x = x * (1.0 + 0.3 * k);
        // each stage is y = G u + (1 - G) s; through all four, y4 = a u + b
        let big: [f32; 4] = g.map(|g| g / (1.0 + g));
        let (mut a, mut b) = (1.0f32, 0.0f32);
        for (gi, s) in big.iter().zip(self.s) {
            a *= gi;
            b = gi * b + (1.0 - gi) * s;
        }
        // the feedback high-pass: hp = (1 - Gh)(y4 - sh)
        let gh = gh / (1.0 + gh);
        let h = 1.0 - gh;
        // u = x - k hp(y4), solved for u
        let u = (x - k * h * (b - self.hp)) / (1.0 + k * h * a);
        let mut y = u;
        for (gi, s) in big.iter().zip(self.s.iter_mut()) {
            let v = (y - *s) * gi;
            let out = v + *s;
            *s = flush(out + v);
            y = out;
        }
        // advance the high-pass's low-pass state with the output
        let v = (y - self.hp) * gh;
        self.hp = flush(self.hp + 2.0 * v);
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_resonance_rings_down_at_every_cutoff() {
        for hz in [40.0, 200.0, 1000.0, 5000.0, 8000.0, 20_000.0] {
            let mut f = Diode::default();
            let mut peak = 0.0f32;
            let mut tail = 0.0f32;
            for i in 0..48_000 * 3 {
                let y = f.tick(if i == 0 { 1.0 } else { 0.0 }, hz, 1.0, 48_000.0);
                assert!(y.is_finite());
                if i < 48_000 / 2 {
                    peak = peak.max(y.abs());
                } else if i > 48_000 * 2 {
                    tail = tail.max(y.abs());
                }
            }
            assert!(tail < peak * 1e-3, "{hz} Hz: tail {tail:e} against a peak of {peak:e}");
        }
    }

    #[test]
    fn a_tail_flushes_to_exact_zero() {
        let mut f = Diode::default();
        f.tick(1.0, 50.0, 1.0, 48_000.0);
        let mut last = 1.0;
        for _ in 0..48_000 * 30 {
            last = f.tick(0.0, 50.0, 1.0, 48_000.0);
        }
        assert_eq!(last, 0.0);
    }
}
