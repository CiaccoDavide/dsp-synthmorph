//! Velvet: a 1970s divide-down string machine. Three registers per note, phase-locked
//! to one master phase as on the real machine (Violin: a bright 8′ saw; Viola: a nasal
//! 8′ pulse; Cello: a dark 16′ saw), a fixed two-peak Body, a Tone low-pass, and a
//! three-phase ensemble chorus per voice: one delay line read by three taps 120° apart,
//! each swept by a slow (0.6 Hz) and a fast (6.5 Hz) sine. On its own the machine is
//! completely static; all its movement comes from the ensemble (D55).

use crate::dsp::blep::{pulse, saw};
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{SQRT_2, TAU};

/// The ensemble's delay line, at most (seconds).
const DELAY_MAX: f32 = 0.015;
/// The taps' centre delay, and the slow and fast sweeps at Ensemble 1 (seconds).
const CENTRE: f32 = 0.006;
const SLOW_DEPTH: f32 = 0.0025;
const FAST_DEPTH: f32 = 0.0003;
/// The sweeps' rates at Speed 1 (Hz).
const SLOW_HZ: f32 = 0.6;
const FAST_HZ: f32 = 6.5;
/// The registers' fixed filters (Hz) and the Body peaks.
const SHELF_HZ: f32 = 3000.0;
const VIOLA_HZ: f32 = 1200.0;
const CELLO_CAP: f32 = 2000.0;
const BODY_HZ: [f32; 2] = [450.0, 2500.0];
/// The registers' sum is scaled by this, so all three at 1 stay near full scale.
const MIX: f32 = 0.6;
/// How far Ensemble 1 dips the dry signal, and the taps' gain.
const DRY_DIP: f32 = 0.4;
const WET: f32 = 0.5;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
pub mod m {
    pub const VIOLIN: usize = 0;
    pub const VIOLA: usize = 1;
    pub const CELLO: usize = 2;
    pub const TONE: usize = 3;
    pub const BODY: usize = 4;
    pub const ENSEMBLE: usize = 5;
    pub const SPEED: usize = 6;
    pub const WIDTH: usize = 7;
    pub const VELBRIGHT: usize = 8;
    pub const PW: usize = 9;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "strings",
    name: "Velvet",
    blurb: "A 1970s string machine: violin, viola and cello registers through a shimmering ensemble",
    macros: &[
        MacroSpec::new("violin", "Violin", (0.0, 1.0, 0.8), "%", MacroScale::Linear).with_blurb("The bright 8′ saw register"),
        MacroSpec::new("viola", "Viola", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("The nasal 8′ pulse register"),
        MacroSpec::new("cello", "Cello", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The dark 16′ register, an octave down"),
        MacroSpec::new("tone", "Tone", (500.0, 16_000.0, 7000.0), "Hz", MacroScale::Log).with_blurb("The output low-pass: dark to bright"),
        MacroSpec::new("body", "Body", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Two fixed formant peaks, for a string-section colour"),
        MacroSpec::new("ensemble", "Ensemble", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("The chorus's depth and mix: 0 is the raw, static machine"),
        MacroSpec::new("speed", "Speed", (0.25, 4.0, 1.0), "×", MacroScale::Log).with_blurb("Scales both chorus rates (0.6 Hz and 6.5 Hz at 1)"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.8), "%", MacroScale::Linear).with_blurb("How far apart the chorus taps sit in stereo"),
        MacroSpec::new("velbright", "Vel bright", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Velocity to brightness: harder notes open Tone (the original had no velocity)"),
        MacroSpec::new("pw", "Viola PW", (0.1, 0.5, 0.35), "%", MacroScale::Linear).with_blurb("The Viola pulse's width: route an LFO here for a PWM shimmer"),
    ],
};

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// The master phase at the 16′ rate, in cycles: the 8′ registers read it doubled.
    phase: f32,
    /// The ensemble's slow and fast sweep phases, in cycles.
    slow: f32,
    fast: f32,
    /// The delay line's write position.
    write: usize,
    shelf: Svf,
    viola: Svf,
    cello: Svf,
    body: [Svf; 2],
    tone: [Svf; 2],
    /// The values reached at the end of the last call, ramped from in the next.
    last: Ramped,
    running: bool,
}

/// The controls ramped across each call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramped {
    violin: f32,
    viola: f32,
    cello: f32,
    body: f32,
    /// Tone's prewarped gain.
    tone_g: f32,
    ensemble: f32,
    width: f32,
    pw: f32,
}

#[derive(Default)]
pub struct Velvet {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Every voice's delay line, `len` samples each, one after another.
    delay: Vec<f32>,
    len: usize,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

/// A start phase from the note: the real oscillators run all the time, so a repeated
/// note never starts the same way twice in a row, but the same phrase renders the same.
fn hashed_phase(note: f32, clock: u64) -> f32 {
    let mut x = (note.to_bits() as u64) ^ clock.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    (x & 0xFFFF) as f32 / 65536.0
}

impl Velvet {
    fn targets(&self, ctx: &VoiceCtx) -> Ramped {
        let sr = self.sample_rate;
        let bright = 2f32.powf(3.0 * mac(ctx, m::VELBRIGHT) * (ctx.velocity - 0.5));
        let tone = (mac(ctx, m::TONE) * bright).min(0.45 * sr);
        Ramped {
            violin: mac(ctx, m::VIOLIN),
            viola: mac(ctx, m::VIOLA),
            cello: mac(ctx, m::CELLO),
            body: mac(ctx, m::BODY),
            tone_g: prewarp(tone, sr),
            ensemble: mac(ctx, m::ENSEMBLE),
            width: mac(ctx, m::WIDTH),
            pw: mac(ctx, m::PW),
        }
    }
}

impl Instrument for Velvet {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        // room for the longest tap plus the interpolation's neighbour
        self.len = (DELAY_MAX * sample_rate).ceil() as usize + 4;
        self.delay = vec![0.0; SLOTS * self.len];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let last = self.targets(ctx);
        self.voices[voice] = Voice { phase: hashed_phase(ctx.note, ctx.clock), last, ..Voice::default() };
        self.delay[voice * self.len..(voice + 1) * self.len].fill(0.0);
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let to = self.targets(ctx);
        let len = self.len;
        let line = &mut self.delay[voice * len..(voice + 1) * len];
        let v = &mut self.voices[voice];
        let from = if v.running { v.last } else { to };
        v.running = true;
        v.last = to;
        let step = 1.0 / n as f32;
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;

        // pitch: the 16′ phase; the 8′ registers run at twice its rate
        let f8 = note_hz(ctx.note).min(0.45 * sr);
        let dt16 = 0.5 * f8 / sr;
        let dt8 = 2.0 * dt16;
        let g_shelf = prewarp(SHELF_HZ, sr);
        let g_viola = prewarp(VIOLA_HZ, sr);
        let g_cello = prewarp((6.0 * 0.5 * f8).clamp(150.0, CELLO_CAP), sr);
        let g_body = [prewarp(BODY_HZ[0], sr), prewarp(BODY_HZ[1], sr)];
        let speed = mac(ctx, m::SPEED);
        let (ds, df) = (SLOW_HZ * speed / sr, FAST_HZ * speed / sr);
        let (slow_d, fast_d, centre) = (SLOW_DEPTH * sr, FAST_DEPTH * sr, CENTRE * sr);

        for i in 0..n {
            let t = (i + 1) as f32 * step;
            let pw = lerp(from.pw, to.pw, t);
            // the registers
            let ph8 = {
                let p = 2.0 * v.phase;
                p - p.floor()
            };
            let violin = saw(ph8, dt8);
            let violin = violin + v.shelf.tick_g(violin, g_shelf, SQRT_2).hp;
            let viola = pulse(ph8, dt8, pw);
            let viola = 0.35 * viola + 1.4 * v.viola.tick_g(viola, g_viola, 0.7).bp;
            let cello = v.cello.tick_g(saw(v.phase, dt16), g_cello, SQRT_2).lp;
            v.phase += dt16;
            v.phase -= v.phase.floor();
            let dry = MIX * (lerp(from.violin, to.violin, t) * violin + lerp(from.viola, to.viola, t) * viola + lerp(from.cello, to.cello, t) * cello);
            // Body, then Tone
            let body = v.body[0].tick_g(dry, g_body[0], 0.5).bp + v.body[1].tick_g(dry, g_body[1], 0.5).bp;
            let x = dry + lerp(from.body, to.body, t) * 0.8 * body;
            // Tone: a 4-pole Butterworth low-pass (two sections)
            let g = lerp(from.tone_g, to.tone_g, t);
            let x = v.tone[0].tick_g(x, g, 0.765_367).lp;
            let x = v.tone[1].tick_g(x, g, 1.847_759).lp;

            // the ensemble: three taps 120° apart on one line
            line[v.write] = flush(x);
            let e = lerp(from.ensemble, to.ensemble, t);
            let mut taps = [0.0; 3];
            for (k, tap) in taps.iter_mut().enumerate() {
                let off = k as f32 / 3.0;
                let d = centre + e * (slow_d * (TAU * (v.slow + off)).sin() + fast_d * (TAU * (v.fast + off)).sin());
                let pos = v.write as f32 - d;
                let pos = if pos < 0.0 { pos + len as f32 } else { pos };
                let i0 = pos as usize % len;
                let frac = pos - pos.floor();
                let i1 = (i0 + 1) % len;
                *tap = line[i0] + (line[i1] - line[i0]) * frac;
            }
            v.write = (v.write + 1) % len;
            v.slow += ds;
            v.slow -= v.slow.floor();
            v.fast += df;
            v.fast -= v.fast.floor();
            // tap 1 left, tap 3 right, tap 2 both; Width narrows them to mono
            let w = lerp(from.width, to.width, t);
            let (a, b) = (0.5 * (1.0 + w), 0.5 * (1.0 - w));
            let wet_l = WET * (a * taps[0] + 0.7 * taps[1] + b * taps[2]);
            let wet_r = WET * (b * taps[0] + 0.7 * taps[1] + a * taps[2]);
            let dry_gain = 1.0 - DRY_DIP * e;
            l[i] = soft_limit(dry_gain * x + e * wet_l);
            r[i] = soft_limit(dry_gain * x + e * wet_r);
        }
    }
}
