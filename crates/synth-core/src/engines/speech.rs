//! "Lexi": a talking chip. Each note speaks a word at the note's pitch, from a table of
//! 25 ms frames (`speech_words`): every frame becomes a 10-pole filter (F1–F3 from the
//! frame, F4 and F5 fixed, all scaled by Size), turned into reflection coefficients and
//! interpolated in 8 steps across the frame, as the late-1970s chips did. A buzz (a
//! decaying chirp, an impulse train or a saw, with Hiss) or noise drives a 10-stage
//! lattice at a low internal Rate (8 kHz by default); the output is held between
//! internal samples, smoothed by a 6-pole low-pass at 0.45 × Rate and DC-blocked. Crunch quantizes
//! the coefficients and the output.
//!
//! Fixed mode speaks Word; Cycle speaks the next word on each note (from Word through
//! Count words, back to Word after a 2 s pause or a change of those macros); Key picks
//! the word by the key's place in the octave. The part brings the amp envelope,
//! velocity, level, pan, glide and pitch (D6).

use super::speech_words::{words, Frame, Words, FRAME_RATE, NAMES};
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};

pub const MODES: &[&str] = &["Fixed", "Cycle", "Key"];
pub const ENDS: &[&str] = &["Hold", "Silence", "Loop"];
pub const SOURCES: &[&str] = &["Chirp", "Pulse", "Saw"];
const CYCLE: usize = 1;
const KEY: usize = 2;
const SILENCE: usize = 1;
const LOOP: usize = 2;
const PULSE: usize = 1;
const SAW: usize = 2;

