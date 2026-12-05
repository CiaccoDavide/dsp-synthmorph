//! Grain's eight built-in sources: tones that change along their length, so a grain's
//! position picks its timbre. Each is 2^16 frames at a fixed table rate of 48 kHz (about
//! 1.37 s), built once per process into a shared static (D36), with 8 octave mip levels:
//! level m keeps only what stays under 20 kHz when read 2^m times faster, so a grain
//! picks its level from its read speed and high notes never alias.
//!
//! The pitched sources are built on a base pitch a whisker under C2 (`BASE_HZ`, exactly 89
//! cycles in the table, so they loop without a seam). Most are made from keyframe
//! spectra: 128 single cycles along the table, each built by inverse FFT with only the
//! partials its mip level allows, read at the base pitch and crossfaded (the last
//! keyframe fades back into the first). Bells and Glass are summed partial by partial;
//! Air is filtered noise. Samples are stored as 16-bit (about 8 MB in all).

use crate::dsp::svf::Svf;
use realfft::num_complex::Complex;
use realfft::RealFftPlanner;
use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

pub const FRAMES: usize = 1 << 16;
pub const MASK: usize = FRAMES - 1;
pub const LEVELS: usize = 8;
pub const TABLE_RATE: f32 = 48_000.0;
/// Whole cycles of the base pitch in one table.
const CYCLES: usize = 89;
/// The base pitch of the pitched sources: 89 cycles in 2^16 frames at 48 kHz (65.19 Hz,
/// 5 cents under C2).
pub const BASE_HZ: f32 = CYCLES as f32 * TABLE_RATE / FRAMES as f32;
/// One base period, in frames.
pub const PERIOD: f64 = FRAMES as f64 / CYCLES as f64;
pub const SOURCES: usize = 8;
pub const NAMES: &[&str] = &["Morph", "Choir", "Bells", "Strings", "Glass", "Organ", "Air", "Pulse"];
/// The sources that repeat every base period (their timbre moving slowly along the
/// table): grains read them a period at a time. Bells and Air are read straight through.
pub const PERIODIC: [bool; SOURCES] = [true, true, false, true, true, true, false, true];
/// The highest frequency a level may hold at the table rate, read once (level 0) as fast.
const TOP_HZ: f64 = 20_160.0;
const KEYS: usize = 128;
const CYCLE: usize = 2048;
const PEAK: f32 = 0.9;
const SCALE: f32 = 32_767.0;

pub struct Tables {
    /// `SOURCES × LEVELS` tables of `FRAMES` samples.
    data: Vec<i16>,
}

impl Tables {
    /// One sample, `i` wrapped into the table.
    #[inline]
    pub fn at(&self, source: usize, level: usize, i: usize) -> f32 {
        f32::from(self.data[(source * LEVELS + level) * FRAMES + (i & MASK)]) * (1.0 / SCALE)
    }

    /// The value at fractional frame `pos` (0..FRAMES), linearly interpolated.
    #[inline]
    pub fn read(&self, source: usize, level: usize, pos: f64) -> f32 {
        let i = pos.floor();
        let f = (pos - i) as f32;
        let i = i as usize;
        let base = (source * LEVELS + level) * FRAMES;
        let a = f32::from(self.data[base + (i & MASK)]);
        let b = f32::from(self.data[base + ((i + 1) & MASK)]);
        (a + (b - a) * f) * (1.0 / SCALE)
    }
}

/// The shared tables, built on first use (allocates and takes a moment: call it from
/// `reset`).
pub fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(build)
}

/// The partials (harmonic numbers) a level may hold.
fn max_harmonic(level: usize) -> usize {
    (TOP_HZ / (1 << level) as f64 / f64::from(BASE_HZ)) as usize
}

/// A harmonic spectrum at position `t` (0..1): amplitude and phase of harmonics 1..=n.
type Spectrum = fn(t: f64, k: usize) -> (f64, f64);

