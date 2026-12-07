//! Walnut: a three-oscillator 1970s monosynth played polyphonically (D98). Each note
//! takes the next of eight voice cards, and the analogue sound is modelled where it
//! arises in the circuit, every deviation scaled by Age (0 is an ideal instrument, 0.5
//! a well-kept one, 1 a tired one):
//!
//! - **Oscillators** that never reset: a card's three phases keep running between notes
//!   at the last pitch they played, so attacks differ and stacks never lock. Each
//!   drifts on two smooth random walks (0.05 and 0.7 Hz) read by absolute time, has a
//!   seeded tuning offset and tracking error, and a hint of jitter. Six waves (osc 3:
//!   a reverse saw and pink noise), the saw slightly bowed like a charging capacitor,
//!   and each AC-coupled so a low square's plateau droops.
//! - **The mixer drives the filter:** the sum goes through the input pair (`tanh`) at
//!   Drive's gain; in Drive's top quarter the filter's output feeds back into the mixer.
//! - **A transistor ladder** ([`NonlinearLadder`]), 2× oversampled with the mixer and
//!   the input pair: it slews, growls, thins the bass as Emphasis rises and sings a
//!   bounded sine at the top.
//! - **RC contours:** the filter's attack charges toward 1.25 and stops at 1 (a convex
//!   curve); decay and release are exponential, and the release is the decay.
//! - **Cards:** each has seeded tolerances on cutoff, the four capacitors, resonance,
//!   contour times and oscillator levels.
//!
//! The part brings the amp envelope, velocity, glide, mono and bend (D6).

use crate::dsp::bandlimit::{tables, Corrector, Tables, DELAY};
use crate::dsp::halfband::Halfband;
use crate::dsp::ladder::{fast_tanh, NonlinearLadder, POLE_SPREAD};
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::PI;

