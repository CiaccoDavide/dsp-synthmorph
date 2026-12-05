//! "Kit": an analog-style drum machine. The key picks the drum (the General MIDI drum
//! map, [`drum_for`]); each drum is a small synth with its own envelopes, so the part's
//! amp envelope is only a gate. Drums are one-shots: key-up is ignored, and once a
//! drum's envelopes are under -100 dB the engine reports the voice finished (D34).
//!
//! - **Kick:** a sine whose pitch falls from up to 4× (Kick punch) to Kick tune, a short
//!   click, and drive through a normalised `tanh`.
//! - **Snare and toms:** two sines with pitch drops; the snare adds band-passed noise
//!   (Snappy).
//! - **Hats and cymbal:** six polyBLEP squares at the classic non-harmonic ratios,
//!   through a band-pass and a steep high-pass (no aliased whistle, nothing low).
//! - **Clap:** three noise bursts 10 ms apart, the last one ringing on as the tail.
//! - **Cowbell:** two squares (540 and 800 Hz) through a band-pass.
//! - **Choke:** a closed hat's `start` sets every sounding open hat to a 20 ms decay.
//! - **Pitch:** the drum's pitch is fixed; bend and the Pitch destination move the tuned
//!   drums (kick, snare, toms) by `ctx.note - ctx.key` only.
//! - **Tone and Vel → tone:** brighter filters and noise, a deeper kick sweep and more
//!   click, for the whole kit and for harder hits.

use crate::dsp::svf::Svf;
use crate::dsp::{blep, flush, prewarp};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The drums, as the key map picks them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drum {
    #[default]
    Kick,
    Rim,
    Snare,
    Clap,
    TomLow,
    TomMid,
    TomHigh,
    ClosedHat,
    OpenHat,
    Cymbal,
    Cowbell,
}

/// The drum a key plays: the General MIDI drum map from 35 to 59 (its extra keys go
/// to the nearest drum of the same kind), repeated by octaves above and below, so every
/// key plays something and C is always a kick.
pub fn drum_for(key: u8) -> Drum {
    let mut k = key as i32;
    while k < 35 {
        k += 12;
    }
    while k > 59 {
        k -= 12;
    }
    match k {
        35 | 36 => Drum::Kick,
        37 => Drum::Rim,
        38 | 40 => Drum::Snare,
        39 => Drum::Clap,
        41 | 43 => Drum::TomLow,
        42 | 44 | 54 => Drum::ClosedHat,
        45 | 47 => Drum::TomMid,
        46 => Drum::OpenHat,
        48 | 50 => Drum::TomHigh,
        56 | 58 => Drum::Cowbell,
        _ => Drum::Cymbal, // 49, 51–53, 55, 57, 59: crash, ride, china, splash
    }
}

