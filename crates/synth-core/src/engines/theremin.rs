//! "Ether": theremin and ondes-style leads. One oscillator in five tones (the
//! theremin's beating-oscillator sine with its weak 2nd and 3rd harmonics, and the
//! ondes' sine, hollow, bowed and nasal stops), an octave stop, breath (Air), a tube-like
//! Warmth and a fixed body formant. Each voice's pitch reaches the note through a
//! second-order "hand" that lags and overshoots, starts each note a Scoop below, and
//! carries a vibrato that waits, then grows, with a wandering rate. The tone then plays
//! through one of the ondes' speakers: springs, a gong, or a palm of twelve sympathetic
//! strings.
//!
//! The part brings the amp envelope, velocity, level, pan and the glide (D6): Hand
//! shapes how a pitch lands, not how long the slide takes. Pressure and the wheel reach
//! the level and the vibrato through the matrix (D26).

use crate::dsp::blep::{pulse, saw};
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

pub const TONES: &[&str] = &["Theremin", "Sine", "Hollow", "Bowed", "Nasal"];
const THEREMIN: usize = 0;
const SINE: usize = 1;
const HOLLOW: usize = 2;
const BOWED: usize = 3;
const NASAL: usize = 4;

pub const SPEAKERS: &[&str] = &["Direct", "Springs", "Gong", "Palm"];
const DIRECT: usize = 0;
const SPRINGS: usize = 1;
const GONG: usize = 2;
const PALM: usize = 3;

