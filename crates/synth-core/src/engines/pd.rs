//! Kink: mid-1980s phase distortion. Each of two lines reads a cosine through a bent
//! phase: Saw, Square, Pulse, Double and Saw-pulse bend it with a piecewise-linear
//! transfer, and Reso 1–3 play a cosine at m × f0 under a saw, triangle or trapezoid
//! window, m rising with the bend like a resonant filter's peak. DCW sets how far
//! everything bends; one ADSR (the DCW envelope) moves both lines' DCW over the note.
//! A line can alternate two waves cycle by cycle; line 2 has an interval (octaves and
//! fifths, D57) and a fine detune; Ring blends the lines toward their product.
//!
//! Antialiasing: no knee is narrower than two samples, the resonant cosine stays under
//! 0.45 × the sample rate, and the windows' step at each cycle start gets a polyBLEP.
//! A 10 Hz DC blocker (the resonant waves aren't zero-mean), then `soft_limit`.

use crate::dsp::blep::blep;
use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::envelope::{Adsr, Envelope};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

pub const WAVES: &[&str] = &["Saw", "Square", "Pulse", "Double", "Saw-pulse", "Reso 1", "Reso 2", "Reso 3"];
const ALT_WAVES: &[&str] = &["None", "Saw", "Square", "Pulse", "Double", "Saw-pulse", "Reso 1", "Reso 2", "Reso 3"];
/// Line 2's interval, as offered, and in semitones.
const INTERVALS: &[&str] = &["-1 oct", "0", "+5th", "+1 oct", "+1 oct 5th"];
const INTERVAL_ST: [f32; 5] = [-12.0, 0.0, 7.0, 12.0, 19.0];
/// The narrowest knee, in samples at the current pitch.
const KNEE_SAMPLES: f32 = 2.0;
/// The knee at full bend, in cycles (before the two-sample limit): about 250 harmonics.
const KNEE_FULL: f32 = 0.004;

