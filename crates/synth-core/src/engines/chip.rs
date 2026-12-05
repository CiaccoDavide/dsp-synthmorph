//! "Pixel": an 8-bit sound chip. One main oscillator (a pulse of four chip duties or a
//! free width, a 32-step 4-bit triangle, a saw, or a 15-bit shift-register noise in its
//! long and short loops), a hidden 50 % pulse for Ring and Sync, a tracker-style
//! arpeggio and a pitch sweep in Hz and seconds, a detuned second copy, then a crusher
//! (sample-and-hold Rate and Bits) per voice.
//!
//! The grit is chosen, not accidental: every jump (the pulse's edges, the triangle's
//! stairs, the noise's clocks, a sync reset, a ring flip) falls anywhere inside a
//! sample and is band-limited where it happens from a table (`dsp::bandlimit`), so with
//! the crusher off a high note stays clean and in tune. The voice runs 8 samples late.
//! The crusher works before the part's amp envelope, so a release fades smoothly (D68).
//! The part brings the amp envelope, velocity, level, pan, glide and pitch (D6).

use crate::dsp::bandlimit::{tables, Corrector, Tables};
use crate::dsp::{flush, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

pub const WAVES: &[&str] = &["Pulse", "Triangle", "Saw", "Noise"];
pub const DUTIES: &[&str] = &["12.5 %", "25 %", "50 %", "75 %", "Free"];
pub const NOISE_MODES: &[&str] = &["Long", "Short"];
pub const SWITCH: &[&str] = &["Off", "On"];
pub const ARPS: &[&str] = &["Off", "Octave", "Fifth", "Major", "Minor", "Maj7", "Min7", "Sus4", "Dim", "Oct up-down"];

/// Wave indices.
const PULSE: usize = 0;
const TRIANGLE: usize = 1;
const SAW: usize = 2;
const NOISE: usize = 3;
const FREE: usize = 4;
const DUTY: [f32; 4] = [0.125, 0.25, 0.5, 0.75];

/// The arpeggios' steps (semitones), one row per Arp choice after Off.
const PATTERNS: [&[f32]; 9] = [
    &[0.0, 12.0],
    &[0.0, 7.0],
    &[0.0, 4.0, 7.0],
    &[0.0, 3.0, 7.0],
    &[0.0, 4.0, 7.0, 11.0],
    &[0.0, 3.0, 7.0, 10.0],
    &[0.0, 5.0, 7.0],
    &[0.0, 3.0, 6.0],
    &[0.0, 12.0, 24.0, 12.0],
];

/// The triangle's stairs a cycle, its levels, and the noise's clocks a cycle.
const STAIRS: usize = 32;
const NOISE_CLOCKS: f32 = 8.0;
/// The shift register's seed (all ones) and the second tap of each mode.
const SEED: u16 = 0x7fff;
const TAPS_LONG: u16 = 1;
const TAPS_SHORT: u16 = 6;
/// The fastest phase step (cycles a sample).
const MAX_STEP: f32 = 0.45;
/// The sweep: an exponential of this many time constants, lowered to end at 0.
const SWEEP_CURVE: f32 = 2.0;
/// The mix into the crusher (a 12.5 % pulse peaks just under 1), and the output level.
const IN: f32 = 0.55;
/// Each wave's gain into the crusher, so a 25 % pulse, the triangle and the saw peak
/// alike and the noise a little under.
const GAIN: [f32; 4] = [1.0, 1.5, 1.5, 1.2];
const OUT: f32 = 0.85;
const DC_HZ: f32 = 3.0;
/// Rate at or above this is off.
const RATE_OFF: f32 = 47_999.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const WAVE: usize = 0;
    pub const DUTY: usize = 1;
    pub const NOISE: usize = 2;
    pub const RING: usize = 3;
    pub const SYNC: usize = 4;
    pub const MODPITCH: usize = 5;
    pub const ARP: usize = 6;
    pub const ARPRATE: usize = 7;
    pub const SWEEP: usize = 8;
    pub const SWEEPTIME: usize = 9;
    pub const DETUNE: usize = 10;
    pub const BITS: usize = 11;
    pub const RATE: usize = 12;
    pub const WIDTH: usize = 13;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "chip",
    name: "Pixel",
    blurb: "An 8-bit sound chip: stepped pulse, triangle and noise, ring and sync, fast arpeggios and sweeps",
    macros: &[
        MacroSpec::new("wave", "Wave", (0.0, 3.0, 0.0), "", MacroScale::Choice(WAVES)).with_blurb("The main oscillator's wave"),
        MacroSpec::new("duty", "Duty", (0.0, 4.0, 1.0), "", MacroScale::Choice(DUTIES)).with_blurb("The pulse's width: thin and nasal to hollow, or Free for the Width knob"),
        MacroSpec::new("noisemode", "Noise", (0.0, 1.0, 0.0), "", MacroScale::Choice(NOISE_MODES)).with_blurb("Hiss, or a short metallic loop"),
        MacroSpec::new("ring", "Ring", (0.0, 1.0, 0.0), "", MacroScale::Choice(SWITCH)).with_blurb("Multiplies the wave by the mod oscillator: bell-like and clangy"),
        MacroSpec::new("sync", "Sync", (0.0, 1.0, 0.0), "", MacroScale::Choice(SWITCH)).with_blurb("Locks the wave to the note and lets Mod pitch tear its timbre"),
        MacroSpec::new("modpitch", "Mod pitch", (-24.0, 24.0, 7.0), "st", MacroScale::Linear).with_blurb("The mod oscillator's pitch (Ring) or the synced wave's pitch (Sync)"),
        MacroSpec::new("arp", "Arp", (0.0, 9.0, 0.0), "", MacroScale::Choice(ARPS)).with_blurb("Plays a chord as a fast arpeggio on one note"),
        MacroSpec::new("arprate", "Arp rate", (5.0, 60.0, 50.0), "Hz", MacroScale::Log).with_blurb("Arpeggio steps a second"),
        MacroSpec::new("sweep", "Sweep", (-48.0, 48.0, 0.0), "st", MacroScale::Linear).with_blurb("A pitch offset at note start that slides back to the note"),
        MacroSpec::new("sweeptime", "Sweep time", (0.005, 2.0, 0.15), "s", MacroScale::Log).with_blurb("How long the sweep takes"),
        MacroSpec::new("detune", "Detune", (0.0, 50.0, 0.0), "ct", MacroScale::Linear).with_blurb("Adds a second copy this many cents up: fatter, chorused"),
        MacroSpec::new("bits", "Bits", (2.0, 16.0, 8.0), "", MacroScale::Int).with_blurb("Output resolution: 16 is clean, 4 is crunchy"),
        MacroSpec::new("rate", "Rate", (1000.0, 48_000.0, 48_000.0), "Hz", MacroScale::Log).with_blurb("Sample-and-hold rate: lower is grittier; the top is off"),
        MacroSpec::new("width", "Width", (0.05, 0.95, 0.5), "", MacroScale::Linear).with_blurb("The pulse's width when Duty is Free: route an LFO here for PWM"),
    ],
};

