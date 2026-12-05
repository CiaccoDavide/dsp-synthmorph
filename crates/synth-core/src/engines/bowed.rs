//! "Bow": a bowed string, violin to double bass. Each voice is a waveguide string split
//! at the bow point into a bridge segment and a neck segment; the bow, moving at its own
//! speed envelope (Bow-in, Lift, a Bite with velocity, Rosin grain), grips and slips
//! through the friction curve `(|Δv · s| + 0.75)^-4`, its slope set by Pressure. When
//! the bow has lifted (its weight comes off over Lift while it keeps moving), the string
//! rings on with the Ring T60. The bridge's force goes
//! through four open strings that ring along (Sympathy) and a wooden body of four
//! resonances (Body, Body amount).
//!
//! The part brings the amp envelope, velocity, level, pan and pitch (D6). Expression
//! (the wheel on Speed, pressure on Pressure, vibrato on Pitch) comes from the matrix
//! (D26).

use crate::dsp::string::{lowpass_delay, lowpass_gain, Allpass1, Tune};
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The lowest note the string is sized for; lower notes (bent down) stop at it.
const LOWEST_NOTE: f32 = 24.0;

pub const BODIES: &[&str] = &["Violin", "Viola", "Cello", "Bass"];
/// The violin's body resonances (Hz) and their levels; the other bodies scale the
/// frequencies by `BODY_SCALE`.
const BODY_PEAKS: [(f32, f32); 4] = [(280.0, 1.0), (460.0, 0.8), (1000.0, 0.7), (2500.0, 0.6)];
const BODY_SCALE: [f32; 4] = [1.0, 0.85, 0.45, 0.3];
/// The body's peaks' damping (1/Q) and the body's level against the bare string.
const BODY_DAMPING: f32 = 0.35;
const BODY_GAIN: f32 = 1.6;
/// Each body's open strings (MIDI notes), for Sympathy.
const OPEN: [[f32; 4]; 4] = [[55.0, 62.0, 69.0, 76.0], [48.0, 55.0, 62.0, 69.0], [36.0, 43.0, 50.0, 57.0], [28.0, 33.0, 38.0, 43.0]];
/// The open strings' ring (s), how much of the bridge drives them, and their level.
const OPEN_T60: f32 = 2.5;
const OPEN_COUPLING: f32 = 0.02;
const OPEN_GAIN: f32 = 2.0;

