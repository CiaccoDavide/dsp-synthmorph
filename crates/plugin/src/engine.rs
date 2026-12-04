//! The host-side engine both hosts run: the synth core, plus what the UI needs from
//! the audio thread (spectrogram columns, per-part meters) and the notes the UI
//! plays (on-screen keyboard, panic).
//!
//! Threads: the UI sends [`Msg`]s through an `rtrb` ring; the audio thread sends
//! [`Column`]s back through another, and writes meters as atomics. Nothing blocks.

use realfft::{RealFftPlanner, RealToComplex};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use synth_core::{Event, Msg, Settings, Synth, PARTS};

/// Rows of a spectrogram column, log-spaced from [`VIEW_MIN_HZ`] to [`VIEW_MAX_HZ`].
pub const ROWS: usize = 160;
pub const VIEW_MIN_HZ: f32 = 30.0;
pub const VIEW_MAX_HZ: f32 = 18_000.0;
/// One column every 10 ms, whatever the sample rate.
pub const COLUMN_SECONDS: f32 = 0.01;
const FFT: usize = 2048;
/// Events kept per block (more are dropped, never allocated for).
pub const MAX_EVENTS: usize = 1024;

/// One column of the output spectrogram, in dB (0 dB = a full-scale sine).
#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub output: [f32; ROWS],
}

impl Column {
    pub fn silent(db: f32) -> Self {
        Self { output: [db; ROWS] }
    }
}

/// Audio → UI: per-part voice counts and peak levels.
#[derive(Default)]
pub struct Meters {
    voices: [AtomicU32; PARTS],
    peak: [AtomicU32; PARTS],
}

impl Meters {
    pub fn voices(&self, part: usize) -> usize {
        self.voices[part].load(Relaxed) as usize
    }
    /// Peak level of the last block, linear.
    pub fn peak(&self, part: usize) -> f32 {
        f32::from_bits(self.peak[part].load(Relaxed))
    }
}

/// Reduces the output to spectrogram columns. Allocation-free after `new`.
struct Analyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    ring: Vec<f32>,
    pos: usize,
    input: Vec<f32>,
    spectrum: Vec<realfft::num_complex::Complex<f32>>,
    scratch: Vec<realfft::num_complex::Complex<f32>>,
    hop: f32,
    since: f32,
    /// FFT bin range of each row.
    bins: [(usize, usize); ROWS],
}

impl Analyzer {
    fn new(sample_rate: f32) -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FFT);
        let window: Vec<f32> = (0..FFT).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / FFT as f32).cos()).collect();
        let hz_to_bin = FFT as f32 / sample_rate;
        let mut bins = [(0, 1); ROWS];
        for (r, b) in bins.iter_mut().enumerate() {
            let f0 = VIEW_MIN_HZ * (VIEW_MAX_HZ / VIEW_MIN_HZ).powf(r as f32 / ROWS as f32);
            let f1 = VIEW_MIN_HZ * (VIEW_MAX_HZ / VIEW_MIN_HZ).powf((r + 1) as f32 / ROWS as f32);
            let b0 = ((f0 * hz_to_bin) as usize).min(FFT / 2);
            *b = (b0, ((f1 * hz_to_bin) as usize).max(b0 + 1).min(FFT / 2 + 1));
        }
        Self {
            input: fft.make_input_vec(),
            spectrum: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            window,
            ring: vec![0.0; FFT],
            pos: 0,
            hop: COLUMN_SECONDS * sample_rate,
            since: 0.0,
            bins,
        }
    }

    /// Feed output samples; returns a column each time one is due (at most one per call
    /// per 10 ms of audio; the caller loops over chunks).
    fn feed(&mut self, l: &[f32], r: &[f32], mut emit: impl FnMut(&Column)) {
        for (a, b) in l.iter().zip(r) {
            self.ring[self.pos] = 0.5 * (a + b);
            self.pos = (self.pos + 1) % FFT;
            self.since += 1.0;
            if self.since >= self.hop {
                self.since -= self.hop;
                let col = self.column();
                emit(&col);
            }
        }
    }

    fn column(&mut self) -> Column {
        for i in 0..FFT {
            self.input[i] = self.ring[(self.pos + i) % FFT] * self.window[i];
        }
        let _ = self.fft.process_with_scratch(&mut self.input, &mut self.spectrum, &mut self.scratch);
        // a full-scale sine reads 0 dB: |X| = A·N/4 under a Hann window
        let norm = 4.0 / FFT as f32;
        let mut col = Column::silent(-120.0);
        for (out, &(b0, b1)) in col.output.iter_mut().zip(&self.bins) {
            let m = self.spectrum[b0..b1].iter().map(|c| c.norm()).fold(0.0f32, f32::max);
            *out = 20.0 * (m * norm).max(1e-6).log10();
        }
        col
    }
}

