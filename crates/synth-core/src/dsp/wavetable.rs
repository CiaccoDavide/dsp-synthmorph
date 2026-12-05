//! Mipmapped wavetables (Scan, and Compass later): a table is a run of single-cycle
//! frames, each stored at [`LEVELS`] band-limited levels, one an octave apart. Level `k`
//! keeps the harmonics up to `TOP >> k` in `max(4 × harmonics, 256)` samples, each made
//! by an inverse FFT of the frame's spectrum. Every frame is scaled so its full-band
//! level peaks at 1, with the same factor on every level, so neither scanning nor a
//! level change jumps in loudness.
//!
//! Built off the audio thread (it allocates and runs FFTs); read on it, allocation-free,
//! with 4-point Hermite interpolation. [`level_mix`] picks two neighbouring levels and a
//! crossfade, so the top harmonics fade out across an octave instead of switching off.

use realfft::num_complex::Complex;
use realfft::RealFftPlanner;

/// Harmonics in the fullest level.
pub const TOP: usize = 1024;
/// Levels, `TOP` down to a single harmonic.
pub const LEVELS: usize = 11;
/// Guard samples kept round each stored cycle: one before, two after (Hermite reads).
const GUARD: usize = 3;

/// The harmonics level `k` keeps.
pub const fn harmonics(level: usize) -> usize {
    TOP >> level
}

/// The samples in one cycle of level `k`.
pub const fn cycle_len(level: usize) -> usize {
    let n = 4 * harmonics(level);
    if n < 256 { 256 } else { n }
}

/// One frame's spectrum: for harmonic `n` (index `n`, 1..=TOP; index 0 is ignored) the
/// cosine and sine amplitudes, so the wave is `Σ a cos(2πnx) + b sin(2πnx)`.
pub type Spectrum = [(f32, f32)];

/// A run of frames, every level of each, in one flat buffer.
pub struct Wavetable {
    data: Vec<f32>,
    frames: usize,
    /// Where each level starts inside a frame, and a frame's length.
    offset: [usize; LEVELS],
    stride: usize,
}

impl Wavetable {
    /// Build `frames` frames, asking `spectrum(frame, out)` to fill each frame's
    /// spectrum (`out` has `TOP + 1` entries, cleared to zero). Allocates.
    pub fn build(frames: usize, mut spectrum: impl FnMut(usize, &mut Spectrum)) -> Self {
        let mut offset = [0; LEVELS];
        let mut stride = 0;
        for (k, o) in offset.iter_mut().enumerate() {
            *o = stride;
            stride += cycle_len(k) + GUARD;
        }
        let mut data = vec![0.0; frames * stride];
        let mut planner = RealFftPlanner::<f32>::new();
        let mut spec = vec![(0.0, 0.0); TOP + 1];
        for f in 0..frames {
            spec.fill((0.0, 0.0));
            spectrum(f, &mut spec);
            let base = f * stride;
            for (k, &off) in offset.iter().enumerate() {
                let n = cycle_len(k);
                let ifft = planner.plan_fft_inverse(n);
                let mut bins = ifft.make_input_vec();
                for (h, &(a, b)) in spec.iter().enumerate().take(harmonics(k).min(n / 2 - 1) + 1).skip(1) {
                    bins[h] = Complex::new(0.5 * a, -0.5 * b);
                }
                let mut out = ifft.make_output_vec();
                ifft.process(&mut bins, &mut out).expect("sizes match");
                let at = base + off;
                data[at + 1..at + 1 + n].copy_from_slice(&out);
                data[at] = out[n - 1];
                data[at + 1 + n] = out[0];
                data[at + 2 + n] = out[1];
            }
            // the full-band level peaks at 1; every level shares its factor
            let full = &data[base + 1..base + 1 + cycle_len(0)];
            let peak = full.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            if peak > 0.0 {
                for v in &mut data[base..base + stride] {
                    *v /= peak;
                }
            }
        }
        Self { data, frames, offset, stride }
    }

    pub fn frames(&self) -> usize {
        self.frames
    }

    /// Frame `frame` at level `level`, phase 0..1 (Hermite interpolation).
    #[inline]
    pub fn read(&self, frame: usize, level: usize, phase: f32) -> f32 {
        let n = cycle_len(level);
        let at = frame * self.stride + self.offset[level];
        let pos = phase * n as f32;
        let i = (pos as usize).min(n - 1);
        let t = pos - i as f32;
        let s = &self.data[at + i..at + i + 4];
        let (xm, x0, x1, x2) = (s[0], s[1], s[2], s[3]);
        let c1 = 0.5 * (x1 - xm);
        let c2 = xm - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm) + 1.5 * (x0 - x1);
        ((c3 * t + c2) * t + c1) * t + x0
    }

    /// One stored cycle (for tests).
    pub fn cycle(&self, frame: usize, level: usize) -> &[f32] {
        let at = frame * self.stride + self.offset[level] + 1;
        &self.data[at..at + cycle_len(level)]
    }
}

