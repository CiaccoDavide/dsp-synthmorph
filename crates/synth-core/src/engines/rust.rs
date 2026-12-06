//! "Rust": one cycle on a tape loop that wears out as you hold. Each note writes one
//! period of a clean wave (Sine, Triangle, Saw, Square, Pulse) into a loop exactly one
//! period long and plays it round and round. Every point the read head passes is worn
//! behind it (write-after-read), so the work is spread along the loop and there's no
//! seam:
//! - **Dull** blends the point toward a low-pass running along the tape, its cutoff fixed
//!   at the 3rd harmonic, so the treble fades from the top down at the same rate in
//!   seconds on every note;
//! - **Drive** blends it toward a soft clip (the tape saturates and squares up);
//! - **Dropouts** start a raised-cosine dip at the head now and then, printed for good;
//! - **Print** bleeds in the layer half a loop away;
//! - **Hiss** prints a little noise (a steady level, through a slow leak), and a
//!   playback hiss grows with the tape's age;
//! - **Fresh** rewrites part of the clean cycle on every pass, so wear and Fresh find a
//!   balance and the note settles at an age.
//!
//! Each pass wears by w = 1 / (f0 × Life) (the period over Life), so a note ages in the
//! same seconds whatever its pitch. The age (0..1) scales the wow (a slow random walk)
//! and the flutter (two sines and a little jitter). A second read head, Width × P/4 along
//! the loop with its own flutter phase, is the right channel. After release, Stop slows
//! the tape to a halt (the pitch falls and the output fades with the speed).
//!
//! The tape's random streams are seeded by the key and the velocity, not the slot: the
//! same key at the same velocity always wears the same way.

