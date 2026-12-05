//! "Swarm": every note is a flock of up to 12 small oscillators ("birds") that fly in
//! pitch and pan under boids rules, like a murmuration of starlings.
//!
//! - **The flock** updates once per render call (dt = the call's length). In pitch
//!   (cents from the note) each bird feels Cohesion (a spring toward the flock's
//!   centre), Gravity (the same pull on every bird, toward the note, so it moves the
//!   centre without squeezing the flock), Separation (a push from any bird closer than
//!   Spacing), Alignment (steering toward the others' velocity, weighted by nearness),
//!   Wander (each bird's own slowly changing random force, set by Energy) and a fixed
//!   damping; its speed is capped at Speed max. In pan each bird has a home (spread
//!   evenly across the stereo field) it is pulled back to, under the same wander,
//!   alignment and damping, so Width stays meaningful whatever the other knobs do.
//! - **At note start** the flock is scattered: random offsets up to ±Scatter and random
//!   pans, with random phases (no unison thump). Gravity and Cohesion then fold it onto
//!   the note. With Dispersal, key-up loosens both and pushes every bird away from the
//!   centre, so a released note blooms into a cloud as it fades.
//! - **Each bird** is a polyBLEP saw or triangle, or a sine. Its pitch and its pan gains
//!   are ramped across the call; a bird that Birds turns on or off fades in 20 ms.
//! - **The output** is the sum scaled by 1/√birds, through a one-pole Tone low-pass and
//!   `soft_limit`. The noise is seeded from the voice slot and the key, so renders are
//!   identical every time.

