//! "Bounce": every note drops balls onto a small tuned surface. Each impact rings the
//! surface at the note's pitch, and the bounces close up and soften like a ping-pong
//! ball coming to rest: tok … tok .. tok . tk tk trrr.
//!
//! The physics is closed-form, per impact, not simulated per sample. The note-on is a
//! ball's first impact, at speed v₀ = √(2 g h). After an impact at speed v the ball
//! leaves at e·v and lands 2 e v / g later at e·v, with e (Bounciness), g (Gravity) read
//! at that impact. Under a 2 ms gap, or 1e-4 × v₀, the ball rolls: a low rumble of
//! seeded noise fading over 0.3 s, then rest. Each impact is a raised-cosine force pulse
//! at its exact fractional time, area ∝ speed, its width falling from 4 ms to 0.1 ms with
//! Hardness × the speed (so slow bounces are duller, not only quieter). The pulses,
//! panned per ball, drive a left and a right bank of 6 band-pass resonators whose
//! ratios, levels and relative decays come from the Surface's table; mode 1 is at the
//! note and rings for Ring.
//!
//! Balls after the first are scattered in height and bounciness (seeded from the slot,
//! the note and the ball) and wait a seeded 0–50 ms, and no two impacts of a voice land
//! within 0.6 ms of each other. A voice reports finished once every ball rests and the
//! surface is silent (D34). Catch (On release) stops the balls on key-up. Pulses are
//! scaled by 1/√Balls, and the output bends softly toward ±1 (`limit`).

use crate::dsp::flush;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_4, SQRT_2, TAU};

pub const SURFACES: &[&str] = &["Wood", "Glass", "Metal", "Skin"];
pub const CATCH: &[&str] = &["Keep bouncing", "Catch"];
pub const MAX_BALLS: usize = 8;
pub const MODES: usize = 6;

/// One surface: mode frequency ratios, levels and decays (× Ring).
pub struct Surface {
    pub ratios: [f32; MODES],
    pub levels: [f32; MODES],
    pub decays: [f32; MODES],
}

pub const SURFACE_TABLE: [Surface; 4] = [
    // a free bar: the beam's inharmonic modes, the highs short
    Surface { ratios: [1.0, 2.756, 5.404, 8.933, 13.34, 18.64], levels: [1.0, 0.5, 0.3, 0.2, 0.12, 0.08], decays: [1.0, 0.5, 0.3, 0.2, 0.15, 0.1] },
    // a small glass plate: close, bright modes that all ring long
    Surface { ratios: [1.0, 1.73, 2.37, 3.03, 4.12, 5.27], levels: [1.0, 0.8, 0.65, 0.5, 0.4, 0.3], decays: [1.0, 0.9, 0.8, 0.7, 0.6, 0.5] },
    // a thin metal plate: inharmonic, very long
    Surface { ratios: [1.0, 1.41, 2.24, 2.92, 3.83, 4.67], levels: [1.0, 0.7, 0.6, 0.5, 0.4, 0.35], decays: [1.0, 0.95, 0.9, 0.85, 0.8, 0.75] },
    // a membrane: its Bessel modes, the highs heavily damped
    Surface { ratios: [1.0, 1.59, 2.14, 2.30, 2.65, 2.92], levels: [1.0, 0.6, 0.4, 0.3, 0.2, 0.15], decays: [1.0, 0.4, 0.25, 0.18, 0.12, 0.1] },
];

