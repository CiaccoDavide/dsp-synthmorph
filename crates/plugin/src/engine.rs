//! The host-side engine both hosts run: the synth core, plus what the UI needs from
//! the audio thread (spectrogram columns, per-part meters) and the notes the UI
//! plays (on-screen keyboard, panic).
//!
//! Threads: the UI sends [`Msg`]s through an `rtrb` ring; the audio thread sends
//! [`Column`]s back through another, and writes meters as atomics. Nothing blocks.

use realfft::{RealFftPlanner, RealToComplex};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use synth_core::{Event, Msg, Settings, Synth, PARTS, SCOPE};

/// Rows of a spectrogram column, log-spaced from [`VIEW_MIN_HZ`] to [`VIEW_MAX_HZ`].
pub const ROWS: usize = 160;
pub const VIEW_MIN_HZ: f32 = 30.0;
pub const VIEW_MAX_HZ: f32 = 18_000.0;
/// One column every 10 ms, whatever the sample rate.
pub const COLUMN_SECONDS: f32 = 0.01;
const FFT: usize = 2048;
/// Events kept per block (more are dropped, never allocated for).
pub const MAX_EVENTS: usize = 1024;

/// [`Column::part`] for a row no part plays in.
pub const NO_PART: u8 = u8::MAX;
/// Below this a part does not colour a row.
const PART_FLOOR_DB: f32 = -90.0;

/// One column of the output spectrogram, in dB (0 dB = a full-scale sine).
#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub output: [f32; ROWS],
    /// The loudest part in each row (0-based), or [`NO_PART`]. Filled only while part
    /// colours are on ([`Meters::set_part_colours`]).
    pub part: [u8; ROWS],
}

impl Column {
    pub fn silent(db: f32) -> Self {
        Self { output: [db; ROWS], part: [NO_PART; ROWS] }
    }
}

/// Audio ↔ UI atomics: per-part voice counts, peak levels, keys down and the shown
/// part's engine scope from the audio thread; the part-colours switch and the shown
/// part from the UI.
#[derive(Default)]
pub struct Meters {
    voices: [AtomicU32; PARTS],
    peak: [AtomicU32; PARTS],
    keys: [[AtomicU64; 2]; PARTS],
    part_colours: AtomicBool,
    scope: Scope,
}

/// The newest voice's live state on the part the UI shows (`Instrument::scope`, D54).
struct Scope {
    part: AtomicU32,
    len: AtomicU32,
    values: [AtomicU32; SCOPE],
}

impl Default for Scope {
    fn default() -> Self {
        Self { part: AtomicU32::new(0), len: AtomicU32::new(0), values: std::array::from_fn(|_| AtomicU32::new(0)) }
    }
}

impl Meters {
    /// Whether `note` is held down on `part` (from MIDI, the host or the UI).
    pub fn key_down(&self, part: usize, note: u8) -> bool {
        let n = note.min(127);
        self.keys[part][n as usize / 64].load(Relaxed) >> (n % 64) & 1 == 1
    }

    /// Ask the audio thread for per-part spectrogram colours (eight more FFTs).
    pub fn set_part_colours(&self, on: bool) {
        self.part_colours.store(on, Relaxed);
    }

    pub fn part_colours(&self) -> bool {
        self.part_colours.load(Relaxed)
    }

    /// Set `part`'s keys-down mask (the audio thread, and tests).
    pub fn store_keys(&self, part: usize, mask: [u64; 2]) {
        for (word, bits) in self.keys[part].iter().zip(mask) {
            word.store(bits, Relaxed);
        }
    }

    /// Which part's engine scope the audio thread publishes (the part the UI shows).
    pub fn set_scope_part(&self, part: usize) {
        self.scope.part.store(part.min(PARTS - 1) as u32, Relaxed);
    }

    pub fn scope_part(&self) -> usize {
        self.scope.part.load(Relaxed) as usize
    }

