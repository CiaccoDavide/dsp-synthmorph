//! Helpers shared by the behavioural tests: render the rack, measure pitch and level.
#![allow(dead_code)]

use realfft::RealFftPlanner;
use synth_core::{Event, Msg, Settings, Synth};

pub const SR: f32 = 48_000.0;
pub const BLOCK: usize = 256;

pub fn on(time: u32, note: u8, velocity: f32) -> Event {
    Event::new(time, Msg::NoteOn { channel: 0, note, velocity })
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
