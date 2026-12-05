//! "Jawari": a sitar. A bright metal string whose curved bridge (the jawari) makes it
//! buzz and bloom, two high drone strings (chikari) struck with every note, and eleven
//! sympathetic strings (the taraf) tuned to a raga on a tonic, ringing behind the melody.
//!
//! The main string is a delay loop read through a 4-point Lagrange interpolator (it stays
//! smooth while its length moves fast, for meend), closed through a one-pole loss filter
//! and a gain set from Sustain at the current length. The jawari shortens the loop by up
//! to 2 samples while the string's displacement at the bridge rises past the bridge's
//! curve; the shortening's running mean is taken back out, so the buzz never detunes the
//! note. The taraf hears the main string (one way, so nothing can run away) and rings
//! where the note or its harmonics land on its pitches.
//!
//! The part brings the amp envelope, velocity, level, pan and the slides (bend, glide
//! and Pitch routes move `ctx.note`, and the string follows it sample by sample).

use crate::dsp::string::{lowpass_delay, lowpass_gain, Tune, STAGES};
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The lowest note the main string is sized for; lower notes (bent down) stop at it.
const LOWEST_NOTE: f32 = 24.0;
/// The highest the main string goes (a fraction of the sample rate).
const TOP: f32 = 0.2;
/// Damping at full: extra loss for higher harmonics, in dB/s per Hz^2 (as Strand).
const MAX_LOSS: f32 = 200e-6;
/// A pulled string (meend upward) brightens: its extra loss falls by up to this much,
/// reached two semitones above the played key.
const PULL_OPEN: f32 = 0.6;
const PULL_SPAN: f32 = 2.0;
/// The jawari: the string rests on the bridge's curve, leaving it only this far on the
/// other side of rest (displacement peaks at 1 after the pluck). The loop shortens by
/// `JAWARI_DEPTH × Jawari × (0.5 + velocity)` samples per unit above that, never more
/// than `JAWARI_MAX`. The shortening's mean (over about `JAWARI_MEAN_HZ`) is removed, so
/// the buzz never detunes the note. A gentle depth buzzes most: a deep one throws the
/// energy up so hard that the loop's losses eat it.
const JAWARI_THRESHOLD: f32 = -0.3;
const JAWARI_DEPTH: f32 = 1.0;
const JAWARI_MAX: f32 = 2.0;
const JAWARI_MEAN_HZ: f32 = 5.0;
/// The string settles onto the bridge after the pluck: the jawari grows in with this
/// time constant (s), so the buzz blooms rather than starting at once.
const JAWARI_BLOOM: f32 = 0.08;
/// The jawari's one-sided pull pumps DC into the loop (and the taraf rings at 0 Hz).
/// What the shortening changes in the read (the read with it, less the read without)
/// is averaged over about this long (Hz), and that mean taken back out: no DC builds
/// up, and the loop itself has no high-pass (which would ring as a mode a few Hz up).
const JAWARI_DC_HZ: f32 = 2.0;
/// The pick pulse's width (samples; the chikari's strike), the pluck's low-pass at
/// Pluck 0 (Hz) and how many octaves Pluck × velocity opens it.
const PLUCK_WIDTH: f32 = 3.0;
const PLUCK_HZ: f32 = 500.0;
const PLUCK_OCTAVES: f32 = 6.0;
/// The chikari: two strings at Sa + 1 and + 2 octaves over the taraf's Sa, ringing for
/// this T60 (s), through this loss pole, struck at this level.
const CHIKARI_T60: f32 = 1.0;
const CHIKARI_POLE: f32 = 0.15;
const CHIKARI_LEVEL: f32 = 0.5;
/// The taraf: eleven strings from Sa in the octave from C4, their loss pole (darker than
/// the main string), how much of the main string reaches them, and their level at Taraf 1.
pub const TARAF_STRINGS: usize = 11;
const TARAF_LOW: u8 = 60;
const TARAF_POLE: f32 = 0.35;
const TARAF_IN: f32 = 0.004;
const TARAF_OUT: f32 = 1.0;
/// The gourd: three fixed resonances (Hz, damping, gain), mixed by Body.
const BODY: [(f32, f32, f32); 3] = [(110.0, 0.3, 1.2), (240.0, 0.25, 0.9), (520.0, 0.2, 0.7)];
const BODY_THIN: f32 = 0.3;
/// Output: a DC blocker (Hz), the level, and the voice ends after key-up once quieter
/// than this.
const DC_HZ: f32 = 10.0;
const OUT: f32 = 0.8;
const SILENT: f32 = 3.2e-5;