    /// Publish a scope (the audio thread, and tests). Only `values[..len]` count.
    pub fn store_scope(&self, values: &[f32; SCOPE], len: usize) {
        let len = len.min(SCOPE);
        for (a, v) in self.scope.values.iter().zip(&values[..len]) {
            a.store(v.to_bits(), Relaxed);
        }
        self.scope.len.store(len as u32, Relaxed);
    }

    /// Copy the latest scope into `out` and return its length (0: no live data).
    pub fn scope(&self, out: &mut [f32; SCOPE]) -> usize {
        let len = (self.scope.len.load(Relaxed) as usize).min(SCOPE);
        for (o, a) in out[..len].iter_mut().zip(&self.scope.values) {
            *o = f32::from_bits(a.load(Relaxed));
        }
        len
    }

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
    /// Each part's output, a ring like `ring` (written while part colours are on).
    part_ring: Vec<Vec<f32>>,
    /// The loudest part's magnitude per row while a column is built.
    row_peak: [f32; ROWS],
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
            part_ring: (0..PARTS).map(|_| vec![0.0; FFT]).collect(),
            row_peak: [0.0; ROWS],
        }
    }

    /// Feed output samples; returns a column each time one is due (at most one per call
    /// per 10 ms of audio; the caller loops over chunks).
    #[cfg(test)]
    fn feed(&mut self, l: &[f32], r: &[f32], emit: impl FnMut(&Column)) {
        self.feed_parts(l, r, None, emit);
    }

    /// Like [`Analyzer::feed`], with each part's own output (`parts[k][i]`, missing
    /// samples read as 0) for the part colours. `None`: no colours.
    fn feed_parts(&mut self, l: &[f32], r: &[f32], parts: Option<&Synth>, mut emit: impl FnMut(&Column)) {
        for (i, (a, b)) in l.iter().zip(r).enumerate() {
            self.ring[self.pos] = 0.5 * (a + b);
            if let Some(synth) = parts {
                for (k, ring) in self.part_ring.iter_mut().enumerate() {
                    ring[self.pos] = synth.part_output(k).get(i).copied().unwrap_or(0.0);
                }
            }
            self.pos = (self.pos + 1) % FFT;
            self.since += 1.0;
            if self.since >= self.hop {
                self.since -= self.hop;
                let col = self.column(parts.is_some());
                emit(&col);
            }
        }
    }

    /// The magnitude spectrum of the last FFT samples of `ring`, into `self.spectrum`.
    fn spectrum_of(&mut self, part: Option<usize>) {
        let ring = match part {
            Some(k) => &self.part_ring[k],
            None => &self.ring,
        };
        for i in 0..FFT {
            self.input[i] = ring[(self.pos + i) % FFT] * self.window[i];
        }
        let _ = self.fft.process_with_scratch(&mut self.input, &mut self.spectrum, &mut self.scratch);
    }

    fn row_magnitude(&self, row: usize) -> f32 {
        let (b0, b1) = self.bins[row];
        self.spectrum[b0..b1].iter().map(|c| c.norm()).fold(0.0f32, f32::max)
    }

    fn column(&mut self, with_parts: bool) -> Column {
        // a full-scale sine reads 0 dB: |X| = A·N/4 under a Hann window
        let norm = 4.0 / FFT as f32;
        let mut col = Column::silent(-120.0);
        self.spectrum_of(None);
        for row in 0..ROWS {
            col.output[row] = 20.0 * (self.row_magnitude(row) * norm).max(1e-6).log10();
        }
        if with_parts {
            let floor = 10f32.powf(PART_FLOOR_DB / 20.0) / norm;
            self.row_peak = [floor; ROWS];
            for k in 0..PARTS {
                self.spectrum_of(Some(k));
                for row in 0..ROWS {
                    let m = self.row_magnitude(row);
                    if m > self.row_peak[row] {
                        self.row_peak[row] = m;
                        col.part[row] = k as u8;
                    }
                }
            }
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
    scope: [f32; SCOPE],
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
            scope: [0.0; SCOPE],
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
            self.meters.store_keys(part, self.synth.keys_down(part));
        }
        let len = self.synth.scope(self.meters.scope_part(), &mut self.scope);
        self.meters.store_scope(&self.scope, len);
        if send_columns {
            if let Some(tx) = &mut self.columns {
                let parts = self.meters.part_colours().then_some(&self.synth);
                self.analyzer.feed_parts(l, r, parts, |col| {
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
        tx.push(Msg::note_on(0, 60, 0.8)).unwrap();
        let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
        e.process(&[], &mut l, &mut r, &Settings::default(), false);
        assert_eq!(meters.voices(0), 1);
        assert!(meters.peak(0) > 0.0);
        assert!(l.iter().any(|x| x.abs() > 0.0));
    }

    /// The split: bass (part 1) below C4, keys (part 2) from C4.
    fn split() -> Settings {
        let mut s = Settings::default();
        s.parts[1].on = true;
        s.parts[0].key_hi = 59;
        s.parts[1].key_lo = 60;
        s
    }

    fn run(e: &mut Engine, s: &Settings, blocks: usize) {
        let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
        for _ in 0..blocks {
            e.process(&[], &mut l, &mut r, s, true);
        }
    }

    #[test]
    fn meters_show_the_keys_down_per_part() {
        let meters = Arc::new(Meters::default());
        let mut e = Engine::new(48_000.0, 512, None, meters.clone(), None);
        let s = split();
        let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
        let evs = [Event::new(0, Msg::note_on(0, 36, 0.8)), Event::new(10, Msg::note_on(0, 64, 0.8)), Event::new(20, Msg::note_on(0, 100, 0.8))];
        e.process(&evs, &mut l, &mut r, &s, false);
        assert!(meters.key_down(0, 36) && !meters.key_down(0, 64));
        assert!(meters.key_down(1, 64) && meters.key_down(1, 100) && !meters.key_down(1, 36));
        assert!((2..PARTS).all(|p| (0..128).all(|n| !meters.key_down(p, n))));
        e.process(&[Event::new(0, Msg::NoteOff { channel: 0, note: 64 })], &mut l, &mut r, &s, false);
        assert!(!meters.key_down(1, 64) && meters.key_down(1, 100));
    }

    /// The row a frequency falls in.
    fn row_of(hz: f32) -> usize {
        ((hz / VIEW_MIN_HZ).ln() / (VIEW_MAX_HZ / VIEW_MIN_HZ).ln() * ROWS as f32) as usize
    }

    #[test]
    fn part_colours_name_the_loudest_part_in_each_row() {
        let (tx, mut rx) = rtrb::RingBuffer::new(1024);
        let meters = Arc::new(Meters::default());
        meters.set_part_colours(true);
        let mut e = Engine::new(48_000.0, 512, Some(tx), meters.clone(), None);
        let s = split();
        let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
        e.process(&[Event::new(0, Msg::note_on(0, 33, 1.0)), Event::new(0, Msg::note_on(0, 72, 1.0))], &mut l, &mut r, &s, true);
        run(&mut e, &s, 40);
        let mut last = None;
        while let Ok(c) = rx.pop() {
            last = Some(c);
        }
        let c = last.expect("columns");
        let (bass, keys) = (row_of(synth_core::note_hz(33.0)), row_of(synth_core::note_hz(72.0)));
        assert_eq!(c.part[bass], 0, "55 Hz is the bass part's");
        assert_eq!(c.part[keys], 1, "523 Hz is the keys part's");
        assert_eq!(c.part[row_of(12_000.0)], NO_PART, "nothing plays at 12 kHz");
    }

    #[test]
    fn part_colours_are_off_until_asked() {
        let (tx, mut rx) = rtrb::RingBuffer::new(1024);
        let meters = Arc::new(Meters::default());
        let mut e = Engine::new(48_000.0, 512, Some(tx), meters, None);
        let s = split();
        let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
        e.process(&[Event::new(0, Msg::note_on(0, 33, 1.0))], &mut l, &mut r, &s, true);
        run(&mut e, &s, 20);
        let c = rx.pop().expect("columns");
        assert!(c.part.iter().all(|&p| p == NO_PART));
    }
}
