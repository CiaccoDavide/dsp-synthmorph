//! "Rip": hard sync. Each voice has a master oscillator at the note and a slave (Saw,
//! Pulse or Triangle) Sync semitones above it, whose phase resets every time the master
//! wraps. A sweep envelope (attack, then decay back to Sync) pushes the slave further at
//! the start of each note, so the bright peak slides down the harmonics while the pitch
//! stays put. Master, Ring (master × slave) and Sub (a square an octave down) mix in,
//! then a DC blocker, a key-tracked low-pass (Tone) and Drive.
//!
//! The resets fall anywhere inside a sample. Each one is band-limited where it happens,
//! the jump (and, for the triangle, the change of slope) smeared from a table over 16
//! samples (`dsp::bandlimit`), and so are the oscillators' own edges: the voice runs 8
//! samples late. No oversampling. The part brings the amp envelope,
//! velocity, level, pan, glide and pitch (D6); a legato move keeps the sweep where it is.

use crate::dsp::bandlimit::{tables, Corrector, Tables};
use crate::dsp::svf::{damping, Svf};
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

pub const WAVES: &[&str] = &["Saw", "Pulse", "Triangle"];
pub const MASTER_WAVES: &[&str] = &["Saw", "Pulse"];
/// Wave indices (Saw is 0, the fallback in every match).
const PULSE: usize = 1;
const TRIANGLE: usize = 2;