fn morph(t: f64, k: usize) -> (f64, f64) {
    // a pure sine for the first tenth, brightening to a full saw held over the last 15 %
    let u = ((t - 0.1) / 0.75).clamp(0.0, 1.0);
    let a = if k == 1 { 1.0 } else if u <= 0.0 { 0.0 } else { (-((k - 1) as f64) * 3.0 * (1.0 - u) / u).exp() / k as f64 };
    (a, 0.0)
}

/// The formants (Hz) of a, e, i, o, u.
const VOWELS: [[f64; 3]; 5] = [[800.0, 1150.0, 2900.0], [400.0, 2000.0, 2550.0], [270.0, 2300.0, 3000.0], [450.0, 800.0, 2830.0], [325.0, 700.0, 2530.0]];

fn choir(t: f64, k: usize) -> (f64, f64) {
    // the five vowels in turn along the table, gliding from one to the next
    let x = t * 5.0;
    let (i, f) = (x.floor() as usize % 5, x.fract());
    let j = (i + 1) % 5;
    let s = f * f * (3.0 - 2.0 * f);
    let hz = k as f64 * f64::from(BASE_HZ);
    let mut env = 0.01;
    for (n, (g, bw)) in [(1.0, 80.0), (0.6, 100.0), (0.3, 140.0)].iter().enumerate() {
        let formant = VOWELS[i][n] + (VOWELS[j][n] - VOWELS[i][n]) * s;
        env += g / (1.0 + ((hz - formant) / bw).powi(2));
    }
    // a soft glottal source, falling away above 5 kHz
    let roll = 1.0 / (1.0 + (hz / 5000.0).powi(4));
    (env * roll / (k as f64).sqrt(), 0.0)
}