use crate::dsp::{blep, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The longest loop (samples); lower notes read it slower than one point a sample.
pub const MAX_P: usize = 2048;
/// The shortest loop (the cubic read needs four points).
const MIN_P: usize = 4;
/// "One Life" of each wear, as a share of full ruin per pass × w: Dull, Drive, Print.
pub const K_DULL: f32 = 3.0;
const K_DRIVE: f32 = 2.0;
const K_PRINT: f32 = 0.35;
/// The printed hiss per pass (× √w) and its leak per pass (× w).
const K_HISS: f32 = 0.11;
const HISS_LEAK: f32 = 0.2;
/// The playback hiss at Hiss 1 and full age (before the output gain).
const HISS_PLAY: f32 = 0.03;
/// Dropouts per Life at Dropouts 1.
const DROP_RATE: f32 = 12.0;
/// Dull's along-tape low-pass cutoff, in harmonics of the loop.
const DULL_HC: f32 = 3.0;
/// Wow: a random walk at about this rate, this deep (cents) at Wow 1 and full age.
const WOW_HZ: f32 = 0.7;
const WOW_CENTS: f32 = 40.0;
/// Flutter: two incommensurate sines (Hz) and their depth (cents) at Flutter 1, full age.
const FLUTTER_HZ: (f32, f32) = (9.3, 13.7);
const FLUTTER_CENTS: f32 = 12.0;
/// The table is bounded here (a soft knee above 1).
const BOUND: f32 = 1.5;
/// The output gain: a tape at its bound stays under full scale.
const OUT: f32 = 0.62;
/// Wear at most this many points a sample (a far legato bend skips the rest).
const WEAR_MAX: usize = 8;
/// Points of the loop the backdrop shows.
const SHOWN: usize = 58;

pub const SHAPES: &[&str] = &["Sine", "Triangle", "Saw", "Square", "Pulse"];

mod m {
    pub const SHAPE: usize = 0;
    pub const LIFE: usize = 1;
    pub const FRESH: usize = 2;
    pub const DULL: usize = 3;
    pub const DRIVE: usize = 4;
    pub const DROPOUTS: usize = 5;
    pub const PRINT: usize = 6;
    pub const HISS: usize = 7;
    pub const WOW: usize = 8;
    pub const FLUTTER: usize = 9;
    pub const WIDTH: usize = 10;
    pub const STOP: usize = 11;
    pub const TONE: usize = 12;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "rust",
    name: "Rust",
    blurb: "One cycle on a tape loop that wears out as you hold: clean, then warm, then ruined",
    macros: &[
        MacroSpec::new("shape", "Shape", (0.0, 4.0, 2.0), "", MacroScale::Choice(SHAPES)).with_blurb("The clean cycle written to the tape (read at note start)"),
        MacroSpec::new("life", "Life", (0.5, 60.0, 8.0), "s", MacroScale::Log).with_blurb("How long a held note takes to wear out"),
        MacroSpec::new("fresh", "Fresh", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("How much clean signal is rewritten each pass: keeps the note young"),
        MacroSpec::new("dull", "Dull", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How much treble the tape loses as it wears"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How much the tape saturates as it wears"),
        MacroSpec::new("dropouts", "Dropouts", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How often the tape loses patches of oxide"),
        MacroSpec::new("print", "Print", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("How much of the loop bleeds into itself"),
        MacroSpec::new("hiss", "Hiss", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much noise builds up with each pass"),
        MacroSpec::new("wow", "Wow", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("Slow pitch drift that grows with age"),
        MacroSpec::new("flutter", "Flutter", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Fast pitch wobble that grows with age"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("A second head for the right channel: stereo"),
        MacroSpec::new("stop", "Stop", (0.0, 2.0, 0.0), "s", MacroScale::Linear).with_blurb("After release, the tape slows to a halt over this time (0 is off)"),
        MacroSpec::new("tone", "Tone", (200.0, 16_000.0, 10_000.0), "Hz", MacroScale::Log).with_blurb("A gentle low-pass on the output"),
    ],
};

#[derive(Clone, Copy)]
struct Voice {
    /// The loop's length (samples) and the f0 it was written for.
    p: usize,
    f0: f32,
    /// The left head (0..p) and the right head's drift from its Width offset (samples).
    pos: f32,
    dr: f32,
    age: f32,
    rng: u32,
    /// Dull's low-pass running along the tape.
    lp: f32,
    /// A dropout being printed: points left, its length and its depth (gain at the bottom).
    dip_left: usize,
    dip_len: usize,
    dip_gain: f32,
    dropouts: u32,
    /// Wow: the walk's target, two one-pole stages, and the time to the next target (s).
    wow_target: f32,
    wow_a: f32,
    wow_b: f32,
    wow_due: f32,
    /// Flutter phases (cycles): left 1 and 2, right 1 and 2; and the shared jitter.
    ph: [f32; 4],
    jitter: f32,
    /// The last call's read speed (points a sample) and width, ramped across calls.
    speed: f32,
    width: f32,
    fresh: bool,
    tone: [f32; 2],
    released: bool,
    since: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            p: MIN_P,
            f0: 440.0,
            pos: 0.0,
            dr: 0.0,
            age: 0.0,
            rng: 1,
            lp: 0.0,
            dip_left: 0,
            dip_len: 1,
            dip_gain: 1.0,
            dropouts: 0,
            wow_target: 0.0,
            wow_a: 0.0,
            wow_b: 0.0,
            wow_due: 1.0,
            ph: [0.0; 4],
            jitter: 0.0,
            speed: 0.0,
            width: 0.0,
            fresh: true,
            tone: [0.0; 2],
            released: false,
            since: 0.0,
        }
    }
}

impl Voice {
    fn next(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Uniform in (0, 1].
    fn unit(&mut self) -> f32 {
        ((self.next() >> 8) as f32 + 1.0) / 16_777_216.0
    }

    /// Uniform in [−1, 1).
    fn bipolar(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// The table's bound: values up to 1 pass, larger ones bend toward `BOUND`.
#[inline]
fn bound(x: f32) -> f32 {
    let a = x.abs();
    if a <= 1.0 { x } else { x.signum() * (1.0 + (BOUND - 1.0) * ((a - 1.0) / (BOUND - 1.0)).tanh()) }
}

/// A 4-point cubic (Catmull-Rom) read of a loop of `p` points at `pos` (0..p).
#[inline]
fn read(t: &[f32], p: usize, pos: f32) -> f32 {
    let i = pos.floor();
    let f = pos - i;
    let i = i as usize % p;
    let x0 = t[(i + p - 1) % p];
    let x1 = t[i];
    let x2 = t[(i + 1) % p];
    let x3 = t[(i + 2) % p];
    let c1 = 0.5 * (x2 - x0);
    let c2 = x0 - 2.5 * x1 + 2.0 * x2 - 0.5 * x3;
    let c3 = 0.5 * (x3 - x0) + 1.5 * (x1 - x2);
    ((c3 * f + c2) * f + c1) * f + x1
}

pub struct Rust {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Each slot's tape and its clean cycle, `MAX_P` points a slot.
    tape: Vec<f32>,
    clean: Vec<f32>,
}

impl Default for Rust {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), tape: Vec::new(), clean: Vec::new() }
    }
}

impl Rust {
    /// `voice`'s tape as it stands (for tests): one period, `p` points.
    pub fn table(&self, voice: usize) -> &[f32] {
        let p = self.voices[voice].p;
        &self.tape[voice * MAX_P..voice * MAX_P + p]
    }

    /// `voice`'s age, 0 (fresh) to 1 (worn out) (for tests).
    pub fn age(&self, voice: usize) -> f32 {
        self.voices[voice].age
    }

    /// How many dropouts `voice`'s tape has taken (for tests).
    pub fn dropouts(&self, voice: usize) -> u32 {
        self.voices[voice].dropouts
    }
}

/// The clean cycle at phase `t` (0..1), band-limited with `dt`, starting at zero.
fn source(shape: usize, t: f32, dt: f32) -> f32 {
    match shape {
        0 => (TAU * t).sin(),
        1 => {
            // from its rising zero crossing
            let u = (t + 0.25).fract();
            1.0 - 4.0 * (u - 0.5).abs()
        }
        2 => blep::saw(t, dt),
        3 => blep::pulse(t, dt, 0.5),
        _ => blep::pulse(t, dt, 0.25),
    }
}

impl Instrument for Rust {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.tape = vec![0.0; SLOTS * MAX_P];
        self.clean = vec![0.0; SLOTS * MAX_P];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let f0 = note_hz(ctx.note).max(1.0);
        let p = ((sr / f0).round() as usize).clamp(MIN_P, MAX_P);
        let velocity = ctx.velocity.clamp(0.0, 1.0);
        let level = 0.6 + 0.4 * velocity;
        let shape = (INFO.macros[m::SHAPE].map(ctx.macros[m::SHAPE]).round() as usize).min(SHAPES.len() - 1);
        // half the table's bandwidth: a legato move up an octave stays alias-free
        let dt = (2.0 / p as f32).min(0.5);
        let (tape, clean) = (&mut self.tape[voice * MAX_P..(voice + 1) * MAX_P], &mut self.clean[voice * MAX_P..(voice + 1) * MAX_P]);
        for i in 0..p {
            let x = level * source(shape, i as f32 / p as f32, dt);
            tape[i] = x;
            clean[i] = x;
        }
        let seed = (u32::from(ctx.key) + 1).wrapping_mul(0x9E37_79B9) ^ ((velocity * 1000.0) as u32 + 1).wrapping_mul(0x85EB_CA6B);
        let mut v = Voice { p, f0, rng: seed | 1, ..Voice::default() };
        // Dull's along-tape low-pass starts settled on the clean cycle
        let a = (-TAU * DULL_HC / p as f32).exp();
        for _ in 0..2 {
            for &x in &tape[..p] {
                v.lp = a * v.lp + (1.0 - a) * x;
            }
        }
        // the transport starts at a seeded point of its walk and flutter
        let g = v.bipolar();
        v.wow_target = g;
        v.wow_a = g;
        v.wow_b = g;
        v.wow_due = (0.5 + v.unit()) / WOW_HZ;
        for k in 0..4 {
            v.ph[k] = v.unit();
        }
        self.voices[voice] = v;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn finished(&self, voice: usize) -> bool {
        // a halted tape is silent: its output fades with the speed
        let v = &self.voices[voice];
        v.released && v.speed == 0.0 && v.since > 0.0
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let life = mac(m::LIFE).max(0.05);
        let fresh = mac(m::FRESH).clamp(0.0, 1.0);
        let dull = mac(m::DULL).clamp(0.0, 1.0);
        let drive = mac(m::DRIVE).clamp(0.0, 1.0);
        let dropouts = mac(m::DROPOUTS).clamp(0.0, 1.0);
        let print = mac(m::PRINT).clamp(0.0, 1.0);
        let hiss = mac(m::HISS).clamp(0.0, 1.0);
        let wow = mac(m::WOW).clamp(0.0, 1.0);
        let flutter = mac(m::FLUTTER).clamp(0.0, 1.0);
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let stop = mac(m::STOP).max(0.0);
        let tone_a = 1.0 - (-TAU * mac(m::TONE).min(0.45 * sr) / sr).exp();
        let v = &mut self.voices[voice];
        let tape = &mut self.tape[voice * MAX_P..(voice + 1) * MAX_P];
        let clean = &self.clean[voice * MAX_P..(voice + 1) * MAX_P];
        let p = v.p;
        let pf = p as f32;
        // the wear per pass, and what each worn point gets
        let w = 1.0 / (v.f0 * life);
        let per_point = 1.0 / pf;
        let b_dull = (dull * K_DULL * w).min(0.9);
        let b_drive = (drive * K_DRIVE * w).min(1.0);
        let b_print = (print * K_PRINT * w).min(0.5);
        let hiss_in = hiss * K_HISS * w.sqrt();
        let leak = 1.0 - (HISS_LEAK * w * hiss).min(0.5);
        let rf = if fresh >= 1.0 { 1.0 } else { (4.0 * w * fresh / (1.0 - fresh)).min(1.0) };
        let p_drop = dropouts * DROP_RATE * w * per_point;
        let a_lp = (-TAU * DULL_HC / pf).exp();
        let half = p / 2;
        let drive_norm = 1.0 / 1.5f32.tanh();
        // the read speed for this call, ramped from the last one
        let base1 = note_hz(ctx.note) * pf / sr;
        if v.fresh {
            v.speed = base1;
            v.width = width;
        }
        let (base0, width0) = (v.speed, v.width);
        v.fresh = false;
        let wow_c = 1.0 - (-TAU * WOW_HZ / sr).exp();
        let jit_c = 1.0 - (-TAU * 30.0 / sr).exp();
        let (fl_l, fl_r) = (FLUTTER_HZ.0 / sr, FLUTTER_HZ.1 / sr);
        let mut stopped = false;
        for j in 0..n {
            let t = (j + 1) as f32 / n as f32;
            let base = base0 + (base1 - base0) * t;
            let wd = width0 + (width - width0) * t;
            // the transport: wow and flutter grow with the age
            v.wow_due -= 1.0 / sr;
            if v.wow_due <= 0.0 {
                v.wow_target = v.bipolar();
                v.wow_due += (0.5 + v.unit()) / WOW_HZ;
            }
            v.wow_a += wow_c * (v.wow_target - v.wow_a);
            v.wow_b += wow_c * (v.wow_a - v.wow_b);
            let noise = v.bipolar();
            v.jitter += jit_c * (noise - v.jitter);
            let sl = 0.6 * (TAU * v.ph[0]).sin() + 0.4 * (TAU * v.ph[1]).sin() + 0.8 * v.jitter;
            let sr_ = 0.6 * (TAU * v.ph[2]).sin() + 0.4 * (TAU * v.ph[3]).sin() + 0.8 * v.jitter;
            for (k, inc) in [fl_l, fl_r, fl_l, fl_r].into_iter().enumerate() {
                v.ph[k] += inc;
                v.ph[k] -= v.ph[k].floor();
            }
            let depth = v.age * FLUTTER_CENTS * flutter;
            let wow_cents = v.age * WOW_CENTS * wow * v.wow_b;
            let ratio_l = ((wow_cents + depth * sl) / 1200.0).exp2();
            let ratio_r = ((wow_cents + depth * (sl + wd * (sr_ - sl))) / 1200.0).exp2();
            // the tape stop after release
            let stop_f = if v.released && stop > 0.0 {
                let left = (1.0 - v.since / stop).max(0.0);
                left * left
            } else {
                1.0
            };
            if v.released {
                v.since += 1.0 / sr;
            }
            let speed = base * ratio_l * stop_f;
            // read both heads
            let off = wd * pf * 0.25 + v.dr;
            let pr = (v.pos + off).rem_euclid(pf);
            let yl = read(tape, p, v.pos);
            let yr = read(tape, p, pr);
            v.dr += base * stop_f * (ratio_r - ratio_l);
            v.dr = v.dr.clamp(-pf, pf);
            // wear the points the left head passed, two behind it (out of the read)
            let from = v.pos.floor() as usize;
            let next = v.pos + speed;
            let crossed = (next.floor() as usize).saturating_sub(from);
            for c in crossed.saturating_sub(WEAR_MAX) + 1..=crossed {
                let i = (from + c + 2 * p - 2) % p;
                let mut x = tape[i];
                // Dull: toward the along-tape low-pass
                v.lp = a_lp * v.lp + (1.0 - a_lp) * x;
                x += b_dull * (v.lp - x);
                // Drive: toward a soft clip
                x += b_drive * ((1.5 * x).tanh() * drive_norm - x);
                // Dropouts: a dip printed as the head moves across it
                if v.dip_left == 0 && p_drop > 0.0 && v.unit() < p_drop {
                    let len = (4.0 * (pf * 0.25 / 4.0).max(1.0).powf(v.unit())) as usize;
                    v.dip_len = len.max(4);
                    v.dip_left = v.dip_len;
                    v.dip_gain = 10f32.powf(-(3.0 + 17.0 * v.unit()) / 20.0);
                    v.dropouts += 1;
                }
                if v.dip_left > 0 {
                    let k = (v.dip_len - v.dip_left) as f32 / v.dip_len as f32;
                    x *= 1.0 - (1.0 - v.dip_gain) * 0.5 * (1.0 - (TAU * k).cos());
                    v.dip_left -= 1;
                }
                // Print: the layer half a loop away
                x += b_print * (tape[(i + half) % p] - x);
                // Hiss: printed noise and its leak
                if hiss_in > 0.0 {
                    x = (x + hiss_in * v.bipolar()) * leak;
                }
                // Fresh: part of the clean cycle rewritten
                x += rf * (clean[i] - x);
                tape[i] = bound(x);
                v.age = (v.age + (w * (1.0 - v.age) - rf * v.age) * per_point).clamp(0.0, 1.0);
            }
            v.pos = next.rem_euclid(pf);
            // the output: the heads fade with the tape speed, plus the playback hiss
            let g = OUT * stop_f.sqrt();
            let h = OUT * HISS_PLAY * hiss * v.age * stop_f.sqrt();
            // the right hiss is its own noise only as far as Width splits the heads
            let other = v.bipolar();
            let (ol, or) = (yl * g + h * noise, yr * g + h * (noise + wd * (other - noise)));
            v.tone[0] += tone_a * (ol - v.tone[0]);
            v.tone[1] += tone_a * (or - v.tone[1]);
            l[j] = soft_limit(v.tone[0]);
            r[j] = soft_limit(v.tone[1]);
            stopped = stop_f == 0.0;
        }
        v.speed = if stopped { 0.0 } else { base1 };
        v.width = width;
        for t in &mut v.tone {
            if t.abs() < 1e-20 {
                *t = 0.0;
            }
        }
    }

    /// The tape: [age, left head, right head (0..1 along the loop)], then `SHOWN` points
    /// of the loop, evenly spaced from its start.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let tape = &self.tape[voice * MAX_P..voice * MAX_P + v.p];
        let pf = v.p as f32;
        out[0] = v.age;
        out[1] = v.pos / pf;
        out[2] = (v.pos + v.width * pf * 0.25 + v.dr).rem_euclid(pf) / pf;
        for k in 0..SHOWN {
            out[3 + k] = read(tape, v.p, k as f32 * pf / SHOWN as f32);
        }
        3 + SHOWN
    }
}