/// The triangle's value on stair `s` (0..32): 15 down to 0, then 0 up to 15, on 16
/// levels spanning -1..1.
#[inline]
fn stair(s: usize) -> f32 {
    let s = s % STAIRS;
    let level = if s < STAIRS / 2 { 15 - s } else { s - STAIRS / 2 };
    level as f32 / 7.5 - 1.0
}

/// The sign of the mod oscillator (a 50 % pulse) at phase `q`.
#[inline]
fn sign(q: f32) -> f32 {
    if q - q.floor() < 0.5 { 1.0 } else { -1.0 }
}

/// What one render call holds fixed for the waves.
#[derive(Clone, Copy)]
struct Shape {
    wave: usize,
    ring: bool,
    sync: bool,
    taps: u16,
}

/// One copy of the oscillator pair: the main and mod phases (cycles) and the noise.
#[derive(Clone, Copy, Debug)]
struct Osc {
    p: f32,
    q: f32,
    lfsr: u16,
    /// The pulse width at the last sample: the falling edge moves when Width does.
    pw: f32,
}

impl Default for Osc {
    fn default() -> Self {
        Self { p: 0.0, q: 0.0, lfsr: SEED, pw: 0.25 }
    }
}

impl Osc {
    #[inline]
    fn noise(&self) -> f32 {
        if self.lfsr & 1 == 1 { 1.0 } else { -1.0 }
    }