/// Poles, and the fourth and fifth formants (Hz, before Size).
pub const ORDER: usize = 10;
const F45: [f32; 2] = [3300.0, 3750.0];
/// The formants' bandwidths (Hz): narrow for a voice, wide for noise.
const BW_VOICED: [f32; 5] = [90.0, 110.0, 170.0, 250.0, 300.0];
const BW_NOISE: [f32; 5] = [800.0, 1000.0, 1200.0, 1200.0, 1400.0];
/// A pole pair above this share of the internal rate is dropped: nearer Nyquist, its
/// images above the rate's half would pass the output filter.
const TOP: f32 = 0.4;
/// Interpolation steps a frame.
const STEPS: f32 = 8.0;
/// The chirp: 40 samples at 8 kHz, a sine sweeping down and dying away.
const CHIRP_LEN: usize = 40;
const CHIRP_RATE: f32 = 8000.0;
/// A plosive's burst: this long, this loud against the frame's noise.
const BURST_S: f32 = 0.004;
const BURST_GAIN: f32 = 3.0;
/// Cycle starts again from Word after this long without a note.
const PAUSE_S: f32 = 2.0;
/// With End on Silence, the filter rings on this many frames, then the voice is 0.
const TAIL_FRAMES: f32 = 1.0;
/// The 6-pole Butterworth low-pass after the hold: its three sections' damping.
const LP_K: [f32; 3] = [1.931_852, std::f32::consts::SQRT_2, 0.517_638];
/// The lattice's level into a soft limit (whose half is the crunch's full scale), and
/// the output level.
const LEVEL: f32 = 1.6;
const OUT: f32 = 0.95;
/// An impulse buzz has a mean, and the filter's gain at 0 Hz lifts it: a DC blocker at
/// the host rate takes it off.
const DC_HZ: f32 = 20.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const WORD: usize = 0;
    pub const MODE: usize = 1;
    pub const COUNT: usize = 2;
    pub const SPEED: usize = 3;
    pub const START: usize = 4;
    pub const END: usize = 5;
    pub const INTONATION: usize = 6;
    pub const SOURCE: usize = 7;
    pub const HISS: usize = 8;
    pub const SIZE: usize = 9;
    pub const RATE: usize = 10;
    pub const CRUNCH: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "speech",
    name: "Lexi",
    blurb: "A talking chip: speaks a handful of words through an LPC lattice filter, at the pitch you play",
    macros: &[
        MacroSpec::new("word", "Word", (0.0, 13.0, 6.0), "", MacroScale::Choice(NAMES)).with_blurb("The word each note speaks"),
        MacroSpec::new("mode", "Mode", (0.0, 2.0, 0.0), "", MacroScale::Choice(MODES)).with_blurb("One word, the next word on each note, or a word for each key"),
        MacroSpec::new("count", "Count", (2.0, 14.0, 4.0), "", MacroScale::Int).with_blurb("How many words Cycle steps through before it starts again"),
        MacroSpec::new("speed", "Speed", (0.25, 4.0, 1.0), "×", MacroScale::Log).with_blurb("How fast the word is spoken, without changing its pitch"),
        MacroSpec::new("start", "Start", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Where in the word to start; route an LFO here to scrub it"),
        MacroSpec::new("end", "End", (0.0, 2.0, 0.0), "", MacroScale::Choice(ENDS)).with_blurb("When the word is over: hold its last sound, go quiet, or loop"),
        MacroSpec::new("intonation", "Intonation", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The word's own pitch contour: 0 is a monotone on the note"),
        MacroSpec::new("source", "Source", (0.0, 2.0, 0.0), "", MacroScale::Choice(SOURCES)).with_blurb("The buzz the voice is made from"),
        MacroSpec::new("hiss", "Hiss", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("Breath noise mixed into the voiced sounds"),
        MacroSpec::new("size", "Size", (0.7, 1.4, 1.0), "×", MacroScale::Log).with_blurb("Scales every formant: below 1 is a bigger, darker voice"),
        MacroSpec::new("rate", "Rate", (4000.0, 24_000.0, 8000.0), "Hz", MacroScale::Log).with_blurb("The internal sample rate: 8 kHz is the classic toy"),
        MacroSpec::new("crunch", "Crunch", (4.0, 16.0, 10.0), "", MacroScale::Int).with_blurb("Bits for the filter and the output: lower is rougher"),
    ],
};

/// The word Key mode speaks on each key of the octave, from C.
const KEY_WORDS: [usize; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

/// A frame's filter: reflection coefficients (the unused ones 0) and the gain that keeps
/// white noise through it at unit power.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Filter {
    pub k: [f32; ORDER],
    pub gain: f32,
}

/// The 10-pole filter for `frame` at internal rate `fs`, formants scaled by `size`:
/// the pole pairs multiplied out into a polynomial, then stepped down to reflection
/// coefficients. Fixed-size arrays: safe on the audio thread.
pub fn filter(frame: &Frame, size: f32, fs: f32) -> Filter {
    let bw = if frame.voiced { &BW_VOICED } else { &BW_NOISE };
    let formants = [frame.f[0], frame.f[1], frame.f[2], F45[0], F45[1]];
    let mut a = [0.0f64; ORDER + 1];
    a[0] = 1.0;
    let mut p = 0;
    for (i, &f) in formants.iter().enumerate() {
        let hz = f * size;
        if hz >= TOP * fs || hz < 50.0 {
            continue;
        }
        let r = f64::from((-PI * bw[i] / fs).exp());
        let c1 = -2.0 * r * f64::from((TAU * hz / fs).cos());
        let c2 = r * r;
        // multiply by 1 + c1 z^-1 + c2 z^-2
        for j in (1..=p + 2).rev() {
            let two = if j >= 2 { c2 * a[j - 2] } else { 0.0 };
            a[j] += c1 * a[j - 1] + two;
        }
        p += 2;
    }
    let mut k = [0.0f32; ORDER];
    let mut gain = 1.0f64;
    for mm in (1..=p).rev() {
        let km = a[mm].clamp(-0.9999, 0.9999);
        k[mm - 1] = km as f32;
        gain *= 1.0 - km * km;
        let d = 1.0 - km * km;
        let prev = a;
        for i in 1..mm {
            a[i] = (prev[i] - km * prev[mm - i]) / d;
        }
        a[mm] = 0.0;
    }
    Filter { k, gain: gain.sqrt() as f32 }
}

/// A coefficient on `bits` bits, kept inside ±(1 − 2^−bits) so the lattice stays stable.
#[inline]
pub fn crunch_k(k: f32, bits: f32) -> f32 {
    let q = (bits - 1.0).exp2();
    let edge = 1.0 - (-bits).exp2();
    ((k * q).round() / q).clamp(-edge, edge)
}

/// A sample on `bits` bits, midtread: 2^(bits − 1) − 1 steps each side of 0.
#[inline]
pub fn crunch_out(x: f32, bits: f32) -> f32 {
    let q = (bits - 1.0).exp2() - 1.0;
    (x.clamp(-1.0, 1.0) * q).round() / q
}

/// Loudness 0..15 as a gain: 2 dB a step, 0 silent.
#[inline]
fn amp(energy: f32) -> f32 {
    if energy <= 0.0 { 0.0 } else { 10f32.powf((energy - 15.0) * 0.1) }
}

/// The settings one internal sample needs.
#[derive(Clone, Copy)]
struct Params {
    end: usize,
    source: usize,
    speed: f32,
    start: f32,
    intonation: f32,
    hiss: f32,
    size: f32,
    rate: f32,
    bits: f32,
    note: f32,
}

#[derive(Clone, Debug)]
struct Voice {
    word: usize,
    /// Frames travelled since Start, the frame and step being spoken.
    travelled: f32,
    frame: isize,
    step: isize,
    /// The interpolation's ends and where it is.
    from: Filter,
    to: Filter,
    k: [f32; ORDER],
    gain: f32,
    e: (f32, f32),
    pitch: (f32, f32),
    level: f32,
    semis: f32,
    /// The coefficients the lattice uses (on Crunch bits) and the source's phase step,
    /// both set once an interpolation step.
    kq: [f32; ORDER],
    dphi: f32,
    voiced: bool,
    /// The lattice's backward states, the source's phase and samples since its last
    /// pulse, the burst still to come (internal samples), the noise.
    g: [f32; ORDER + 1],
    phase: f32,
    since: f32,
    burst: f32,
    rng: u32,
    /// The internal clock against the host's, the value held, the output low-pass.
    acc: f32,
    held: f32,
    lp: [Svf; 3],
    dc: (f32, f32),
    /// End on Silence: internal samples of ringing left, then nothing.
    tail: f32,
    done: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            word: 0,
            travelled: 0.0,
            frame: -1,
            step: -1,
            from: Filter::default(),
            to: Filter::default(),
            k: [0.0; ORDER],
            gain: 1.0,
            e: (0.0, 0.0),
            pitch: (0.0, 0.0),
            level: 0.0,
            semis: 0.0,
            kq: [0.0; ORDER],
            dphi: 0.0,
            voiced: true,
            g: [0.0; ORDER + 1],
            phase: 0.0,
            since: 1e9,
            burst: 0.0,
            rng: 1,
            acc: 1.0,
            held: 0.0,
            lp: [Svf::default(); 3],
            dc: (0.0, 0.0),
            tail: -1.0,
            done: false,
        }
    }
}