/// The bow's top speed (in the string's velocity units) at Speed 1.
const MAX_SPEED: f32 = 0.25;
/// The friction curve's slope from Pressure 0 (slips) to 1 (grips).
const SLOPE_LIGHT: f32 = 2.6;
const SLOPE_HEAVY: f32 = 1.0;
/// The string's loop gain at the fundamental while the bow is on it (the bow takes its
/// share on top), the same on every note.
const BOWED_GAIN: f32 = 0.97;
const MAX_GAIN: f32 = 0.999;
/// The string's loss (dB/s per Hz², the f² law) from Brightness 0 (dull gut) to 1
/// (bright steel), on a log scale.
const LOSS_DULL: f32 = 3e-4;
const LOSS_BRIGHT: f32 = 1.5e-5;
/// A heavier bow sharpens the string's corner: the loss is this many times more at
/// Pressure 0 and this many times less at Pressure 1.
const PRESSURE_LOSS: f32 = 8.0;
/// A player bows harder for a faster bow and nearer the bridge (Schelleng): the slope
/// follows the bow's position against this one, and its speed against this one.
const POSITION_REF: f32 = 0.12;
const SPEED_REF: f32 = 0.15;
const SPEED_LAW: f32 = 0.7;
/// Lower strings need more force too: below this pitch the slope falls by this power.
const KEY_REF_HZ: f32 = 440.0;
const KEY_LAW: f32 = 0.3;
/// The position's power in the force, nearer the bridge than `POSITION_REF` and beyond
/// it (measured: these keep the Helmholtz motion over the widest range; nearer the
/// bridge it turns glassy, as on a real string).
const POSITION_NEAR: f32 = 0.5;
const POSITION_FAR: f32 = 1.0;
/// Rosin: noise on the bow's speed at Rosin 1.
const ROSIN: f32 = 0.3;
/// Bite: for this long (s), up to this much more pressure and speed.
const BITE_TIME: f32 = 0.04;
const BITE_PRESSURE: f32 = 0.3;
const BITE_SPEED: f32 = 2.0;
/// How fast the loop's gain moves between bowed and free (s).
const GAIN_TIME: f32 = 0.01;
/// The output level, and the DC blocker (Hz).
const OUT: f32 = 0.7;
/// How much a bow nearer the bridge than `POSITION_REF` is turned down (as a power of
/// its position against it).
const LEVEL_LAW: f32 = 0.7;
const DC_HZ: f32 = 20.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const BODY: usize = 0;
    pub const PRESSURE: usize = 1;
    pub const POSITION: usize = 2;
    pub const SPEED: usize = 3;
    pub const BOWIN: usize = 4;
    pub const LIFT: usize = 5;
    pub const RING: usize = 6;
    pub const BRIGHT: usize = 7;
    pub const BODYMIX: usize = 8;
    pub const ROSIN: usize = 9;
    pub const BITE: usize = 10;
    pub const SYMPATHY: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "bowed",
    name: "Bow",
    blurb: "A bowed string, violin to double bass: bow pressure, position and speed on a waveguide string with a wooden body",
    macros: &[
        MacroSpec::new("body", "Body", (0.0, 3.0, 0.0), "", MacroScale::Choice(BODIES)).with_blurb("The size of the wooden body (the pitch still follows the key)"),
        MacroSpec::new("pressure", "Pressure", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How hard the bow presses: airy and soft to gritty and scratchy. Route pressure here"),
        MacroSpec::new("position", "Position", (0.02, 0.3, 0.12), "", MacroScale::Linear).with_blurb("Where the bow is: near the bridge (glassy) to over the fingerboard (soft)"),
        MacroSpec::new("speed", "Speed", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How fast the bow moves: louder and brighter. Route the wheel here for swells"),
        MacroSpec::new("bowin", "Bow-in", (0.01, 2.0, 0.08), "s", MacroScale::Log).with_blurb("How fast the bow gets up to speed when a note starts"),
        MacroSpec::new("lift", "Lift", (0.01, 2.0, 0.15), "s", MacroScale::Log).with_blurb("How fast the bow slows and leaves the string after key-up"),
        MacroSpec::new("ring", "Ring", (0.1, 10.0, 1.5), "s", MacroScale::Log).with_blurb("How long the string rings once the bow has lifted"),
        MacroSpec::new("bright", "Brightness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The string's loss: dull gut to bright steel"),
        MacroSpec::new("bodymix", "Body amount", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("How much of the wooden body you hear"),
        MacroSpec::new("rosin", "Rosin", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("The grainy noise of the bow hair"),
        MacroSpec::new("bite", "Bite", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much a hard key-press accents the start of the stroke"),
        MacroSpec::new("sympathy", "Sympathy", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("The body's open strings ringing along with the notes they share"),
    ],
};

/// The bridge segment: a delay line read at a fractional delay (linear interpolation),
/// so the bow point can move smoothly.
#[derive(Clone, Debug, Default)]
struct Line {
    buf: Vec<f32>,
    mask: usize,
    pos: usize,
}

impl Line {
    fn new(max: usize) -> Self {
        let cap = (max + 4).next_power_of_two();
        Self { buf: vec![0.0; cap], mask: cap - 1, pos: 0 }
    }

    #[inline]
    fn at(&self, d: usize) -> f32 {
        self.buf[(self.pos + self.buf.len() - d) & self.mask]
    }

    /// The sample written `d` samples ago (d >= 1).
    #[inline]
    fn read(&self, d: f32) -> f32 {
        let d = d.clamp(1.0, (self.buf.len() - 3) as f32);
        let (di, df) = (d as usize, d - d.floor());
        let a = self.at(di);
        a + (self.at(di + 1) - a) * df
    }

    #[inline]
    fn write(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) & self.mask;
    }
}

/// The neck segment: whole samples plus a fractional all-pass, so the note is exactly in
/// tune; a change of length is bridged without a step (as `Waveguide` does).
#[derive(Clone, Debug, Default)]
struct Neck {
    line: Line,
    ap: Allpass1,
    len: usize,
    coef: f32,
}

impl Neck {
    /// The segment's output for a total delay of `d` samples (the all-pass included).
    /// The all-pass is first-order Thiran (exact at DC, a fraction of a cent off at the
    /// fundamental), cheap enough to work out every sample.
    #[inline]
    fn read(&mut self, d: f32) -> f32 {
        let len = (d - 0.5).floor().clamp(1.0, (self.line.buf.len() - 3) as f32);
        let frac = d - len;
        let coef = (1.0 - frac) / (1.0 + frac);
        let len = len as usize;
        let x = self.line.at(len);
        if len != self.len && self.len != 0 {
            let held = self.coef * self.line.at(self.len) + self.ap.state();
            self.ap.hold(held, x, coef);
        }
        self.len = len;
        self.coef = coef;
        self.ap.tick(x, coef)
    }
}

/// One open string: a loop tuned in `reset` (a delay read between samples, a one-pole
/// loss), rung by the bridge.
#[derive(Clone, Copy, Debug, Default)]
struct OpenTune {
    delay: f32,
    pole: f32,
    gain: f32,
}

#[derive(Clone, Debug, Default)]
struct Open {
    line: Line,
    lp: f32,
}

impl Open {
    #[inline]
    fn tick(&mut self, x: f32, t: &OpenTune) -> f32 {
        let y = self.line.read(t.delay);
        self.lp = (1.0 - t.pole) * y + t.pole * self.lp;
        self.line.write(flush(t.gain * self.lp + x));
        y
    }
}

/// The controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// The bridge and neck segments' delays (samples).
    bridge: f32,
    neck: f32,
    pole: f32,
    /// The loop gain under the bow and once it has lifted.
    bowed: f32,
    ring: f32,
    /// The output's level: the string swings wider for a bow near the bridge, so it is
    /// turned down there.
    level: f32,
    /// The force the bow needs here: its position against `POSITION_REF`, and the key.
    position: f32,
    pressure: f32,
    speed: f32,
    body: f32,
    mix: f32,
    rosin: f32,
    sympathy: f32,
}

#[derive(Clone, Debug)]
struct Voice {
    bridge: Line,
    neck: Neck,
    lp: f32,
    gain: f32,
    /// The bow envelope 0..1 (of Speed), and whether it is lifting.
    env: f32,
    released: bool,
    /// The bow envelope at key-up: the bow keeps this speed while it lifts.
    lifted_at: f32,
    age: u32,
    bite: f32,
    body: [Svf; 4],
    open: [Open; 4],
    dc: (f32, f32),
    last: Ramp,
    seed: u32,
}

pub struct Bow {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Each body's open strings, tuned in `reset`.
    opens: [[OpenTune; 4]; 4],
}

impl Default for Bow {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), opens: [[OpenTune::default(); 4]; 4] }
    }
}