/// The knee width for bend `d`: half a cycle at 0, narrowing exponentially to
/// `KNEE_FULL` at 1, so the harmonics added (about 1 / knee) grow evenly along DCW
/// instead of all arriving at its very top (D57).
fn bend(d: f32) -> f32 {
    0.5 * (KNEE_FULL / 0.5).powf(d)
}

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
pub mod m {
    pub const WAVE1: usize = 0;
    pub const WAVE1B: usize = 1;
    pub const DCW1: usize = 2;
    pub const WAVE2: usize = 3;
    pub const WAVE2B: usize = 4;
    pub const DCW2: usize = 5;
    pub const MIX: usize = 6;
    pub const INTERVAL: usize = 7;
    pub const DETUNE: usize = 8;
    pub const RING: usize = 9;
    pub const DATTACK: usize = 10;
    pub const DDECAY: usize = 11;
    pub const DSUSTAIN: usize = 12;
    pub const DRELEASE: usize = 13;
    pub const DCWKEY: usize = 14;
    pub const VELDCW: usize = 15;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "pd",
    name: "Kink",
    blurb: "Phase distortion: bent cosines and resonant waves that open and close like a filter, on two lines",
    macros: &[
        MacroSpec::new("wave1", "Wave 1", (0.0, 7.0, 0.0), "", MacroScale::Choice(WAVES)).with_blurb("Line 1's waveform"),
        MacroSpec::new("wave1b", "Wave 1b", (0.0, 8.0, 0.0), "", MacroScale::Choice(ALT_WAVES)).with_blurb("A second wave line 1 plays on every other cycle: a sub-octave colour"),
        MacroSpec::new("dcw1", "DCW 1", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How far line 1's wave is bent: a sine at 0, the full shape at 100%"),
        MacroSpec::new("wave2", "Wave 2", (0.0, 7.0, 1.0), "", MacroScale::Choice(WAVES)).with_blurb("Line 2's waveform"),
        MacroSpec::new("wave2b", "Wave 2b", (0.0, 8.0, 0.0), "", MacroScale::Choice(ALT_WAVES)).with_blurb("Line 2's alternate wave, on every other cycle"),
        MacroSpec::new("dcw2", "DCW 2", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How far line 2's wave is bent"),
        MacroSpec::new("mix", "Lines", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Line 1 alone (0), both (50%), line 2 alone (100%)"),
        MacroSpec::new("interval", "Interval 2", (0.0, 4.0, 1.0), "", MacroScale::Choice(INTERVALS)).with_blurb("Line 2 an octave down, at the note, a fifth up, an octave up, or an octave and a fifth up"),
        MacroSpec::new("detune", "Detune", (-50.0, 50.0, 0.0), "ct", MacroScale::Linear).with_blurb("Line 2's fine tuning: thickness and beating"),
        MacroSpec::new("ring", "Ring", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Blends the lines toward line 1 × line 2: metallic"),
        MacroSpec::new("dattack", "DCW attack", (0.001, 5.0, 0.001), "s", MacroScale::Log).with_blurb("How fast the bend opens at note start"),
        MacroSpec::new("ddecay", "DCW decay", (0.01, 10.0, 0.5), "s", MacroScale::Log).with_blurb("How fast the bend falls to the sustain"),
        MacroSpec::new("dsustain", "DCW sustain", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("The bend held while the key is down"),
        MacroSpec::new("drelease", "DCW release", (0.01, 5.0, 0.3), "s", MacroScale::Log).with_blurb("How fast the bend closes after key-up"),
        MacroSpec::new("dcwkey", "DCW key", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("High notes get less bend, so they stay sweet"),
        MacroSpec::new("veldcw", "Vel DCW", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Velocity to DCW: harder notes bend further, brighter"),
    ],
};

/// A waveform: the five bent cosines and the three resonant ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    Saw,
    Square,
    Pulse,
    Double,
    SawPulse,
    Reso1,
    Reso2,
    Reso3,
}

impl Wave {
    pub fn from_index(i: usize) -> Self {
        [Wave::Saw, Wave::Square, Wave::Pulse, Wave::Double, Wave::SawPulse, Wave::Reso1, Wave::Reso2, Wave::Reso3][i.min(7)]
    }
}

/// Saw: the cosine's first half squeezed into `[0, k]`, the second stretched after it.
fn saw_phase(p: f32, k: f32) -> f32 {
    if p < k { 0.5 * p / k } else { 0.5 + 0.5 * (p - k) / (1.0 - k) }
}

/// Pulse: the whole cosine squeezed into `[0, w]`, then held at its top.
fn pulse_phase(p: f32, w: f32) -> f32 {
    if p < w { p / w } else { 1.0 }
}

/// The bent phase φ′ of a non-resonant wave at phase `p` and bend `d` (0..1), its knee
/// kept at least `min_knee` wide. The identity at `d = 0`.
pub fn transfer(wave: Wave, p: f32, d: f32, min_knee: f32) -> f32 {
    let d = d.clamp(0.0, 1.0);
    let knee = |k: f32| k.max(min_knee).min(0.5);
    match wave {
        Wave::Saw => saw_phase(p, knee(bend(d))),
        Wave::Square => {
            // each half: the half-cosine squeezed into its start, then held flat
            let k = knee(bend(d));
            let (half, q) = if p < 0.5 { (0.0, p) } else { (0.5, p - 0.5) };
            half + if q < k { 0.5 * q / k } else { 0.5 }
        }
        Wave::Pulse => pulse_phase(p, (2.0 * bend(d)).max(min_knee)),
        Wave::Double => {
            // toward 2φ mod 1 (an octave up); cos is even about 0.5, so the jump in φ′ at
            // the middle leaves the output continuous
            let target = if p < 0.5 { 2.0 * p } else { 2.0 * p - 1.0 };
            (1.0 - d) * p + d * target
        }
        Wave::SawPulse => {
            // Saw for the first half-cycle, Pulse for the second (each over its half)
            let k = bend(d).max(2.0 * min_knee).min(0.5);
            if p < 0.5 {
                0.5 * saw_phase(2.0 * p, k)
            } else {
                0.5 + 0.5 * pulse_phase(2.0 * p - 1.0, (2.0 * bend(d)).max(2.0 * min_knee))
            }
        }
        _ => p,
    }
}

/// A resonant wave's window at phase `p`, and its jump at the cycle start (the value
/// at phase 0 minus the value just before 1).
fn window(wave: Wave, p: f32) -> (f32, f32) {
    match wave {
        Wave::Reso1 => (1.0 - p, 1.0),
        Wave::Reso2 => (1.0 - (2.0 * p - 1.0).abs(), 0.0),
        _ => ((2.0 * (1.0 - p)).min(1.0), 1.0),
    }
}

/// One sample of a wave at phase `p` (cycles), bend `d`, phase step `dt`.
#[inline]
fn sample(wave: Wave, p: f32, d: f32, dt: f32, reso_cap: f32) -> f32 {
    match wave {
        Wave::Reso1 | Wave::Reso2 | Wave::Reso3 => {
            // 16^d: the peak climbs evenly in pitch, from the fundamental to the 16th
            let mult = 16f32.powf(d).min(reso_cap).max(1.0);
            let (w, jump) = window(wave, p);
            let x = w * (TAU * mult * p).cos();
            // the window's step at the cycle start, smoothed (cos is 1 there)
            x + 0.5 * jump * blep(p, dt)
        }
        _ => (TAU * transfer(wave, p, d, KNEE_SAMPLES * dt)).cos(),
    }
}

#[derive(Clone, Copy, Debug)]
struct Line {
    phase: f32,
    /// Counts cycles, for the alternate wave.
    odd: bool,
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    lines: [Line; 2],
    env: Envelope,
    /// The DCW envelope's level at the end of the last call (ramped from).
    env_last: f32,
    /// The DC blocker's last input and output.
    dc: (f32, f32),
}

#[derive(Default)]
pub struct Kink {
    sample_rate: f32,
    voices: Vec<Voice>,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

fn adsr(ctx: &VoiceCtx) -> Adsr {
    Adsr { attack: mac(ctx, m::DATTACK), decay: mac(ctx, m::DDECAY), sustain: mac(ctx, m::DSUSTAIN), release: mac(ctx, m::DRELEASE) }
}

/// The DCW scale from velocity and key (the knobs and envelope multiply it).
fn scale(ctx: &VoiceCtx) -> f32 {
    let vd = mac(ctx, m::VELDCW);
    let vel = 1.0 - vd + vd * ctx.velocity;
    let key = 1.0 - mac(ctx, m::DCWKEY) * ((ctx.note - 48.0).max(0.0) / 60.0);
    (vel * key).clamp(0.0, 1.0)
}

impl Instrument for Kink {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let blank = Voice { lines: [Line { phase: 0.0, odd: false }; 2], env: Envelope::new(sample_rate), env_last: 0.0, dc: (0.0, 0.0) };
        self.voices = vec![blank; SLOTS];
    }

    fn start(&mut self, voice: usize, _ctx: &VoiceCtx) {
        let v = &mut self.voices[voice];
        v.lines = [Line { phase: 0.0, odd: false }; 2];
        v.env = Envelope::new(self.sample_rate);
        v.env.gate_on();
        v.env_last = 0.0;
        v.dc = (0.0, 0.0);
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].env.gate_off();
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        let (e0, e1) = (v.env_last, v.env.advance(&adsr(ctx), n as u32));
        v.env_last = e1;
        let s = scale(ctx);
        let dcw = [mac(ctx, m::DCW1) * s, mac(ctx, m::DCW2) * s];
        let waves = [
            (Wave::from_index(mac(ctx, m::WAVE1) as usize), mac(ctx, m::WAVE1B) as usize),
            (Wave::from_index(mac(ctx, m::WAVE2) as usize), mac(ctx, m::WAVE2B) as usize),
        ];
        let interval = INTERVAL_ST[(mac(ctx, m::INTERVAL).round() as usize).min(INTERVAL_ST.len() - 1)];
        let hz = [note_hz(ctx.note), note_hz(ctx.note + interval + mac(ctx, m::DETUNE) / 100.0)];
        let dt = [(hz[0] / sr).min(0.45), (hz[1] / sr).min(0.45)];
        let cap = [0.45 * sr / hz[0], 0.45 * sr / hz[1]];
        let (mix, ring) = (mac(ctx, m::MIX), mac(ctx, m::RING));
        let dc_k = 1.0 - TAU * 10.0 / sr;
        let step = 1.0 / n as f32;
        for i in 0..n {
            let env = e0 + (e1 - e0) * (i + 1) as f32 * step;
            let mut out = [0.0; 2];
            for (k, o) in out.iter_mut().enumerate() {
                let line = &mut v.lines[k];
                let (a, b) = waves[k];
                let wave = if b > 0 && line.odd { Wave::from_index(b - 1) } else { a };
                *o = sample(wave, line.phase, (dcw[k] * env).clamp(0.0, 1.0), dt[k], cap[k]);
                line.phase += dt[k];
                if line.phase >= 1.0 {
                    line.phase -= line.phase.floor();
                    line.odd = !line.odd;
                }
            }
            let sum = (1.0 - mix) * out[0] + mix * out[1];
            let x = (1.0 - ring) * sum + ring * out[0] * out[1];
            // 10 Hz DC blocker
            let y = x - v.dc.0 + dc_k * v.dc.1;
            v.dc = (x, y);
            let o = soft_limit(0.9 * y);
            l[i] = o;
            r[i] = o;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BENT: [Wave; 5] = [Wave::Saw, Wave::Square, Wave::Pulse, Wave::Double, Wave::SawPulse];

    #[test]
    fn every_transfer_runs_from_zero_to_one() {
        for w in BENT {
            for d in [0.0, 0.3, 0.7, 1.0] {
                assert!(transfer(w, 0.0, d, 0.01).abs() < 1e-6, "{w:?} at {d}: φ′(0) isn't 0");
                let end = transfer(w, 0.999_999, d, 0.01);
                assert!((end - 1.0).abs() < 1e-3, "{w:?} at {d}: φ′(1) is {end}");
            }
        }
    }

    #[test]
    fn every_bent_wave_is_continuous() {
        // in the output (cos of φ′): Double's φ′ jumps at the middle, its cosine doesn't
        for w in BENT {
            for d in [0.0, 0.3, 0.7, 1.0] {
                let mut last = (TAU * transfer(w, 0.0, d, 0.01)).cos();
                for i in 1..=200_000 {
                    let p = i as f32 / 200_000.0;
                    let x = (TAU * transfer(w, p.min(0.999_999), d, 0.01)).cos();
                    assert!((x - last).abs() < 0.02, "{w:?} at {d} jumps at {p}: {last} to {x}");
                    last = x;
                }
            }
        }
    }

    #[test]
    fn saw_square_and_pulse_are_the_identity_at_dcw_0() {
        for w in [Wave::Saw, Wave::Square, Wave::Pulse] {
            for i in 0..100 {
                let p = i as f32 / 100.0;
                assert!((transfer(w, p, 0.0, 0.01) - p).abs() < 1e-6, "{w:?} at phase {p}");
            }
        }
    }
}