    #[inline]
    fn clock(&mut self, taps: u16) {
        let fb = (self.lfsr ^ (self.lfsr >> taps)) & 1;
        self.lfsr = (self.lfsr >> 1) | (fb << 14);
    }

    /// The main wave's value at phase `p`: in 0..1, or, taken from below (`left`), in
    /// 0 (excluded) ..=1.
    #[inline]
    fn wave(&self, sh: Shape, pw: f32, p: f32, left: bool) -> f32 {
        match sh.wave {
            PULSE => {
                let high = if left { p <= pw } else { p < pw };
                (if high { 1.0 } else { -1.0 }) - (2.0 * pw - 1.0)
            }
            TRIANGLE => {
                let x = p * STAIRS as f32;
                let s = if left { (x.ceil() as usize).max(1) - 1 } else { x as usize };
                stair(s.min(STAIRS - 1))
            }
            SAW => 2.0 * p - 1.0,
            _ => self.noise(),
        }
    }

    /// The mean of a synced wave over one cycle of the mod oscillator, whose wave runs
    /// `r` of its own cycles a cycle: every whole cycle averages 0, so it's the part
    /// cycle it ends on. Taken off, the offset doesn't thump under the amp envelope as
    /// Mod pitch moves.
    #[inline]
    fn sync_offset(&self, sh: Shape, pw: f32, r: f32) -> f32 {
        let f = r - r.floor();
        let area = match sh.wave {
            PULSE => {
                let c = 1.0 - 2.0 * pw;
                if f < pw { f * (1.0 + c) } else { pw * (1.0 + c) + (f - pw) * (c - 1.0) }
            }
            TRIANGLE => {
                let x = f * STAIRS as f32;
                let whole = x as usize;
                ((0..whole).map(stair).sum::<f32>() + (x - whole as f32) * stair(whole)) / STAIRS as f32
            }
            SAW => f * f - f,
            _ => 0.0,
        };
        area / r.max(1e-3)
    }