pub const SA_NAMES: &[&str] = &["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub const RAGAS: &[&str] = &["Bilawal", "Yaman", "Khamaj", "Kafi", "Asavari", "Bhairavi", "Bhairav", "Todi", "Purvi", "Marwa"];
/// Each raga's notes, in semitones from Sa.
const RAGA_NOTES: [&[u8]; 10] = [
    &[0, 2, 4, 5, 7, 9, 11],
    &[0, 2, 4, 6, 7, 9, 11],
    &[0, 2, 4, 5, 7, 9, 10],
    &[0, 2, 3, 5, 7, 9, 10],
    &[0, 2, 3, 5, 7, 8, 10],
    &[0, 1, 3, 5, 7, 8, 10],
    &[0, 1, 4, 5, 7, 8, 11],
    &[0, 1, 3, 6, 7, 8, 11],
    &[0, 1, 4, 6, 7, 8, 11],
    &[0, 1, 4, 6, 9, 11],
];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const JAWARI: usize = 0;
    pub const PLUCK: usize = 1;
    pub const POSITION: usize = 2;
    pub const DAMPING: usize = 3;
    pub const SUSTAIN: usize = 4;
    pub const MUTE: usize = 5;
    pub const SA: usize = 6;
    pub const RAGA: usize = 7;
    pub const TARAF: usize = 8;
    pub const TARAFDECAY: usize = 9;
    pub const CHIKARI: usize = 10;
    pub const BODY: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "sitar",
    name: "Jawari",
    blurb: "A sitar: a buzzing-bridge string with sympathetic strings tuned to a raga, made for slides",
    macros: &[
        MacroSpec::new("jawari", "Jawari", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("The bridge's buzz: 0 is a plain string, 1 a bright buzz that blooms after the pluck"),
        MacroSpec::new("pluck", "Pluck", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("How bright the wire plectrum is; harder notes are brighter still"),
        MacroSpec::new("position", "Position", (0.03, 0.3, 0.08), "", MacroScale::Linear).with_blurb("Where the string is struck: near the bridge (low) is thin and bright"),
        MacroSpec::new("damping", "Damping", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much faster the high partials fade than the fundamental"),
        MacroSpec::new("sustain", "Sustain", (0.5, 20.0, 6.0), "s", MacroScale::Log).with_blurb("How long the main string rings: the time it takes to fall 60 dB"),
        MacroSpec::new("mute", "Mute", (0.05, 3.0, 0.6), "s", MacroScale::Log).with_blurb("How fast a released note is muted; the sympathetic strings ring on"),
        MacroSpec::new("sa", "Sa", (0.0, 11.0, 1.0), "", MacroScale::Choice(SA_NAMES)).with_blurb("The tonic the sympathetic and drone strings are tuned to"),
        MacroSpec::new("raga", "Raga", (0.0, 9.0, 1.0), "", MacroScale::Choice(RAGAS)).with_blurb("The notes the sympathetic strings are tuned to"),
        MacroSpec::new("taraf", "Taraf", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How strongly the sympathetic strings answer the notes you play"),
        MacroSpec::new("tarafdecay", "Taraf decay", (1.0, 15.0, 5.0), "s", MacroScale::Log).with_blurb("How long the sympathetic strings ring"),
        MacroSpec::new("chikari", "Chikari", (0.0, 1.0, 0.15), "%", MacroScale::Linear).with_blurb("The two high drone strings, struck with every note"),
        MacroSpec::new("body", "Body", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("The gourd's resonance: a warmer, rounder low end"),
    ],
};

/// The taraf's eleven notes for tonic `sa` (0 = C) and raga `raga`: Sa in the octave from
/// C4, then the raga's notes upward.
pub fn taraf_notes(sa: usize, raga: usize) -> [u8; TARAF_STRINGS] {
    let set = RAGA_NOTES[raga.min(RAGA_NOTES.len() - 1)];
    let base = TARAF_LOW + sa.min(11) as u8;
    let mut out = [0; TARAF_STRINGS];
    let mut n = 0;
    for k in 0u8.. {
        if set.contains(&(k % 12)) {
            out[n] = base + k;
            n += 1;
            if n == TARAF_STRINGS {
                break;
            }
        }
    }
    out
}

/// The chikari's two notes for tonic `sa`.
pub fn chikari_notes(sa: usize) -> [u8; 2] {
    let base = TARAF_LOW + sa.min(11) as u8;
    [base + 12, base + 24]
}

/// A delay line read at a fractional delay through a 4-point Lagrange interpolator.
#[derive(Clone, Debug, Default)]
struct Line {
    buf: Vec<f32>,
    mask: usize,
    pos: usize,
}

impl Line {
    fn new(max_delay: usize) -> Self {
        let cap = (max_delay + 4).next_power_of_two();
        Self { buf: vec![0.0; cap], mask: cap - 1, pos: 0 }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
    }

    /// The signal `d` samples ago (2 <= d <= len - 3), Lagrange-interpolated.
    #[inline]
    fn read(&self, d: f32) -> f32 {
        let d = d.clamp(2.0, (self.buf.len() - 3) as f32);
        let di = d as usize;
        let t = d - di as f32;
        let at = |k: usize| self.buf[(self.pos + self.buf.len() - k) & self.mask];
        let (xm, x0, x1, x2) = (at(di - 1), at(di), at(di + 1), at(di + 2));
        let (tp, tm, tm2) = (t + 1.0, t - 1.0, t - 2.0);
        -t * tm * tm2 * (1.0 / 6.0) * xm + tp * tm * tm2 * 0.5 * x0 - tp * t * tm2 * 0.5 * x1 + tp * t * tm * (1.0 / 6.0) * x2
    }

    #[inline]
    fn write(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) & self.mask;
    }

    fn flush(&mut self) {
        for x in &mut self.buf {
            *x = flush(*x);
        }
    }
}

/// A fixed string's loop: delay (samples), loss pole and gain.
#[derive(Clone, Copy, Debug, Default)]
struct Fixed {
    delay: f32,
    pole: f32,
    gain: f32,
}

impl Fixed {
    fn new(note: u8, sample_rate: f32, t60: f32, pole: f32) -> Self {
        let hz = note_hz(f32::from(note)).min(TOP * sample_rate);
        let w = TAU * hz / sample_rate;
        let gain = (10f32.powf(-3.0 / (t60 * hz)) / lowpass_gain(pole, w)).min(0.99999);
        Self { delay: sample_rate / hz - lowpass_delay(pole, w), pole, gain }
    }
}

/// The main string's loop at one moment, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Loop {
    delay: f32,
    pole: f32,
    gain: f32,
}

#[derive(Clone, Debug, Default)]
struct Voice {
    main: Line,
    lp: f32,
    last: Loop,
    /// The string at the bridge a sample ago, and the jawari's mean shortening.
    prev: f32,
    jawari_mean: f32,
    /// The running mean of what the jawari changes in the read.
    jawari_dc: f32,
    /// The jawari's grip, rising from 0 at the pluck to 1.
    grip: f32,
    velocity: f32,
    released: bool,
    done: bool,
    chikari: [Line; 2],
    chikari_lp: [f32; 2],
    chikari_loop: [Fixed; 2],
    taraf: [Line; TARAF_STRINGS],
    taraf_lp: [f32; TARAF_STRINGS],
    taraf_loop: [Fixed; TARAF_STRINGS],
    /// What the taraf and chikari are tuned for: (Sa, Raga, Taraf decay).
    tuned: (usize, usize, f32),
    body: [Svf; 3],
    dc: (f32, f32),
    clock_end: u64,
}

pub struct Jawari {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Scratch for building a pluck (one period at the lowest note).
    burst: Vec<f32>,
    body_g: [f32; 3],
}

impl Default for Jawari {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), burst: Vec::new(), body_g: [0.0; 3] }
    }
}