use crate::dsp::blep;
use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// Birds per voice, at most.
pub const BIRDS: usize = 12;
const SHAPES: &[&str] = &["Saw", "Triangle", "Sine"];
/// Separation's spacing at 1, in cents.
const SPACING_MAX: f32 = 25.0;
/// The springs' strengths at 1 (per second squared) and the damping (per second).
const GRAVITY_K: f32 = 40.0;
const COHESION_K: f32 = 40.0;
const SEPARATION_K: f32 = 200.0;
const ALIGNMENT_K: f32 = 6.0;
const DAMPING: f32 = 10.0;
/// Wander's force at Energy 1 (cents per second squared) and how fast it changes.
const WANDER: f32 = 1500.0;
const WANDER_TIME: f32 = 0.3;
/// The pan spring (toward each bird's home) and the pan wander's scale against pitch:
/// a pan of 1 counts as this many cents.
const PAN_K: f32 = 16.0;
const PAN_CENTS: f32 = 250.0;
/// Dispersal at 1: the outward push after key-up (cents per second squared).
const DISPERSE: f32 = 3000.0;
/// How fast a bird that Birds turns on or off fades.
const FADE: f32 = 0.02;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const SHAPE: usize = 0;
    pub const BIRDS: usize = 1;
    pub const SCATTER: usize = 2;
    pub const GRAVITY: usize = 3;
    pub const COHESION: usize = 4;
    pub const SEPARATION: usize = 5;
    pub const ALIGNMENT: usize = 6;
    pub const ENERGY: usize = 7;
    pub const SPEED: usize = 8;
    pub const WIDTH: usize = 9;
    pub const TONE: usize = 10;
    pub const DISPERSE: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "swarm",
    name: "Swarm",
    blurb: "A flock of oscillators per note that scatter, gather and circle the pitch",
    macros: &[
        MacroSpec::new("shape", "Shape", (0.0, 2.0, 0.0), "", MacroScale::Choice(SHAPES)).with_blurb("Each bird's waveform"),
        MacroSpec::new("birds", "Birds", (2.0, 12.0, 8.0), "", MacroScale::Int).with_blurb("How many oscillators fly per note"),
        MacroSpec::new("scatter", "Scatter", (0.0, 1200.0, 300.0), "ct", MacroScale::Linear).with_blurb("How widely the flock is spread when a note starts"),
        MacroSpec::new("gravity", "Gravity", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How strongly the flock is pulled back to the note"),
        MacroSpec::new("cohesion", "Cohesion", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much the birds stay together"),
        MacroSpec::new("separation", "Separation", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much the birds avoid each other: the smallest detune between them"),
        MacroSpec::new("alignment", "Alignment", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much the birds move together, in swirls"),
        MacroSpec::new("energy", "Energy", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Random restlessness: calm to agitated"),
        MacroSpec::new("speed", "Speed max", (1.0, 2000.0, 200.0), "ct/s", MacroScale::Log).with_blurb("The fastest a bird can move in pitch"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("How far the flock spreads in stereo"),
        MacroSpec::new("tone", "Tone", (200.0, 16_000.0, 8000.0), "Hz", MacroScale::Log).with_blurb("A gentle low-pass on the flock"),
        MacroSpec::new("disperse", "Dispersal", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Letting go of the key scatters the flock again as it fades"),
    ],
};

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// Each bird's pitch (cents from the note) and pitch velocity (cents per second).
    off: [f32; BIRDS],
    vel: [f32; BIRDS],
    /// Each bird's pan (-1..1, before Width), pan velocity and home pan.
    pan: [f32; BIRDS],
    pan_vel: [f32; BIRDS],
    home: [f32; BIRDS],
    /// Each bird's wander force (pitch and pan), drifting toward random targets.
    wander: [f32; BIRDS],
    pan_wander: [f32; BIRDS],
    phase: [f32; BIRDS],
    /// Each bird's phase step and pan gains at the end of the last call (ramped from).
    inc: [f32; BIRDS],
    gl: [f32; BIRDS],
    gr: [f32; BIRDS],
    /// Each bird's level (Birds fades them in and out).
    amp: [f32; BIRDS],
    /// The Tone low-pass, left and right.
    lp: (f32, f32),
    released: bool,
    /// False until the first render after `start` (nothing to ramp from yet).
    running: bool,
    rng: u32,
}

impl Voice {
    fn white(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

#[derive(Default)]
pub struct Swarm {
    sample_rate: f32,
    voices: Vec<Voice>,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

fn birds(ctx: &VoiceCtx) -> usize {
    (mac(ctx, m::BIRDS).round() as usize).clamp(2, BIRDS)
}

/// The smallest distance Separation keeps between birds, in cents.
pub fn spacing(separation: f32) -> f32 {
    SPACING_MAX * separation.clamp(0.0, 1.0)
}

/// Equal-power pan gains: exactly equal at the centre, so Width 0 is mono.
fn gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    ((0.5 * (1.0 - p)).sqrt(), (0.5 * (1.0 + p)).sqrt())
}

impl Swarm {
    /// Every bird's pitch offset (cents from the note) on `voice`: for tests.
    #[doc(hidden)]
    pub fn offsets(&self, voice: usize) -> &[f32; BIRDS] {
        &self.voices[voice].off
    }

    /// Every bird's pan (-1..1, before Width) on `voice`: for tests.
    #[doc(hidden)]
    pub fn pans(&self, voice: usize) -> &[f32; BIRDS] {
        &self.voices[voice].pan
    }

    /// Run the flock for `dt` seconds.
    fn fly(v: &mut Voice, ctx: &VoiceCtx, dt: f32) {
        let n = birds(ctx);
        let mut gravity = GRAVITY_K * mac(ctx, m::GRAVITY);
        let mut cohesion = COHESION_K * mac(ctx, m::COHESION);
        let separation = SEPARATION_K * mac(ctx, m::SEPARATION);
        let spacing = spacing(mac(ctx, m::SEPARATION)).max(1e-3);
        let alignment = ALIGNMENT_K * mac(ctx, m::ALIGNMENT);
        let wander = WANDER * mac(ctx, m::ENERGY);
        let speed = mac(ctx, m::SPEED);
        let disperse = if v.released { mac(ctx, m::DISPERSE) } else { 0.0 };
        gravity *= 1.0 - disperse;
        cohesion *= 1.0 - disperse;
        let inv = 1.0 / n as f32;
        let centre = v.off[..n].iter().sum::<f32>() * inv;
        let pan_centre = v.pan[..n].iter().sum::<f32>() * inv;
        let w = 1.0 - (-dt / WANDER_TIME).exp();
        // white targets smoothed by `w` keep this spread (a one-pole's noise gain)
        let wander = wander * ((2.0 - w) / w).sqrt();
        let damp = (-DAMPING * dt).exp();
        let mut acc = [0.0f32; BIRDS];
        let mut pan_acc = [0.0f32; BIRDS];
        for i in 0..n {
            // the wander forces drift toward new random targets
            let (a, b) = (v.white(), v.white());
            v.wander[i] += w * (a * wander - v.wander[i]);
            v.pan_wander[i] += w * (b * wander - v.pan_wander[i]);
            let mut a = -gravity * centre + cohesion * (centre - v.off[i]) + v.wander[i];
            let mut pa = PAN_K * (1.0 - disperse) * (v.home[i] - v.pan[i]) + v.pan_wander[i] / PAN_CENTS;
            // separation and alignment, pair by pair
            let (mut steer, mut pan_steer, mut weight) = (0.0, 0.0, 0.0);
            for j in 0..n {
                if j == i {
                    continue;
                }
                let d = v.off[i] - v.off[j];
                if d.abs() < spacing {
                    // push apart, harder the closer; two birds on top of each other split
                    // by their order
                    let dir = if d != 0.0 { d.signum() } else if i < j { -1.0 } else { 1.0 };
                    a += separation * dir * (spacing - d.abs());
                }
                let near = 1.0 / (1.0 + (d / 100.0) * (d / 100.0));
                steer += near * v.vel[j];
                pan_steer += near * v.pan_vel[j];
                weight += near;
            }
            if weight > 0.0 {
                a += alignment * (steer / weight - v.vel[i]);
                pa += alignment * (pan_steer / weight - v.pan_vel[i]);
            }
            if disperse > 0.0 {
                // away from the centre, in pitch and in pan
                let dir = if v.off[i] != centre { (v.off[i] - centre).signum() } else if i % 2 == 0 { 1.0 } else { -1.0 };
                a += DISPERSE * disperse * dir;
                let pdir = if v.pan[i] != pan_centre { (v.pan[i] - pan_centre).signum() } else { v.home[i].signum() };
                pa += DISPERSE / PAN_CENTS * disperse * pdir;
            }
            acc[i] = a;
            pan_acc[i] = pa;
        }
        for i in 0..n {
            v.vel[i] = ((v.vel[i] + acc[i] * dt) * damp).clamp(-speed, speed);
            v.off[i] += v.vel[i] * dt;
            v.pan_vel[i] = (v.pan_vel[i] + pan_acc[i] * dt) * damp;
            v.pan[i] = (v.pan[i] + v.pan_vel[i] * dt).clamp(-1.0, 1.0);
            if v.pan[i].abs() >= 1.0 {
                v.pan_vel[i] = 0.0;
            }
        }
        // birds that Birds turned off just glide to a stop
        for i in n..BIRDS {
            v.vel[i] *= damp;
            v.off[i] += v.vel[i] * dt;
        }
    }
}

impl Instrument for Swarm {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    /// Each bird as (pitch offset in cents, pan -1..1, level 0..1).
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        for i in 0..BIRDS {
            out[3 * i] = v.off[i];
            out[3 * i + 1] = v.pan[i];
            out[3 * i + 2] = v.amp[i];
        }
        3 * BIRDS
    }


    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        // the same slot and key always scatter the same way
        let seed = (voice as u32 + 1).wrapping_mul(0x9E37_79B9) ^ (ctx.key as u32 + 1).wrapping_mul(0x85EB_CA6B);
        let mut v = Voice { rng: seed | 1, ..Voice::default() };
        for _ in 0..4 {
            v.white();
        }
        let scatter = mac(ctx, m::SCATTER);
        let n = birds(ctx);
        // homes spread evenly across the stereo field, in a shuffled order
        let mut order = [0usize; BIRDS];
        for (i, o) in order.iter_mut().enumerate() {
            *o = i;
        }
        for i in (1..n).rev() {
            let j = ((v.white() * 0.5 + 0.5) * (i + 1) as f32) as usize;
            order.swap(i, j.min(i));
        }
        for (i, &o) in order.iter().enumerate() {
            // the birds Birds leaves off get a random home, for if it turns them on
            v.home[i] = if i < n { -1.0 + 2.0 * o as f32 / (n - 1) as f32 } else { v.white() };
            v.off[i] = scatter * v.white();
            v.pan[i] = v.white();
            v.phase[i] = v.white() * 0.5 + 0.5;
            v.amp[i] = if i < n { 1.0 } else { 0.0 };
        }
        self.voices[voice] = v;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let len = l.len().min(r.len());
        if len == 0 {
            return;
        }
        let v = &mut self.voices[voice];
        let dt = len as f32 / sr;
        let n = birds(ctx);
        let shape = mac(ctx, m::SHAPE).round() as usize;
        let width = mac(ctx, m::WIDTH);
        Self::fly(v, ctx, dt);
        // the birds' pitch and pan at the end of this call
        let mut inc = [0.0f32; BIRDS];
        let mut gl = [0.0f32; BIRDS];
        let mut gr = [0.0f32; BIRDS];
        let fade = (-dt / FADE).exp();
        let mut amp_to = [0.0f32; BIRDS];
        for i in 0..BIRDS {
            inc[i] = (note_hz(ctx.note + v.off[i] / 100.0) / sr).min(0.45);
            (gl[i], gr[i]) = gains(v.pan[i] * width);
            let target = if i < n { 1.0 } else { 0.0 };
            amp_to[i] = target + (v.amp[i] - target) * fade;
            if amp_to[i] < 1e-4 && target == 0.0 {
                amp_to[i] = 0.0;
            }
        }
        if !v.running {
            v.inc = inc;
            v.gl = gl;
            v.gr = gr;
            v.running = true;
        }
        l[..len].fill(0.0);
        r[..len].fill(0.0);
        let step = 1.0 / len as f32;
        for i in 0..BIRDS {
            if v.amp[i] == 0.0 && amp_to[i] == 0.0 {
                continue;
            }
            let (d_inc, d_gl, d_gr, d_amp) = ((inc[i] - v.inc[i]) * step, (gl[i] - v.gl[i]) * step, (gr[i] - v.gr[i]) * step, (amp_to[i] - v.amp[i]) * step);
            let (mut p, mut dp, mut a, mut ga, mut gb) = (v.phase[i], v.inc[i], v.amp[i], v.gl[i], v.gr[i]);
            for (x, y) in l[..len].iter_mut().zip(r[..len].iter_mut()) {
                dp += d_inc;
                a += d_amp;
                ga += d_gl;
                gb += d_gr;
                let s = match shape {
                    0 => blep::saw(p, dp),
                    1 => blep::triangle(p, dp),
                    _ => (TAU * p).sin(),
                } * a;
                *x += s * ga;
                *y += s * gb;
                p += dp;
                if p >= 1.0 {
                    p -= 1.0;
                }
            }
            v.phase[i] = p;
            v.amp[i] = amp_to[i];
        }
        v.inc = inc;
        v.gl = gl;
        v.gr = gr;
        // 1/√birds, and the Tone low-pass
        let norm = 1.0 / (n as f32).sqrt();
        let g = 1.0 - (-TAU * mac(ctx, m::TONE).min(0.45 * sr) / sr).exp();
        let (mut a, mut b) = v.lp;
        for (x, y) in l[..len].iter_mut().zip(r[..len].iter_mut()) {
            a += g * (*x * norm - a);
            b += g * (*y * norm - b);
            *x = soft_limit(a);
            *y = soft_limit(b);
        }
        v.lp = (crate::dsp::flush(a), crate::dsp::flush(b));
    }
}
