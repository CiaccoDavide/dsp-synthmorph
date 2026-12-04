//! A zero-delay-feedback state-variable filter (the TPT form after Zavalishin and
//! Simper): 12 dB/octave low-pass, band-pass and high-pass from one structure.
//! Stable for any cutoff below Nyquist and any damping above zero.

use super::{flush, prewarp};

#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
}

/// One sample's three outputs.
#[derive(Clone, Copy, Debug)]
pub struct SvfOut {
    pub lp: f32,
    /// Band-pass scaled to unity gain at its centre.
    pub bp: f32,
    pub hp: f32,
}

/// Damping for a resonance of 0..1: 1/Q from sqrt 2 (Butterworth, -3 dB at the
/// cutoff) down to 0.02 (Q 50), never zero.
pub fn damping(reso: f32) -> f32 {
    let r = reso.clamp(0.0, 1.0);
    std::f32::consts::SQRT_2 + (0.02 - std::f32::consts::SQRT_2) * r
}

impl Svf {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Filter one sample at `hz` with damping `k` (see [`damping`]).
    #[inline]
    pub fn tick(&mut self, x: f32, hz: f32, k: f32, sample_rate: f32) -> SvfOut {
        self.tick_g(x, prewarp(hz, sample_rate), k)
    }

    /// The same with the prewarped gain `g` already computed.
    #[inline]
    pub fn tick_g(&mut self, x: f32, g: f32, k: f32) -> SvfOut {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = flush(2.0 * v1 - self.ic1);
        self.ic2 = flush(2.0 * v2 - self.ic2);
        SvfOut { lp: v2, bp: k * v1, hp: x - k * v1 - v2 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tail_flushes_to_exact_zero() {
        let mut f = Svf::default();
        f.tick(1.0, 50.0, damping(1.0), 48_000.0);
        let mut last = 1.0;
        for _ in 0..48_000 * 20 {
            last = f.tick(0.0, 50.0, damping(1.0), 48_000.0).lp;
        }
        assert_eq!(last, 0.0);
        assert_eq!((f.ic1, f.ic2), (0.0, 0.0));
    }
}
