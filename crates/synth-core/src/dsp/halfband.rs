//! A 2× decimator for engines that run oversampled (Fold first): a polyphase IIR
//! halfband, two chains of first-order all-passes whose outputs are averaged (the
//! classic elliptic halfband, after Valenzuela and Constantinides as in de Soras's
//! "hiir"). It passes everything below about 0.45 of the output's Nyquist frequency flat
//! and takes the band that would fold back above it down by more than 60 dB.
//!
//! The coefficients are worked out in [`Halfband::new`] without allocating, so a voice can
//! hold one in a fixed-size struct.

use super::string::Allpass1;
use std::f64::consts::PI;

/// All-passes in the two chains together. Six (three a chain) with a transition of 0.05
/// of the input rate reject the folding band by about 80 dB.
const COEFS: usize = 6;
/// The transition band's width, as a fraction of the input sample rate: the passband ends
/// at 0.25 − TRANSITION / 2 of it and the stopband starts at 0.25 + TRANSITION / 2.
const TRANSITION: f64 = 0.05;

#[derive(Clone, Copy, Debug)]
pub struct Halfband {
    coefs: [f32; COEFS],
    even: [Allpass1; COEFS / 2],
    odd: [Allpass1; COEFS / 2],
}

impl Default for Halfband {
    fn default() -> Self {
        Self::new()
    }
}

impl Halfband {
    pub fn new() -> Self {
        Self { coefs: design(), even: [Allpass1::default(); COEFS / 2], odd: [Allpass1::default(); COEFS / 2] }
    }

    pub fn reset(&mut self) {
        for a in self.even.iter_mut().chain(self.odd.iter_mut()) {
            a.reset();
        }
    }

    /// Two input samples (the earlier first) in, one output sample out. The filter is
    /// `(A(z²) + z⁻¹ B(z²)) / 2`, A holding the even coefficients and B the odd; at the
    /// pair's second sample A sees that sample and B the one before it.
    #[inline]
    pub fn process(&mut self, x0: f32, x1: f32) -> f32 {
        let mut a = x1;
        for (k, s) in self.even.iter_mut().enumerate() {
            a = s.tick(a, self.coefs[2 * k]);
        }
        let mut b = x0;
        for (k, s) in self.odd.iter_mut().enumerate() {
            b = s.tick(b, self.coefs[2 * k + 1]);
        }
        0.5 * (a + b)
    }

    /// Flush the all-passes' states to zero once they are tiny (call once per block).
    pub fn settle(&mut self) {
        for a in self.even.iter_mut().chain(self.odd.iter_mut()) {
            a.flush();
        }
    }
}

/// The all-pass coefficients for `COEFS` and `TRANSITION`, from the elliptic halfband's
/// closed form (all in f64; no allocation).
fn design() -> [f32; COEFS] {
    let order = (2 * COEFS + 1) as f64;
    let k = ((1.0 - 2.0 * TRANSITION) * PI / 4.0).tan().powi(2);
    let kk = (1.0 - k * k).powf(0.25);
    let e = 0.5 * (1.0 - kk) / (1.0 + kk);
    let e4 = e.powi(4);
    let q = e * (1.0 + e4 * (2.0 + e4 * (15.0 + 150.0 * e4)));
    let mut out = [0.0f32; COEFS];
    for (i, c) in out.iter_mut().enumerate() {
        let n = (i + 1) as f64;
        // the two theta-like series of the elliptic design
        let mut num = 0.0;
        let mut sign = 1.0;
        for m in 0..64 {
            let m = m as f64;
            let term = q.powf(m * (m + 1.0)) * ((2.0 * m + 1.0) * n * PI / order).sin() * sign;
            num += term;
            sign = -sign;
            if term.abs() < 1e-30 {
                break;
            }
        }
        let mut den = 0.0;
        let mut sign = -1.0;
        for m in 1..64 {
            let m = m as f64;
            let term = q.powf(m * m) * (2.0 * m * n * PI / order).cos() * sign;
            den += term;
            sign = -sign;
            if term.abs() < 1e-30 {
                break;
            }
        }
        let w = num * q.powf(0.25) / (den + 0.5);
        let w2 = w * w;
        let x = ((1.0 - w2 * k) * (1.0 - w2 / k)).sqrt() / (1.0 + w2);
        *c = ((1.0 - x) / (1.0 + x)) as f32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The level (relative to the input's) of a sine at `hz_in` (a fraction of the input
    /// rate) after decimation, measured on the output by correlating with the frequency
    /// it lands on.
    fn gain(hz_in: f64) -> f64 {
        let mut h = Halfband::new();
        let n_out = 1 << 15;
        let mut out = Vec::with_capacity(n_out);
        for n in 0..n_out {
            let t0 = (2 * n) as f64;
            let x = |t: f64| (2.0 * PI * hz_in * t).sin() as f32;
            out.push(h.process(x(t0), x(t0 + 1.0)) as f64);
        }
        // the output frequency (folded at the output's Nyquist)
        let mut f_out = (2.0 * hz_in).fract();
        if f_out > 0.5 {
            f_out = 1.0 - f_out;
        }
        let skip = 4096;
        let (mut c, mut s) = (0.0, 0.0);
        for (n, y) in out.iter().enumerate().skip(skip) {
            let ph = 2.0 * PI * f_out * n as f64;
            c += y * ph.cos();
            s += y * ph.sin();
        }
        2.0 * (c * c + s * s).sqrt() / (n_out - skip) as f64
    }

    fn db(x: f64) -> f64 {
        20.0 * x.max(1e-12).log10()
    }

    #[test]
    fn the_passband_is_flat_below_0_4_of_the_output_nyquist() {
        // the output's Nyquist is a quarter of the input rate
        for k in 1..=20 {
            let hz = 0.25 * 0.4 * k as f64 / 20.0;
            let g = db(gain(hz));
            assert!(g.abs() < 0.1, "{hz:.4} of the input rate: {g:.3} dB");
        }
    }

    #[test]
    fn what_would_fold_back_is_60_db_down() {
        // everything from 0.55 of the output's Nyquist mirrored above it: input
        // frequencies from 0.25 + 0.025 of the input rate to its Nyquist
        for k in 0..=20 {
            let hz = 0.275 + (0.5 - 0.275) * k as f64 / 20.0 - 1e-4;
            let g = db(gain(hz));
            assert!(g < -60.0, "{hz:.4} of the input rate: {g:.1} dB");
        }
    }

    #[test]
    fn the_coefficients_are_stable_all_passes() {
        for c in design() {
            assert!(c > 0.0 && c < 1.0, "{c}");
        }
    }
}