/// xorshift32, uniform in -1..1.
fn noise(seed: &mut u32) -> f32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// The friction curve: how much of the velocity difference the bow passes on.
#[inline]
fn friction(dv: f32, slope: f32) -> f32 {
    ((dv * slope).abs() + 0.75).powi(-4).min(1.0)
}

fn body_index(ctx: &VoiceCtx) -> usize {
    (INFO.macros[m::BODY].map(ctx.macros[m::BODY]).round().max(0.0) as usize).min(BODIES.len() - 1)
}

impl Bow {
    fn ramp(&self, ctx: &VoiceCtx) -> Ramp {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let hz = note_hz(ctx.note.max(LOWEST_NOTE)).min(0.2 * sr);
        let w = TAU * hz / sr;
        let period = sr / hz;
        let loss = LOSS_DULL * (LOSS_BRIGHT / LOSS_DULL).powf(mac(m::BRIGHT)) * PRESSURE_LOSS.powf(1.0 - 2.0 * mac(m::PRESSURE));
        let free = Tune::new(hz, sr, mac(m::RING), loss, 0.0);
        let pole = free.pole;
        let filter = lowpass_delay(pole, w);
        // the bow at Position of the string from the bridge; the bridge segment never
        // under 2 samples, the neck takes the rest of the loop
        let position = mac(m::POSITION);
        // the loss filter sits at the bridge: its delay comes out of the bridge side, so
        // the bow sits at Position of the whole loop (and its notches land on harmonics)
        let bridge = (position * period - filter).max(2.0);
        let neck = (period - bridge - filter).max(1.5);
        let ring = free.gain;
        // never above 1 at DC, where the loss filter passes everything
        let bowed = (BOWED_GAIN / lowpass_gain(pole, w)).min(MAX_GAIN);
        Ramp {
            bridge,
            neck,
            pole,
            bowed,
            ring,
            level: (position / POSITION_REF).min(1.0).powf(LEVEL_LAW),
            position: {
                let r = position / POSITION_REF;
                r.powf(if r < 1.0 { POSITION_NEAR } else { POSITION_FAR })
            } * (hz / KEY_REF_HZ).powf(KEY_LAW).min(1.0),
            pressure: mac(m::PRESSURE),
            speed: mac(m::SPEED),
            body: BODY_SCALE[body_index(ctx)],
            mix: mac(m::BODYMIX),
            rosin: mac(m::ROSIN),
            sympathy: mac(m::SYMPATHY),
        }
    }
}