/// The two levels to read for a wave at `hz` (its lowest level whose top stays below
/// `limit` Hz, and the next) and the second one's weight. As the pitch rises toward
/// the next switch the weight moves wholly onto the next level, so a change of level
/// is a crossfade, never a step.
#[inline]
pub fn level_mix(hz: f32, limit: f32) -> (usize, usize, f32) {
    // `l`: how many octaves of harmonics to drop for the top to reach `limit` exactly
    let l = (TOP as f32 * hz.max(1e-3) / limit).log2();
    if l <= -1.0 {
        return (0, 1, 0.0);
    }
    // read the level just above `l` (always safe), fading into the next as `l` climbs
    // toward it, so at every switch the old mix already sits wholly on the new level
    let lo = l.floor();
    let k = (lo + 1.0) as usize;
    if k >= LEVELS - 1 {
        return (LEVELS - 1, LEVELS - 1, 0.0);
    }
    (k, k + 1, l - lo)
}

/// The spectrum of one cycle sampled in `x` (any length, a power of two is fastest),
/// into `out` up to its length: for building frames in the time domain.
pub fn analyse(x: &[f32], out: &mut Spectrum) {
    let n = x.len();
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let mut input = x.to_vec();
    let mut bins = fft.make_output_vec();
    fft.process(&mut input, &mut bins).expect("sizes match");
    for (h, o) in out.iter_mut().enumerate().skip(1) {
        if h >= bins.len() - 1 {
            *o = (0.0, 0.0);
            continue;
        }
        let c = bins[h];
        *o = (2.0 * c.re / n as f32, -2.0 * c.im / n as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saw(f: usize, out: &mut Spectrum) {
        let _ = f;
        for (n, o) in out.iter_mut().enumerate().skip(1) {
            let sign = if n % 2 == 1 { 1.0 } else { -1.0 };
            *o = (0.0, sign * 2.0 / (std::f32::consts::PI * n as f32));
        }
    }

    #[test]
    fn a_one_over_n_spectrum_rebuilds_a_saw() {
        // 128 harmonics: level 3 holds all of them, so it is the whole wave
        let t = Wavetable::build(1, |f, out| {
            saw(f, out);
            out[129..].fill((0.0, 0.0));
        });
        let c = t.cycle(0, 3);
        let n = c.len();
        let want: Vec<f32> = (0..n)
            .map(|i| {
                let x = i as f32 / n as f32;
                (1..=128).map(|h| (if h % 2 == 1 { 1.0 } else { -1.0 }) * 2.0 / (std::f32::consts::PI * h as f32) * (std::f32::consts::TAU * h as f32 * x).sin()).sum()
            })
            .collect();
        let peak = want.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        let worst = c.iter().zip(&want).map(|(v, w)| (v - w / peak).abs()).fold(0.0, f32::max);
        assert!(20.0 * worst.log10() < -60.0, "the rebuilt saw is off by {worst}");
    }

    #[test]
    fn each_level_keeps_only_its_harmonics() {
        let t = Wavetable::build(1, saw);
        for k in 0..LEVELS {
            let c = t.cycle(0, k);
            let mut s = vec![(0.0, 0.0); c.len() / 2];
            analyse(c, &mut s);
            let top = harmonics(k);
            let above = s.iter().skip(top + 1).fold(0.0_f32, |m, &(a, b)| m.max((a * a + b * b).sqrt()));
            let first = (s[1].0 * s[1].0 + s[1].1 * s[1].1).sqrt();
            assert!(20.0 * (above / first).max(1e-12).log10() < -90.0, "level {k} has content above harmonic {top}");
        }
    }

    #[test]
    fn every_frame_peaks_at_one() {
        let t = Wavetable::build(4, |f, out| {
            out[1] = (0.0, 1.0);
            out[3] = (0.0, f as f32 * 3.0);
        });
        for f in 0..4 {
            let peak = t.cycle(f, 0).iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            assert!((20.0 * peak.log10()).abs() < 0.1, "frame {f} peaks at {peak}");
        }
    }

    #[test]
    fn levels_crossfade_and_never_pass_the_limit() {
        let limit = 21_600.0;
        let mut last = (0, 0, 0.0);
        let mut hz = 20.0;
        while hz < 20_000.0 {
            let (k, k2, w) = level_mix(hz, limit);
            assert!(harmonics(k) as f32 * hz <= limit * 1.0001, "{hz} Hz reads level {k}");
            assert!(k2 == k + 1 || k2 == LEVELS - 1);
            if k != last.0 && hz > 20.0 {
                // the switch happens where the previous mix sat wholly on the new level
                assert!(last.1 == k && last.2 > 0.99 || k == last.0, "a jump at {hz} Hz from {last:?} to {k}");
            }
            last = (k, k2, w);
            hz *= 1.0005;
        }
    }
}