impl Voice {
    #[inline]
    fn noise(&mut self) -> f32 {
        // xorshift32, uniform in -1..1 at unit power
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32 / u32::MAX as f32 * 2.0 - 1.0) * 1.732_050_8
    }

    /// Moves to frame `i` of the word: the filter heads for that frame's, from wherever
    /// the interpolation is now.
    fn enter(&mut self, words: &Words, i: usize, p: &Params, jump: bool) {
        let f = &words.frames[self.word][i];
        let target = filter(f, p.size, p.rate);
        let level = amp(f.energy);
        if jump {
            self.from = target;
        } else {
            self.from = Filter { k: self.k, gain: self.gain };
        }
        self.e = (if jump { level } else { self.level }, level);
        self.pitch = (if jump { f.pitch } else { self.semis }, f.pitch);
        self.to = target;
        self.voiced = f.voiced;
        if f.burst {
            self.burst = BURST_S * p.rate;
        }
    }

    /// The lattice's coefficients on Crunch bits and the source's phase step, from the
    /// interpolation's place and this call's note (pitch bend and glide move it).
    fn refresh(&mut self, p: &Params) {
        for i in 0..ORDER {
            self.kq[i] = if p.bits < 16.0 { crunch_k(self.k[i], p.bits) } else { self.k[i] };
        }
        self.dphi = (note_hz(p.note + p.intonation * 0.5 * self.semis) / p.rate).min(0.49);
    }

    /// One internal sample.
    fn tick(&mut self, words: &Words, chirp: &[f32; CHIRP_LEN + 1], p: &Params) -> f32 {
        if self.done {
            return 0.0;
        }
        let frames = &words.frames[self.word];
        let len = frames.len() as f32;
        let start = p.start.clamp(0.0, 1.0) * (len - 1.0);
        let mut pos = start + self.travelled;
        if pos >= len {
            match p.end {
                LOOP => {
                    self.travelled -= (len - start).max(1.0);
                    pos = start + self.travelled.max(0.0);
                }
                SILENCE if self.tail < 0.0 => self.tail = TAIL_FRAMES / FRAME_RATE * p.rate,
                _ => {}
            }
        }
        self.travelled += p.speed * FRAME_RATE / p.rate;
        let over = pos >= len;
        let (frame, step) = if over {
            (if p.end == SILENCE { frames.len() as isize - 1 } else { words.last_voiced[self.word] as isize }, STEPS as isize - 1)
        } else {
            (pos as isize, ((pos - pos.floor()) * STEPS) as isize)
        };
        if frame != self.frame {
            self.enter(words, frame as usize, p, self.frame < 0);
            self.frame = frame;
            self.step = -1;
        }
        if step != self.step {
            self.step = step;
            let w = (step + 1) as f32 / STEPS;
            for i in 0..ORDER {
                self.k[i] = self.from.k[i] + (self.to.k[i] - self.from.k[i]) * w;
            }
            self.gain = self.from.gain + (self.to.gain - self.from.gain) * w;
            self.level = self.e.0 + (self.e.1 - self.e.0) * w;
            self.semis = self.pitch.0 + (self.pitch.1 - self.pitch.0) * w;
            self.refresh(p);
        }
        // the source
        let silent = over && p.end == SILENCE;
        if silent {
            self.tail -= 1.0;
            if self.tail <= 0.0 {
                self.done = true;
                return 0.0;
            }
        }
        let dphi = self.dphi;
        self.phase += dphi;
        self.since += 1.0;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.since = self.phase / dphi;
        }
        let period = 1.0 / dphi;
        let buzz = match p.source {
            PULSE => {
                if self.since < 1.0 {
                    period.sqrt()
                } else {
                    0.0
                }
            }
            SAW => (2.0 * self.phase - 1.0) * 1.732_050_8,
            _ => {
                let x = self.since * CHIRP_RATE / p.rate;
                if x < CHIRP_LEN as f32 {
                    let i = x as usize;
                    let c = chirp[i] + (chirp[i + 1] - chirp[i]) * (x - i as f32);
                    c * (period * CHIRP_RATE / p.rate).sqrt()
                } else {
                    0.0
                }
            }
        };
        let n = self.noise();
        let mut src = if self.voiced { (buzz + p.hiss * n) / (1.0 + p.hiss * p.hiss).sqrt() } else { n };
        if self.burst > 0.0 {
            self.burst -= 1.0;
            src += BURST_GAIN * self.noise();
        }
        let e = if silent { 0.0 } else { src * self.level * self.gain };
        // the lattice, its coefficients on Crunch bits
        let mut f = e;
        for i in (0..ORDER).rev() {
            let k = self.kq[i];
            f -= k * self.g[i];
            self.g[i + 1] = flush(k * f + self.g[i]);
        }
        self.g[0] = flush(f);
        let y = 0.5 * soft_limit(LEVEL * f);
        if p.bits < 16.0 { crunch_out(y, p.bits) } else { y }
    }
}