impl Instrument for Bow {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.opens = OPEN.map(|strings| {
            strings.map(|n| {
                let hz = note_hz(n);
                let t = Tune::new(hz, sample_rate, OPEN_T60, 13e-6, 0.0);
                OpenTune { delay: sample_rate / hz - lowpass_delay(t.pole, TAU * hz / sample_rate), pole: t.pole, gain: t.gain }
            })
        });
        let longest = (sample_rate / note_hz(LOWEST_NOTE)).ceil() as usize + 4;
        let open_longest = (sample_rate / note_hz(OPEN[3][0])).ceil() as usize + 8;
        self.voices = (0..SLOTS)
            .map(|i| Voice {
                bridge: Line::new(longest),
                neck: Neck { line: Line::new(longest), ..Neck::default() },
                lp: 0.0,
                gain: 0.99,
                env: 0.0,
                released: false,
                lifted_at: 0.0,
                age: 0,
                bite: 0.0,
                body: [Svf::default(); 4],
                open: std::array::from_fn(|_| Open { line: Line::new(open_longest), lp: 0.0 }),
                dc: (0.0, 0.0),
                last: Ramp::default(),
                seed: 0x2545_F491u32.wrapping_mul(i as u32 + 1),
            })
            .collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let bite = INFO.macros[m::BITE].map(ctx.macros[m::BITE]) * ctx.velocity;
        let ramp = self.ramp(ctx);
        let v = &mut self.voices[voice];
        // a fresh string under a bow at rest; the body and the open strings ring on
        v.bridge.buf.fill(0.0);
        v.neck.line.buf.fill(0.0);
        v.neck.ap.reset();
        v.neck.len = 0;
        v.lp = 0.0;
        v.gain = ramp.bowed;
        v.env = 0.0;
        v.released = false;
        v.lifted_at = 0.0;
        v.age = 0;
        v.bite = bite;
        v.last = ramp;
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        v.released = true;
        v.lifted_at = v.env;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let to = self.ramp(ctx);
        let rise = 1.0 / (mac(m::BOWIN) * sr);
        let fall = 1.0 / (mac(m::LIFT) * sr);
        let opens = self.opens[body_index(ctx)];
        let v = &mut self.voices[voice];
        let from = v.last;
        v.last = to;
        let dc = (-TAU * DC_HZ / sr).exp();
        let gain_k = 1.0 - (-1.0 / (GAIN_TIME * sr)).exp();
        let bite_n = BITE_TIME * sr;
        let sympathetic = from.sympathy > 0.0 || to.sympathy > 0.0;
        // the body's peaks, prewarped at both ends of the call
        let g_from = BODY_PEAKS.map(|(hz, _)| prewarp(hz * from.body, sr));
        let g_to = BODY_PEAKS.map(|(hz, _)| prewarp(hz * to.body, sr));
        let step = 1.0 / l.len().max(1) as f32;
        // the force the bow's speed asks for, at both ends of the call (a power is too
        // dear to take every sample)
        let n = l.len() as f32;
        let speed_force = |env: f32, age: f32, speed: f32| {
            let bite = if age < bite_n { v.bite * (1.0 - age / bite_n) } else { 0.0 };
            let bow = MAX_SPEED * speed * env * (1.0 + BITE_SPEED * bite);
            (SPEED_REF / bow.max(1e-3)).powf(SPEED_LAW)
        };
        let (env_end, moving_now) = if v.released {
            (v.lifted_at, v.lifted_at)
        } else {
            ((v.env + rise * n).min(1.0), v.env)
        };
        let force_from = speed_force(moving_now, v.age as f32, from.speed);
        let force_to = speed_force(env_end, v.age as f32 + n, to.speed);
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let k = |x: f32, y: f32| x + (y - x) * t;
            // the bow: a straight rise over Bow-in, a fall over Lift
            v.env = if v.released { (v.env - fall).max(0.0) } else { (v.env + rise).min(1.0) };
            let age = v.age as f32;
            let bite = if age < bite_n { v.bite * (1.0 - age / bite_n) } else { 0.0 };
            v.age = v.age.saturating_add(1);
            let pressure = (k(from.pressure, to.pressure) + BITE_PRESSURE * bite).min(1.0);
            let grain = 1.0 + ROSIN * k(from.rosin, to.rosin) * noise(&mut v.seed);
            // lifting, the bow keeps moving as its weight comes off the string
            let moving = if v.released { v.lifted_at } else { v.env };
            let bow = MAX_SPEED * k(from.speed, to.speed) * moving * (1.0 + BITE_SPEED * bite) * grain;
            let force = k(force_from, force_to) * k(from.position, to.position);
            let slope = (SLOPE_LIGHT + (SLOPE_HEAVY - SLOPE_LIGHT) * pressure) * force;
            // bowed, the loop loses what the bow takes; lifted, it rings for Ring
            let lifted = v.released && v.env <= 0.0;
            let target = if lifted { k(from.ring, to.ring) } else { k(from.bowed, to.bowed) };
            v.gain += (target - v.gain) * gain_k;
            // the string: each end reflects inverted, the bridge through its loss filter
            let pole = k(from.pole, to.pole);
            let at_bridge = v.bridge.read(k(from.bridge, to.bridge));
            v.lp = (1.0 - pole) * at_bridge + pole * v.lp;
            let from_bridge = -v.gain * v.lp;
            let from_nut = -v.neck.read(k(from.neck, to.neck));
            // the bow grips or slips on the string's velocity under it
            let push = if lifted {
                0.0
            } else {
                let dv = bow - (from_bridge + from_nut);
                let grip = if v.released { v.env / v.lifted_at.max(1e-6) } else { 1.0 };
                grip * dv * friction(dv, slope)
            };
            v.neck.line.write(flush(from_bridge + push));
            v.bridge.write(flush(from_nut + push));
            // the bridge drives the open strings and the body
            let mut y = at_bridge * k(from.level, to.level);
            if sympathetic {
                let mut ring = 0.0;
                for (s, t) in v.open.iter_mut().zip(opens.iter()) {
                    ring += s.tick(OPEN_COUPLING * at_bridge, t);
                }
                y += OPEN_GAIN * k(from.sympathy, to.sympathy) * ring;
            }
            let mut body = 0.0;
            for (j, f) in v.body.iter_mut().enumerate() {
                body += BODY_PEAKS[j].1 * f.tick_g(y, k(g_from[j], g_to[j]), BODY_DAMPING).bp;
            }
            let mix = k(from.mix, to.mix);
            let out = (1.0 - mix) * y + mix * BODY_GAIN * body;
            let z = out - v.dc.0 + dc * v.dc.1;
            v.dc = (out, flush(z));
            let z = soft_limit(OUT * z);
            *a = z;
            *b = z;
        }
        v.lp = flush(v.lp);
        v.neck.ap.flush();
        for s in &mut v.open {
            s.lp = flush(s.lp);
        }
    }
}