fn choice(ctx: &VoiceCtx, i: usize, n: usize) -> usize {
    (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1)
}

/// The raised-cosine pick pulse at `x` samples from its start.
#[inline]
fn pulse(x: f32) -> f32 {
    if (0.0..PLUCK_WIDTH).contains(&x) { 0.5 - 0.5 * (TAU * x / PLUCK_WIDTH).cos() } else { 0.0 }
}

impl Jawari {
    /// The main string's loop for this context.
    fn main_loop(&self, released: bool, ctx: &VoiceCtx) -> Loop {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sustain = mac(m::SUSTAIN);
        let t60 = if released { mac(m::MUTE).min(sustain) } else { sustain };
        let damping = mac(m::DAMPING);
        let pull = ((ctx.note - f32::from(ctx.key)) / PULL_SPAN).clamp(0.0, 1.0);
        let loss = MAX_LOSS * damping * damping * damping * (1.0 - PULL_OPEN * pull);
        let hz = note_hz(ctx.note.max(LOWEST_NOTE)).min(TOP * sr);
        let t = Tune::new(hz, sr, t60, loss, 0.0);
        // Tune leaves room for its dispersion all-passes (one sample each at zero
        // stiffness): this loop has none, so the line takes their samples
        Loop { delay: t.delay + STAGES as f32, pole: t.pole, gain: t.gain }
    }

