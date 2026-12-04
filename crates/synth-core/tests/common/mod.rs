//! Helpers shared by the behavioural tests: render the rack, measure pitch and level.
#![allow(dead_code)]

use realfft::RealFftPlanner;
use synth_core::{Event, Msg, Settings, Synth};

pub const SR: f32 = 48_000.0;
pub const BLOCK: usize = 256;

pub fn on(time: u32, note: u8, velocity: f32) -> Event {
    Event::new(time, Msg::note_on(0, note, velocity))
}

pub fn off(time: u32, note: u8) -> Event {
    Event::new(time, Msg::NoteOff { channel: 0, note })
}

/// Render `seconds` of the rack, firing `events` (times in samples from the start,
/// sorted) at their exact sample. Returns the left channel.
pub fn render(synth: &mut Synth, s: &Settings, events: &[Event], seconds: f32) -> Vec<f32> {
    let total = (seconds * SR) as usize;
    let mut out = Vec::with_capacity(total);
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut block_events = Vec::new();
    let mut pos = 0usize;
    while pos < total {
        let n = BLOCK.min(total - pos);
        block_events.clear();
        for e in events {
            let t = e.time as usize;
            if t >= pos && t < pos + n {
                block_events.push(Event::new((t - pos) as u32, e.msg));
            }
        }
        synth.process(&block_events, &mut l[..n], &mut r[..n], s);
        out.extend_from_slice(&l[..n]);
        pos += n;
    }
    out
}

pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-12).log10()
}

/// The largest jump between neighbouring samples (a click shows as a big step).
pub fn max_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// The frequency of the strongest partial, refined by parabolic interpolation.
pub fn peak_hz(x: &[f32]) -> f32 {
    let n = x.len().next_power_of_two() / 2;
    let x = &x[..n];
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let mut input: Vec<f32> = x
        .iter()
        .enumerate()
        .map(|(i, v)| v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()))
        .collect();
    let mut spec = fft.make_output_vec();
    fft.process(&mut input, &mut spec).unwrap();
    let mag: Vec<f32> = spec.iter().map(|c| c.norm()).collect();
    let k = (1..mag.len() - 1).max_by(|&a, &b| mag[a].total_cmp(&mag[b])).unwrap();
    let (a, b, c) = (mag[k - 1].ln(), mag[k].ln(), mag[k + 1].ln());
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    (k as f32 + d) * SR / n as f32
}

/// The largest absolute sample (an envelope reading over a short window).
pub fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// The amplitude of the partial nearest `hz` (the strongest bin within ±1 bin), from a
/// Blackman-Harris FFT over the whole slice (cut to a power of two). Its sidelobes sit
/// below -92 dB, so partials a few bins apart don't leak into each other.
pub fn partial(x: &[f32], hz: f32) -> f32 {
    let n = if x.len().is_power_of_two() { x.len() } else { x.len().next_power_of_two() / 2 };
    let x = &x[..n];
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let mut input: Vec<f32> = x
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = std::f32::consts::TAU * i as f32 / n as f32;
            v * (0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos() - 0.01168 * (3.0 * x).cos())
        })
        .collect();
    let mut spec = fft.make_output_vec();
    fft.process(&mut input, &mut spec).unwrap();
    let k = (hz * n as f32 / SR).round() as usize;
    let lo = k.saturating_sub(1);
    let hi = (k + 1).min(spec.len() - 1);
    // the window's coherent gain is 0.35875, and a real FFT splits the amplitude over +-f
    (lo..=hi).map(|i| spec[i].norm()).fold(0.0, f32::max) * 2.0 / (0.35875 * n as f32)
}

/// The frequency of a clean, single tone from its rising zero crossings (interpolated).
/// Unlike an FFT peak it reads a fast glide without bias, over a short window.
pub fn crossing_hz(x: &[f32]) -> f32 {
    let mut first = None;
    let mut last = 0.0;
    let mut count = 0;
    for i in 1..x.len() {
        if x[i - 1] < 0.0 && x[i] >= 0.0 {
            let t = (i - 1) as f32 + x[i - 1] / (x[i - 1] - x[i]);
            first.get_or_insert(t);
            last = t;
            count += 1;
        }
    }
    match first {
        Some(f) if count > 1 => (count - 1) as f32 * SR / (last - f),
        _ => 0.0,
    }
}

/// Events on any channel.
pub fn on_ch(time: u32, channel: u8, note: u8, velocity: f32) -> Event {
    Event::new(time, Msg::note_on(channel, note, velocity))
}

pub fn secs(t: f32) -> usize {
    (t * SR) as usize
}

/// The amplitude spectrum of `x` (cut to a power of two) through a Blackman-Harris
/// window, one value per bin; bin `k` is `k * SR / n` Hz, with `n` returned too.
pub fn spectrum(x: &[f32]) -> (Vec<f32>, usize) {
    let n = if x.len().is_power_of_two() { x.len() } else { x.len().next_power_of_two() / 2 };
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let mut input: Vec<f32> = x[..n]
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = std::f32::consts::TAU * i as f32 / n as f32;
            v * (0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos() - 0.01168 * (3.0 * x).cos())
        })
        .collect();
    let mut spec = fft.make_output_vec();
    fft.process(&mut input, &mut spec).unwrap();
    (spec.iter().map(|c| c.norm() * 2.0 / (0.35875 * n as f32)).collect(), n)
}

/// The strongest component between `lo` and `hi` Hz, as an amplitude.
pub fn band_peak(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    s[bin(lo)..=bin(hi)].iter().fold(0.0, |m: f32, &v| m.max(v))
}