    /// Band-limits the main wave's corners crossed from phase `p0` (excluded) to `p1`
    /// (unwrapped, `p1 - p0` under 1; included unless `open`), `p1` being reached `end`
    /// samples before the sample being made. The pulse width moves from `pw.0` to `pw.1`
    /// meanwhile, so its falling edge is found against the moving width (it can pass
    /// the phase either way). `ring(x)` is the mod oscillator's sign `x` samples before
    /// it. The noise clocks here.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn corners(&mut self, bl: &mut Corrector, t: &Tables, sh: Shape, pw: (f32, f32), p0: f32, p1: f32, dt: f32, end: f32, open: bool, w: f32, ring: &dyn Fn(f32) -> f32) {
        let x_at = |c: f32| end + (p1 - c) / dt;
        let crossed = |c: f32| p0 < c && (c < p1 || (c == p1 && !open));
        match sh.wave {
            PULSE => {
                if crossed(1.0) {
                    let x = x_at(1.0);
                    bl.step(t, x, 2.0 * w * ring(x));
                }
                // the falling edge, in the phase less the width
                let (r0, r1) = (p0 - pw.0, p1 - pw.1);
                let span = (p1 - p0) / dt;
                for o in [0.0, 1.0] {
                    let down = r0 < o && (o < r1 || (o == r1 && !open));
                    let up = r1 < o && o <= r0;
                    if down || up {
                        let x = end + (r1 - o) / (r1 - r0) * span;
                        bl.step(t, x, w * if down { -2.0 } else { 2.0 } * ring(x));
                    }
                }
            }
            SAW => {
                if crossed(1.0) {
                    let x = x_at(1.0);
                    bl.step(t, x, -2.0 * w * ring(x));
                }
            }
            TRIANGLE | NOISE => {
                let n = if sh.wave == TRIANGLE { STAIRS as f32 } else { NOISE_CLOCKS };
                let mut k = (p0 * n).floor() + 1.0;
                loop {
                    let c = k / n;
                    if !crossed(c) {
                        break;
                    }
                    let x = x_at(c);
                    let h = if sh.wave == TRIANGLE {
                        let s = k as usize;
                        stair(s) - stair(s + STAIRS - 1)
                    } else {
                        let before = self.noise();
                        self.clock(sh.taps);
                        self.noise() - before
                    };
                    if h != 0.0 {
                        bl.step(t, x, w * h * ring(x));
                    }
                    k += 1.0;
                }
            }
            _ => {}
        }
    }

    /// One sample on: every jump band-limited into `bl` (weighted by `w`), the naive
    /// value returned. `dt` is the main phase's step and `dq` the mod's.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn tick(&mut self, bl: &mut Corrector, t: &Tables, sh: Shape, pw: f32, dt: f32, dq: f32, w: f32) -> f32 {
        let q1 = self.q + dq;
        // the mod's sign `x` samples before this sample (it has no reset of its own)
        let ring_at = |x: f32| if sh.ring { sign(q1 - dq * x) } else { 1.0 };
        let wrapped = q1 >= 1.0;
        if sh.sync && wrapped {
            // the main phase resets where the mod wraps: up to there, the jump, and on
            let x = ((q1 - 1.0) / dq).min(0.999_999);
            let reach = self.p + dt * (1.0 - x);
            self.corners(bl, t, sh, (self.pw, pw), self.p, reach, dt, x, true, w, &ring_at);
            let at = reach - (reach.ceil() - 1.0);
            // the ring's sign flips at the same moment (-1 to +1)
            let before = self.wave(sh, pw, at, true) * if sh.ring { -1.0 } else { 1.0 };
            let after = self.wave(sh, pw, 0.0, false);
            bl.step(t, x, w * (after - before));
            if sh.ring && sh.wave == SAW {
                bl.ramp(t, x, w * 4.0 * dt);
            }
            let p1 = dt * x;
            self.corners(bl, t, sh, (pw, pw), 0.0, p1, dt, 0.0, false, w, &ring_at);
            self.p = p1;
        } else {
            let p1 = self.p + dt;
            self.corners(bl, t, sh, (self.pw, pw), self.p, p1, dt, 0.0, false, w, &ring_at);
            self.p = p1 - p1.floor();
        }
        if sh.ring {
            // the mod's own edges flip the wave: at its middle (+1 to -1) and, without
            // sync, at its wrap (-1 to +1)
            let edges = [(0.5, -2.0), (1.0, 2.0), (1.5, -2.0)];
            for (c, ds) in edges {
                if self.q < c && c <= q1 && !(sh.sync && c == 1.0) {
                    let x = (q1 - c) / dq;
                    // the main phase at that moment, counting any reset after it
                    let mut p = self.p - dt * x;
                    p -= p.floor();
                    bl.step(t, x, w * ds * self.wave(sh, pw, p, false));
                    if sh.wave == SAW {
                        bl.ramp(t, x, w * ds * 2.0 * dt);
                    }
                }
            }
        }
        self.q = q1 - q1.floor();
        self.pw = pw;
        self.wave(sh, pw, self.p, false) * if sh.ring { sign(self.q) } else { 1.0 }
    }
}

/// The controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// The note's phase step (cycles a sample), before the arpeggio and sweep.
    dt: f32,
    /// 2^(Mod pitch / 12) and 2^(Detune / 1200).
    mod_ratio: f32,
    detune: f32,
    width: f32,
}