/// A fixed pseudo-random number in 0..1 for (a, b).
fn hash(a: usize, b: usize) -> f64 {
    let mut x = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 29;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

fn strings(t: f64, k: usize) -> (f64, f64) {
    // a section: each partial of a saw-like spectrum wobbles at its own slow rate
    let seconds = t * FRAMES as f64 / f64::from(TABLE_RATE);
    let rate = 0.6 + 2.4 * hash(k, 1);
    let wobble = 1.0 + 0.4 * (TAU * (rate * seconds + hash(k, 2))).sin();
    let hz = k as f64 * f64::from(BASE_HZ);
    let roll = 1.0 / (1.0 + (hz / 6000.0).powi(2));
    (wobble * roll / k as f64, TAU * hash(k, 3))
}

/// Drawbar harmonics (8', 4', 2 2/3', 2', 1 3/5', 1 1/3', 1') and four registrations.
const DRAWBARS: [usize; 7] = [1, 2, 3, 4, 5, 6, 8];
const REGISTERS: [[f64; 7]; 4] = [[1.0, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0], [1.0, 0.7, 0.0, 0.5, 0.0, 0.0, 0.0], [1.0, 0.8, 0.6, 0.7, 0.4, 0.0, 0.0], [1.0, 1.0, 0.8, 0.9, 0.6, 0.6, 0.7]];

fn organ(t: f64, k: usize) -> (f64, f64) {
    // four registrations in a row, flute to full, each changing over the last 5 % of its
    // quarter
    let x = t * 4.0;
    let (i, f) = (x.floor() as usize % 4, x.fract());
    let mix = ((f - 0.95) / 0.05).clamp(0.0, 1.0);
    let j = (i + 1) % 4;
    let a = DRAWBARS.iter().position(|&h| h == k).map_or(0.0, |d| REGISTERS[i][d] + (REGISTERS[j][d] - REGISTERS[i][d]) * mix);
    (a, 0.0)
}

fn pulse(t: f64, k: usize) -> (f64, f64) {
    // the width sweeps 5 % to 50 % and back
    let w = 0.05 + 0.45 * (1.0 - (2.0 * t - 1.0).abs());
    let kf = k as f64;
    // a pulse high for w of the cycle, centred on phase 0: cosine partials
    (2.0 / (kf * PI) * (kf * PI * w).sin(), PI / 2.0)
}

/// A single cycle of `CYCLE` samples holding harmonics 1..=n of `spectrum` at `t`.
fn cycle(planner: &mut RealFftPlanner<f64>, spectrum: Spectrum, t: f64, n: usize, out: &mut [f64]) {
    let ifft = planner.plan_fft_inverse(CYCLE);
    let mut bins = vec![Complex::new(0.0, 0.0); CYCLE / 2 + 1];
    for (k, bin) in bins.iter_mut().enumerate().take(n.min(CYCLE / 2 - 1) + 1).skip(1) {
        let (a, phase) = spectrum(t, k);
        // a · sin(θ + phase)
        *bin = Complex::new(0.5 * a * phase.sin(), -0.5 * a * phase.cos());
    }
    ifft.process(&mut bins, out).expect("sizes match");
}

/// A whole level of a keyframed source.
fn keyframed(planner: &mut RealFftPlanner<f64>, spectrum: Spectrum, level: usize) -> Vec<f64> {
    let n = max_harmonic(level);
    let mut keys = vec![vec![0.0; CYCLE]; KEYS];
    for (i, key) in keys.iter_mut().enumerate() {
        cycle(planner, spectrum, i as f64 / KEYS as f64, n, key);
    }
    let span = FRAMES / KEYS;
    (0..FRAMES)
        .map(|i| {
            let phase = (i * CYCLES % FRAMES) as f64 / FRAMES as f64;
            let x = phase * CYCLE as f64;
            let (j, f) = (x.floor() as usize, x.fract());
            let read = |key: &[f64]| key[j] + (key[(j + 1) % CYCLE] - key[j]) * f;
            let (k, m) = (i / span, (i % span) as f64 / span as f64);
            let (a, b) = (read(&keys[k]), read(&keys[(k + 1) % KEYS]));
            a + (b - a) * m
        })
        .collect()
}

/// A partial at `hz`, rounded to whole cycles in the table so the source loops cleanly.
fn looped(hz: f64) -> f64 {
    let step = f64::from(TABLE_RATE) / FRAMES as f64;
    (hz / step).round().max(1.0) * step
}

/// Four struck inharmonic chords, one a quarter, each decaying before the next.
fn bells(level: usize) -> Vec<f64> {
    const CHORDS: [&[f64]; 4] = [&[1.0, 2.76, 5.40, 8.93, 13.34], &[1.0, 2.0, 2.4, 3.0, 4.0, 5.33], &[1.0, 1.59, 2.14, 2.30, 2.65, 3.6], &[1.0, 3.0, 4.95, 6.98, 9.2]];
    let top = TOP_HZ / (1 << level) as f64;
    let quarter = FRAMES / 4;
    let rate = f64::from(TABLE_RATE);
    let mut out = vec![0.0; FRAMES];
    for (c, ratios) in CHORDS.iter().enumerate() {
        for (n, r) in ratios.iter().enumerate() {
            let hz = looped(r * f64::from(BASE_HZ));
            if hz >= top {
                continue;
            }
            let amp = 1.0 / (1.0 + n as f64);
            // higher partials die faster; a 3 ms strike
            let tau = 0.35 / (1.0 + 0.6 * n as f64);
            for (i, o) in out.iter_mut().enumerate() {
                // time since this chord struck, counted round the table
                let since = (i + FRAMES - c * quarter) % FRAMES;
                let s = since as f64 / rate;
                let attack = (s / 0.003).min(1.0);
                *o += amp * attack * (-s / tau).exp() * (TAU * hz * i as f64 / rate).sin();
            }
        }
    }
    out
}

/// Sparse odd partials, each beating slowly against a twin a cycle or two above.
fn glass(level: usize) -> Vec<f64> {
    const PARTIALS: [(f64, f64); 5] = [(1.0, 1.0), (3.0, 0.5), (7.0, 0.3), (11.0, 0.2), (17.0, 0.12)];
    let top = TOP_HZ / (1 << level) as f64;
    let rate = f64::from(TABLE_RATE);
    let step = rate / FRAMES as f64;
    let mut out = vec![0.0; FRAMES];
    for (n, &(k, a)) in PARTIALS.iter().enumerate() {
        let hz = k * f64::from(BASE_HZ);
        if hz >= top {
            continue;
        }
        let twin = hz + step * (1 + n % 2) as f64;
        for (i, v) in out.iter_mut().enumerate() {
            let t = i as f64 / rate;
            *v += 0.5 * a * ((TAU * hz * t).sin() + (TAU * twin * t + n as f64).sin());
        }
    }
    out
}

/// Noise through a band that sweeps from 200 Hz to 10 kHz along the table, then a
/// steep low-pass for the level, looped by a crossfade.
fn air(level: usize) -> Vec<f64> {
    let fade = 4096;
    let n = FRAMES + fade;
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut band = [Svf::default(), Svf::default()];
    let mut low = [Svf::default(); 4];
    let top = (TOP_HZ / (1 << level) as f64).min(20_000.0) as f32;
    let raw: Vec<f64> = (0..n)
        .map(|i| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let white = (x >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0;
            let t = (i % FRAMES) as f32 / FRAMES as f32;
            let centre = 200.0 * 50.0f32.powf(t);
            let mut y = white;
            for b in &mut band {
                y = b.tick(y, centre, 0.5, TABLE_RATE).bp;
            }
            for l in &mut low {
                y = l.tick(y, top, 1.0, TABLE_RATE).lp;
            }
            f64::from(y)
        })
        .collect();
    (0..FRAMES)
        .map(|i| {
            if i < fade {
                // the end of the run carries on into the start (equal power)
                let g = (i as f64 / fade as f64 * PI / 2.0).sin();
                raw[i] * g + raw[FRAMES + i] * (1.0 - g * g).sqrt()
            } else {
                raw[i]
            }
        })
        .collect()
}

fn build() -> Tables {
    let mut planner = RealFftPlanner::<f64>::new();
    let mut data = vec![0i16; SOURCES * LEVELS * FRAMES];
    for source in 0..SOURCES {
        let mut scale = 1.0;
        for level in 0..LEVELS {
            let mut x = match source {
                0 => keyframed(&mut planner, morph, level),
                1 => keyframed(&mut planner, choir, level),
                2 => bells(level),
                3 => keyframed(&mut planner, strings, level),
                4 => glass(level),
                5 => keyframed(&mut planner, organ, level),
                6 => air(level),
                _ => keyframed(&mut planner, pulse, level),
            };
            // no DC; every level shares level 0's scale, so they match in loudness
            let mean = x.iter().sum::<f64>() / x.len() as f64;
            x.iter_mut().for_each(|v| *v -= mean);
            if level == 0 {
                let peak = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
                scale = f64::from(PEAK) / peak.max(1e-9);
            }
            let base = (source * LEVELS + level) * FRAMES;
            for (i, v) in x.iter().enumerate() {
                data[base + i] = ((v * scale).clamp(-1.0, 1.0) * f64::from(SCALE)).round() as i16;
            }
        }
    }
    Tables { data }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_finite_loud_enough_and_free_of_dc() {
        let t = tables();
        for (s, name) in NAMES.iter().enumerate() {
            for level in [0, LEVELS - 1] {
                let x: Vec<f32> = (0..FRAMES).map(|i| t.at(s, level, i)).collect();
                let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
                let mean = x.iter().sum::<f32>() / FRAMES as f32;
                let rms = (x.iter().map(|v| v * v).sum::<f32>() / FRAMES as f32).sqrt();
                if level == 0 {
                    assert!((0.5..=1.0).contains(&peak), "{} level 0: peak {peak}", name);
                }
                assert!(rms > 0.0, "{} level {level} is silent", name);
                assert!(20.0 * (mean.abs() / peak.max(1e-9)).max(1e-12).log10() < -40.0, "{} level {level}: DC {mean}", name);
            }
        }
    }

    #[test]
    fn the_base_pitch_loops_in_whole_cycles() {
        assert!((PERIOD * CYCLES as f64 - FRAMES as f64).abs() < 1e-9);
        assert!((1200.0 * (BASE_HZ / 65.406).log2()).abs() < 6.0);
    }
}