/// The impact speed that gives a unit force pulse: a 1 m drop at 9.81 m/s².
const V_REF: f32 = 4.429;
/// Pulse widths (s): soft, hard; never under two samples.
const WIDTH: (f32, f32) = (0.004, 0.0001);
/// Rolling starts under this gap (s) or this share of v₀.
const ROLL_GAP: f64 = 0.002;
const ROLL_SPEED: f32 = 1e-4;
/// The rumble's length (s), low-pass (Hz) and level at Roll 1.
const ROLL_LEN: f32 = 0.3;
const ROLL_HZ: f32 = 300.0;
const ROLL_GAIN: f32 = 0.15;
/// Balls after the first wait up to this long (s) to start.
const DELAY: f32 = 0.05;
/// No two impacts of one voice closer than this (s).
const FLAM: f64 = 0.0006;
/// Scatter at 1 moves a ball's height by up to this many octaves and its bounciness by
/// up to this much.
const SCATTER_HEIGHT: f32 = 1.0;
const SCATTER_BOUNCE: f32 = 0.12;
/// Force pulses that can sound at once in a voice.
const PULSES: usize = 16;
/// Modes stay under this share of the sample rate.
const TOP: f32 = 0.45;
const LEVEL: f32 = 0.75;
/// A voice is silent under this level.
const SILENT: f32 = 1.6e-5;
/// How fast a landing's flash fades on the backdrop (s).
const FLASH: f32 = 0.15;
/// A voice's first impacts are remembered, for tests: this many.
pub const LOG: usize = 128;