pub struct Engine {
    synth: Synth,
    analyzer: Analyzer,
    columns: Option<rtrb::Producer<Column>>,
    meters: Arc<Meters>,
    ui_notes: Option<rtrb::Consumer<Msg>>,
    events: Vec<Event>,
}

impl Engine {
    /// Allocates everything. Call this off the audio thread.
    pub fn new(sample_rate: f32, max_block: usize, columns: Option<rtrb::Producer<Column>>, meters: Arc<Meters>, ui_notes: Option<rtrb::Consumer<Msg>>) -> Self {
        Self {
            synth: Synth::new(sample_rate, max_block),
            analyzer: Analyzer::new(sample_rate),
            columns,
            meters,
            ui_notes,
            events: Vec::with_capacity(MAX_EVENTS),
        }
    }

    pub fn reset(&mut self) {
        self.synth.reset();
    }

    /// Render one block. `host_events` are sorted by time. Real-time safe.
    pub fn process(&mut self, host_events: &[Event], l: &mut [f32], r: &mut [f32], s: &Settings, send_columns: bool) {
        self.events.clear();
        // notes from the UI play at the start of the block
        if let Some(rx) = &mut self.ui_notes {
            while self.events.len() < MAX_EVENTS / 2 {
                match rx.pop() {
                    Ok(msg) => self.events.push(Event::new(0, msg)),
                    Err(_) => break,
                }
            }
        }
        for e in host_events {
            if self.events.len() == MAX_EVENTS {
                break;
            }
            self.events.push(*e);
        }
        // the UI's notes sit at 0, ahead of the host's, so the list stays sorted
        self.synth.process(&self.events, l, r, s);
        for part in 0..PARTS {
            self.meters.voices[part].store(self.synth.active_voices(part) as u32, Relaxed);
            self.meters.peak[part].store(self.synth.take_peak(part).to_bits(), Relaxed);
        }
        if send_columns {
            if let Some(tx) = &mut self.columns {
                self.analyzer.feed(l, r, |col| {
                    if tx.slots() > 0 {
                        let _ = tx.push(*col);
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_scale_sine_reads_0_db() {
        let sr = 48_000.0;
        let mut a = Analyzer::new(sr);
        let x: Vec<f32> = (0..4800).map(|i| (std::f32::consts::TAU * 1000.0 * i as f32 / sr).sin()).collect();
        let mut last = Column::silent(-120.0);
        a.feed(&x, &x, |c| last = *c);
        let peak = last.output.iter().cloned().fold(f32::MIN, f32::max);
        assert!(peak.abs() < 1.0, "{peak} dB");
    }

    #[test]
    fn columns_come_every_10_ms() {
        let sr = 44_100.0;
        let mut a = Analyzer::new(sr);
        let mut n = 0;
        a.feed(&vec![0.0; 44_100], &vec![0.0; 44_100], |_| n += 1);
        assert!((99..=100).contains(&n), "{n}");
    }

    #[test]
    fn notes_from_the_ui_play_and_meters_follow() {
        let (mut tx, rx) = rtrb::RingBuffer::new(16);
        let meters = Arc::new(Meters::default());
        let mut e = Engine::new(48_000.0, 512, None, meters.clone(), Some(rx));
        tx.push(Msg::NoteOn { channel: 0, note: 60, velocity: 0.8 }).unwrap();
        let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
        e.process(&[], &mut l, &mut r, &Settings::default(), false);
        assert_eq!(meters.voices(0), 1);
        assert!(meters.peak(0) > 0.0);
        assert!(l.iter().any(|x| x.abs() > 0.0));
    }
}
