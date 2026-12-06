//! "Shard": a pitched glitch. Each note is a virtual buffer of Length ms of an evolving
//! oscillator, cut into shards of Slice ms (both whole cycles of the start note), and
//! played back by chance: a shard repeats, plays backwards, is skipped, stutters (its
//! first 1 to 3 cycles looped) or drops out, else the next one plays forward. Bits and
//! a sample-and-hold Rate grind the result.
//!
//! The buffer is never recorded: the source is a pure function of (cycle, phase) at the
//! note's pitch, so reading the buffer is evaluating it, backwards is evaluating it at
//! 1 − φ (a reversed band-limited edge is still band-limited), and there is no audio
//! memory. Every cut falls on a cycle boundary, where a periodic source meets the same
//! value going either way, so however broken the rhythm, the note stays in tune and
//! the joins stay continuous. Edge crossfades (raised cosine) from the old shard carrying
//! on to the new one, for the jumps in timbre and the gaps.
//!
//! With Rate lock Key the crusher's rate is a whole multiple of the note, so its aliases
//! fold onto the note's harmonics. The right channel keeps the same grid and makes its
//! own choice at a boundary with probability Width, else copies the left.

use crate::dsp::{blep, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// What a shard does.
pub const FORWARD: u8 = 0;
pub const REPEAT: u8 = 1;
pub const REVERSE: u8 = 2;
pub const SKIP: u8 = 3;
pub const STUTTER: u8 = 4;
pub const GAP: u8 = 5;
/// The splice log's length (entries).
const LOG: usize = 16_384;
/// Shards each voice remembers for the backdrop.
const RECENT: usize = 16;
/// The output gain.
const OUT: f32 = 0.7;

pub const WAVES: &[&str] = &["Saw-Square", "Pulse", "Fold", "Sync"];
pub const LOCKS: &[&str] = &["Key", "Free"];

mod m {
    pub const WAVE: usize = 0;
    pub const MORPH: usize = 1;
    pub const LENGTH: usize = 2;
    pub const SLICE: usize = 3;
    pub const REPEAT: usize = 4;
    pub const REVERSE: usize = 5;
    pub const SKIP: usize = 6;
    pub const STUTTER: usize = 7;
    pub const GAP: usize = 8;
    pub const EDGE: usize = 9;
    pub const BITS: usize = 10;
    pub const RATE: usize = 11;
    pub const RATE_LOCK: usize = 12;
    pub const WIDTH: usize = 13;
    pub const TONE: usize = 14;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "shard",
    name: "Shard",
    blurb: "A pitched glitch: an oscillator cut into cycle-sized shards and replayed out of order",
    macros: &[
        MacroSpec::new("wave", "Wave", (0.0, 3.0, 0.0), "", MacroScale::Choice(WAVES)).with_blurb("The oscillator that gets cut up"),
        MacroSpec::new("morph", "Morph", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How much the timbre changes along the buffer"),
        MacroSpec::new("length", "Length", (20.0, 2000.0, 400.0), "ms", MacroScale::Log).with_blurb("How long the buffer is before it loops (read at note start)"),
        MacroSpec::new("slice", "Slice", (2.0, 250.0, 40.0), "ms", MacroScale::Log).with_blurb("How long each shard is, rounded to whole cycles (read at note start)"),
        MacroSpec::new("repeat", "Repeat", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("The chance a shard plays again"),
        MacroSpec::new("reverse", "Reverse", (0.0, 1.0, 0.15), "%", MacroScale::Linear).with_blurb("The chance a shard plays backwards"),
        MacroSpec::new("skip", "Skip", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("The chance the playhead jumps a shard"),
        MacroSpec::new("stutter", "Stutter", (0.0, 1.0, 0.15), "%", MacroScale::Linear).with_blurb("The chance a shard breaks into quick repeats"),
        MacroSpec::new("gap", "Gap", (0.0, 1.0, 0.05), "%", MacroScale::Linear).with_blurb("The chance a shard is silent"),
        MacroSpec::new("edge", "Edge", (0.0, 5.0, 0.5), "ms", MacroScale::Linear).with_blurb("A short crossfade at each cut: hard to smooth"),
        MacroSpec::new("bits", "Bits", (2.0, 16.0, 16.0), "", MacroScale::Int).with_blurb("Bit depth: lower is grittier"),
        MacroSpec::new("rate", "Rate", (400.0, 48_000.0, 48_000.0), "Hz", MacroScale::Log).with_blurb("Sample rate of the crusher: lower is grittier"),
        MacroSpec::new("rate_lock", "Rate lock", (0.0, 1.0, 0.0), "", MacroScale::Choice(LOCKS)).with_blurb("Key keeps the crush in tune with the note"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How often left and right glitch differently"),
        MacroSpec::new("tone", "Tone", (200.0, 16_000.0, 12_000.0), "Hz", MacroScale::Log).with_blurb("A gentle low-pass before the crusher"),
    ],
};

/// The source at morph `m` (0..1), phase `ph`, step `dt`.
fn source(wave: usize, m: f32, ph: f32, dt: f32) -> f32 {
    match wave {
        0 => (1.0 - m) * blep::saw(ph, dt) + m * blep::pulse(ph, dt, 0.5),
        1 => {
            // scaled so the narrow pulse's peak stays at 1: the limiter mustn't bend it into DC
            let pw = 0.5 - 0.42 * m;
            blep::pulse(ph, dt, pw) / (2.0 * (1.0 - pw))
        }
        2 => {
            // a sine through a triangle folder, its gain 1 to 6
            let x = (1.0 + 5.0 * m) * (TAU * ph).sin();
            let u = (x + 1.0) * 0.25;
            1.0 - 4.0 * (u - u.floor() - 0.5).abs()
        }
        _ => {
            // a saw hard-synced to the note, its slave at 1 to 4 times the note
            let k = 1.0 + 3.0 * m;
            let s = k * ph;
            let mut y = 2.0 * (s - s.floor()) - 1.0;
            let j = s.round();
            if j >= 1.0 && j <= k.ceil() - 1.0 {
                y -= blep::blep(s - s.floor(), (k * dt).min(0.5));
            }
            // the master's reset drops the slave from its last value to −1
            let last = k - k.ceil() + 1.0;
            // less the cycle's mean: the last, partial ramp (frac(k) long) isn't centred
            let f = k - k.floor();
            y - last * blep::blep(ph, dt) - (f * f - f) / k
        }
    }
}

/// One playback path through the buffer.
#[derive(Clone, Copy, Default, PartialEq)]
struct Reader {
    /// The shard's first cycle in the buffer, what it does, and a stutter's loop (cycles).
    start: u32,
    action: u8,
    loop_len: u32,
}

impl Reader {
    /// The buffer cycle and phase at `e` cycles into the shard (`len` cycles long, in a
    /// buffer of `buf`), and whether it plays backwards.
    fn at(&self, e: f32, len: u32, buf: u32) -> (u32, f32, bool) {
        let whole = e.floor();
        let ph = e - whole;
        let w = whole as i64;
        let (c, back) = match self.action {
            REVERSE => (self.start as i64 + len as i64 - 1 - w, true),
            STUTTER => (self.start as i64 + w % self.loop_len.max(1) as i64, false),
            _ => (self.start as i64 + w, false),
        };
        (c.rem_euclid(buf as i64) as u32, ph, back)
    }

    fn sample(&self, e: f32, len: u32, buf: u32, wave: usize, morph: f32, dt: f32) -> f32 {
        if self.action == GAP {
            return 0.0;
        }
        let (c, ph, back) = self.at(e, len, buf);
        // Morph sweeps up the buffer and back, so the loop point doesn't jump
        let m = morph * (1.0 - (2.0 * c as f32 / buf as f32 - 1.0).abs());
        source(wave, m, if back { 1.0 - ph } else { ph }, dt)
    }
}

#[derive(Clone, Copy)]
struct Side {
    now: Reader,
    /// The shard before the last cut, carrying on, faded out over the Edge.
    ghost: Reader,
    fade: u32,
    fade_len: u32,
    rng: u32,
    tone: f32,
    held: f32,
}

impl Default for Side {
    fn default() -> Self {
        Self { now: Reader::default(), ghost: Reader::default(), fade: 0, fade_len: 1, rng: 1, tone: 0.0, held: 0.0 }
    }
}

impl Side {
    fn unit(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / 16_777_216.0
    }

    /// The next shard after `self.now`, by one draw against the probabilities.
    fn choose(&mut self, p: &[f32; 5], len: u32, buf: u32) -> Reader {
        let u = self.unit();
        let mut acc = 0.0;
        let mut action = FORWARD;
        for (k, &q) in p.iter().enumerate() {
            acc += q;
            if u < acc {
                action = [REPEAT, REVERSE, SKIP, STUTTER, GAP][k];
                break;
            }
        }
        let next = (self.now.start + len) % buf;
        let start = match action {
            REPEAT => self.now.start,
            SKIP => (next + len) % buf,
            _ => next,
        };
        let loop_len = if action == STUTTER { (1 + (self.unit() * 3.0) as u32).min(len) } else { len };
        Reader { start, action, loop_len }
    }

    fn sample(&self, e: f32, len: u32, buf: u32, wave: usize, morph: f32, dt: f32) -> f32 {
        let now = self.now.sample(e, len, buf, wave, morph, dt);
        if self.fade == 0 {
            return now;
        }
        // the old shard carries on past its end, faded out
        let old = self.ghost.sample(e + len as f32, len, buf, wave, morph, dt);
        let w = 0.5 - 0.5 * (std::f32::consts::PI * (self.fade_len - self.fade) as f32 / self.fade_len as f32).cos();
        old + (now - old) * w
    }
}

#[derive(Clone, Copy)]
struct Voice {
    /// Cycles in the buffer and in a shard.
    buf: u32,
    len: u32,
    /// Cycles into the current shard.
    e: f32,
    sides: [Side; 2],
    rate_acc: f32,
    clock: u64,
    /// The last shards: (start, action), newest at `recent_at`.
    recent: [(u32, u8); RECENT],
    recent_at: usize,
    count: usize,
    f0: f32,
    fresh: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self { buf: 1, len: 1, e: 0.0, sides: [Side::default(); 2], rate_acc: 0.0, clock: 0, recent: [(0, 0); RECENT], recent_at: 0, count: 0, f0: 440.0, fresh: true }
    }
}

pub struct Shard {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Every cut: (voice, sample within the note, the left side's new action).
    log: Vec<(usize, u64, u8)>,
}

impl Default for Shard {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), log: Vec::new() }
    }
}

impl Shard {
    /// The cuts so far, oldest first (for tests): the voice, the sample within its note
    /// at which the new shard starts, and its action.
    pub fn splices(&self) -> &[(usize, u64, u8)] {
        &self.log
    }

    /// `voice`'s buffer and shard length in cycles (for tests).
    pub fn sizes(&self, voice: usize) -> (u32, u32) {
        (self.voices[voice].buf, self.voices[voice].len)
    }
}

impl Instrument for Shard {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.log = Vec::with_capacity(LOG);
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let f0 = note_hz(ctx.note).max(1.0);
        let buf = ((mac(m::LENGTH) * 0.001 * f0).round() as u32).max(1);
        let len = ((mac(m::SLICE) * 0.001 * f0).round() as u32).clamp(1, buf);
        let seed = 0x9E37_79B9 ^ (voice as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ (u32::from(ctx.key) + 1).wrapping_mul(0xC2B2_AE35);
        let mut v = Voice { buf, len, f0, ..Voice::default() };
        // the first shard always plays forward from the start: every note starts on its attack
        v.sides[0].rng = seed | 1;
        v.sides[1].rng = (seed ^ 0x6A09_E667).wrapping_mul(0x2545_F491) | 1;
        v.recent[0] = (0, FORWARD);
        v.count = 1;
        self.voices[voice] = v;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let wave = (mac(m::WAVE).round() as usize).min(WAVES.len() - 1);
        let morph = mac(m::MORPH).clamp(0.0, 1.0);
        let mut p = [mac(m::REPEAT), mac(m::REVERSE), mac(m::SKIP), mac(m::STUTTER), mac(m::GAP)].map(|q| q.clamp(0.0, 1.0));
        let total: f32 = p.iter().sum();
        if total > 1.0 {
            for q in &mut p {
                *q /= total;
            }
        }
        let edge = (mac(m::EDGE).max(0.0) * 0.001 * sr) as u32;
        let bits = mac(m::BITS).round().clamp(2.0, 16.0) as i32;
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let tone_a = 1.0 - (-TAU * mac(m::TONE).min(0.45 * sr) / sr).exp();
        let f1 = note_hz(ctx.note);
        let v = &mut self.voices[voice];
        // the crusher: bypassed at the full rate; Key rounds it to a whole multiple of
        // the note (at least one)
        let set = mac(m::RATE);
        let rate = if set >= 0.999 * sr {
            sr
        } else if mac(m::RATE_LOCK) < 0.5 {
            ((set / f1).round().max(1.0) * f1).min(sr)
        } else {
            set.min(sr)
        };
        let hold = rate < sr;
        // 2^bits − 1 levels spanning ±1 exactly: tops at 1 aren't clipped (no DC)
        let step = 1.0 / ((1i32 << (bits - 1)) - 1) as f32;
        let half = (1i32 << (bits - 1)) as f32;
        if v.fresh {
            v.f0 = f1;
            v.fresh = false;
        }
        let f0a = v.f0;
        let (len, buf) = (v.len, v.buf);
        for j in 0..n {
            let f = f0a + (f1 - f0a) * (j + 1) as f32 / n as f32;
            let dt = (f / sr).min(0.49);
            let out = [v.sides[0].sample(v.e, len, buf, wave, morph, dt), v.sides[1].sample(v.e, len, buf, wave, morph, dt)];
            for s in &mut v.sides {
                s.fade = s.fade.saturating_sub(1);
            }
            // the cut, on a cycle boundary
            v.e += dt;
            if v.e >= len as f32 {
                v.e -= len as f32;
                let next_l = v.sides[0].choose(&p, len, buf);
                let own = v.sides[1].unit() < width;
                let next_r = if own { v.sides[1].choose(&p, len, buf) } else { next_l };
                for (s, next) in v.sides.iter_mut().zip([next_l, next_r]) {
                    let before = s.now;
                    // a plain continuation needs no crossfade
                    let seamless = next.action == FORWARD && matches!(before.action, FORWARD | REPEAT | SKIP) && next.start == (before.start + len) % buf;
                    if edge > 0 && !seamless {
                        s.ghost = before;
                        s.fade_len = edge.min((len as f32 / dt) as u32).max(1);
                        s.fade = s.fade_len;
                    } else {
                        s.fade = 0;
                    }
                    s.now = next;
                }
                v.recent_at = (v.recent_at + 1) % RECENT;
                v.recent[v.recent_at] = (next_l.start, next_l.action);
                v.count = (v.count + 1).min(RECENT);
                if self.log.len() < self.log.capacity() {
                    self.log.push((voice, v.clock + j as u64 + 1, next_l.action));
                }
            }
            // Tone, then the crusher
            for (ch, s) in v.sides.iter_mut().enumerate() {
                s.tone += tone_a * (out[ch] - s.tone);
            }
            if hold {
                v.rate_acc += rate / sr;
                if v.rate_acc >= 1.0 {
                    v.rate_acc -= 1.0;
                    for s in &mut v.sides {
                        s.held = s.tone;
                    }
                }
            } else {
                for s in &mut v.sides {
                    s.held = s.tone;
                }
            }
            let crush = |x: f32| (x / step).round().clamp(1.0 - half, half - 1.0) * step;
            l[j] = soft_limit(OUT * crush(v.sides[0].held));
            r[j] = soft_limit(OUT * crush(v.sides[1].held));
        }
        v.f0 = f1;
        v.clock += n as u64;
        for s in &mut v.sides {
            if s.tone.abs() < 1e-20 {
                s.tone = 0.0;
            }
        }
    }

    /// The strip: [shard length over the buffer, the playhead (0..1 along the buffer),
    /// count], then (start, action) of the last shards, newest first, starts over the
    /// buffer.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let buf = v.buf as f32;
        let (c, ph, _) = v.sides[0].now.at(v.e, v.len, v.buf);
        out[0] = v.len as f32 / buf;
        out[1] = (c as f32 + ph) / buf;
        out[2] = v.count as f32;
        for k in 0..v.count {
            let (start, action) = v.recent[(v.recent_at + RECENT - k) % RECENT];
            out[3 + 2 * k] = start as f32 / buf;
            out[4 + 2 * k] = action as f32;
        }
        3 + 2 * v.count
    }
}
