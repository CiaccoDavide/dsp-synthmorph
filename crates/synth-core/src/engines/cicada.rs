//! "Cicada": insect song. Each caller clicks: a Tymbal buckles at `f0 / Divide`, each
//! buckle Ribs clicks 0.4 ms apart, each half as loud as the last; or a Stridulate file
//! scrapes one click per tooth, the tooth rate bent up and down by each stroke of the
//! scraper. The clicks pass through a resonant body (one band-pass per side) at the
//! note's pitch, so the song is playable: low notes tick, high ones buzz.
//!
//! Each caller sings in phrases: a raised-sine swell for the first `1 − Rest` of each,
//! loudness and click rate rising with it by Rise, then silence. Up to eight callers per
//! note, each with its own rate (Spread), pan (Width) and phrase start, share the
//! voice's body. Caller 0 is the plain one: no offsets, and its first click starts on
//! the note's first sample.
//!
//! A click is a sampled Blackman pulse eight samples wide (at 48 kHz), evaluated at its
//! exact fractional time, so timing is exact and the click aliases far below the note.
//! Clicks are written into a ring per side, so one can straddle render calls; every
//! time is kept in absolute samples (f64), so the call size changes nothing.

use crate::dsp::svf::Svf;
use crate::dsp::{prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_4, PI, SQRT_2, TAU};

/// Callers per voice at most.
pub const CALLERS: usize = 8;
/// A click's width in seconds (8 samples at 48 kHz).
const CLICK: f32 = 8.0 / 48_000.0;
/// The gap between a buckle's clicks (s), and the most ribs.
const RIB_GAP: f32 = 0.0004;
const MAX_RIBS: usize = 8;
/// Stridulate: each stroke bends the tooth rate by ± this × Sweep.
const SWEEP: f32 = 0.4;
/// Jitter at full moves each buckle by up to ± this share of its period.
const JITTER: f32 = 0.2;
/// A Blackman pulse's area over its width.
const AREA: f32 = 0.42;

