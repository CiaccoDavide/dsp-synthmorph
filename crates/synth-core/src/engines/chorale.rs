//! "Chorale": a synthetic voice that sings vowels. A glottal pulse with breath, through
//! five parallel formant band-passes ([`crate::dsp::svf`]) set from the tables in
//! [`super::chorale_formants`].
//!
//! - **The source** is a Rosenberg-style glottal flow derivative: a rising lobe while the
//!   folds open, a falling one while they close, then silence. The closure is a step,
//!   band-limited with polyBLEP. Tension shortens the open phase and sharpens the
//!   closure: soft and breathy to pressed and bright. Velocity adds a little Tension.
//! - **Breath** is noise gated by the glottal flow. A delayed vibrato and Humanise (slow
//!   random pitch wobble, a little variation in the vibrato's onset) keep it alive.
//! - **Formants** don't follow the note, so the vowel stays put while the pitch moves.
//!   Vowel morphs between neighbouring vowels; a Word walks a vowel sequence from the
//!   note start, Word time a step (holding each vowel, then gliding to the next), then
//!   holds the last. Size scales every formant. The filters ramp across each call.
//!   Each vowel is scaled to carry about the same energy; formants are at least 0.6 ×
//!   the pitch wide, and F1 rises to the pitch on notes above it (as a soprano's does),
//!   so high notes don't fall silent between the harmonics.
//! - **Ensemble** adds two more singers per voice, ±8 cents and each with its own
//!   phase, vibrato and wobble, through the same formants: a small section per note.

use super::chorale_formants::{blend, morph, vowel, Vowel, VOICES, VOWELS, WORDS, WORD_NAMES};
use crate::dsp::{blep, prewarp, soft_limit, svf::Svf};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};