/// Cycle mode's engine-wide count: which word comes next, and what it was counted for.
#[derive(Clone, Copy, Debug, Default)]
struct Counter {
    next: usize,
    settings: (usize, usize, usize),
    last: Option<u64>,
}

pub struct Lexi {
    sample_rate: f32,
    words: &'static Words,
    chirp: [f32; CHIRP_LEN + 1],
    voices: Vec<Voice>,
    counter: Counter,
}

impl Default for Lexi {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, words: words(), chirp: chirp(), voices: Vec::new(), counter: Counter::default() }
    }
}

/// The chirp: a sine sweeping from 2.5 kHz down to 500 Hz over 5 ms and dying away,
/// its mean taken off and its energy 1 (one more sample of 0 to interpolate into).
fn chirp() -> [f32; CHIRP_LEN + 1] {
    let mut c = [0.0f32; CHIRP_LEN + 1];
    let mut phase = 0.0f32;
    for (n, v) in c.iter_mut().take(CHIRP_LEN).enumerate() {
        let t = n as f32 / CHIRP_LEN as f32;
        let hz = 2500.0 + (500.0 - 2500.0) * t;
        *v = phase.sin() * (-(n as f32) / 12.0).exp();
        phase += TAU * hz / CHIRP_RATE;
    }
    let mean = c[..CHIRP_LEN].iter().sum::<f32>() / CHIRP_LEN as f32;
    for v in c.iter_mut().take(CHIRP_LEN) {
        *v -= mean;
    }
    let energy = c.iter().map(|v| v * v).sum::<f32>().sqrt();
    c.iter_mut().for_each(|v| *v /= energy);
    c
}