    /// Retune a voice's taraf and chikari if Sa, Raga or Taraf decay moved.
    fn tune(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let key = (choice(ctx, m::SA, 12), choice(ctx, m::RAGA, RAGAS.len()), INFO.macros[m::TARAFDECAY].map(ctx.macros[m::TARAFDECAY]));
        let v = &mut self.voices[voice];
        if v.tuned == key && v.taraf_loop[0].delay > 0.0 {
            return;
        }
        v.tuned = key;
        for (l, n) in v.taraf_loop.iter_mut().zip(taraf_notes(key.0, key.1)) {
            *l = Fixed::new(n, sr, key.2, TARAF_POLE);
        }
        for (l, n) in v.chikari_loop.iter_mut().zip(chikari_notes(key.0)) {
            *l = Fixed::new(n, sr, CHIKARI_T60, CHIKARI_POLE);
        }
    }
}

impl Instrument for Jawari {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let longest = (sample_rate / note_hz(LOWEST_NOTE)).ceil() as usize + 8;
        let taraf = (sample_rate / note_hz(f32::from(TARAF_LOW))).ceil() as usize + 8;
        let chikari = (sample_rate / note_hz(f32::from(TARAF_LOW + 12))).ceil() as usize + 8;
        self.burst = vec![0.0; longest];
        self.body_g = BODY.map(|(hz, _, _)| prewarp(hz, sample_rate));
        self.voices = (0..SLOTS)
            .map(|_| Voice {
                main: Line::new(longest),
                chikari: [Line::new(chikari), Line::new(chikari)],
                taraf: std::array::from_fn(|_| Line::new(taraf)),
                tuned: (usize::MAX, 0, 0.0),
                ..Voice::default()
            })
            .collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let main = self.main_loop(false, ctx);
        self.tune(voice, ctx);
        // the pluck: one period of the plucked string's shape (a triangle peaking at
        // Position: the string pulled aside there), low-passed by Pluck x velocity,
        // without DC, peaking at 1
        let period = (sr / note_hz(ctx.note.max(LOWEST_NOTE)).min(TOP * sr)).round() as usize;
        let len = period.clamp(4, self.burst.len());
        let apex = (mac(m::POSITION) * len as f32).max(1.0);
        let hz = (PLUCK_HZ * (PLUCK_OCTAVES * mac(m::PLUCK) * (0.4 + 0.6 * ctx.velocity)).exp2()).min(0.45 * sr);
        let a = (-TAU * hz / sr).exp();
        let burst = &mut self.burst[..len];
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        // run the low-pass over the shape twice, so the start of the period is settled
        for pass in 0..2 {
            for (n, b) in burst.iter_mut().enumerate() {
                let x = n as f32;
                let shape = if x < apex { x / apex } else { (len as f32 - x) / (len as f32 - apex) };
                s1 = shape + a * (s1 - shape);
                s2 = s1 + a * (s2 - s1);
                if pass == 1 {
                    *b = s2;
                }
            }
        }
        let mean = burst.iter().sum::<f32>() / len as f32;
        let peak = burst.iter().fold(0.0f32, |p, b| p.max((b - mean).abs())).max(1e-9);
        let v = &mut self.voices[voice];
        let sounding = v.clock_end == ctx.clock;
        v.main.clear();
        for b in burst.iter() {
            v.main.write((b - mean) / peak);
        }
        v.lp = 0.0;
        v.prev = 0.0;
        v.jawari_dc = 0.0;
        v.grip = 0.0;
        v.last = main;
        v.jawari_mean = 0.0;
        v.velocity = ctx.velocity;
        v.released = false;
        v.done = false;
        // the taraf keeps ringing into a note on a voice that was still sounding
        if !sounding {
            for t in &mut v.taraf {
                t.clear();
            }
            v.taraf_lp = [0.0; TARAF_STRINGS];
            v.body = [Svf::default(); 3];
            v.dc = (0.0, 0.0);
        }
        // the chikari are struck: a bright pulse pair a sixth of the way along
        let chikari = mac(m::CHIKARI) * CHIKARI_LEVEL * (0.5 + 0.5 * ctx.velocity);
        for k in 0..2 {
            let line = &mut v.chikari[k];
            line.clear();
            v.chikari_lp[k] = 0.0;
            if chikari > 0.0 {
                let p = v.chikari_loop[k].delay.round().max(4.0) as usize;
                let at = p as f32 / 6.0;
                for n in 0..p {
                    line.write(chikari * (pulse(n as f32) - pulse(n as f32 - at)));
                }
            }
        }
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn finished(&self, voice: usize) -> bool {
        self.voices[voice].done
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let n = l.len().min(r.len());
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        self.tune(voice, ctx);
        let released = self.voices[voice].released;
        let to = self.main_loop(released, ctx);
        let jawari = JAWARI_DEPTH * mac(m::JAWARI);
        let taraf = mac(m::TARAF) * TARAF_OUT;
        let body = mac(m::BODY);
        let body_g = self.body_g;
        let mean_a = 1.0 - (-TAU * JAWARI_MEAN_HZ / sr).exp();
        let grip_a = 1.0 - (-1.0 / (JAWARI_BLOOM * sr)).exp();
        let dc = (-TAU * DC_HZ / sr).exp();
        let jawari_dc_a = 1.0 - (-TAU * JAWARI_DC_HZ / sr).exp();
        let v = &mut self.voices[voice];
        if v.done {
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            v.clock_end = ctx.clock + n as u64;
            return;
        }
        let from = v.last;
        v.last = to;
        let jawari = jawari * (0.5 + v.velocity);
        let step = 1.0 / n.max(1) as f32;
        let mut loudest = 0.0f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let delay = from.delay + (to.delay - from.delay) * t;
            let pole = from.pole + (to.pole - from.pole) * t;
            let gain = from.gain + (to.gain - from.gain) * t;
            // the main string, shortened by the jawari while the string presses into
            // the bridge's curve; the shortening's mean goes back, so the pitch holds
            let shorten = if jawari > 0.0 {
                v.grip += (1.0 - v.grip) * grip_a;
                let s = (v.grip * jawari * (v.prev - JAWARI_THRESHOLD).max(0.0)).min(JAWARI_MAX);
                v.jawari_mean += (s - v.jawari_mean) * mean_a;
                s - v.jawari_mean
            } else {
                0.0
            };
            let y = if jawari > 0.0 {
                let pulled = v.main.read(delay - shorten);
                let change = pulled - v.main.read(delay);
                v.jawari_dc += (change - v.jawari_dc) * jawari_dc_a;
                pulled - v.jawari_dc
            } else {
                v.main.read(delay)
            };
            v.prev = y;
            v.lp = y + pole * (v.lp - y);
            v.main.write(gain * v.lp);
            // the chikari ring on their own
            let mut drone = 0.0;
            for k in 0..2 {
                let c = &v.chikari_loop[k];
                let x = v.chikari[k].read(c.delay);
                v.chikari_lp[k] = x + c.pole * (v.chikari_lp[k] - x);
                v.chikari[k].write(c.gain * v.chikari_lp[k]);
                drone += x;
            }
            // the taraf hears the main string, and never answers back into it
            let mut halo = 0.0;
            if taraf > 0.0 {
                let input = TARAF_IN * y;
                for k in 0..TARAF_STRINGS {
                    let s = &v.taraf_loop[k];
                    let x = v.taraf[k].read(s.delay);
                    v.taraf_lp[k] = x + s.pole * (v.taraf_lp[k] - x);
                    v.taraf[k].write(input + s.gain * v.taraf_lp[k]);
                    halo += x;
                }
            }
            let dry = y + drone + taraf * halo;
            // the gourd
            let mut out = dry;
            if body > 0.0 {
                let mut res = 0.0;
                for (k, &(_, damp, g)) in BODY.iter().enumerate() {
                    res += g * v.body[k].tick_g(dry, body_g[k], damp).bp;
                }
                out = dry * (1.0 - BODY_THIN * body) + body * res;
            }
            let o = out - v.dc.0 + dc * v.dc.1;
            v.dc = (out, flush(o));
            let o = soft_limit(OUT * o);
            loudest = loudest.max(o.abs());
            *a = o;
            *b = o;
        }
        v.lp = flush(v.lp);
        v.chikari_lp = v.chikari_lp.map(flush);
        v.taraf_lp = v.taraf_lp.map(flush);
        if v.released && loudest < SILENT {
            v.main.flush();
            for t in &mut v.taraf {
                t.flush();
            }
            v.done = true;
        }
        v.clock_end = ctx.clock + n as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_taraf_follows_the_raga_from_sa_upward() {
        assert_eq!(taraf_notes(0, 0), [60, 62, 64, 65, 67, 69, 71, 72, 74, 76, 77]);
        // Marwa has six notes: the strings run into the next octave
        assert_eq!(taraf_notes(6, 9), [66, 67, 70, 72, 75, 77, 78, 79, 82, 84, 87]);
        assert_eq!(chikari_notes(0), [72, 84]);
    }

    #[test]
    fn the_lagrange_read_is_exact_on_a_line() {
        let mut l = Line::new(64);
        for k in 0..64 {
            l.write(k as f32);
        }
        // the newest sample (63) is 1 ago: d samples ago is 64 - d
        for d in [2.0, 7.25, 20.5, 40.9] {
            assert!((l.read(d) - (64.0 - d)).abs() < 1e-3, "{d}: {}", l.read(d));
        }
    }
}