#[derive(Clone, Debug, Default)]
struct Voice {
    osc: [Osc; 2],
    /// The second copy runs from the first moment Detune is above 0 until the next note
    /// (it starts as an exact copy, so turning it on is silent).
    doubled: bool,
    bl: Corrector,
    /// The naive mix of the last sample, for a note that starts on a sounding voice.
    last: f32,
    /// Samples since the note began, the arpeggio's step and the samples into it.
    age: f32,
    arp_step: usize,
    arp_time: f32,
    /// Sweep, in semitones, fixed at the note.
    sweep: f32,
    dc: (f32, f32),
    /// The sample-and-hold: its phase and the value held.
    hold: f32,
    held: f32,
    restart: bool,
    sounding: bool,
    clock_end: u64,
    ramp: Ramp,
}

pub struct Pixel {
    sample_rate: f32,
    tables: &'static Tables,
    voices: Vec<Voice>,
}

impl Default for Pixel {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, tables: tables(), voices: Vec::new() }
    }
}

fn choice(ctx: &VoiceCtx, i: usize, n: usize) -> usize {
    (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1)
}

impl Pixel {
    fn ramp(&self, ctx: &VoiceCtx) -> Ramp {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let duty = choice(ctx, m::DUTY, DUTIES.len());
        Ramp {
            dt: note_hz(ctx.note) / self.sample_rate,
            mod_ratio: (mac(m::MODPITCH) / 12.0).exp2(),
            detune: (mac(m::DETUNE) / 1200.0).exp2(),
            width: if duty == FREE { mac(m::WIDTH) } else { DUTY[duty] },
        }
    }
}