fn choice(ctx: &VoiceCtx, i: usize, n: usize) -> usize {
    (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1)
}

impl Lexi {
    fn params(&self, ctx: &VoiceCtx) -> Params {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        Params {
            end: choice(ctx, m::END, ENDS.len()),
            source: choice(ctx, m::SOURCE, SOURCES.len()),
            speed: mac(m::SPEED),
            start: mac(m::START),
            intonation: mac(m::INTONATION),
            hiss: mac(m::HISS),
            size: mac(m::SIZE),
            rate: mac(m::RATE).min(self.sample_rate),
            bits: mac(m::CRUNCH).round(),
            note: ctx.note,
        }
    }

    /// The word a note starts: Word, the next in Cycle, or the key's.
    fn pick(&mut self, ctx: &VoiceCtx) -> usize {
        let word = choice(ctx, m::WORD, NAMES.len());
        let mode = choice(ctx, m::MODE, MODES.len());
        let count = (INFO.macros[m::COUNT].map(ctx.macros[m::COUNT]).round() as usize).clamp(1, NAMES.len());
        match mode {
            CYCLE => {
                let c = &mut self.counter;
                let paused = c.last.is_none_or(|t| ctx.clock.saturating_sub(t) as f32 > PAUSE_S * self.sample_rate);
                if paused || c.settings != (word, mode, count) {
                    c.next = 0;
                }
                c.settings = (word, mode, count);
                c.last = Some(ctx.clock);
                let w = (word + c.next % count) % NAMES.len();
                c.next = (c.next + 1) % count;
                w
            }
            KEY => KEY_WORDS[usize::from(ctx.key) % 12],
            _ => word,
        }
    }
}