mod m {
    pub const HEIGHT: usize = 0;
    pub const GRAVITY: usize = 1;
    pub const BOUNCE: usize = 2;
    pub const BALLS: usize = 3;
    pub const SCATTER: usize = 4;
    pub const SURFACE: usize = 5;
    pub const RING: usize = 6;
    pub const HARDNESS: usize = 7;
    pub const ROLL: usize = 8;
    pub const CATCH: usize = 9;
    pub const WIDTH: usize = 10;
    pub const TONE: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "bounce",
    name: "Bounce",
    blurb: "Every note drops balls onto a tuned surface: bounces that speed up and settle",
    macros: &[
        MacroSpec::new("height", "Height", (0.05, 4.0, 1.0), "m", MacroScale::Log).with_blurb("How high the ball is dropped from: longer gaps and harder hits"),
        MacroSpec::new("gravity", "Gravity", (1.0, 100.0, 9.81), "m/s²", MacroScale::Log).with_blurb("Stronger gravity makes everything faster and harder"),
        MacroSpec::new("bounce", "Bounciness", (0.3, 0.98, 0.75), "", MacroScale::Linear).with_blurb("How much speed survives each bounce: a few bounces or a long roll-off"),
        MacroSpec::new("balls", "Balls", (1.0, 8.0, 1.0), "", MacroScale::Int).with_blurb("How many balls drop per note"),
        MacroSpec::new("scatter", "Scatter", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How different the balls are, so their rhythms interleave"),
        MacroSpec::new("surface", "Surface", (0.0, 3.0, 0.0), "", MacroScale::Choice(SURFACES)).with_blurb("What the balls land on"),
        MacroSpec::new("ring", "Ring", (0.02, 5.0, 0.4), "s", MacroScale::Log).with_blurb("How long the surface rings after each hit"),
        MacroSpec::new("hardness", "Hardness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("A soft rubber ball or a hard marble: duller or brighter hits"),
        MacroSpec::new("roll", "Roll", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How loud the rumble is when the ball settles"),
        MacroSpec::new("catch", "On release", (0.0, 1.0, 0.0), "", MacroScale::Choice(CATCH)).with_blurb("Catch: letting go of the key catches the balls and the surface rings out"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How far apart the balls land in stereo"),
        MacroSpec::new("tone", "Tone", (200.0, 16000.0, 12000.0), "Hz", MacroScale::Log).with_blurb("A low-pass on the output"),
    ],
};

#[derive(Clone, Copy, Default, PartialEq)]
enum State {
    #[default]
    Rest,
    Flying,
    Rolling,
}

#[derive(Clone, Copy, Default)]
struct Ball {
    state: State,
    /// The next impact (samples since the note began) and its speed (m/s).
    next: f64,
    speed: f32,
    /// The first impact's speed.
    v0: f32,
    /// The drop height (m) and the bounciness offset from Scatter.
    height: f32,
    de: f32,
    /// Left and right gains.
    gain: [f32; 2],
    /// The last impact: time (samples), speed it left at (m/s), and gravity then.
    last: f64,
    leave: f32,
    g: f32,
    /// Rumble samples left.
    roll: f32,
}

#[derive(Clone, Copy, Default)]
struct Pulse {
    /// Start (samples since the note began), width (samples), area a channel.
    start: f64,
    width: f32,
    area: [f32; 2],
}

#[derive(Clone, Copy)]
struct Voice {
    balls: [Ball; MAX_BALLS],
    count: usize,
    pulses: [Pulse; PULSES],
    /// Samples since the note began.
    age: u64,
    /// Resonator states (y1, y2, x1, x2) per channel and mode.
    res: [[[f32; 4]; MODES]; 2],
    /// Resonator coefficients the last call ended on (2R cos w, R², gain) per mode.
    coef: [[f32; 3]; MODES],
    fresh: bool,
    lp: [f32; 2],
    rumble: f32,
    noise: u32,
    catch: bool,
    quiet: bool,
    /// Impacts in the last call, and the first LOG impact times (samples).
    hits_last_call: usize,
    log: [f64; LOG],
    logged: usize,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            balls: [Ball::default(); MAX_BALLS],
            count: 0,
            pulses: [Pulse::default(); PULSES],
            age: 0,
            res: [[[0.0; 4]; MODES]; 2],
            coef: [[0.0; 3]; MODES],
            fresh: true,
            lp: [0.0; 2],
            rumble: 0.0,
            noise: 1,
            catch: false,
            quiet: true,
            hits_last_call: 0,
            log: [0.0; LOG],
            logged: 0,
        }
    }
}

#[derive(Default)]
pub struct Bounce {
    sample_rate: f32,
    voices: Vec<Voice>,
}

/// Leaves |x| ≤ ½ alone and bends larger values toward 1, never reaching it: a long
/// ring under a hail of impacts piles up, and must stay under 0 dBFS.
fn limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.5 { x } else { x.signum() * (0.5 + 0.5 * ((a - 0.5) * 2.0).tanh()) }
}

/// A seeded uniform in [0, 1) for (seed, k).
fn uniform(seed: u64, k: u64) -> f32 {
    let mut z = seed ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

impl Bounce {
    /// The first [`LOG`] impact times of `voice`'s note (samples since it began).
    pub fn impacts(&self, voice: usize) -> &[f64] {
        let v = &self.voices[voice];
        &v.log[..v.logged.min(LOG)]
    }

    /// How many impacts the last render call of `voice` scheduled.
    pub fn impacts_last_call(&self, voice: usize) -> usize {
        self.voices[voice].hits_last_call
    }
}

impl Instrument for Bounce {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let (height, g, scatter, width) = (mac(m::HEIGHT), mac(m::GRAVITY), mac(m::SCATTER).clamp(0.0, 1.0), mac(m::WIDTH).clamp(0.0, 1.0));
        let count = (mac(m::BALLS) as usize).clamp(1, MAX_BALLS);
        let seed = 0x2545_F491_4F6C_DD1D ^ (voice as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93) ^ u64::from(ctx.key).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let v = &mut self.voices[voice];
        *v = Voice { count, noise: (seed as u32 | 1) ^ (seed >> 32) as u32 | 1, catch: mac(m::CATCH) > 0.5, quiet: false, ..Voice::default() };
        for b in 0..count {
            let k = 4 * b as u64;
            let (u_h, u_e, u_d, u_p) = (uniform(seed, k), uniform(seed, k + 1), uniform(seed, k + 2), uniform(seed, k + 3));
            let first = b == 0;
            let h = if first { height } else { height * (SCATTER_HEIGHT * scatter * (2.0 * u_h - 1.0)).exp2() };
            let de = if first { 0.0 } else { SCATTER_BOUNCE * scatter * (2.0 * u_e - 1.0) };
            let delay = if first || scatter <= 0.0 { 0.0 } else { (DELAY * u_d * sr) as f64 };
            let pan = if count == 1 { 0.0 } else { width * (2.0 * u_p - 1.0) };
            let (s, c) = ((1.0 + pan) * FRAC_PI_4).sin_cos();
            let v0 = (2.0 * g * h).sqrt();
            v.balls[b] = Ball { state: State::Flying, next: delay, speed: v0, v0, height: h, de, gain: [c * SQRT_2, s * SQRT_2], last: -1.0, leave: 0.0, g, roll: 0.0 };
        }
        // keep the scattered first impacts apart too
        for b in 1..count {
            for o in 0..b {
                if (v.balls[b].next - v.balls[o].next).abs() < FLAM * sr as f64 {
                    v.balls[b].next = v.balls[o].next + FLAM * sr as f64;
                }
            }
        }
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        if v.catch {
            for b in &mut v.balls[..v.count] {
                b.state = State::Rest;
                b.roll = 0.0;
            }
        }
    }

    fn finished(&self, voice: usize) -> bool {
        let v = &self.voices[voice];
        v.quiet && v.balls[..v.count].iter().all(|b| b.state == State::Rest)
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let (g, e, hard) = (mac(m::GRAVITY), mac(m::BOUNCE), mac(m::HARDNESS).clamp(0.0, 1.0));
        let surface = &SURFACE_TABLE[(mac(m::SURFACE) as usize).min(SURFACE_TABLE.len() - 1)];
        let ring = mac(m::RING);
        let roll_level = mac(m::ROLL).clamp(0.0, 1.0) * ROLL_GAIN;
        let lp_a = 1.0 - (-TAU * mac(m::TONE).min(TOP * sr) / sr).exp();
        let roll_a = 1.0 - (-TAU * ROLL_HZ / sr).exp();
        let f0 = note_hz(ctx.note);
        let total = surface.levels.iter().map(|l| l * l).sum::<f32>().sqrt();
        let mut coef1 = [[0.0f32; 3]; MODES];
        for (k, c) in coef1.iter_mut().enumerate() {
            let hz = f0 * surface.ratios[k];
            let rr = 10f32.powf(-3.0 / (ring * surface.decays[k] * sr));
            let level = if hz < TOP * sr { 0.5 * surface.levels[k] / total } else { 0.0 };
            *c = [2.0 * rr * (TAU * hz.min(TOP * sr) / sr).cos(), rr * rr, level];
        }
        let v = &mut self.voices[voice];
        v.catch = mac(m::CATCH) > 0.5;
        let coef0 = if v.fresh { coef1 } else { v.coef };
        v.fresh = false;
        let end = (v.age + n as u64) as f64;
        // schedule every impact inside this call
        v.hits_last_call = 0;
        for b in 0..v.count {
            while v.balls[b].state == State::Flying && v.balls[b].next < end {
                let ball = v.balls[b];
                let (t, speed) = (ball.next, ball.speed);
                // the pulse: area ∝ speed, narrower for harder, faster hits
                let s = hard * (speed / ball.v0.max(1e-9)).min(1.0);
                let width = ((WIDTH.0 + (WIDTH.1 - WIDTH.0) * s) * sr).max(2.0);
                let area = speed / V_REF / (v.count as f32).sqrt();
                let slot = (0..PULSES).min_by(|&a, &c| (v.pulses[a].start + v.pulses[a].width as f64).total_cmp(&(v.pulses[c].start + v.pulses[c].width as f64))).unwrap_or(0);
                v.pulses[slot] = Pulse { start: t, width, area: [area * ball.gain[0], area * ball.gain[1]] };
                if v.logged < LOG {
                    v.log[v.logged] = t;
                    v.logged += 1;
                }
                v.hits_last_call += 1;
                // the next bounce, with this moment's gravity and bounciness
                let eb = (e + ball.de).clamp(0.05, 0.99);
                let leave = eb * speed;
                let gap = 2.0 * leave as f64 / g as f64;
                let ball = &mut v.balls[b];
                ball.last = t;
                ball.leave = leave;
                ball.g = g;
                if gap < ROLL_GAP || leave < ROLL_SPEED * ball.v0 {
                    ball.state = State::Rolling;
                    ball.roll = ROLL_LEN * sr;
                    continue;
                }
                let mut next = t + gap * sr as f64;
                // never land within FLAM of another ball's impact
                for o in 0..v.count {
                    if o != b {
                        let other = &v.balls[o];
                        for when in [other.last, other.next] {
                            if (next - when).abs() < FLAM * sr as f64 {
                                next = when + FLAM * sr as f64;
                            }
                        }
                    }
                }
                let ball = &mut v.balls[b];
                ball.next = next;
                ball.speed = leave;
            }
        }
        // only the pulses that overlap this call
        let mut live = [0usize; PULSES];
        let mut lives = 0;
        for (i, p) in v.pulses.iter().enumerate() {
            if p.width > 0.0 && p.start < end && p.start + p.width as f64 > v.age as f64 {
                live[lives] = i;
                lives += 1;
            }
        }
        let rolling = v.balls[..v.count].iter().any(|b| b.state == State::Rolling);
        let inv = 1.0 / n as f32;
        let mut loud = 0.0f32;
        for j in 0..n {
            let t = (j + 1) as f32 * inv;
            let now = (v.age + j as u64) as f64;
            let mut force = [0.0f32; 2];
            for &i in &live[..lives] {
                let p = &v.pulses[i];
                let x = (now - p.start) as f32;
                if x >= 0.0 && x < p.width {
                    let w = (1.0 - (TAU * x / p.width).cos()) / p.width;
                    force[0] += p.area[0] * w;
                    force[1] += p.area[1] * w;
                }
            }
            for b in v.balls[..v.count].iter_mut().filter(|_| rolling) {
                if b.state == State::Rolling {
                    if b.roll <= 0.0 {
                        b.state = State::Rest;
                        continue;
                    }
                    v.noise ^= v.noise << 13;
                    v.noise ^= v.noise >> 17;
                    v.noise ^= v.noise << 5;
                    let x = (v.noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
                    let a = roll_level * (b.v0 / V_REF) * b.roll / (ROLL_LEN * sr);
                    v.rumble += roll_a * (x - v.rumble);
                    force[0] += a * v.rumble * b.gain[0];
                    force[1] += a * v.rumble * b.gain[1];
                    b.roll -= 1.0;
                }
            }
            let mut out = [0.0f32; 2];
            for k in 0..MODES {
                let c0 = coef0[k];
                let c1 = coef1[k];
                let (a1, a2, gain) = (c0[0] + (c1[0] - c0[0]) * t, c0[1] + (c1[1] - c0[1]) * t, c0[2] + (c1[2] - c0[2]) * t);
                for (ch, o) in out.iter_mut().enumerate() {
                    let [y1, y2, x1, x2] = v.res[ch][k];
                    let x = force[ch];
                    let y = gain * (x - x2) + a1 * y1 - a2 * y2;
                    v.res[ch][k] = [flush(y), flush(y1), x, x1];
                    *o += y;
                }
            }
            for (lp, &o) in v.lp.iter_mut().zip(&out) {
                *lp = flush(*lp + lp_a * (o - *lp));
                loud = loud.max(o.abs());
            }
            l[j] = limit(LEVEL * v.lp[0]);
            r[j] = limit(LEVEL * v.lp[1]);
        }
        v.coef = coef1;
        v.age += n as u64;
        v.quiet = loud < SILENT && v.balls[..v.count].iter().all(|b| b.state != State::Rolling);
    }

    /// The balls in flight: [count], then per ball its pan (−1..1), its height (0..1 of
    /// its drop) and its landing light (1 at an impact, fading).
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let sr = self.sample_rate;
        out[0] = v.count as f32;
        let now = v.age as f64;
        for (b, ball) in v.balls[..v.count].iter().enumerate() {
            let at = 1 + 3 * b;
            out[at] = (ball.gain[1] * ball.gain[1] - ball.gain[0] * ball.gain[0]) * 0.5;
            let h = ball.height.max(1e-6);
            out[at + 1] = match ball.state {
                State::Flying if ball.last < 0.0 => {
                    // still falling to its first impact
                    let dt = ((ball.next - now) / sr as f64).max(0.0) as f32;
                    (0.5 * ball.g * dt * dt / h).min(1.0)
                }
                State::Flying => {
                    let dt = ((now - ball.last) / sr as f64) as f32;
                    ((ball.leave * dt - 0.5 * ball.g * dt * dt) / h).clamp(0.0, 1.0)
                }
                _ => 0.0,
            };
            out[at + 2] = if ball.last >= 0.0 { (-((now - ball.last) as f32) / (FLASH * sr)).exp() } else { 0.0 };
        }
        1 + 3 * v.count
    }
}