const WAVES: &[&str] = &["Tri", "Shark", "Saw", "Square", "Wide", "Narrow"];
const WAVES3: &[&str] = &["Tri", "Rev saw", "Saw", "Square", "Wide", "Narrow", "Noise"];
const KEYTRACKS: &[&str] = &["0", "1/3", "2/3", "1"];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const WAVE1: usize = 0;
    pub const WAVE2: usize = 1;
    pub const WAVE3: usize = 2;
    pub const TUNE2: usize = 3;
    pub const TUNE3: usize = 4;
    pub const LVL2: usize = 5;
    pub const LVL3: usize = 6;
    pub const DRIVE: usize = 7;
    pub const CUTOFF: usize = 8;
    pub const EMPHASIS: usize = 9;
    pub const CONTOUR: usize = 10;
    pub const FATTACK: usize = 11;
    pub const FDECAY: usize = 12;
    pub const FSUSTAIN: usize = 13;
    pub const KEYTRACK: usize = 14;
    pub const AGE: usize = 15;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "walnut",
    name: "Walnut",
    blurb: "A three-oscillator 1970s monosynth made polyphonic: a driven transistor ladder, curved contours, and voices that drift like real circuits",
    macros: &[
        MacroSpec::new("wave1", "Wave 1", (0.0, 5.0, 2.0), "", MacroScale::Choice(WAVES)).with_blurb("Oscillator 1's wave: triangle, shark tooth, saw, square, or a wide or narrow pulse"),
        MacroSpec::new("wave2", "Wave 2", (0.0, 5.0, 2.0), "", MacroScale::Choice(WAVES)).with_blurb("Oscillator 2's wave: triangle, shark tooth, saw, square, or a wide or narrow pulse"),
        MacroSpec::new("wave3", "Wave 3", (0.0, 6.0, 2.0), "", MacroScale::Choice(WAVES3)).with_blurb("Oscillator 3's wave (a reverse saw instead of the shark tooth), or pink noise"),
        MacroSpec::new("tune2", "Tune 2", (-24.0, 24.0, 0.08), "st", MacroScale::Linear).with_blurb("Oscillator 2's pitch from oscillator 1, in semitones; Shift-drag for cents"),
        MacroSpec::new("tune3", "Tune 3", (-24.0, 24.0, -12.0), "st", MacroScale::Linear).with_blurb("Oscillator 3's pitch from oscillator 1, in semitones; Shift-drag for cents"),
        MacroSpec::new("lvl2", "Osc 2", (0.0, 1.0, 0.8), "%", MacroScale::Linear).with_blurb("Oscillator 2's level in the mixer (oscillator 1 is always full)"),
        MacroSpec::new("lvl3", "Osc 3", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("Oscillator 3's level in the mixer, or the noise's"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How hard the mixer drives the filter: clean to growling. The top quarter feeds the output back into the mixer"),
        MacroSpec::new("cutoff", "Cutoff", (20.0, 20_000.0, 1_500.0), "Hz", MacroScale::Log).with_blurb("The ladder filter's cutoff, at C3 (Keytrack moves it with the note)"),
        MacroSpec::new("emphasis", "Emphasis", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Resonance: thins the bass on the way up and sings into a sine at the top"),
        MacroSpec::new("contour", "Contour", (0.0, 4.0, 2.0), "oct", MacroScale::Linear).with_blurb("How far the filter contour opens the cutoff, in octaves"),
        MacroSpec::new("fattack", "F.Attack", (0.001, 10.0, 0.005), "s", MacroScale::Log).with_blurb("Filter contour attack: a capacitor charging, quick at first"),
        MacroSpec::new("fdecay", "F.Decay", (0.005, 20.0, 0.4), "s", MacroScale::Log).with_blurb("Filter contour decay to the sustain level, and its release after the key"),
        MacroSpec::new("fsustain", "F.Sustain", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Filter contour level while the key is held"),
        MacroSpec::new("keytrack", "Keytrack", (0.0, 3.0, 2.0), "", MacroScale::Choice(KEYTRACKS)).with_blurb("How far the cutoff follows the keyboard: none, a third, two thirds or all of it"),
        MacroSpec::new("age", "Age", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How far the circuits are from ideal: drift, tolerances, wave shapes and bleed. 0 is perfect"),
    ],
};

/// The voice cards a note rotates through.
pub const CARDS: usize = 8;
/// The filter's oversampling.
const OVER: usize = 2;
/// Drift and tracking are worked out at knots this many samples apart (on absolute
/// time) and interpolated between.
const KNOT: u64 = 16;

/// At Age 0.5 (they scale with Age / 0.5): the oscillators' drift, offset and jitter
/// (cents) and tracking error (cents an octave from C3); the cards' cutoff, capacitor,
/// resonance and contour-time tolerances (fractions) and level tolerance (dB); the AC
/// coupling's corner (Hz); and the saw's bow.
const DRIFT_CENTS: f32 = 2.5;
const OFFSET_CENTS: f32 = 1.5;
const JITTER_CENTS: f32 = 0.05;
const TRACK_CENTS: f32 = 1.3;
const CUTOFF_TOL: f32 = 0.04;
const CAP_TOL: f32 = 0.02;
const RESO_TOL: f32 = 0.03;
const TIME_TOL: f32 = 0.06;
const LEVEL_TOL_DB: f32 = 0.5;
const AC_HZ: f32 = 1.0;
/// The output's coupling capacitor's corner (Hz, at Age 0.5).
const OUT_HZ: f32 = 0.5;
const BOW: f32 = 0.06;
/// An idle oscillator's bleed through the mixer (−70 dB), at any Age above 0.
const BLEED: f32 = 3.16e-4;
/// The feedback at Emphasis 1 (past 4: it self-oscillates).
const K_MAX: f32 = 4.4;
/// How much of the pass band lost to resonance is given back (the rest is the
/// authentic bass loss).
const MAKEUP: f32 = 0.3;
/// Where the attack aims: it stops at 1 on the way.
const ATTACK_TARGET: f32 = 1.25;
/// The output's level.
const OUT: f32 = 0.8;

/// A seeded number in −1..1.
fn hash(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// A smooth random walk: seeded values at whole `t`, joined by smoothsteps.
fn walk(seed: u32, t: f64) -> f32 {
    let n = t.floor();
    let f = (t - n) as f32;
    let i = n as u32;
    let a = hash(seed ^ i.wrapping_mul(0x9e37_79b9));
    let b = hash(seed ^ i.wrapping_add(1).wrapping_mul(0x9e37_79b9));
    a + (b - a) * f * f * (3.0 - 2.0 * f)
}

/// The drift of `card`'s oscillator `osc` at absolute time `t` (s), in −1..1: a slow
/// walk (0.05 Hz) and a quicker one (0.7 Hz).
fn drift(card: usize, osc: usize, t: f64) -> f32 {
    let seed = 0x5eed_0000 ^ ((card * 3 + osc) as u32).wrapping_mul(0x632b_e5ab);
    0.6 * walk(seed, t * 0.05) + 0.4 * walk(seed ^ 0xa5a5_a5a5, t * 0.7)
}

/// A card's tolerances as seeded numbers in −1..1 (scaled by Age where they are used).
#[derive(Clone, Copy, Debug, Default)]
struct Tolerances {
    offset: [f32; 3],
    track: [f32; 3],
    level: [f32; 3],
    cutoff: f32,
    caps: [f32; 4],
    reso: f32,
    times: f32,
}

impl Tolerances {
    fn seeded(card: usize) -> Self {
        let u = |k: u32| hash(0x0ca2_d000 ^ (card as u32).wrapping_mul(0x2c1b_3c6d) ^ k.wrapping_mul(0x297a_2d39));
        Self {
            offset: [u(1), u(2), u(3)],
            track: [u(4), u(5), u(6)],
            level: [u(7), u(8), u(9)],
            cutoff: u(10),
            caps: [u(11), u(12), u(13), u(14)],
            reso: u(15),
            times: u(16),
        }
    }
}

/// A voice card: its tolerances, and its oscillators' phases, pitches (phase step a
/// sample at the base rate) and the sample they were left at, so they run on between
/// notes.
#[derive(Clone, Copy, Debug, Default)]
struct Card {
    tol: Tolerances,
    phase: [f32; 3],
    dt: [f64; 3],
    clock: u64,
}

/// The wave ids (oscillator 3's Reverse saw and Noise come after the shared six).
const TRI: u8 = 0;
const SHARK: u8 = 1;
const SAW: u8 = 2;
const SQUARE: u8 = 3;
const WIDE: u8 = 4;
const NARROW: u8 = 5;
const REV: u8 = 6;
const NOISE: u8 = 7;
const WAVE3_IDS: [u8; 7] = [TRI, REV, SAW, SQUARE, WIDE, NARROW, NOISE];

/// xorshift32 white noise, −1..1.
#[inline]
fn white(rng: &mut u32) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    *rng as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// `ln cosh x`, the antiderivative of `tanh`, without overflow.
#[inline]
fn log_cosh(x: f32) -> f32 {
    let a = x.abs();
    a + (-2.0 * a).exp().ln_1p() - std::f32::consts::LN_2
}

/// The pulse width of a pulse wave.
fn width(id: u8) -> f32 {
    match id {
        SQUARE => 0.5,
        WIDE => 0.3,
        _ => 0.1,
    }
}

/// A saw bowed like a charging capacitor: `bow` adds a zero-mean parabola (0 at the
/// wrap, so the jump stays 2).
#[inline]
fn saw(p: f32, bow: f32) -> f32 {
    2.0 * p - 1.0 + bow * (4.0 * p * (1.0 - p) - 2.0 / 3.0)
}

#[inline]
fn tri(p: f32) -> f32 {
    1.0 - 4.0 * (p - 0.5).abs()
}

/// Wave `id`'s naive value at phase `p` (not Noise).
#[inline]
fn value(id: u8, p: f32, bow: f32) -> f32 {
    match id {
        TRI => tri(p),
        SHARK => 0.5 * (tri(p) + saw(p, bow)),
        SAW => saw(p, bow),
        REV => -saw(p, bow),
        _ => {
            let pw = width(id);
            (if p < pw { 1.0 } else { -1.0 }) - (2.0 * pw - 1.0)
        }
    }
}

/// Band-limits every corner wave `id` passes going from phase `p0` (excluded) to `p1`
/// (unwrapped, included), `w` its share of the oscillator's output: the jumps as steps
/// and the changes of slope (a sample's worth) as ramps.
#[inline]
#[allow(clippy::too_many_arguments)]
fn corners(bl: &mut Corrector, t: &Tables, id: u8, p0: f32, p1: f32, dt: f32, bow: f32, w: f32) {
    let mut add = |q: f32, jump: f32, slope: f32| {
        if p0 < q && q <= p1 {
            let x = (p1 - q) / dt;
            if jump != 0.0 {
                bl.step(t, x, w * jump);
            }
            if slope != 0.0 {
                bl.ramp(t, x, w * slope);
            }
        }
    };
    let (tri_k, saw_k) = match id {
        TRI => (1.0, 0.0),
        SHARK => (0.5, 0.5),
        SAW => (0.0, 1.0),
        REV => (0.0, -1.0),
        NOISE => (0.0, 0.0),
        _ => {
            let pw = width(id);
            add(pw, -2.0, 0.0);
            add(1.0, 2.0, 0.0);
            add(1.0 + pw, -2.0, 0.0);
            return;
        }
    };
    if tri_k != 0.0 {
        add(0.5, 0.0, -8.0 * dt * tri_k);
        add(1.0, 0.0, 8.0 * dt * tri_k);
        add(1.5, 0.0, -8.0 * dt * tri_k);
    }
    if saw_k != 0.0 {
        // the jump, and the bow's change of slope at the wrap
        add(1.0, -2.0 * saw_k, 8.0 * bow * dt * saw_k);
    }
}

/// The continuous controls, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// Oscillator 2 and 3's pitch ratios (tune and tracking error) and oscillator 1's
    /// tracking.
    ratio: [f32; 3],
    lvl2: f32,
    lvl3: f32,
    /// The mixer's gain into the input pair, and how much of the output loops back.
    drive: f32,
    feedback: f32,
    /// log2 Hz, with the keytrack and the card's tolerance
    cutoff: f32,
    emphasis: f32,
    /// How far the poles sit above the cutoff (less as Emphasis rises).
    spread: f32,
    contour: f32,
}

impl Ramp {
    fn from(ctx: &VoiceCtx, tol: &Tolerances, age: f32) -> Self {
        let v = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let s = age / 0.5;
        let octaves = (ctx.note - 48.0) / 12.0;
        let track = |o: usize| TRACK_CENTS * s * tol.track[o] * octaves / 1200.0;
        let keytrack = v(m::KEYTRACK).round() / 3.0;
        Self {
            ratio: [track(0).exp2(), (v(m::TUNE2) / 12.0 + track(1)).exp2(), (v(m::TUNE3) / 12.0 + track(2)).exp2()],
            lvl2: v(m::LVL2),
            lvl3: v(m::LVL3),
            drive: 0.35 * (v(m::DRIVE) * 4.5).exp2(),
            feedback: ((v(m::DRIVE) - 0.75) / 0.25).clamp(0.0, 1.0),
            cutoff: v(m::CUTOFF).log2() + keytrack * octaves + (1.0 + CUTOFF_TOL * s * tol.cutoff).log2(),
            emphasis: v(m::EMPHASIS).clamp(0.0, 1.0),
            spread: POLE_SPREAD.powf(1.0 - v(m::EMPHASIS).clamp(0.0, 1.0)),
            contour: v(m::CONTOUR),
        }
    }

    fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        let l = |x: f32, y: f32| x + (y - x) * t;
        Self {
            ratio: [l(a.ratio[0], b.ratio[0]), l(a.ratio[1], b.ratio[1]), l(a.ratio[2], b.ratio[2])],
            lvl2: l(a.lvl2, b.lvl2),
            lvl3: l(a.lvl3, b.lvl3),
            drive: l(a.drive, b.drive),
            feedback: l(a.feedback, b.feedback),
            cutoff: l(a.cutoff, b.cutoff),
            emphasis: l(a.emphasis, b.emphasis),
            spread: l(a.spread, b.spread),
            contour: l(a.contour, b.contour),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Attack,
    Decay,
    Release,
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    card: usize,
    /// Oscillator phases (cycles), their band-limiting, and the AC coupling's last
    /// input and output.
    ph: [f32; 3],
    bl: [Corrector; 3],
    ac: [(f32, f32); 3],
    /// The waves playing, the ones fading out, and the fade (1 → 0).
    waves: [u8; 3],
    old: [u8; 3],
    fade: f32,
    /// The filter contour.
    env: f32,
    stage: Stage,
    ladder: NonlinearLadder,
    down: Halfband,
    /// The input pair's last input and its antiderivative.
    pair: (f32, f32),
    /// The output's coupling capacitor: its last input and output.
    dc: (f32, f32),
    /// The feedback loop: the last filter output and its coupling capacitor's state.
    fb: f32,
    fb_hp: (f32, f32),
    /// Jitter's low-pass per oscillator, the noise source and the pink filter.
    jitter: [f32; 3],
    rng: u32,
    pink: [f32; 3],
    /// The drift knot the voice is in (absolute, in KNOTs) and each oscillator's drift
    /// ratio at its two ends.
    knot: u64,
    drift: [[f32; 2]; 3],
    last: Ramp,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            card: 0,
            ph: [0.0; 3],
            bl: [Corrector::default(); 3],
            ac: [(0.0, 0.0); 3],
            waves: [SAW; 3],
            old: [SAW; 3],
            fade: 0.0,
            env: 0.0,
            stage: Stage::Release,
            ladder: NonlinearLadder::default(),
            down: Halfband::new(),
            pair: (0.0, 0.0),
            dc: (0.0, 0.0),
            fb: 0.0,
            fb_hp: (0.0, 0.0),
            jitter: [0.0; 3],
            rng: 1,
            pink: [0.0; 3],
            knot: u64::MAX,
            drift: [[1.0; 2]; 3],
            last: Ramp::default(),
        }
    }
}

pub struct Walnut {
    sample_rate: f32,
    tables: &'static Tables,
    voices: Vec<Voice>,
    cards: [Card; CARDS],
    next: usize,
}

impl Default for Walnut {
    fn default() -> Self {
        let mut cards = [Card::default(); CARDS];
        for (i, c) in cards.iter_mut().enumerate() {
            c.tol = Tolerances::seeded(i);
        }
        Self { sample_rate: 48_000.0, tables: tables(), voices: Vec::new(), cards, next: 0 }
    }
}

impl Walnut {
    /// For tests: the card voice `voice` plays on.
    pub fn card_of(&self, voice: usize) -> usize {
        self.voices[voice].card
    }

    /// For tests: voice `voice`'s filter contour (0..1).
    pub fn contour(&self, voice: usize) -> f32 {
        self.voices[voice].env
    }
}

/// The waves chosen by the macros.
fn chosen(ctx: &VoiceCtx) -> [u8; 3] {
    let c = |i: usize, n: usize| (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1);
    [c(m::WAVE1, 6) as u8, c(m::WAVE2, 6) as u8, WAVE3_IDS[c(m::WAVE3, 7)]]
}

impl Instrument for Walnut {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        *self = Self::default();
        self.sample_rate = sample_rate;
        self.voices = (0..SLOTS).map(|i| Voice { rng: 0x9e37_79b9 ^ (i as u32 + 1).wrapping_mul(0x85eb_ca6b), ..Voice::default() }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let card = self.next;
        self.next = (self.next + 1) % CARDS;
        let c = &self.cards[card];
        let age = INFO.macros[m::AGE].map(ctx.macros[m::AGE]);
        let v = &mut self.voices[voice];
        v.card = card;
        // the card's oscillators ran on at their last pitch since it last played
        let idle = ctx.clock.saturating_sub(c.clock) as f64;
        for o in 0..3 {
            v.ph[o] = (c.phase[o] as f64 + c.dt[o] * idle).fract() as f32;
        }
        v.waves = chosen(ctx);
        v.old = v.waves;
        v.fade = 0.0;
        // the coupling capacitors have long settled on running oscillators: start each
        // at its steady state, so a note doesn't begin with a thump
        // and the band-limiter's delay holds the wave just played, not the last note's
        let bow = BOW * age / 0.5;
        v.last = Ramp::from(ctx, &c.tol, age);
        let osr = self.sample_rate * OVER as f32;
        for o in 0..3 {
            let id = v.waves[o];
            let x = if id == NOISE { 0.0 } else { value(id, v.ph[o], bow) };
            v.ac[o] = (x, x);
            let dt = note_hz(ctx.note) / osr * v.last.ratio[o];
            v.bl[o].reset();
            for k in (1..=DELAY).rev() {
                let p = (v.ph[o] - k as f32 * dt).rem_euclid(1.0);
                v.bl[o].push(if id == NOISE { 0.0 } else { value(id, p, bow) });
            }
        }
        // the contour retriggers from where it is; the ladder and couplings carry on
        v.stage = Stage::Attack;
        v.knot = u64::MAX;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].stage = Stage::Release;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let osr = sr * OVER as f32;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let age = mac(m::AGE);
        let s = age / 0.5;
        let card = self.voices[voice].card;
        let tol = self.cards[card].tol;
        let v = &mut self.voices[voice];

        // a wave change crossfades over 2 ms
        let want = chosen(ctx);
        if want != v.waves {
            v.old = v.waves;
            v.waves = want;
            v.fade = 1.0;
        }
        let fade_step = 1.0 / (0.002 * osr);

        // the contour's rates, with the card's tolerance on its times
        let times = 1.0 + TIME_TOL * s * tol.times;
        let attack = mac(m::FATTACK) * times;
        let decay = mac(m::FDECAY) * times;
        let sustain = mac(m::FSUSTAIN);
        // charging toward 1.25 reaches 1 at the attack time: τ = A / ln 5
        let a_coef = 1.0 - (-(ATTACK_TARGET / (ATTACK_TARGET - 1.0)).ln() / (attack * sr)).exp();
        // decay and release fall 60 dB in the decay time
        let d_coef = (-6.908 / (decay * sr)).exp();

        let levels = [0, 1, 2].map(|o| (LEVEL_TOL_DB * s * tol.level[o] / 20.0 * std::f32::consts::LOG2_10).exp2());
        let bleed = if age > 0.0 { BLEED } else { 0.0 };
        let caps = [0, 1, 2, 3].map(|i| 1.0 + CAP_TOL * s * tol.caps[i]);
        let reso_tol = 1.0 + RESO_TOL * s * tol.reso;
        let bow = BOW * s;
        let jitter = JITTER_CENTS * s * std::f32::consts::LN_2 / 1200.0;
        // the AC coupling: a one-pole high-pass per oscillator (off at Age 0)
        let ac = if age > 0.0 { 1.0 / (1.0 + 2.0 * PI * AC_HZ * s / osr) } else { 1.0 };
        // jitter's 2 kHz low-pass
        let jit_lp = 1.0 - (-2.0 * PI * 2_000.0 / sr).exp();
        // the output's coupling capacitor (off at Age 0)
        let dc_hp = if age > 0.0 { 1.0 / (1.0 + 2.0 * PI * OUT_HZ * s / sr) } else { 1.0 };
        // the loop's coupling capacitor (20 Hz)
        let fb_hp = 1.0 / (1.0 + 2.0 * PI * 20.0 / osr);
        let base = note_hz(ctx.note) / osr;
        let tb = self.tables;

        let (from, to) = (v.last, Ramp::from(ctx, &tol, age));
        v.last = to;
        let step = 1.0 / l.len().max(1) as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let c = Ramp::lerp(&from, &to, (i + 1) as f32 * step);
            // drift and offset, from knots on absolute time
            let n = ctx.clock + i as u64;
            if n / KNOT != v.knot {
                v.knot = n / KNOT;
                for o in 0..3 {
                    for (e, d) in v.drift[o].iter_mut().enumerate() {
                        let t = ((v.knot + e as u64) * KNOT) as f64 / sr as f64;
                        let cents = s * (OFFSET_CENTS * tol.offset[o] + DRIFT_CENTS * drift(card, o, t));
                        *d = (cents / 1200.0).exp2();
                    }
                }
            }
            let frac = (n % KNOT) as f32 / KNOT as f32;

            // the contour
            match v.stage {
                Stage::Attack => {
                    v.env += (ATTACK_TARGET - v.env) * a_coef;
                    if v.env >= 1.0 {
                        v.env = 1.0;
                        v.stage = Stage::Decay;
                    }
                }
                Stage::Decay => v.env = sustain + (v.env - sustain) * d_coef,
                Stage::Release => v.env = flush(v.env * d_coef),
            }
            let hz = (c.cutoff + c.contour * v.env).clamp(3.0, 15.0).exp2();
            let g = prewarp(hz, osr) * c.spread;
            let k = c.emphasis * K_MAX * reso_tol;
            // jitter: white noise low-passed, as a tiny pitch wobble on each oscillator
            let mut wobble = [1.0f32; 3];
            if jitter > 0.0 {
                for (o, w) in wobble.iter_mut().enumerate() {
                    v.jitter[o] += (white(&mut v.rng) - v.jitter[o]) * jit_lp;
                    *w = 1.0 + jitter * v.jitter[o];
                }
            }

            let mut sub = [0.0f32; OVER];
            for x_out in sub.iter_mut() {
                let mut osc = [0.0f32; 3];
                for o in 0..3 {
                    let ratio = c.ratio[o] * (v.drift[o][0] + (v.drift[o][1] - v.drift[o][0]) * frac);
                    let dt = (base * ratio * wobble[o]).min(0.45);
                    let (id, old) = (v.waves[o], v.old[o]);
                    let fade = if old != id { v.fade } else { 0.0 };
                    let p1 = v.ph[o] + dt;
                    corners(&mut v.bl[o], tb, id, v.ph[o], p1, dt, bow, 1.0 - fade);
                    if fade > 0.0 {
                        corners(&mut v.bl[o], tb, old, v.ph[o], p1, dt, bow, fade);
                    }
                    let ph = p1 - p1.floor();
                    v.ph[o] = ph;
                    let mut naive = |w: u8| {
                        if w == NOISE {
                            // pink noise (Paul Kellet's three-pole economy filter)
                            let white = white(&mut v.rng);
                            let p = &mut v.pink;
                            p[0] = 0.997_65 * p[0] + white * 0.099_046;
                            p[1] = 0.963 * p[1] + white * 0.296_516_4;
                            p[2] = 0.57 * p[2] + white * 1.052_691_3;
                            0.25 * (p[0] + p[1] + p[2] + white * 0.184_8)
                        } else {
                            value(w, ph, bow)
                        }
                    };
                    let mut n = naive(id);
                    if fade > 0.0 {
                        n = n * (1.0 - fade) + naive(old) * fade;
                    }
                    let x = v.bl[o].push(n);
                    // AC coupling
                    let (px, py) = v.ac[o];
                    let y = if ac < 1.0 { ac * (py + x - px) } else { x };
                    v.ac[o] = (x, flush(y));
                    osc[o] = y;
                }
                if v.fade > 0.0 {
                    v.fade = (v.fade - fade_step).max(0.0);
                }
                let lvl = |x: f32| if x > 0.0 { x } else { bleed };
                let mix = osc[0] * levels[0] + osc[1] * levels[1] * lvl(c.lvl2) + osc[2] * levels[2] * lvl(c.lvl3) + c.feedback * v.fb;
                // the input pair, its aliasing reduced by its antiderivative (ADAA), then
                // the ladder (with a little of the pass band given back)
                let u = mix * c.drive;
                let lc = log_cosh(u);
                let x = if (u - v.pair.0).abs() > 1e-3 { (lc - v.pair.1) / (u - v.pair.0) } else { fast_tanh(0.5 * (u + v.pair.0)) };
                v.pair = (u, lc);
                let y = v.ladder.tick(x * (1.0 + MAKEUP * k), g, caps, k);
                // the loop's coupling capacitor
                let (px, py) = v.fb_hp;
                let hp = fb_hp * (py + y - px);
                v.fb_hp = (y, flush(hp));
                v.fb = hp;
                // the VCA's input stage bends a little (oversampled, so it doesn't alias)
                *x_out = fast_tanh(0.5 * y) / 0.5;
            }
            // the output's coupling capacitor takes away the DC the input pair makes
            // from a lopsided mix
            let y = v.down.process(sub[0], sub[1]);
            let hp = if dc_hp < 1.0 {
                let (px, py) = v.dc;
                let hp = dc_hp * (py + y - px);
                v.dc = (y, flush(hp));
                hp
            } else {
                y
            };
            let out = soft_limit(OUT * hp);
            *a = out;
            *b = out;
        }
        v.down.settle();
        for bl in &mut v.bl {
            bl.settle();
        }
        // the card's oscillators carry on from here
        let ratio = to.ratio;
        let cd = &mut self.cards[card];
        cd.phase = v.ph;
        for ((dt, r), drift) in cd.dt.iter_mut().zip(ratio).zip(&v.drift) {
            *dt = (base * r * drift[0]) as f64 * OVER as f64;
        }
        cd.clock = ctx.clock + l.len() as u64;
    }
}