pub const MODES: &[&str] = &["Tymbal", "Stridulate"];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const MODE: usize = 0;
    pub const DIVIDE: usize = 1;
    pub const RIBS: usize = 2;
    pub const BODY: usize = 3;
    pub const CLICK: usize = 4;
    pub const CALLERS: usize = 5;
    pub const SPREAD: usize = 6;
    pub const WIDTH: usize = 7;
    pub const PHRASE: usize = 8;
    pub const RISE: usize = 9;
    pub const REST: usize = 10;
    pub const STROKE: usize = 11;
    pub const SWEEP: usize = 12;
    pub const JITTER: usize = 13;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "cicada",
    name: "Cicada",
    blurb: "Insect song: clicking tymbals or a scraping file through a resonant body, in a chorus of callers",
    macros: &[
        MacroSpec::new("mode", "Mode", (0.0, 1.0, 0.0), "", MacroScale::Choice(MODES)).with_blurb("A clicking membrane (cicada) or a scraping file (cricket)"),
        MacroSpec::new("divide", "Divide", (2.0, 64.0, 16.0), "", MacroScale::Int).with_blurb("How many body cycles per click: low is a buzz, high is ticking"),
        MacroSpec::new("ribs", "Ribs", (1.0, 8.0, 3.0), "", MacroScale::Int).with_blurb("Clicks per buckle of the membrane (Tymbal)"),
        MacroSpec::new("body", "Body", (1.0, 100.0, 20.0), "Q", MacroScale::Log).with_blurb("How sharply the body rings at the note"),
        MacroSpec::new("click", "Click", (0.0, 1.0, 0.15), "%", MacroScale::Linear).with_blurb("The raw clicks mixed in, for snap"),
        MacroSpec::new("callers", "Chorus", (1.0, 8.0, 1.0), "", MacroScale::Int).with_blurb("How many insects sing each note"),
        MacroSpec::new("spread", "Spread", (0.0, 0.2, 0.03), "%", MacroScale::Linear).with_blurb("How far apart the callers' rates are"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How far apart the callers are in stereo"),
        MacroSpec::new("phrase", "Phrase", (0.1, 10.0, 1.5), "s", MacroScale::Log).with_blurb("How long one call is, rest included"),
        MacroSpec::new("rise", "Rise", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much each call speeds up and swells"),
        MacroSpec::new("rest", "Rest", (0.0, 0.9, 0.2), "%", MacroScale::Linear).with_blurb("The silent part of each phrase"),
        MacroSpec::new("stroke", "Stroke", (1.0, 30.0, 6.0), "Hz", MacroScale::Log).with_blurb("How fast the scraper moves (Stridulate)"),
        MacroSpec::new("sweep", "Sweep", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much each stroke bends the tooth rate (Stridulate)"),
        MacroSpec::new("jitter", "Jitter", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("How unevenly the clicks are timed"),
    ],
};

/// A hash of a seed and an index, uniform in -1..1.
fn hash(seed: u32, i: u32) -> f32 {
    let mut x = seed ^ i.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// The swell at phrase phase `p` (cycles) with `rest`: a raised sine over the call, 0
/// in the rest.
pub fn swell(p: f64, rest: f32) -> f32 {
    let call = (1.0 - rest as f64).max(1e-6);
    let p = p - p.floor();
    if p >= call {
        return 0.0;
    }
    let s = (PI as f64 * p / call).sin() as f32;
    s * s
}

#[derive(Clone, Copy, Debug, Default)]
struct Caller {
    /// The unjittered time of the next buckle, and the jittered one (absolute samples).
    grid: f64,
    next: f64,
    /// The buckle count (seeds the jitter).
    count: u32,
    /// The phrase phase (cycles) at the voice's `now`.
    phrase: f64,
    /// Rate factor, pan and seed.
    rate: f32,
    pan: f32,
    seed: u32,
    /// The current loudness, for the scope.
    level: f32,
}

#[derive(Clone, Debug)]
struct Voice {
    callers: [Caller; CALLERS],
    /// Samples since the note started.
    now: f64,
    /// The scraper's phase (cycles) at `now`.
    stroke: f64,
    body: [Svf; 2],
    /// How many callers sang in the last call (for the scope).
    active: usize,
    /// Clicks waiting to be heard, by absolute sample (masked).
    ring: [Vec<f32>; 2],
}

pub struct Cicada {
    sample_rate: f32,
    voices: Vec<Voice>,
    mask: usize,
    /// The click as samples of a Blackman pulse: its width in samples.
    width: f32,
}

impl Default for Cicada {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), mask: 0, width: 8.0 }
    }
}

/// Add a Blackman pulse starting at absolute time `t` (samples), `width` wide, scaled by
/// `l` and `r`, into the rings.
#[inline]
fn click(ring: &mut [Vec<f32>; 2], mask: usize, t: f64, width: f32, l: f32, r: f32) {
    let first = t.ceil();
    let mut i = first;
    let end = t + width as f64;
    while i < end {
        let x = ((i - t) as f32 / width).clamp(0.0, 1.0);
        let b = 0.42 - 0.5 * (TAU * x).cos() + 0.08 * (2.0 * TAU * x).cos();
        let k = (i as u64 as usize) & mask;
        ring[0][k] += l * b;
        ring[1][k] += r * b;
        i += 1.0;
    }
}

impl Instrument for Cicada {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, max_block: usize) {
        self.sample_rate = sample_rate;
        self.width = CLICK * sample_rate;
        // a buckle's ribs and its last click's width, ahead of the call being heard
        let ahead = (RIB_GAP * MAX_RIBS as f32 * sample_rate + self.width) as usize + 4;
        let size = (max_block.max(64) + ahead).next_power_of_two();
        self.mask = size - 1;
        self.voices = (0..SLOTS)
            .map(|_| Voice { callers: [Caller::default(); CALLERS], now: 0.0, stroke: 0.0, body: [Svf::default(); 2], active: 1, ring: [vec![0.0; size], vec![0.0; size]] })
            .collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let spread = mac(m::SPREAD).clamp(0.0, 0.2);
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let v = &mut self.voices[voice];
        v.now = 0.0;
        v.stroke = 0.0;
        v.body = [Svf::default(); 2];
        for r in &mut v.ring {
            r.fill(0.0);
        }
        let base = (voice as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ (ctx.key as u32).wrapping_mul(0xC2B2_AE35);
        for (c, caller) in v.callers.iter_mut().enumerate() {
            let seed = base ^ (c as u32 + 1).wrapping_mul(0x27D4_EB2F);
            // caller 0 is the plain one: its first click starts on the first sample
            let (rate, pan, phase) = if c == 0 { (1.0, 0.0, 0.0) } else { (1.0 + spread * hash(seed, 1), width * hash(seed, 2), 0.5 + 0.5 * hash(seed, 3) as f64) };
            *caller = Caller { grid: 0.0, next: 0.0, count: 0, phrase: phase, rate, pan, seed, level: 0.0 };
            if c > 0 {
                // the others start somewhere in their first period
                let d = 0.5 + 0.5 * hash(seed, 4) as f64;
                caller.grid += d * (mac(m::DIVIDE) as f64) * self.sample_rate as f64 / note_hz(ctx.note).max(1.0) as f64;
                caller.next = caller.grid;
            }
        }
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let f0 = note_hz(ctx.note).clamp(1.0, 0.45 * sr);
        let divide = mac(m::DIVIDE).round().clamp(2.0, 64.0);
        let period = (divide * sr / f0) as f64;
        let stridulate = mac(m::MODE).round() >= 1.0;
        let ribs = if stridulate { 1 } else { (mac(m::RIBS).round() as usize).clamp(1, MAX_RIBS) };
        let q = mac(m::BODY).clamp(1.0, 100.0);
        let mix = mac(m::CLICK).clamp(0.0, 1.0);
        let callers = (mac(m::CALLERS).round() as usize).clamp(1, CALLERS);
        let phrase_inc = 1.0 / (mac(m::PHRASE).max(0.05) as f64 * sr as f64);
        let rise = mac(m::RISE).clamp(0.0, 1.0);
        let rest = mac(m::REST).clamp(0.0, 0.9);
        let stroke_inc = mac(m::STROKE).max(0.1) as f64 / sr as f64;
        let sweep = SWEEP * mac(m::SWEEP).clamp(0.0, 1.0);
        let jitter = JITTER * mac(m::JITTER).clamp(0.0, 1.0);
        let rib_gap = (RIB_GAP * sr) as f64;
        let (width, mask) = (self.width, self.mask);
        // the body: a band-pass at the note, its ring-up over a click period made up, so
        // Body and Divide don't change the level much
        let w = TAU * f0 / sr;
        let k = 1.0 / q;
        let g = prewarp(f0, sr);
        let ring_up = q * (1.0 - (-PI * divide / q).exp()) / (AREA * width * w);
        let norm = 1.0 / (callers as f32).sqrt();
        let (body_gain, raw_gain) = (0.5 * (1.0 - mix) * ring_up * norm, 0.85 * mix * norm);
        let v = &mut self.voices[voice];
        v.active = callers;
        let (now, end) = (v.now, v.now + n as f64);
        for c in 0..callers {
            let caller = &mut v.callers[c];
            if caller.next < now {
                // a caller just added by the Chorus knob joins from here
                caller.grid = now;
                caller.next = now;
            }
            while caller.next < end {
                let t = caller.next;
                let p = caller.phrase + (t - now) * phrase_inc;
                let s = swell(p, rest);
                let calling = p - p.floor() < (1.0 - rest) as f64;
                let loud = if calling { (1.0 - rise) + rise * s } else { 0.0 };
                if loud > 0.0 {
                    let a = FRAC_PI_4 * (caller.pan + 1.0);
                    let (gl, gr) = (a.cos() * SQRT_2 * loud, a.sin() * SQRT_2 * loud);
                    let mut amp = 1.0;
                    for j in 0..ribs {
                        click(&mut v.ring, mask, t + j as f64 * rib_gap, width, gl * amp, gr * amp);
                        amp *= 0.5;
                    }
                }
                // the next buckle: the swell speeds it up, the scraper bends it
                let mut rate = caller.rate * (1.0 + rise * (s - 0.5));
                if stridulate {
                    let sp = v.stroke + (t - now) * stroke_inc;
                    rate *= 1.0 - sweep * (TAU * (sp - sp.floor()) as f32).cos();
                }
                let step = period / rate.max(0.05) as f64;
                caller.grid += step;
                caller.count = caller.count.wrapping_add(1);
                let j = if jitter > 0.0 { jitter as f64 * step * hash(caller.seed, caller.count + 16) as f64 } else { 0.0 };
                caller.next = (caller.grid + j).max(t + 1.0);
                caller.level = loud;
            }
        }
        for caller in &mut v.callers[callers..] {
            caller.level = 0.0;
        }
        let start = now as u64 as usize;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let at = (start + i) & mask;
            let (xl, xr) = (v.ring[0][at], v.ring[1][at]);
            v.ring[0][at] = 0.0;
            v.ring[1][at] = 0.0;
            let yl = v.body[0].tick_g(xl, g, k).bp;
            let yr = v.body[1].tick_g(xr, g, k).bp;
            *a = soft_limit(body_gain * yl + raw_gain * xl);
            *b = soft_limit(body_gain * yr + raw_gain * xr);
        }
        for caller in &mut v.callers {
            caller.phrase += n as f64 * phrase_inc;
            caller.phrase -= caller.phrase.floor();
        }
        v.stroke += n as f64 * stroke_inc;
        v.stroke -= v.stroke.floor();
        v.now = end;
    }

    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        // [count, then each caller's pan and loudness]
        let v = &self.voices[voice];
        let count = v.active.min(CALLERS);
        out[0] = count as f32;
        for (c, caller) in v.callers.iter().take(count).enumerate() {
            out[1 + 2 * c] = caller.pan;
            out[2 + 2 * c] = caller.level;
        }
        1 + 2 * count
    }
}