impl Instrument for Pixel {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tables = tables();
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let ramp = self.ramp(ctx);
        let sweep = INFO.macros[m::SWEEP].map(ctx.macros[m::SWEEP]);
        let v = &mut self.voices[voice];
        // a voice rendered right up to this note was sounding: it jumps from where it
        // was. Otherwise it starts from silence (its old state is stale)
        v.sounding = v.clock_end == ctx.clock;
        if !v.sounding {
            v.bl.reset();
            v.dc = (0.0, 0.0);
            v.last = 0.0;
        }
        v.restart = true;
        v.osc = [Osc::default(); 2];
        v.doubled = false;
        v.age = 0.0;
        v.arp_step = 0;
        v.arp_time = 0.0;
        v.sweep = sweep;
        v.hold = 1.0;
        v.ramp = ramp;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let on = |i: usize| choice(ctx, i, 2) == 1;
        let sh = Shape {
            wave: choice(ctx, m::WAVE, WAVES.len()),
            ring: on(m::RING),
            sync: on(m::SYNC),
            taps: if choice(ctx, m::NOISE, 2) == 1 { TAPS_SHORT } else { TAPS_LONG },
        };
        let arp = choice(ctx, m::ARP, ARPS.len());
        let pattern: &[f32] = if arp == 0 { &[0.0] } else { PATTERNS[arp - 1] };
        let arp_len = sr / mac(m::ARPRATE);
        let sweep_len = mac(m::SWEEPTIME) * sr;
        let floor = (-SWEEP_CURVE).exp();
        let bits = mac(m::BITS).round();
        let steps = if bits >= 16.0 { 0.0 } else { (bits - 1.0).exp2() - 1.0 };
        let rate = mac(m::RATE);
        let hold_step = if rate >= RATE_OFF { 1.0 } else { rate / sr };
        let dc = (-TAU * DC_HZ / sr).exp();
        let to = self.ramp(ctx);
        let tb = self.tables;
        let v = &mut self.voices[voice];
        let from = v.ramp;
        v.ramp = to;
        if !v.doubled && (from.detune > 1.0 || to.detune > 1.0) {
            v.doubled = true;
            v.osc[1] = v.osc[0];
        }
        let copies = if v.doubled { 2 } else { 1 };
        let w = 1.0 / copies as f32;
        let step = 1.0 / l.len().max(1) as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let k = |x: f32, y: f32| x + (y - x) * t;
            // the pitch: the note, the arpeggio's step and the sweep
            let mut semis = pattern[v.arp_step % pattern.len()];
            if v.sweep != 0.0 && v.age < sweep_len {
                let u = v.age / sweep_len;
                semis += v.sweep * ((-SWEEP_CURVE * u).exp() - floor) / (1.0 - floor);
            }
            let dt = k(from.dt, to.dt) * if semis == 0.0 { 1.0 } else { (semis / 12.0).exp2() };
            let ratio = k(from.mod_ratio, to.mod_ratio);
            let detune = k(from.detune, to.detune);
            let pw = k(from.width, to.width);
            let mut naive = 0.0;
            if v.restart {
                // the note starts halfway to this sample: the waves jump to phase 0
                // there, from where the old note was or from silence, band-limited
                v.restart = false;
                let (dp, dq) = if sh.sync { ((dt * ratio).min(MAX_STEP), dt.min(MAX_STEP)) } else { (dt.min(MAX_STEP), (dt * ratio).min(MAX_STEP)) };
                let o = &mut v.osc[0];
                let offset = if sh.sync && !sh.ring { o.sync_offset(sh, pw, dp / dq) } else { 0.0 };
                let start = o.wave(sh, pw, 0.0, false) * if sh.ring { sign(0.0) } else { 1.0 } - offset;
                v.bl.step(tb, 0.5, start - v.last);
                // the half sample after it, with any corner it holds
                let ring_at = |x: f32| if sh.ring { sign(0.5 * dq - dq * x) } else { 1.0 };
                o.corners(&mut v.bl, tb, sh, (pw, pw), 0.0, 0.5 * dp, dp, 0.0, false, 1.0, &ring_at);
                o.p = 0.5 * dp;
                o.pw = pw;
                o.q = 0.5 * dq;
                let now = o.wave(sh, pw, o.p, false) * if sh.ring { sign(o.q) } else { 1.0 } - offset;
                v.osc[1] = v.osc[0];
                naive = v.bl.push(now);
                v.last = now;
            } else {
                for c in 0..copies {
                    let base = if c == 1 { dt * detune } else { dt };
                    let (dp, dq) = if sh.sync { ((base * ratio).min(MAX_STEP), base.min(MAX_STEP)) } else { (base.min(MAX_STEP), (base * ratio).min(MAX_STEP)) };
                    let mut y = v.osc[c].tick(&mut v.bl, tb, sh, pw, dp, dq, w);
                    if sh.sync && !sh.ring {
                        y -= v.osc[c].sync_offset(sh, pw, dp / dq);
                    }
                    naive += w * y;
                }
                v.last = naive;
                naive = v.bl.push(naive);
            }
            // the arpeggio and sweep move on
            v.age += 1.0;
            v.arp_time += 1.0;
            if v.arp_time >= arp_len {
                v.arp_time -= arp_len;
                v.arp_step = (v.arp_step + 1) % pattern.len().max(1);
            }
            let y = naive - v.dc.0 + dc * v.dc.1;
            v.dc = (naive, flush(y));
            // the crusher: hold at Rate, then Bits
            let x = IN * GAIN[sh.wave] * y;
            v.hold += hold_step;
            if v.hold >= 1.0 {
                v.hold -= v.hold.floor();
                v.held = x;
            }
            let x = if steps > 0.0 { (v.held.clamp(-1.0, 1.0) * steps).round() / steps } else { v.held };
            let out = OUT * soft_limit(x);
            *a = out;
            *b = out;
        }
        v.bl.settle();
        v.clock_end = ctx.clock + l.len() as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_triangle_has_sixteen_levels_down_and_up() {
        let levels: Vec<f32> = (0..STAIRS).map(stair).collect();
        assert_eq!(levels[0], 1.0);
        assert_eq!(levels[15], -1.0);
        assert_eq!(levels[16], -1.0);
        assert_eq!(levels[31], 1.0);
        let mut distinct = levels.clone();
        distinct.sort_by(f32::total_cmp);
        distinct.dedup();
        assert_eq!(distinct.len(), 16);
    }

    #[test]
    fn the_shift_register_loops_at_its_two_lengths() {
        for (taps, period) in [(TAPS_LONG, 32_767), (TAPS_SHORT, 93)] {
            let mut o = Osc::default();
            let mut n = 0;
            loop {
                o.clock(taps);
                n += 1;
                if o.lfsr == SEED {
                    break;
                }
            }
            assert_eq!(n, period);
        }
    }
}