/// The slave's fastest phase step (cycles a sample).
const MAX_STEP: f32 = 0.45;
/// Tone follows the key by this power of the pitch ratio to middle C (50 %).
const TRACK: f32 = 0.5;
const TRACK_HZ: f32 = 261.6;
/// Drive: a gain of 1 to 4 into the limiter.
const DRIVE_MAX: f32 = 4.0;
/// The mix's level into the limiter, and the limiter's out (its ceiling is 2: OUT × 2
/// stays under full scale).
const IN: f32 = 1.0;
const OUT: f32 = 0.49;
const DC_HZ: f32 = 20.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const WAVE: usize = 0;
    pub const WIDTH: usize = 1;
    pub const SYNC: usize = 2;
    pub const SWEEP: usize = 3;
    pub const SATTACK: usize = 4;
    pub const SDECAY: usize = 5;
    pub const VELSWEEP: usize = 6;
    pub const MWAVE: usize = 7;
    pub const MASTER: usize = 8;
    pub const RING: usize = 9;
    pub const SUB: usize = 10;
    pub const TONE: usize = 11;
    pub const RESO: usize = 12;
    pub const DRIVE: usize = 13;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "sync",
    name: "Rip",
    blurb: "Hard-sync leads and basses: a slave oscillator reset by the master, swept by its own envelope, with ring mod",
    macros: &[
        MacroSpec::new("wave", "Wave", (0.0, 2.0, 0.0), "", MacroScale::Choice(WAVES)).with_blurb("The slave's wave: the one you hear"),
        MacroSpec::new("width", "Width", (0.05, 0.95, 0.5), "", MacroScale::Linear).with_blurb("The pulse's width"),
        MacroSpec::new("sync", "Sync", (0.0, 48.0, 12.0), "st", MacroScale::Linear).with_blurb("How far the slave sits above the master: where the peak sits in the harmonics"),
        MacroSpec::new("sweep", "Sweep", (-48.0, 48.0, 24.0), "st", MacroScale::Linear).with_blurb("How far the envelope pushes Sync at the start of a note"),
        MacroSpec::new("sattack", "Sweep attack", (0.001, 2.0, 0.001), "s", MacroScale::Log).with_blurb("How long the sweep takes to rise"),
        MacroSpec::new("sdecay", "Sweep decay", (0.01, 5.0, 0.4), "s", MacroScale::Log).with_blurb("How long it takes to fall back to Sync"),
        MacroSpec::new("velsweep", "Vel to sweep", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Harder notes sweep further"),
        MacroSpec::new("mwave", "Master wave", (0.0, 1.0, 0.0), "", MacroScale::Choice(MASTER_WAVES)).with_blurb("The master's wave, for Master and Ring"),
        MacroSpec::new("master", "Master", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("How much of the master oscillator you hear"),
        MacroSpec::new("ring", "Ring", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Master × slave: metallic, bell-like"),
        MacroSpec::new("sub", "Sub", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("A square an octave below, for bass weight"),
        MacroSpec::new("tone", "Tone", (200.0, 20_000.0, 8000.0), "Hz", MacroScale::Log).with_blurb("A low-pass that rounds off the top"),
        MacroSpec::new("reso", "Resonance", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("Emphasis at the Tone cutoff"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Saturation: fatter and louder, then gritty"),
    ],
};

/// The controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// The master's phase step (cycles a sample).
    dt: f32,
    sync: f32,
    /// Sweep, already scaled by velocity (semitones at the envelope's top).
    sweep: f32,
    width: f32,
    master: f32,
    ring: f32,
    sub: f32,
    tone_g: f32,
    k: f32,
    drive: f32,
}

#[derive(Clone, Debug, Default)]
struct Voice {
    /// The phases (cycles) and the band-limited outputs of the master, the slave and
    /// the sub.
    master: f32,
    slave: f32,
    sub: f32,
    bl_master: Corrector,
    bl_slave: Corrector,
    bl_sub: Corrector,
    /// The sweep envelope, and whether it is still rising.
    env: f32,
    rising: bool,
    /// Velocity's share of Sweep, fixed at the note.
    vel_scale: f32,
    dc: (f32, f32),
    tone: Svf,
    /// A note has just started: the phases jump to 0 at the next sample, from where the
    /// old note was (`sounding`) or from silence.
    restart: bool,
    sounding: bool,
    /// The part's clock where this voice's last render ended: a voice started right there
    /// was sounding.
    clock_end: u64,
    ramp: Ramp,
}

pub struct Rip {
    sample_rate: f32,
    tables: &'static Tables,
    voices: Vec<Voice>,
}

impl Default for Rip {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, tables: tables(), voices: Vec::new() }
    }
}

fn choice(ctx: &VoiceCtx, i: usize, n: usize) -> usize {
    (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1)
}

/// The slave's naive value at phase `p` (0..1).
#[inline]
fn value(wave: usize, p: f32, pw: f32) -> f32 {
    match wave {
        PULSE => (if p < pw { 1.0 } else { -1.0 }) - (2.0 * pw - 1.0),
        TRIANGLE => 1.0 - 4.0 * (p - 0.5).abs(),
        _ => 2.0 * p - 1.0,
    }
}

/// Band-limits every corner a wave passes going from phase `p0` (excluded) to `p1`
/// (unwrapped: up to 2; included unless `open`), where `p1` is reached `end` samples
/// before the sample being made.
#[inline]
#[allow(clippy::too_many_arguments)]
fn corners(bl: &mut Corrector, t: &Tables, wave: usize, pw: f32, p0: f32, p1: f32, dt: f32, end: f32, open: bool) {
    let mut add = |q: f32, jump: f32, slope: f32| {
        if p0 < q && (q < p1 || (q == p1 && !open)) {
            let x = end + (p1 - q) / dt;
            if slope != 0.0 {
                bl.ramp(t, x, slope);
            } else {
                bl.step(t, x, jump);
            }
        }
    };
    match wave {
        PULSE => {
            add(pw, -2.0, 0.0);
            add(1.0, 2.0, 0.0);
            add(1.0 + pw, -2.0, 0.0);
        }
        TRIANGLE => {
            add(0.5, 0.0, -8.0 * dt);
            add(1.0, 0.0, 8.0 * dt);
            add(1.5, 0.0, -8.0 * dt);
        }
        _ => add(1.0, -2.0, 0.0),
    }
}

/// A free-running oscillator one sample on: its corners band-limited, its naive value in.
#[inline]
fn run(bl: &mut Corrector, t: &Tables, wave: usize, pw: f32, phase: &mut f32, dt: f32) -> f32 {
    let p1 = *phase + dt;
    corners(bl, t, wave, pw, *phase, p1, dt, 0.0, false);
    *phase = p1 - p1.floor();
    bl.push(value(wave, *phase, pw))
}

impl Rip {
    fn ramp(&self, ctx: &VoiceCtx, vel_scale: f32) -> Ramp {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let hz = note_hz(ctx.note);
        let tone = (mac(m::TONE) * (hz / TRACK_HZ).powf(TRACK)).clamp(20.0, 0.45 * sr);
        Ramp {
            dt: (hz / sr).min(MAX_STEP),
            sync: mac(m::SYNC),
            sweep: mac(m::SWEEP) * vel_scale,
            width: mac(m::WIDTH),
            master: mac(m::MASTER),
            ring: mac(m::RING),
            sub: mac(m::SUB),
            tone_g: prewarp(tone, sr),
            k: damping(mac(m::RESO)),
            drive: 1.0 + (DRIVE_MAX - 1.0) * mac(m::DRIVE),
        }
    }
}

impl Instrument for Rip {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tables = tables();
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let vel = INFO.macros[m::VELSWEEP].map(ctx.macros[m::VELSWEEP]);
        let vel_scale = 1.0 - vel + vel * ctx.velocity;
        let ramp = self.ramp(ctx, vel_scale);
        let v = &mut self.voices[voice];
        // a voice rendered right up to this note was sounding: its waves jump from where
        // they are. Otherwise it starts from silence (its old state is stale)
        v.sounding = v.clock_end == ctx.clock;
        if !v.sounding {
            v.tone.reset();
            v.dc = (0.0, 0.0);
            v.bl_master.reset();
            v.bl_slave.reset();
            v.bl_sub.reset();
        }
        v.restart = true;
        v.env = 0.0;
        v.rising = true;
        v.vel_scale = vel_scale;
        v.ramp = ramp;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let wave = choice(ctx, m::WAVE, WAVES.len());
        let mwave = choice(ctx, m::MWAVE, MASTER_WAVES.len());
        let rise = 1.0 / (mac(m::SATTACK) * sr).max(1.0);
        // the decay reaches 5 % of the sweep after Sweep decay
        let fall = (-(20.0f32).ln() / (mac(m::SDECAY) * sr)).exp();
        let dc = (-TAU * DC_HZ / sr).exp();
        let vel_scale = self.voices[voice].vel_scale;
        let to = self.ramp(ctx, vel_scale);
        let v = &mut self.voices[voice];
        let from = v.ramp;
        v.ramp = to;
        let step = 1.0 / l.len().max(1) as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let k = |x: f32, y: f32| x + (y - x) * t;
            let dt = k(from.dt, to.dt);
            // the sweep envelope
            if v.rising {
                v.env += rise;
                if v.env >= 1.0 {
                    v.env = 1.0;
                    v.rising = false;
                }
            } else {
                v.env = flush(v.env * fall);
            }
            let semis = k(from.sync, to.sync) + k(from.sweep, to.sweep) * v.env;
            let sdt = (dt * (semis / 12.0).exp2()).clamp(1e-6, MAX_STEP);
            let pw = k(from.width, to.width);
            let tb = self.tables;
            let (slave, mst, sub);
            if v.restart {
                // the note starts halfway to this sample: every wave jumps to phase 0 there
                // (from silence, or from where the old note was), band-limited
                v.restart = false;
                let old = |wave: usize, p: f32, pw: f32| if v.sounding { value(wave, p, pw) } else { 0.0 };
                let jumps = (value(wave, 0.0, pw) - old(wave, v.slave, pw), value(mwave, 0.0, 0.5) - old(mwave, v.master, 0.5), value(PULSE, 0.0, 0.5) - old(PULSE, v.sub, 0.5));
                v.bl_slave.step(tb, 0.5, jumps.0);
                v.bl_master.step(tb, 0.5, jumps.1);
                v.bl_sub.step(tb, 0.5, jumps.2);
                v.slave = 0.5 * sdt;
                v.master = 0.5 * dt;
                v.sub = 0.25 * dt;
                slave = v.bl_slave.push(value(wave, v.slave, pw));
                mst = v.bl_master.push(value(mwave, v.master, 0.5));
                sub = v.bl_sub.push(value(PULSE, v.sub, 0.5));
            } else {
                // the slave, reset where the master wraps
                let next = v.master + dt;
                if next >= 1.0 {
                    let wrapped = next - 1.0;
                    let x = (wrapped / dt).min(0.999_999);
                    // the slave up to the reset: a corner exactly at the reset belongs to
                    // the reset (the wave is taken from below, so its jump is not missed)
                    let reach = v.slave + sdt * (1.0 - x);
                    corners(&mut v.bl_slave, tb, wave, pw, v.slave, reach, sdt, x, true);
                    let at = reach - (reach.ceil() - 1.0);
                    v.bl_slave.step(tb, x, value(wave, 0.0, pw) - value(wave, at, pw));
                    if wave == TRIANGLE {
                        let slope = if at < 0.5 { 4.0 * sdt } else { -4.0 * sdt };
                        v.bl_slave.ramp(tb, x, 4.0 * sdt - slope);
                    }
                    let p1 = sdt * x;
                    corners(&mut v.bl_slave, tb, wave, pw, 0.0, p1, sdt, 0.0, false);
                    v.slave = p1;
                } else {
                    let p1 = v.slave + sdt;
                    corners(&mut v.bl_slave, tb, wave, pw, v.slave, p1, sdt, 0.0, false);
                    v.slave = p1 - p1.floor();
                }
                slave = v.bl_slave.push(value(wave, v.slave, pw));
                mst = run(&mut v.bl_master, tb, mwave, 0.5, &mut v.master, dt);
                sub = run(&mut v.bl_sub, tb, PULSE, 0.5, &mut v.sub, 0.5 * dt);
            }
            let mix = slave + k(from.master, to.master) * mst + k(from.ring, to.ring) * mst * slave + k(from.sub, to.sub) * sub;
            let y = mix - v.dc.0 + dc * v.dc.1;
            v.dc = (mix, flush(y));
            let y = v.tone.tick_g(y, k(from.tone_g, to.tone_g), k(from.k, to.k)).lp;
            let y = OUT * soft_limit(IN * k(from.drive, to.drive) * y);
            *a = y;
            *b = y;
        }
        v.bl_master.settle();
        v.bl_slave.settle();
        v.bl_sub.settle();
        v.clock_end = ctx.clock + l.len() as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_naive_waves_span_minus_one_to_one() {
        assert_eq!(value(0, 0.0, 0.5), -1.0);
        assert_eq!(value(TRIANGLE, 0.5, 0.5), 1.0);
        assert_eq!(value(PULSE, 0.2, 0.5), 1.0);
    }
}