impl Instrument for Lexi {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.words = words();
        self.chirp = chirp();
        self.voices = vec![Voice::default(); SLOTS];
        self.counter = Counter::default();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let word = self.pick(ctx);
        let v = &mut self.voices[voice];
        *v = Voice { word, rng: 0x9E37_79B9 ^ (voice as u32 + 1).wrapping_mul(0x85EB_CA6B), ..Voice::default() };
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let p = self.params(ctx);
        let sr = self.sample_rate;
        let step = p.rate / sr;
        let fc = (0.45 * p.rate).min(0.45 * sr);
        let g = prewarp(fc, sr);
        let dc = (-TAU * DC_HZ / sr).exp();
        let (words, chirp) = (self.words, &self.chirp);
        let v = &mut self.voices[voice];
        v.refresh(&p);
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            v.acc += step;
            while v.acc >= 1.0 {
                v.acc -= 1.0;
                v.held = v.tick(words, chirp, &p);
            }
            let y = if v.done {
                v.lp.iter_mut().for_each(Svf::reset);
                v.dc = (0.0, 0.0);
                0.0
            } else {
                let mut y = v.held;
                for (lp, k) in v.lp.iter_mut().zip(LP_K) {
                    y = lp.tick_g(y, g, k).lp;
                }
                let z = y - v.dc.0 + dc * v.dc.1;
                v.dc = (y, flush(z));
                z
            };
            let out = OUT * y;
            *a = out;
            *b = out;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The impulse response of 1 / A(z) for the polynomial the coefficients step up to.
    fn direct(k: &[f32; ORDER], n: usize) -> Vec<f64> {
        // step up: A_m = A_{m-1} + k_m z^-m A_{m-1}(1/z)
        let mut a = vec![1.0f64];
        for &km in k {
            let m = a.len();
            let mut next = a.clone();
            next.push(0.0);
            for i in 1..=m {
                next[i] += f64::from(km) * a[m - i];
            }
            a = next;
        }
        let mut y = vec![0.0f64; n];
        for t in 0..n {
            let mut v = if t == 0 { 1.0 } else { 0.0 };
            for i in 1..a.len() {
                if t >= i {
                    v -= a[i] * y[t - i];
                }
            }
            y[t] = v;
        }
        y
    }

    #[test]
    fn the_lattice_matches_the_direct_filter() {
        let w = words();
        let f = filter(&w.frames[0][5], 1.0, 16_000.0);
        let mut v = Voice::default();
        let mut out = Vec::new();
        for t in 0..64 {
            let mut x = if t == 0 { 1.0f32 } else { 0.0 };
            for i in (0..ORDER).rev() {
                x -= f.k[i] * v.g[i];
                v.g[i + 1] = f.k[i] * x + v.g[i];
            }
            v.g[0] = x;
            out.push(x);
        }
        let want = direct(&f.k, 64);
        for (t, (a, b)) in out.iter().zip(&want).enumerate() {
            assert!((f64::from(*a) - b).abs() < 1e-3 * b.abs().max(1.0), "sample {t}: {a} vs {b}");
        }
    }

    #[test]
    fn every_frame_and_step_gives_a_stable_lattice() {
        let w = words();
        for (wi, frames) in w.frames.iter().enumerate() {
            for size in [0.7, 0.85, 1.0, 1.2, 1.4] {
                for rate in [4000.0, 8000.0, 16_000.0, 24_000.0] {
                    let mut prev: Option<Filter> = None;
                    for (fi, frame) in frames.iter().enumerate() {
                        let f = filter(frame, size, rate);
                        let from = prev.unwrap_or(f);
                        for s in 1..=8 {
                            let t = s as f32 / 8.0;
                            for i in 0..ORDER {
                                let k = from.k[i] + (f.k[i] - from.k[i]) * t;
                                assert!(k.abs() < 1.0, "{} frame {fi} size {size} rate {rate}: k{i} {k}", NAMES[wi]);
                                for bits in 4..=16 {
                                    assert!(crunch_k(k, bits as f32).abs() < 1.0);
                                }
                            }
                        }
                        prev = Some(f);
                    }
                }
            }
        }
    }

    #[test]
    fn crunch_4_leaves_at_most_16_output_values() {
        let mut values: Vec<i32> = (0..10_000).map(|i| (crunch_out((i as f32 * 0.37).sin() * 1.3, 4.0) * 1000.0).round() as i32).collect();
        values.sort_unstable();
        values.dedup();
        assert!(values.len() <= 16, "{} values", values.len());
    }

    #[test]
    fn a_voice_at_crunch_4_speaks_in_at_most_16_values() {
        let w = words();
        let chirp = chirp();
        let p = Params { end: 0, source: 0, speed: 1.0, start: 0.0, intonation: 0.5, hiss: 0.1, size: 1.0, rate: 8000.0, bits: 4.0, note: 57.0 };
        let mut v = Voice { word: 6, ..Voice::default() };
        let mut values: Vec<u32> = (0..8000).map(|_| v.tick(w, &chirp, &p).to_bits()).collect();
        values.sort_unstable();
        values.dedup();
        assert!(values.len() <= 16 && values.len() >= 4, "{} values", values.len());
    }
}
