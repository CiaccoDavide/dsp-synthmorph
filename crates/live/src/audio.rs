//! The audio output: one cpal stream that runs the engine in its callback.
//! A synth has no input, so there is no elastic buffer as in Spectromorph's live app.

use crate::shared::Shared;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream, StreamConfig};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::Instant;
use synthmorph::{Column, Engine};

/// The engine renders at most this many frames at a time.
pub const MAX_BLOCK: usize = 4096;

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub output: Option<String>,
    pub sample_rate: Option<u32>,
    pub period: Option<u32>,
}

pub struct Running {
    _stream: Stream,
    pub output_name: String,
    pub sample_rate: u32,
}

pub fn output_names() -> Vec<String> {
    let host = cpal::default_host();
    host.output_devices().map(|d| d.filter_map(|d| d.name().ok()).collect()).unwrap_or_default()
}

pub fn list_devices() -> String {
    let mut s = String::from("Output devices:\n");
    for n in output_names() {
        s += &format!("  {n}\n");
    }
    s
}

/// The device named `name` exactly, or else the first whose name contains it (case-insensitive).
fn find(devices: impl Iterator<Item = Device>, name: &str) -> Option<Device> {
    let devices: Vec<Device> = devices.collect();
    let lower = name.to_lowercase();
    devices
        .iter()
        .find(|d| d.name().map(|n| n == name).unwrap_or(false))
        .or_else(|| devices.iter().find(|d| d.name().map(|n| n.to_lowercase().contains(&lower)).unwrap_or(false)))
        .cloned()
}

pub fn start(opts: &Options, shared: Arc<Shared>, columns: rtrb::Producer<Column>) -> Result<Running, String> {
    let host = cpal::default_host();
    let dev = match &opts.output {
        Some(n) => find(host.output_devices().map_err(|e| e.to_string())?, n).ok_or_else(|| format!("no output device matching '{n}'"))?,
        None => host.default_output_device().ok_or("no default output device")?,
    };
    let name = dev.name().unwrap_or_default();
    let default = dev.default_output_config().map_err(|e| format!("{name}: {e}"))?;
    if default.sample_format() != SampleFormat::F32 {
        return Err(format!("{name}: only 32-bit float output is supported"));
    }
    let sample_rate = opts.sample_rate.unwrap_or(default.sample_rate().0);
    let channels = default.channels() as usize;
    let cfg = StreamConfig {
        channels: default.channels(),
        sample_rate: cpal::SampleRate(sample_rate),
        buffer_size: opts.period.map_or(cpal::BufferSize::Default, cpal::BufferSize::Fixed),
    };
    let mut engine = Engine::new(sample_rate as f32, MAX_BLOCK, Some(columns), shared.meters.clone(), Some(shared.new_ring()));
    let (mut l, mut r) = (vec![0.0f32; MAX_BLOCK], vec![0.0f32; MAX_BLOCK]);
    let sh = shared.clone();
    let stream = dev
        .build_output_stream(
            &cfg,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let started = Instant::now();
                let frames_total = data.len() / channels;
                let settings = sh.settings();
                for chunk in data.chunks_mut(MAX_BLOCK * channels) {
                    let n = chunk.len() / channels;
                    engine.process(&[], &mut l[..n], &mut r[..n], &settings, true);
                    for (i, frame) in chunk.chunks_mut(channels).enumerate() {
                        frame[0] = l[i];
                        if channels > 1 {
                            frame[1] = r[i];
                        }
                        for x in frame.iter_mut().skip(2) {
                            *x = 0.0;
                        }
                    }
                }
                let budget = frames_total as f32 / sample_rate as f32;
                sh.dsp_load.set(started.elapsed().as_secs_f32() / budget.max(1e-6));
            },
            move |e| {
                eprintln!("audio error: {e}");
                shared.underruns.fetch_add(1, Relaxed);
            },
            None,
        )
        .map_err(|e| format!("{name}: {e}"))?;
    stream.play().map_err(|e| format!("{name}: {e}"))?;
    Ok(Running { _stream: stream, output_name: name, sample_rate })
}
