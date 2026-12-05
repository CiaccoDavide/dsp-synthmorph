//! Small DSP building blocks engines share: band-limited oscillator corrections and
//! zero-delay-feedback filters. Plain structs with no heap, safe on the audio thread.

pub mod bandlimit;
pub mod blep;
pub mod diode;
pub mod halfband;
pub mod ladder;
pub mod partials;
pub mod string;
pub mod svf;
pub mod wavetable;

/// Below this a filter state is flushed to zero, so a decaying tail never turns
/// into denormals (which are very slow on some CPUs).
pub const TINY: f32 = 1e-20;

#[inline]
pub fn flush(x: f32) -> f32 {
    if x.abs() < TINY { 0.0 } else { x }
}

/// `tan(pi * hz / sample_rate)`, the prewarped gain of a TPT integrator, with the
/// frequency kept just below Nyquist.
#[inline]
pub fn prewarp(hz: f32, sample_rate: f32) -> f32 {
    (std::f32::consts::PI * (hz / sample_rate).clamp(1e-6, 0.49)).tan()
}

/// Soft limit that leaves |x| <= 1 alone and bends larger values toward 2.
#[inline]
pub fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 1.0 { x } else { x.signum() * (1.0 + (a - 1.0).tanh()) }
}