/// The theremin's curve: `s + C2 (s² − ½) + C3 s³` gives a 2nd harmonic at C2/2 and a
/// 3rd at C3/4 against a fundamental of 1 + ¾ C3 (about −29 and −33 dB).
const C2: f32 = 0.08;
const C3: f32 = 0.1;
/// Warmth's saturation: `tanh(G (y + B))`, offset and scaled to slope 1 at zero. The bias
/// makes it lopsided, so it adds mostly even harmonics.
const WARM_DRIVE: f32 = 1.5;
const WARM_BIAS: f32 = 0.3;
/// The bowed stop: a narrow pulse over some saw (the saw fills the pulse's spectral
/// nulls, so the body formant shows on every note), and the two pulse stops' low-pass (times f0, never
/// below a floor in Hz, so low notes keep some edge).
const BOW_PW: f32 = 0.12;
const BOW_SAW: f32 = 0.5;
const HOLLOW_LP: (f32, f32) = (5.0, 1200.0);
const BOWED_LP: (f32, f32) = (10.0, 3000.0);
/// The nasal stop: a band-pass at this harmonic, this damping, and how much of the saw
/// stays under it.
const NASAL_HARMONIC: f32 = 3.0;
const NASAL_K: f32 = 0.3;
const NASAL_DRY: f32 = 0.3;
/// Each tone's level, so they sound about as loud.
const TONE_GAIN: [f32; 5] = [0.93, 1.0, 0.8, 1.1, 1.7];
/// The fixed formant's damping (Q 5), boost at Body 1, and how much it thins the rest.
const FORMANT_K: f32 = 0.2;
const FORMANT_GAIN: f32 = 3.0;
const FORMANT_THIN: f32 = 0.6;
/// Air: noise through a band-pass at this centre and damping, at this level.
const AIR_HZ: f32 = 2500.0;
const AIR_K: f32 = 1.2;
const AIR_LEVEL: f32 = 0.4;
/// The hand: its natural speed (rad/s) at Hand 1, eight times faster at Hand 0, and its
/// damping from 1 (no overshoot) down to this at Hand 1 (about 4 % overshoot).
const HAND_SPEED: f32 = 30.0;
const HAND_RANGE: f32 = 8.0;
const HAND_DAMPING: f32 = 0.28;
/// The vibrato rate wanders by this much, to a new random target this often (s), and
/// slews toward it at this rate (Hz).
const DRIFT: f32 = 0.05;
const DRIFT_EVERY: f32 = 0.35;
const DRIFT_HZ: f32 = 1.5;
/// Springs: three loops (ms), each through a chain of first-order all-passes (the
/// drip), a low-pass and this feedback.
const SPRING_MS: [f32; 3] = [25.0, 34.0, 45.0];
const SPRING_STAGES: usize = 8;
const SPRING_AP: f32 = 0.7;
const SPRING_FB: f32 = 0.72;
const SPRING_LP_HZ: f32 = 4500.0;
const SPRING_OUT: f32 = 0.35;
/// Gong: eight modes of a metal plate, fixed whatever the note (Hz, ratios to the
/// lowest), each ringing for this T60 (s) at the lowest, shorter higher up. A narrow
/// mode gathers little of a tone that misses it, so each is boosted by `1/sqrt(k)`.
const GONG_HZ: f32 = 310.0;
const GONG_RATIOS: [f32; 8] = [1.0, 1.53, 2.17, 2.71, 3.29, 4.16, 5.04, 6.13];
const GONG_T60: f32 = 3.0;
const GONG_GAIN: f32 = 1.0;
/// A harmonic right on a mode is boosted a lot: the plate saturates softly at this level.
const GONG_CEIL: f32 = 0.9;
/// Palm: twelve strings tuned C3 to B3, each a comb with a damping low-pass, ringing
/// for this T60 (s).
const PALM_LOW: f32 = 48.0;
const PALM_T60: f32 = 4.0;
const PALM_LP: f32 = 0.3;
const PALM_IN: f32 = 0.03;
const PALM_OUT: f32 = 0.5;
/// On key-up through a ringing speaker (Gong, Palm) the dry tone fades over this (s),
/// and the voice ends once the speaker is under −90 dB.
const DRY_FADE: f32 = 0.1;
const SILENT: f32 = 3.2e-5;
/// Warmth's lopsided curve adds DC, and the speakers' loops ring at DC: a blocker
/// after Warmth (Hz) keeps it out of them; another sits on the output (Hz).
const WARM_DC_HZ: f32 = 20.0;
const DC_HZ: f32 = 10.0;
const OUT: f32 = 0.7;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const WAVE: usize = 0;
    pub const WARMTH: usize = 1;
    pub const OCTAVE: usize = 2;
    pub const AIR: usize = 3;
    pub const FORMANT: usize = 4;
    pub const BODY: usize = 5;
    pub const HAND: usize = 6;
    pub const SCOOP: usize = 7;
    pub const VIBRATO: usize = 8;
    pub const VIBRATE: usize = 9;
    pub const VIBDELAY: usize = 10;
    pub const SPEAKER: usize = 11;
    pub const MIX: usize = 12;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "theremin",
    name: "Ether",
    blurb: "Theremin and ondes-style leads: a pure, singing tone with a hand's swoop, wide vibrato and resonant speakers",
    macros: &[
        MacroSpec::new("wave", "Wave", (0.0, 4.0, 0.0), "", MacroScale::Choice(TONES)).with_blurb("The tone: the theremin's, or one of the ondes' stops"),
        MacroSpec::new("warmth", "Warmth", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Tube-like saturation, from pure to thick"),
        MacroSpec::new("octave", "Octave", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Adds the same tone an octave up"),
        MacroSpec::new("air", "Air", (0.0, 1.0, 0.05), "%", MacroScale::Linear).with_blurb("Breathy hiss on the tone"),
        MacroSpec::new("formant", "Formant", (300.0, 3000.0, 1000.0), "Hz", MacroScale::Log).with_blurb("Where the body's resonance sits; it doesn't follow the note"),
        MacroSpec::new("formantamt", "Body", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How strong the body's resonance is"),
        MacroSpec::new("hand", "Hand", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How the pitch lands: 0 is exact, 1 lags and overshoots, then settles"),
        MacroSpec::new("scoop", "Scoop", (0.0, 200.0, 30.0), "ct", MacroScale::Linear).with_blurb("Each note slides up into pitch from this far below"),
        MacroSpec::new("vibrato", "Vibrato", (0.0, 200.0, 35.0), "ct", MacroScale::Linear).with_blurb("Vibrato depth once it has grown in. Route the wheel here"),
        MacroSpec::new("vibrate", "Vib rate", (3.0, 9.0, 6.0), "Hz", MacroScale::Linear).with_blurb("Vibrato speed; it wanders a little, like a hand"),
        MacroSpec::new("vibdelay", "Vib delay", (0.0, 2.0, 0.4), "s", MacroScale::Linear).with_blurb("The vibrato waits this long after a note starts, then grows in over the same time"),
        MacroSpec::new("diffuser", "Speaker", (0.0, 3.0, 0.0), "", MacroScale::Choice(SPEAKERS)).with_blurb("The speaker the tone plays through: none, springs, a gong, or strings that ring along"),
        MacroSpec::new("diffmix", "Speaker mix", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much of the speaker you hear"),
    ],
};

/// A delay line read whole or at a fractional delay (linear interpolation).
#[derive(Clone, Debug, Default)]
struct Line {
    buf: Vec<f32>,
    pos: usize,
}

impl Line {
    fn new(len: usize) -> Self {
        Self { buf: vec![0.0; len.max(4)], pos: 0 }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
    }

    /// The sample written `d` samples ago (1 <= d < len).
    #[inline]
    fn read(&self, d: f32) -> f32 {
        let n = self.buf.len();
        let d = d.clamp(1.0, (n - 1) as f32);
        let di = d as usize;
        let df = d - di as f32;
        let at = |k: usize| {
            let i = self.pos + n - k;
            self.buf[if i >= n { i - n } else { i }]
        };
        let a = at(di);
        if df == 0.0 { a } else { a + (at(di + 1) - a) * df }
    }

    #[inline]
    fn write(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos += 1;
        if self.pos == self.buf.len() {
            self.pos = 0;
        }
    }

    fn flush(&mut self) {
        for x in &mut self.buf {
            *x = flush(*x);
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Voice {
    /// The tone's phase (cycles).
    phase: f32,
    /// The hand: how far the pitch is from the note (semitones), and how fast it moves.
    err: f32,
    derr: f32,
    /// The note at the end of the last call, to ramp from.
    note: f32,
    /// Seconds since the note started (the vibrato's delay).
    age: f32,
    vib_phase: f32,
    drift: f32,
    drift_to: f32,
    drift_left: f32,
    seed: u32,
    /// The pulse stops' low-pass, and the nasal, formant and air band-passes.
    lp: f32,
    nasal: Svf,
    formant: Svf,
    formant_g: f32,
    air: Svf,
    warm_dc: (f32, f32),
    dc: (f32, f32),
    /// The dry tone's level (1 until key-up through a ringing speaker).
    fade: f32,
    released: bool,
    done: bool,
    springs: [Line; 3],
    spring_ap: [[f32; SPRING_STAGES]; 3],
    spring_lp: [f32; 3],
    gong: [Svf; 8],
    palm: [Line; 12],
    palm_lp: [f32; 12],
    clock_end: u64,
}

pub struct Ether {
    sample_rate: f32,
    voices: Vec<Voice>,
    spring_len: [f32; 3],
    spring_lp: f32,
    gong_g: [f32; 8],
    gong_k: [f32; 8],
    gong_gain: [f32; 8],
    palm_len: [f32; 12],
    palm_fb: [f32; 12],
}

impl Default for Ether {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), spring_len: [0.0; 3], spring_lp: 0.0, gong_g: [0.0; 8], gong_k: [0.0; 8], gong_gain: [0.0; 8], palm_len: [0.0; 12], palm_fb: [0.0; 12] }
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

fn choice(ctx: &VoiceCtx, i: usize, n: usize) -> usize {
    (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1)
}

/// One cycle of `tone` at phase `p` (cycles) and step `dt`, before its filter.
#[inline]
fn wave(tone: usize, p: f32, dt: f32) -> f32 {
    match tone {
        THEREMIN => {
            let s = (TAU * p).sin();
            s + C2 * (s * s - 0.5) + C3 * s * s * s
        }
        SINE => (TAU * p).sin(),
        HOLLOW => pulse(p, dt, 0.5),
        BOWED => pulse(p, dt, BOW_PW) + BOW_SAW * saw(p, dt),
        _ => saw(p, dt),
    }
}

/// Warmth's curve at full: lopsided, slope 1 at zero.
#[inline]
fn warm(y: f32) -> f32 {
    let t0 = (WARM_DRIVE * WARM_BIAS).tanh();
    ((WARM_DRIVE * (y + WARM_BIAS)).tanh() - t0) / (WARM_DRIVE * (1.0 - t0 * t0))
}

/// The hand's speed (rad/s) and damping for Hand `h`.
fn hand(h: f32) -> (f32, f32) {
    (HAND_SPEED * HAND_RANGE.powf(1.0 - h), 1.0 - HAND_DAMPING * h)
}

/// The vibrato's depth (0..1) `age` seconds into a note: nothing for `delay`, then a
/// smooth rise over the same time.
fn vib_fade(age: f32, delay: f32) -> f32 {
    if delay <= 0.0 {
        return 1.0;
    }
    let f = ((age - delay) / delay).clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

impl Instrument for Ether {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let sr = sample_rate;
        self.spring_len = SPRING_MS.map(|ms| (ms * 0.001 * sr).round());
        self.spring_lp = (-TAU * SPRING_LP_HZ / sr).exp();
        for (i, r) in GONG_RATIOS.iter().enumerate() {
            let hz = (GONG_HZ * r).min(0.45 * sr);
            let t60 = GONG_T60 / r.sqrt();
            // a 2-pole resonance decays as exp(-pi B t): B = ln(1000) / (pi T60)
            let bw = 1000f32.ln() / (std::f32::consts::PI * t60);
            self.gong_g[i] = prewarp(hz, sr);
            self.gong_k[i] = bw / hz;
            self.gong_gain[i] = GONG_GAIN / self.gong_k[i].sqrt();
        }
        for i in 0..12 {
            let period = sr / note_hz(PALM_LOW + i as f32);
            // the damping low-pass adds PALM_LP / (1 - PALM_LP) samples at low notes
            self.palm_len[i] = period - PALM_LP / (1.0 - PALM_LP);
            self.palm_fb[i] = 0.001f32.powf(period / (sr * PALM_T60));
        }
        let springs: [usize; 3] = self.spring_len.map(|d| d as usize + 2);
        let palm: [usize; 12] = std::array::from_fn(|i| self.palm_len[i].ceil() as usize + 3);
        self.voices = (0..SLOTS)
            .map(|i| Voice {
                seed: 0x9E37_79B9u32.wrapping_mul(i as u32 + 1) | 1,
                fade: 1.0,
                springs: springs.map(Line::new),
                palm: palm.map(Line::new),
                ..Voice::default()
            })
            .collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let scoop = INFO.macros[m::SCOOP].map(ctx.macros[m::SCOOP]);
        let v = &mut self.voices[voice];
        // a voice rendered right up to this note keeps its phase and its speaker ringing;
        // otherwise everything starts from silence (its old state is stale)
        if v.clock_end != ctx.clock {
            v.phase = 0.0;
            v.lp = 0.0;
            v.nasal.reset();
            v.formant.reset();
            v.air.reset();
            v.dc = (0.0, 0.0);
            v.warm_dc = (0.0, 0.0);
            for s in &mut v.springs {
                s.clear();
            }
            v.spring_ap = [[0.0; SPRING_STAGES]; 3];
            v.spring_lp = [0.0; 3];
            v.gong = [Svf::default(); 8];
            for p in &mut v.palm {
                p.clear();
            }
            v.palm_lp = [0.0; 12];
        }
        v.err = -scoop / 100.0;
        v.derr = 0.0;
        v.note = ctx.note;
        v.age = 0.0;
        v.vib_phase = 0.0;
        v.drift = 0.0;
        v.drift_to = noise(&mut v.seed);
        v.drift_left = DRIFT_EVERY;
        v.formant_g = 0.0;
        v.fade = 1.0;
        v.released = false;
        v.done = false;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn finished(&self, voice: usize) -> bool {
        self.voices[voice].done
    }

    // the speakers index several parallel per-line tables by line
    #[allow(clippy::needless_range_loop)]
    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let dt_s = 1.0 / sr;
        let n = l.len().min(r.len());
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let tone = choice(ctx, m::WAVE, TONES.len());
        let speaker = choice(ctx, m::SPEAKER, SPEAKERS.len());
        let warmth = mac(m::WARMTH);
        let octave = mac(m::OCTAVE);
        let air = mac(m::AIR) * AIR_LEVEL;
        let body = mac(m::BODY);
        let h = mac(m::HAND);
        let (w, zeta) = hand(h);
        let vib_depth = mac(m::VIBRATO) / 100.0;
        let vib_rate = mac(m::VIBRATE);
        let vib_delay = mac(m::VIBDELAY);
        let mix = mac(m::MIX);
        let ringing = speaker == GONG || speaker == PALM;
        let (spring_len, spring_k, palm_len, palm_fb) = (self.spring_len, self.spring_lp, self.palm_len, self.palm_fb);
        let (gong_g, gong_k, gong_gain) = (self.gong_g, self.gong_k, self.gong_gain);
        let v = &mut self.voices[voice];
        if v.done {
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            v.clock_end = ctx.clock + n as u64;
            return;
        }
        // control-rate filters, from the pitch at the start of the call
        let f0 = note_hz(v.note + v.err).min(0.45 * sr);
        let tone_lp = match tone {
            HOLLOW => (-TAU * (HOLLOW_LP.0 * f0).max(HOLLOW_LP.1).min(0.45 * sr) / sr).exp(),
            BOWED => (-TAU * (BOWED_LP.0 * f0).max(BOWED_LP.1).min(0.45 * sr) / sr).exp(),
            _ => 0.0,
        };
        let nasal_g = prewarp(NASAL_HARMONIC * f0, sr);
        let air_g = prewarp(AIR_HZ.min(0.45 * sr), sr);
        let formant_to = prewarp(mac(m::FORMANT).min(0.45 * sr), sr);
        let formant_from = if v.formant_g > 0.0 { v.formant_g } else { formant_to };
        v.formant_g = formant_to;
        let dc = (-TAU * DC_HZ / sr).exp();
        let warm_dc = (-TAU * WARM_DC_HZ / sr).exp();
        let drift_a = 1.0 - (-TAU * DRIFT_HZ / sr).exp();
        let fade_step = dt_s / DRY_FADE;
        let note_from = v.note;
        let note_step = (ctx.note - note_from) / n.max(1) as f32;
        v.note = ctx.note;
        let mut loudest = 0.0f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 / n as f32;
            // the hand: with Hand above 0 the error takes up each move of the note and
            // then rings out; at 0 the pitch follows the note exactly (the scoop still
            // rises, at Hand 0's speed)
            if h > 0.0 {
                v.err -= note_step;
            }
            v.derr += (-w * w * v.err - 2.0 * zeta * w * v.derr) * dt_s;
            v.err += v.derr * dt_s;
            // the vibrato, its rate wandering toward a random target
            v.drift_left -= dt_s;
            if v.drift_left <= 0.0 {
                v.drift_left += DRIFT_EVERY;
                v.drift_to = noise(&mut v.seed);
            }
            v.drift += (v.drift_to - v.drift) * drift_a;
            v.vib_phase += vib_rate * (1.0 + DRIFT * v.drift) * dt_s;
            v.vib_phase -= v.vib_phase.floor();
            let vib = vib_depth * vib_fade(v.age, vib_delay) * (TAU * v.vib_phase).sin();
            v.age += dt_s;
            let pitch = note_from + note_step * (i + 1) as f32 + v.err + vib;
            let hz = note_hz(pitch).min(0.45 * sr);
            let dt = hz / sr;
            v.phase += dt;
            v.phase -= v.phase.floor();
            // the tone, its octave stop, and its filter
            let mut y = wave(tone, v.phase, dt);
            if octave > 0.0 && dt < 0.225 {
                let p2 = 2.0 * v.phase;
                y += octave * wave(tone, p2 - p2.floor(), 2.0 * dt);
            }
            y = match tone {
                HOLLOW | BOWED => {
                    v.lp = y + tone_lp * (v.lp - y);
                    v.lp
                }
                NASAL => NASAL_DRY * y + v.nasal.tick_g(y, nasal_g, NASAL_K).bp,
                _ => y,
            } * TONE_GAIN[tone];
            if warmth > 0.0 {
                y += warmth * (warm(y) - y);
            }
            let x = y;
            y = x - v.warm_dc.0 + warm_dc * v.warm_dc.1;
            v.warm_dc = (x, flush(y));
            // the body, then the air
            let fg = formant_from + (formant_to - formant_from) * t;
            let bp = v.formant.tick_g(y, fg, FORMANT_K).bp;
            y = y * (1.0 - FORMANT_THIN * body) + FORMANT_GAIN * body * bp;
            if air > 0.0 {
                y += air * v.air.tick_g(noise(&mut v.seed), air_g, AIR_K).bp;
            }
            if v.released && ringing {
                v.fade = (v.fade - fade_step).max(0.0);
            }
            y *= v.fade;
            // the speaker
            let out = match speaker {
                DIRECT => y,
                SPRINGS => {
                    let mut wet = 0.0;
                    for k in 0..3 {
                        let back = v.springs[k].read(spring_len[k]);
                        v.spring_lp[k] = back + spring_k * (v.spring_lp[k] - back);
                        let mut s = y + SPRING_FB * v.spring_lp[k];
                        for z in &mut v.spring_ap[k] {
                            let o = SPRING_AP * s + *z;
                            *z = s - SPRING_AP * o;
                            s = o;
                        }
                        v.springs[k].write(s);
                        wet += back;
                    }
                    y + mix * (SPRING_OUT * wet - y)
                }
                GONG => {
                    let mut wet = 0.0;
                    for k in 0..8 {
                        wet += gong_gain[k] * v.gong[k].tick_g(y, gong_g[k], gong_k[k]).bp;
                    }
                    y + mix * (GONG_CEIL * (wet / GONG_CEIL).tanh() - y)
                }
                _ => {
                    let mut wet = 0.0;
                    for k in 0..12 {
                        let back = v.palm[k].read(palm_len[k]);
                        v.palm_lp[k] = back + PALM_LP * (v.palm_lp[k] - back);
                        let s = PALM_IN * y + palm_fb[k] * v.palm_lp[k];
                        v.palm[k].write(s);
                        wet += s;
                    }
                    y + mix * (PALM_OUT * wet - y)
                }
            };
            let o = out - v.dc.0 + dc * v.dc.1;
            v.dc = (out, flush(o));
            let o = soft_limit(OUT * o);
            loudest = loudest.max(o.abs());
            *a = o;
            *b = o;
        }
        v.lp = flush(v.lp);
        v.spring_lp = v.spring_lp.map(flush);
        v.palm_lp = v.palm_lp.map(flush);
        for ap in &mut v.spring_ap {
            *ap = ap.map(flush);
        }
        if v.released && ringing && v.fade == 0.0 {
            // the tail: lines hold old samples that never meet a filter state, so flush
            // them once the speaker is nearly silent, and end the voice when it is
            if loudest < SILENT {
                for s in &mut v.springs {
                    s.flush();
                }
                for p in &mut v.palm {
                    p.flush();
                }
                v.done = true;
            }
        }
        v.clock_end = ctx.clock + n as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_overshoots_a_step_by_about_four_percent_at_full() {
        let (w, zeta) = hand(1.0);
        let (mut e, mut de) = (-1.0f32, 0.0f32);
        let dt = 1.0 / 48_000.0;
        let mut most = f32::MIN;
        for _ in 0..48_000 {
            de += (-w * w * e - 2.0 * zeta * w * de) * dt;
            e += de * dt;
            most = most.max(e);
        }
        assert!((0.025..0.05).contains(&most), "overshoot {most}");
    }

    #[test]
    fn warmth_has_slope_one_at_zero_and_is_lopsided() {
        let slope = (warm(1e-3) - warm(-1e-3)) / 2e-3;
        assert!((slope - 1.0).abs() < 1e-2, "{slope}");
        assert!(warm(1.0) < -warm(-1.0), "{} {}", warm(1.0), warm(-1.0));
    }

    #[test]
    fn the_vibrato_waits_then_grows() {
        assert_eq!(vib_fade(0.3, 0.5), 0.0);
        assert_eq!(vib_fade(1.0, 0.5), 1.0);
        assert!(vib_fade(0.75, 0.5) > 0.4 && vib_fade(0.75, 0.5) < 0.6);
        assert_eq!(vib_fade(0.0, 0.0), 1.0);
    }
}