/// The output gain (one singer peaks around -10 dBFS at the part's level).
const OUT: f32 = 7.0;
/// Breath noise's level at Breath 1.
const BREATH: f32 = 0.5;
/// How much velocity adds to Tension, around a velocity of 0.75.
const VEL_TENSION: f32 = 0.2;
/// The extra singers' detune, in cents.
const ENSEMBLE_CENTS: f32 = 8.0;
/// Humanise at full: the wobble's depth in cents and its corner in Hz.
const JITTER_CENTS: f32 = 12.0;
const JITTER_HZ: f32 = 4.0;
/// The vibrato fades in over this long once its delay is over.
const VIB_FADE: f32 = 0.4;
/// In a word, each step holds its vowel for this share, then glides to the next.
const WORD_HOLD: f32 = 0.6;
/// A formant at or above this fraction of the sample rate is pulled down to it.
const NYQUIST: f32 = 0.45;
const SINGERS: usize = 3;
/// A formant is at least this many times the pitch wide.
const BW_PER_F0: f32 = 0.6;
/// F1 never sits below this many times the pitch.
const F1_TUNING: f32 = 1.05;
/// The square root of the male "a"'s formant energy (see `filters`).
const REF_ENERGY_SQRT: f32 = 0.011_3;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const VOICE: usize = 0;
    pub const VOWEL: usize = 1;
    pub const WORD: usize = 2;
    pub const WORDTIME: usize = 3;
    pub const SIZE: usize = 4;
    pub const TENSION: usize = 5;
    pub const BREATH: usize = 6;
    pub const VIBRATO: usize = 7;
    pub const VIBRATE: usize = 8;
    pub const VIBDELAY: usize = 9;
    pub const ENSEMBLE: usize = 10;
    pub const JITTER: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "chorale",
    name: "Chorale",
    blurb: "A synthetic voice that sings vowels and walks through a word on every note",
    macros: &[
        MacroSpec::new("voice", "Voice", (0.0, 2.0, 1.0), "", MacroScale::Choice(&VOICES)).with_blurb("The singer: a male, female or child voice (the formant set)"),
        MacroSpec::new("vowel", "Vowel", (0.0, 6.0, 0.0), "", MacroScale::Morph(&VOWELS))
            .with_blurb("The vowel: a, e, i, o, u, oo, mm, morphing smoothly between neighbours (when Word is none)"),
        MacroSpec::new("word", "Word", (0.0, 7.0, 0.0), "", MacroScale::Choice(&WORD_NAMES)).with_blurb("A vowel sequence each note sings, once, then holding the last vowel"),
        MacroSpec::new("wordtime", "Word time", (0.05, 2.0, 0.3), "s", MacroScale::Log).with_blurb("How long each step of the word takes"),
        MacroSpec::new("size", "Size", (0.8, 1.25, 1.0), "×", MacroScale::Log).with_blurb("The vocal tract's size: bigger is darker and larger"),
        MacroSpec::new("tension", "Tension", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The voice's push: soft and breathy to pressed and bright"),
        MacroSpec::new("breath", "Breath", (0.0, 1.0, 0.15), "%", MacroScale::Linear).with_blurb("Air noise in the voice"),
        MacroSpec::new("vibrato", "Vibrato", (0.0, 100.0, 25.0), "ct", MacroScale::Linear).with_blurb("Vibrato depth, in cents"),
        MacroSpec::new("vibrate", "Vib rate", (3.0, 8.0, 5.5), "Hz", MacroScale::Linear).with_blurb("Vibrato speed"),
        MacroSpec::new("vibdelay", "Vib delay", (0.0, 1.5, 0.4), "s", MacroScale::Linear).with_blurb("How long a note waits before its vibrato starts"),
        MacroSpec::new("ensemble", "Ensemble", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("From one singer to a small section on every note"),
        MacroSpec::new("jitter", "Humanise", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Small random wobbles in pitch and vibrato timing"),
    ],
};

#[derive(Clone, Copy, Debug, Default)]
struct Singer {
    /// The glottal phase, in cycles.
    phase: f32,
    vib_phase: f32,
    /// This singer's vibrato rate, as a multiple of Vib rate, and its onset delay.
    vib_rate: f32,
    vib_delay: f32,
    /// The slow pitch wobble (-1..1, low-passed noise).
    wobble: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    singers: [Singer; SINGERS],
    formants: [Svf; 5],
    /// The formants' gains, damping and levels reached at the end of the last call.
    g: [f32; 5],
    k: [f32; 5],
    level: [f32; 5],
    /// Seconds since the note started.
    age: f32,
    seed: u32,
}

pub struct Chorale {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Chorale {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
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

/// The vowel sounding `age` seconds into a note.
pub fn vowel_at(ctx: &VoiceCtx, age: f32) -> Vowel {
    let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
    let voice = mac(m::VOICE) as usize;
    let word = WORDS[(mac(m::WORD) as usize).min(WORDS.len() - 1)];
    if word.is_empty() {
        return morph(voice, mac(m::VOWEL));
    }
    let p = (age / mac(m::WORDTIME)).max(0.0);
    let step = p.floor() as usize;
    if step + 1 >= word.len() {
        return vowel(voice, word[word.len() - 1]);
    }
    let t = ((p - step as f32 - WORD_HOLD) / (1.0 - WORD_HOLD)).clamp(0.0, 1.0);
    blend(vowel(voice, word[step]), vowel(voice, word[step + 1]), t * t * (3.0 - 2.0 * t))
}

/// The formant filters' prewarped gains, damping and levels for `ctx` at `age`.
///
/// Every formant is at least `BW_PER_F0` × the pitch wide, as a high voice's are, so
/// sparse harmonics never miss them all. The levels are scaled so every vowel carries
/// about the same energy: the sum of level² × bandwidth / frequency² (the source falls
/// about 6 dB an octave), against the male "a"'s.
fn filters(ctx: &VoiceCtx, age: f32, sample_rate: f32) -> ([f32; 5], [f32; 5], [f32; 5]) {
    let size = INFO.macros[m::SIZE].map(ctx.macros[m::SIZE]);
    let f0 = note_hz(ctx.note);
    let v = vowel_at(ctx, age);
    let mut out = ([0.0; 5], [0.0; 5], [0.0; 5]);
    let mut energy = 0.0;
    for i in 0..5 {
        // F1 rises to the pitch when the note is above it, as a soprano's does
        let tuned = if i == 0 { (v.hz[0] * size).max(F1_TUNING * f0) } else { v.hz[i] * size };
        let hz = tuned.min(NYQUIST * sample_rate);
        let bw = v.bw[i].max(BW_PER_F0 * f0);
        let level = 10f32.powf(v.db[i] / 20.0);
        out.0[i] = prewarp(hz, sample_rate);
        // damping 1/Q = bandwidth / centre
        out.1[i] = (bw / hz).clamp(0.005, 1.5);
        out.2[i] = level;
        energy += level * level * bw / (hz * hz);
    }
    let norm = REF_ENERGY_SQRT / energy.sqrt().max(1e-9);
    for l in &mut out.2 {
        *l *= norm;
    }
    out
}

/// The glottal flow derivative at phase `t` (open quotient `oq`, closing share `tn`),
/// scaled so the closure's step is 1, and the flow itself (0..1, for the breath gate).
#[inline]
fn glottis(t: f32, oq: f32, tn: f32) -> (f32, f32) {
    let tp = oq - tn;
    if t < tp {
        ((tn / tp) * (PI * t / tp).sin(), 0.5 - 0.5 * (PI * t / tp).cos())
    } else if t < oq {
        let a = 0.5 * PI * (t - tp) / tn;
        (-a.sin(), a.cos())
    } else {
        (0.0, 0.0)
    }
}

impl Instrument for Chorale {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    /// The five formants: each one's frequency (Hz) and level, in pairs.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        for i in 0..5 {
            out[2 * i] = v.g[i].atan() * self.sample_rate / std::f32::consts::PI;
            out[2 * i + 1] = v.level[i];
        }
        10
    }


    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice { seed: 1, ..Voice::default() }; SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let jitter = mac(m::JITTER);
        let delay = mac(m::VIBDELAY);
        let v = &mut self.voices[voice];
        v.seed = (0x9E37_79B9u32.wrapping_mul(voice as u32 + 1) ^ ctx.note.to_bits()).max(1);
        for s in &mut v.singers {
            s.phase = 0.5 + 0.5 * noise(&mut v.seed);
            s.vib_phase = 0.0;
            s.vib_rate = 1.0 + 0.04 * noise(&mut v.seed);
            s.vib_delay = delay * (1.0 + 0.25 * jitter * noise(&mut v.seed));
            s.wobble = 0.0;
        }
        // the first singer leads: its vibrato keeps the knob's own rate and delay
        v.singers[0].vib_rate = 1.0;
        v.singers[0].vib_delay = delay;
        v.age = 0.0;
        v.formants = [Svf::default(); 5];
        (v.g, v.k, v.level) = filters(ctx, 0.0, sr);
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let secs = n as f32 / sr;
        let v = &mut self.voices[voice];
        let (g1, k1, lv1) = filters(ctx, v.age + secs, sr);
        let tension = (mac(m::TENSION) + VEL_TENSION * (ctx.velocity - 0.75)).clamp(0.0, 1.0);
        let oq = 0.85 - 0.55 * tension;
        let tn = oq * (0.45 - 0.3 * tension);
        let breath = mac(m::BREATH);
        let ensemble = mac(m::ENSEMBLE);
        let singers = if ensemble > 1e-3 { SINGERS } else { 1 };
        let (vib_depth, vib_rate) = (mac(m::VIBRATO), mac(m::VIBRATE));
        let jitter = mac(m::JITTER) * JITTER_CENTS;
        let wobble_k = 1.0 - (-TAU * JITTER_HZ * secs).exp();
        // each singer's pitch step for this call
        let mut dt = [0.0f32; SINGERS];
        let mut weight = [0.0f32; SINGERS];
        let norm = 1.0 / (1.0 + 2.0 * ensemble * ensemble).sqrt();
        for (i, s) in v.singers.iter_mut().enumerate().take(singers) {
            let onset = ((v.age - s.vib_delay) / VIB_FADE).clamp(0.0, 1.0);
            let vib = vib_depth * onset * onset * (3.0 - 2.0 * onset) * (TAU * s.vib_phase).sin();
            s.vib_phase += vib_rate * s.vib_rate * secs;
            s.vib_phase -= s.vib_phase.floor();
            s.wobble += (noise(&mut v.seed) - s.wobble) * wobble_k;
            let detune = [0.0, -ENSEMBLE_CENTS, ENSEMBLE_CENTS][i];
            let cents = vib + jitter * s.wobble + detune;
            dt[i] = (note_hz(ctx.note + cents / 100.0) / sr).min(0.45);
            weight[i] = if i == 0 { norm } else { ensemble * norm };
        }
        let step = 1.0 / n as f32;
        let (dg, dk, dl): ([f32; 5], [f32; 5], [f32; 5]) =
            (std::array::from_fn(|i| (g1[i] - v.g[i]) * step), std::array::from_fn(|i| (k1[i] - v.k[i]) * step), std::array::from_fn(|i| (lv1[i] - v.level[i]) * step));
        for x in l[..n].iter_mut() {
            let mut src = 0.0;
            for (s, (&d, &w)) in v.singers.iter_mut().zip(dt.iter().zip(&weight)).take(singers) {
                let (pulse, flow) = glottis(s.phase, oq, tn);
                // the closure's step, band-limited
                let mut since = s.phase - oq;
                since -= since.floor();
                let pulse = pulse + 0.5 * blep::blep(since, d);
                let air = BREATH * breath * noise(&mut v.seed) * (0.25 + 0.75 * flow);
                src += w * (pulse * (1.0 - 0.5 * breath) + air);
                s.phase += d;
                s.phase -= s.phase.floor();
            }
            let mut y = 0.0;
            for i in 0..5 {
                v.g[i] += dg[i];
                v.k[i] += dk[i];
                v.level[i] += dl[i];
                y += v.level[i] * v.formants[i].tick_g(src, v.g[i], v.k[i]).bp;
            }
            // leaves normal levels alone; extreme corners (top notes, full breath and
            // ensemble) bend under 2
            *x = soft_limit(OUT * y);
        }
        (v.g, v.k, v.level) = (g1, k1, lv1);
        v.age += secs;
        r[..n].copy_from_slice(&l[..n]);
    }
}