/// The hats' six squares (Hz at Hat tone 1).
const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
/// The toms' pitches (Hz at Tom tune 1) and their decays against Tom decay.
const TOMS: [f32; 3] = [80.0, 120.0, 165.0];
const TOM_DECAY: [f32; 3] = [1.2, 1.0, 0.85];
/// ln(1000): an envelope that falls 60 dB in `t` seconds multiplies by exp(-L60 / (t sr)).
const L60: f32 = 6.907_755;
/// A voice is finished once its envelopes are all under this (-100 dB).
const SILENT: f32 = 1e-5;
/// The choke's decay (to -60 dB).
const CHOKE: f32 = 0.02;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const KICKTUNE: usize = 0;
    pub const KICKDECAY: usize = 1;
    pub const KICKPUNCH: usize = 2;
    pub const KICKDRIVE: usize = 3;
    pub const SNARETUNE: usize = 4;
    pub const SNAPPY: usize = 5;
    pub const SNAREDECAY: usize = 6;
    pub const TOMTUNE: usize = 7;
    pub const TOMDECAY: usize = 8;
    pub const HATTONE: usize = 9;
    pub const CHDECAY: usize = 10;
    pub const OHDECAY: usize = 11;
    pub const CYMDECAY: usize = 12;
    pub const CLAPDECAY: usize = 13;
    pub const TONE: usize = 14;
    pub const VELAMT: usize = 15;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "drums",
    name: "Kit",
    blurb: "Analog-style drum machine: kick, snare, toms, hats, clap and cowbell, one per key",
    macros: &[
        MacroSpec::new("kicktune", "Kick tune", (30.0, 100.0, 50.0), "Hz", MacroScale::Log).with_blurb("The kick's pitch, once its sweep has settled"),
        MacroSpec::new("kickdecay", "Kick decay", (0.05, 3.0, 0.5), "s", MacroScale::Log).with_blurb("From a short punch to a long 808 boom"),
        MacroSpec::new("kickpunch", "Kick punch", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How far the kick's pitch sweeps down, and its click"),
        MacroSpec::new("kickdrive", "Kick drive", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Saturation on the kick"),
        MacroSpec::new("snaretune", "Snare tune", (120.0, 400.0, 180.0), "Hz", MacroScale::Log).with_blurb("The pitch of the snare's body"),
        MacroSpec::new("snappy", "Snappy", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How loud the snare's wires (the noise) are"),
        MacroSpec::new("snaredecay", "Snare decay", (0.05, 1.0, 0.2), "s", MacroScale::Log).with_blurb("How long the snare rings"),
        MacroSpec::new("tomtune", "Tom tune", (0.5, 2.0, 1.0), "×", MacroScale::Log).with_blurb("Tunes the three toms together"),
        MacroSpec::new("tomdecay", "Tom decay", (0.05, 2.0, 0.4), "s", MacroScale::Log).with_blurb("How long the toms ring"),
        MacroSpec::new("hattone", "Hat tone", (0.5, 2.0, 1.0), "×", MacroScale::Log).with_blurb("The metallic pitch of the hats and the cymbal"),
        MacroSpec::new("chdecay", "Closed hat", (0.01, 0.3, 0.05), "s", MacroScale::Log).with_blurb("How long the closed hat rings"),
        MacroSpec::new("ohdecay", "Open hat", (0.1, 2.0, 0.5), "s", MacroScale::Log).with_blurb("How long the open hat rings, until a closed hat cuts it"),
        MacroSpec::new("cymdecay", "Cymbal", (0.3, 5.0, 1.5), "s", MacroScale::Log).with_blurb("How long the cymbal rings"),
        MacroSpec::new("clapdecay", "Clap", (0.05, 1.0, 0.25), "s", MacroScale::Log).with_blurb("The length of the clap's tail"),
        MacroSpec::new("tone", "Tone", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The whole kit, from dark to bright"),
        MacroSpec::new("velamt", "Vel to tone", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Harder hits are brighter and punchier, not just louder"),
    ],
};

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    drum: Drum,
    /// Samples since the hit.
    t: u32,
    /// The filters' brightness (a frequency factor) and the punch, fixed at the hit.
    bright: f32,
    punch: f32,
    phase: [f32; 6],
    /// The main envelope, the pitch drop and the noise (or clap tail) envelope.
    amp: f32,
    pitch: f32,
    noise: f32,
    choked: bool,
    done: bool,
    f: [Svf; 3],
    rng: u32,
}

impl Voice {
    fn white(&mut self) -> f32 {
        // xorshift32
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

#[derive(Default)]
pub struct Drums {
    sample_rate: f32,
    voices: Vec<Voice>,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

/// The per-sample factor of an envelope falling 60 dB in `secs`.
fn fall(secs: f32, sr: f32) -> f32 {
    (-L60 / (secs.max(1e-3) * sr)).exp()
}

impl Instrument for Drums {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = (0..SLOTS).map(|i| Voice { rng: 0x9E37_79B9 ^ (i as u32 + 1).wrapping_mul(0x85EB_CA6B), done: true, ..Voice::default() }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let drum = drum_for(ctx.key);
        if drum == Drum::ClosedHat {
            for v in self.voices.iter_mut().filter(|v| v.drum == Drum::OpenHat && !v.done) {
                v.choked = true;
            }
        }
        // harder hits (by Vel → tone) and Tone brighten the filters, up to two octaves
        let vel = ctx.velocity.clamp(0.0, 1.0);
        let lift = mac(ctx, m::VELAMT) * (vel - 0.7) * 1.5;
        let bright = (2.0 * (mac(ctx, m::TONE) - 0.5) + lift).exp2();
        let punch = (mac(ctx, m::KICKPUNCH) * (1.0 + lift)).clamp(0.0, 1.5);
        let v = &mut self.voices[voice];
        *v = Voice { drum, bright, punch, amp: 1.0, pitch: 1.0, noise: 1.0, rng: v.rng, ..Voice::default() };
    }

    fn finished(&self, voice: usize) -> bool {
        self.voices[voice].done
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let n = l.len().min(r.len());
        let v = &mut self.voices[voice];
        if v.done {
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            return;
        }
        // bend and pitch modulation, for the tuned drums
        let bend = ((ctx.note - ctx.key as f32) / 12.0).exp2();
        let top = 0.45 * sr;
        let b = v.bright;
        match v.drum {
            Drum::Kick => {
                let hz = mac(ctx, m::KICKTUNE) * bend;
                let (ka, kp) = (fall(mac(ctx, m::KICKDECAY), sr), (-1.0 / (0.015 * sr)).exp());
                let sweep = 6.0 * v.punch;
                let drive = 1.0 + 4.0 * mac(ctx, m::KICKDRIVE);
                let norm = 0.9 / drive.tanh();
                // the click: a 0.4 ms bump, louder with punch
                let click_len = 0.0004 * sr;
                let click = 0.6 * v.punch;
                for x in l[..n].iter_mut() {
                    let f = hz * (1.0 + sweep * v.pitch);
                    v.phase[0] += (f / sr).min(0.45);
                    v.phase[0] -= v.phase[0].floor();
                    let mut y = (TAU * v.phase[0]).sin() * v.amp;
                    let t = v.t as f32;
                    if t < click_len {
                        y += click * 0.5 * (1.0 - (TAU * t / click_len).cos());
                    }
                    *x = norm * (drive * y).tanh();
                    v.amp *= ka;
                    v.pitch *= kp;
                    v.t += 1;
                }
            }
            Drum::Snare | Drum::TomLow | Drum::TomMid | Drum::TomHigh | Drum::Rim => {
                let (hz, decay, drop, drop_t, second, wires) = match v.drum {
                    Drum::Snare => (mac(ctx, m::SNARETUNE), 0.7 * mac(ctx, m::SNAREDECAY), 0.6, 0.01, 1.6, mac(ctx, m::SNAPPY)),
                    Drum::Rim => (500.0, 0.035, 0.1, 0.003, 3.44, 0.15),
                    tom => {
                        let i = tom as usize - Drum::TomLow as usize;
                        (TOMS[i] * mac(ctx, m::TOMTUNE), TOM_DECAY[i] * mac(ctx, m::TOMDECAY), 0.7, 0.04, 1.5, 0.0)
                    }
                };
                let hz = hz * bend;
                let noise_decay = match v.drum {
                    Drum::Snare => mac(ctx, m::SNAREDECAY),
                    Drum::Rim => 0.02,
                    _ => 0.01,
                };
                let (ka, kp, kn) = (fall(decay, sr), (-1.0 / (drop_t * sr)).exp(), fall(noise_decay, sr));
                let level = if v.drum == Drum::Rim { 0.5 } else { 0.6 };
                let bp_g = prewarp((3500.0 * b).min(top), sr);
                // the toms get a short tap of noise on the hit
                let tap = if wires > 0.0 { wires } else { 0.15 };
                for x in l[..n].iter_mut() {
                    let f = hz * (1.0 + drop * v.pitch);
                    v.phase[0] += (f / sr).min(0.45);
                    v.phase[0] -= v.phase[0].floor();
                    v.phase[1] += (second * f / sr).min(0.45);
                    v.phase[1] -= v.phase[1].floor();
                    let body = ((TAU * v.phase[0]).sin() + 0.4 * (TAU * v.phase[1]).sin()) * v.amp;
                    let w = v.white();
                    let noise = v.f[0].tick_g(w, bp_g, 1.0).bp * v.noise;
                    *x = level * body + 1.1 * tap * noise;
                    v.amp *= ka;
                    v.pitch *= kp;
                    v.noise *= kn;
                    v.t += 1;
                }
            }
            Drum::ClosedHat | Drum::OpenHat | Drum::Cymbal | Drum::Cowbell => {
                let cowbell = v.drum == Drum::Cowbell;
                let tone = mac(ctx, m::HATTONE);
                let decay = match v.drum {
                    Drum::ClosedHat => mac(ctx, m::CHDECAY),
                    Drum::OpenHat => mac(ctx, m::OHDECAY),
                    Drum::Cymbal => mac(ctx, m::CYMDECAY),
                    _ => 0.06,
                };
                let ka = fall(if v.choked { CHOKE.min(decay) } else { decay }, sr);
                // the cowbell's long, quieter second stage
                let kn = fall(0.4, sr);
                let (bp_hz, hp_hz, gain) = match v.drum {
                    Drum::Cymbal => (4500.0, 3000.0, 3.0),
                    Drum::Cowbell => (900.0, 300.0, 0.9),
                    _ => (7500.0, 6000.0, 7.0),
                };
                let (bp_g, hp_g) = (prewarp((bp_hz * b).min(top), sr), prewarp((hp_hz * b).min(top), sr));
                let voices = if cowbell { 2 } else { 6 };
                let mut dt = [0.0f32; 6];
                for (k, d) in dt.iter_mut().enumerate().take(voices) {
                    let hz = if cowbell { [540.0, 800.0][k] } else { METAL[k] * tone };
                    *d = (hz / sr).min(0.45);
                }
                for x in l[..n].iter_mut() {
                    let mut sum = 0.0;
                    for (ph, &d) in v.phase.iter_mut().zip(&dt).take(voices) {
                        sum += blep::pulse(*ph, d, 0.5);
                        *ph += d;
                        *ph -= ph.floor();
                    }
                    sum /= voices as f32;
                    let y = v.f[0].tick_g(sum, bp_g, 1.0).bp;
                    let y = v.f[1].tick_g(y, hp_g, std::f32::consts::SQRT_2).hp;
                    let y = if cowbell { y } else { v.f[2].tick_g(y, hp_g, std::f32::consts::SQRT_2).hp };
                    let env = if cowbell { 0.7 * v.amp + 0.3 * v.noise } else { v.amp };
                    *x = gain * y * env;
                    v.amp *= ka;
                    v.noise *= kn;
                    v.t += 1;
                }
                if !cowbell {
                    v.noise = 0.0;
                }
            }
            Drum::Clap => {
                let ms = sr / 1000.0;
                let (kb, kt) = ((-1.0 / (0.003 * sr)).exp(), fall(mac(ctx, m::CLAPDECAY), sr));
                let tail_at = (20.0 * ms).round() as u32;
                let bp_g = prewarp((1200.0 * b).min(top), sr);
                for x in l[..n].iter_mut() {
                    let t = v.t as f32;
                    // bursts at 0, 10 and 20 ms; the third starts the tail, 12 dB under them
                    if t == (10.0 * ms).round() || v.t == tail_at {
                        v.amp = 1.0;
                    }
                    if v.t == tail_at {
                        v.noise = 0.25;
                    }
                    let w = v.white();
                    let y = v.f[0].tick_g(w, bp_g, 1.0).bp;
                    let tail = if v.t >= tail_at { v.noise } else { 0.0 };
                    *x = 1.6 * y * (v.amp + tail);
                    v.amp *= kb;
                    if v.t >= tail_at {
                        v.noise *= kt;
                    }
                    v.t += 1;
                }
            }
        }
        let env = match v.drum {
            Drum::Kick => v.amp,
            Drum::Clap => v.amp.max(v.noise),
            Drum::Cowbell => v.amp.max(v.noise),
            Drum::ClosedHat | Drum::OpenHat | Drum::Cymbal => v.amp,
            _ => v.amp.max(v.noise),
        };
        v.amp = flush(v.amp);
        if env < SILENT && v.t as f32 > 0.005 * sr {
            v.done = true;
        }
        r[..n].copy_from_slice(&l[..n]);
    }
}
