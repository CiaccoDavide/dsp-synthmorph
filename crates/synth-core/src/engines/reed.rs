//! "Bellows": free reeds. Accordion, harmonica and harmonium from one reed model: the
//! air through the slot is a clipped sine, `max(0, sin φ − c) / (1 − c)`, its corners
//! smoothed with polyBLAMP, so a reed is a train of rounded pulses whose width falls as
//! the clip level c rises (brighter). Register switches pick up to five reeds a key
//! (an octave down, at pitch, tuned Musette Hz above and below, an octave up), Pressure
//! is the bellows (louder, brighter, a little flat), and each kind has its chamber:
//! the accordion's tone chamber, the harmonica player's hands, the harmonium's box.
//!
//! Three extras: Stradella buttons (the left hand: each octave of keys is a row of
//! buttons, bass notes or major, minor, seventh or diminished chords, all in fixed
//! octaves), the bellows' reversal (a pressure dip every Reversal seconds, timed from
//! the part's clock, so every voice dips together), and harmonica hole bends (the draw
//! notes that bend on a 10-hole harp go flat under hard pressure).
//!
//! The part brings the amp envelope, velocity, level, pan and pitch (D6). Pressure is
//! a macro: presets route the wheel, pressure, velocity or an envelope to it (D26).

use crate::dsp::blep::blamp;
use crate::dsp::svf::Svf;
use crate::dsp::{flush, prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};

pub const KINDS: &[&str] = &["Accordion", "Harmonica", "Harmonium"];
const ACCORDION: usize = 0;
const HARMONICA: usize = 1;
const HARMONIUM: usize = 2;

pub const REGISTERS: &[&str] = &["Clarinet", "Bassoon", "Piccolo", "Violin", "Musette", "Oboe", "Organ", "Tango", "Accordion", "Master"];
/// The reeds: an octave down, Musette Hz below, at pitch, Musette Hz above, an octave up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reed {
    L,
    MMinus,
    M,
    MPlus,
    H,
}
use Reed::*;
/// Each register's reeds, in `REGISTERS` order.
pub const REGISTER_REEDS: [&[Reed]; 10] = [&[M], &[L], &[H], &[M, MPlus], &[MMinus, M, MPlus], &[M, H], &[L, H], &[L, M], &[L, M, MPlus], &[L, MMinus, M, MPlus, H]];

pub const BUTTONS: &[&str] = &["Off", "Stradella"];
pub const KEYS: &[&str] = &["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// The most reeds a voice sounds (a Stradella chord: three notes, two reeds each).
pub const MAX_REEDS: usize = 6;

/// Stradella rows by the key's octave: bass from below 48, then major, minor, seventh
/// and diminished chords, each 12 keys from 48. The chords' notes from the root
/// (the seventh without its fifth, the diminished as root, minor third and sixth, as
/// the buttons sound them).
const ROW_START: u8 = 48;
const CHORDS: [[u8; 3]; 4] = [[0, 4, 7], [0, 3, 7], [0, 4, 10], [0, 3, 9]];
/// The bass note sounds in the octave from E2 (with a reed an octave down), the chords
/// in the octave from E3.
const BASS_LOW: u8 = 40;
const CHORD_LOW: u8 = 52;

/// The reed's clip level: each kind's base (the harmonium's reeds are softer, the
/// harmonica's brighter), how far Bright and Pressure move it, and its limits. At high
/// notes it is held where the pulse stays at least `MIN_PULSE` samples wide.
const CLIP_BASE: [f32; 3] = [0.2, 0.35, -0.1];
const CLIP_BRIGHT: f32 = 0.6;
const CLIP_PRESSURE: f32 = 0.9;
const CLIP_RANGE: (f32, f32) = (-0.6, 0.92);
const MIN_PULSE: f32 = 4.0;
/// Pressure: the reed speaks above this, and its swing grows as `((P − P0) / (1 − P0))^1.2`.
const SPEAK_AT: f32 = 0.08;
/// Sag: Pressure from 0.2 to 1 pulls the pitch down by Sag × this (cents).
const SAG_CENTS: f32 = 30.0;
const SAG_FROM: f32 = 0.2;
/// Speak: the reed grows in with a time constant of Speak / 3 (the harmonium's twice as
/// slow), starting this many cents flat and this much darker (clip level).
const SPEAK_FLAT: f32 = 10.0;
const SPEAK_DARK: f32 = 0.6;
const HARMONIUM_SPEAK: f32 = 2.0;
/// Air: noise through a band-pass (Hz, damping), continuous at this share of Air (the
/// harmonica's full), plus a puff while the reed starts.
const AIR_HZ: f32 = 2500.0;
const AIR_K: f32 = 1.0;
const AIR_LEVEL: f32 = 0.15;
const AIR_STEADY: [f32; 3] = [0.25, 1.0, 0.25];
const AIR_PUFF: f32 = 1.5;
/// Wear: each reed of each key is out by up to Wear × this (cents), the same every time.
const WEAR_CENTS: f32 = 10.0;
/// The chambers. Accordion: a resonant low-pass (Hz), its damping from open to deep.
/// Harmonica: the hands, two peaks (Hz, damping, gain). Harmonium: a box peak (Hz,
/// damping, gain) and a low-pass from open to closed (Hz).
const ACC_HZ: f32 = 1200.0;
const ACC_K: (f32, f32) = (1.2, 0.4);
const HANDS: [(f32, f32, f32); 2] = [(700.0, 0.6, 1.5), (1800.0, 0.7, 1.0)];
const HANDS_THIN: f32 = 0.3;
const BOX: (f32, f32, f32) = (300.0, 0.7, 1.2);
const BOX_LP: (f32, f32) = (6000.0, 2400.0);
/// Reversal: the dip at each turn of the bellows (s, depth of Pressure).
const DIP: f32 = 0.12;
const DIP_DEPTH: f32 = 0.5;
const REVERSAL_OFF: f32 = 0.5;
/// Harmonica hole bends: for a harp in C (hole 1 blows C4), the draw notes that bend,
/// in semitones from the harp's C, and how far each bends at full: holes 1, 2, 3, 4, 6.
const HARP_LOW: u8 = 60;
pub const HOLE_BENDS: [(u8, f32); 5] = [(2, 1.0), (7, 2.0), (11, 3.0), (14, 1.0), (21, 1.0)];
/// Hole bends start at this Pressure and are full at 1.
const BEND_FROM: f32 = 0.6;
/// Output: the DC blocker (Hz), the level (reeds summed as 1/sqrt(count)) and the
/// stereo spread of the reeds at Width 1.
const DC_HZ: f32 = 20.0;
const OUT: f32 = 1.4;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const KIND: usize = 0;
    pub const REGISTER: usize = 1;
    pub const MUSETTE: usize = 2;
    pub const PRESSURE: usize = 3;
    pub const BRIGHT: usize = 4;
    pub const SPEAK: usize = 5;
    pub const AIR: usize = 6;
    pub const CHAMBER: usize = 7;
    pub const SAG: usize = 8;
    pub const WEAR: usize = 9;
    pub const WIDTH: usize = 10;
    pub const BUTTONS: usize = 11;
    pub const REVERSAL: usize = 12;
    pub const HARPKEY: usize = 13;
    pub const HOLEBEND: usize = 14;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "reed",
    name: "Bellows",
    blurb: "Free reeds: accordion, harmonica and harmonium, with musette tuning, register switches and bellows pressure",
    macros: &[
        MacroSpec::new("kind", "Kind", (0.0, 2.0, 0.0), "", MacroScale::Choice(KINDS)).with_blurb("Which free-reed instrument: its reeds and its chamber"),
        MacroSpec::new("register", "Register", (0.0, 9.0, 4.0), "", MacroScale::Choice(REGISTERS)).with_blurb("Which reeds sound: an octave down, at pitch (one, two or three, beating), an octave up"),
        MacroSpec::new("musette", "Musette", (0.0, 10.0, 5.0), "Hz", MacroScale::Linear).with_blurb("How fast the detuned reeds waver against each other, the same speed on every key"),
        MacroSpec::new("pressure", "Pressure", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("The bellows: louder, brighter and a little flatter. Route the wheel or an envelope here"),
        MacroSpec::new("bright", "Bright", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The reed's edge: mellow to buzzy"),
        MacroSpec::new("speak", "Speak", (0.005, 0.3, 0.03), "s", MacroScale::Log).with_blurb("How long a reed takes to start speaking: it starts dark, small and a little flat"),
        MacroSpec::new("air", "Air", (0.0, 1.0, 0.15), "%", MacroScale::Linear).with_blurb("Breath and valve noise"),
        MacroSpec::new("chamber", "Chamber", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("The tone chamber, the cupped hands or the wooden box: drier to deeper"),
        MacroSpec::new("sag", "Sag", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much hard pressure pulls the pitch flat (up to 30 cents)"),
        MacroSpec::new("wear", "Wear", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Fixed random tuning per reed: from new to old and wobbly, the same every time"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("Spreads the reeds left and right"),
        MacroSpec::new("buttons", "Buttons", (0.0, 1.0, 0.0), "", MacroScale::Choice(BUTTONS))
            .with_blurb("Stradella: each octave of keys is a row of left-hand buttons. Below C3 bass notes, then major, minor, seventh and diminished chords"),
        MacroSpec::new("reversal", "Reversal", (0.0, 8.0, 0.0), "s", MacroScale::Linear).with_blurb("The bellows turn every this many seconds, with a short dip in pressure; below 0.5 s is off"),
        MacroSpec::new("harpkey", "Harp key", (0.0, 11.0, 0.0), "", MacroScale::Choice(KEYS)).with_blurb("Harmonica: the harp's key, which sets the holes that bend"),
        MacroSpec::new("holebend", "Hole bend", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Harmonica: how far hard pressure bends the draw notes that bend on a real harp (up to 3 semitones)"),
    ],
};

/// One reed of a voice for a render call: its pitch (MIDI, before sag and Speak), its
/// offset in Hz (musette), its pan (-1..1) and its index for Wear.
#[derive(Clone, Copy, Debug, Default)]
struct Spec {
    note: f32,
    hz: f32,
    pan: f32,
    wear: u32,
}

/// `x` folded into the octave from `low`.
fn fold(x: i32, low: u8) -> f32 {
    let low = i32::from(low);
    (low + (x - low).rem_euclid(12)) as f32
}

/// A hash of key and reed to -1..1 (Wear, start phases).
fn hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ 0x27D4_EB2F;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// The reeds `key` sounds, for the macros in `ctx`: writes them and returns how many.
fn reeds(ctx: &VoiceCtx, out: &mut [Spec; MAX_REEDS]) -> usize {
    let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
    let musette = mac(m::MUSETTE);
    let width = mac(m::WIDTH);
    let bend = ctx.note - f32::from(ctx.key);
    if choice(ctx, m::BUTTONS, BUTTONS.len()) == 1 {
        let key = i32::from(ctx.key);
        if ctx.key < ROW_START {
            let root = fold(key, BASS_LOW) + bend;
            out[0] = Spec { note: root - 12.0, hz: 0.0, pan: -0.3 * width, wear: 0 };
            out[1] = Spec { note: root, hz: 0.0, pan: 0.3 * width, wear: 1 };
            return 2;
        }
        let row = ((ctx.key - ROW_START) / 12).min(3) as usize;
        for (j, iv) in CHORDS[row].iter().enumerate() {
            let note = fold(key + i32::from(*iv), CHORD_LOW) + bend;
            let pan = (j as f32 - 1.0) * 0.6 * width;
            out[2 * j] = Spec { note, hz: 0.0, pan, wear: 2 * j as u32 };
            out[2 * j + 1] = Spec { note, hz: musette, pan: pan + 0.2 * width, wear: 2 * j as u32 + 1 };
        }
        return 6;
    }
    let set = REGISTER_REEDS[choice(ctx, m::REGISTER, REGISTERS.len())];
    for (k, r) in set.iter().enumerate() {
        let (note, hz, pan) = match r {
            L => (ctx.note - 12.0, 0.0, -1.0),
            MMinus => (ctx.note, -musette, -0.5),
            M => (ctx.note, 0.0, 0.0),
            MPlus => (ctx.note, musette, 0.5),
            H => (ctx.note + 12.0, 0.0, 1.0),
        };
        out[k] = Spec { note, hz, pan: pan * width, wear: *r as u32 };
    }
    set.len()
}

fn choice(ctx: &VoiceCtx, i: usize, n: usize) -> usize {
    (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1)
}

/// The reed's swing for a bellows pressure.
fn swing(p: f32) -> f32 {
    ((p - SPEAK_AT) / (1.0 - SPEAK_AT)).max(0.0).powf(1.2)
}

/// The pressure dip at the bellows' turns, `t` seconds into the part's clock: 1 except
/// within half a dip of every multiple of `stroke` after the first.
pub fn reversal(t: f32, stroke: f32) -> f32 {
    if stroke < REVERSAL_OFF || t + 0.5 * DIP < stroke {
        return 1.0;
    }
    let u = (t + 0.5 * DIP) % stroke;
    if u < DIP {
        let s = (PI * u / DIP).sin();
        1.0 - DIP_DEPTH * s * s
    } else {
        1.0
    }
}

/// The hole bend (semitones, before Pressure) of `key` on a harp in `harp` (0 = C).
pub fn hole_bend(key: u8, harp: usize) -> f32 {
    let low = i32::from(HARP_LOW) + harp as i32;
    let r = i32::from(key) - low;
    HOLE_BENDS.iter().find(|(n, _)| i32::from(*n) == r).map_or(0.0, |&(_, b)| b)
}

/// The controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// The reeds' frequencies (Hz, before Speak), their pan gains.
    hz: [f32; MAX_REEDS],
    gl: [f32; MAX_REEDS],
    gr: [f32; MAX_REEDS],
    /// The clip level (before Speak) and its highest value at these frequencies.
    clip: f32,
    clip_max: f32,
    /// The swing (from Pressure) and the steady air.
    swing: f32,
    air: f32,
}

#[derive(Clone, Debug, Default)]
struct Voice {
    phase: [f32; MAX_REEDS],
    count: usize,
    /// The Speak onset, 0 at the note to 1.
    onset: f32,
    seed: u32,
    last: Ramp,
    dc: [(f32, f32); 2],
    chamber: [[Svf; 2]; 2],
    lp: [f32; 2],
    air: Svf,
}

pub struct Bellows {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Bellows {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

impl Bellows {
    fn ramp(&self, ctx: &VoiceCtx, count: &mut usize) -> Ramp {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let kind = choice(ctx, m::KIND, KINDS.len());
        let t = ctx.clock as f32 / sr;
        let p = mac(m::PRESSURE) * reversal(t, mac(m::REVERSAL));
        let mut specs = [Spec::default(); MAX_REEDS];
        let n = reeds(ctx, &mut specs);
        *count = n;
        // pitch: the sag, and on a harmonica's bending holes the hole bend
        let mut cents = -mac(m::SAG) * SAG_CENTS * ((p - SAG_FROM) / (1.0 - SAG_FROM)).max(0.0);
        if kind == HARMONICA && choice(ctx, m::BUTTONS, BUTTONS.len()) == 0 {
            let depth = hole_bend(ctx.key, choice(ctx, m::HARPKEY, KEYS.len()));
            if depth > 0.0 {
                let u = ((p - BEND_FROM) / (1.0 - BEND_FROM)).clamp(0.0, 1.0);
                cents -= 100.0 * depth * mac(m::HOLEBEND) * u * u * (3.0 - 2.0 * u);
            }
        }
        let wear = mac(m::WEAR) * WEAR_CENTS;
        let mut r = Ramp { clip_max: CLIP_RANGE.1, ..Ramp::default() };
        let norm = 1.0 / (n as f32).sqrt();
        for (k, s) in specs[..n].iter().enumerate() {
            let c = cents + wear * hash(u32::from(ctx.key), s.wear);
            let hz = (note_hz(s.note + c / 100.0) + s.hz).clamp(1.0, 0.45 * sr);
            r.hz[k] = hz;
            // above an eighth of the rate even the widest pulse is under MIN_PULSE samples:
            // then the clip stays at its lowest
            r.clip_max = r.clip_max.min((MIN_PULSE * TAU * hz / sr).min(PI).cos().max(CLIP_RANGE.0));
            let a = (s.pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * PI;
            r.gl[k] = a.cos() * norm;
            r.gr[k] = a.sin() * norm;
        }
        r.clip = CLIP_BASE[kind] + CLIP_BRIGHT * (mac(m::BRIGHT) - 0.5) + CLIP_PRESSURE * (p - 0.5);
        r.swing = swing(p);
        r.air = mac(m::AIR) * AIR_LEVEL;
        r
    }
}

impl Instrument for Bellows {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = (0..SLOTS).map(|i| Voice { seed: 0x5DEE_CE66u32.wrapping_mul(i as u32 + 1) | 1, ..Voice::default() }).collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mut count = 0;
        let ramp = self.ramp(ctx, &mut count);
        let v = &mut self.voices[voice];
        // reeds aren't phase-locked: each starts where the slot and the key say
        for (k, ph) in v.phase.iter_mut().enumerate() {
            *ph = 0.5 + 0.5 * hash(voice as u32 * 131 + u32::from(ctx.key), 17 + k as u32);
        }
        v.count = count;
        v.onset = 0.0;
        v.last = ramp;
        v.dc = [(0.0, 0.0); 2];
        v.chamber = [[Svf::default(); 2]; 2];
        v.lp = [0.0; 2];
        v.air.reset();
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let n = l.len().min(r.len());
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let kind = choice(ctx, m::KIND, KINDS.len());
        let chamber = mac(m::CHAMBER);
        let speak = mac(m::SPEAK) * if kind == HARMONIUM { HARMONIUM_SPEAK } else { 1.0 };
        let onset_a = 1.0 - (-3.0 / (speak * sr)).exp();
        let mut count = 0;
        let to = self.ramp(ctx, &mut count);
        let dc = (-TAU * DC_HZ / sr).exp();
        // the chamber, per kind
        let acc_g = prewarp(ACC_HZ, sr);
        let acc_k = ACC_K.0 + (ACC_K.1 - ACC_K.0) * chamber;
        let hands_g = HANDS.map(|(hz, _, _)| prewarp(hz, sr));
        let box_g = prewarp(BOX.0, sr);
        let box_lp = (-TAU * (BOX_LP.0 + (BOX_LP.1 - BOX_LP.0) * chamber) / sr).exp();
        let air_g = prewarp(AIR_HZ.min(0.45 * sr), sr);
        let air_steady = AIR_STEADY[kind];
        let v = &mut self.voices[voice];
        // a register switch mid-note: new reeds start from their own phases
        if count != v.count {
            v.count = count;
            v.last.hz = to.hz;
        }
        let from = v.last;
        v.last = to;
        let step = 1.0 / n.max(1) as f32;
        // the clip's corner, at the call's ends (Speak darkens it while the reed starts)
        let corner = |clip: f32, onset: f32, max: f32| (clip - SPEAK_DARK * (1.0 - onset)).clamp(CLIP_RANGE.0, max.min(CLIP_RANGE.1));
        let onset_end = 1.0 - (1.0 - v.onset) * (1.0 - onset_a).powi(n as i32);
        let c0 = corner(from.clip, v.onset, from.clip_max.min(to.clip_max));
        let c1 = corner(to.clip, onset_end, from.clip_max.min(to.clip_max));
        let (th0, th1) = (c0.asin(), c1.asin());
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            v.onset += (1.0 - v.onset) * onset_a;
            let flat = 1.0 - SPEAK_FLAT * (std::f32::consts::LN_2 / 1200.0) * (1.0 - v.onset);
            let th = th0 + (th1 - th0) * t;
            let c = th.sin();
            let open = 1.0 / (1.0 - c);
            // the slot opens at phase p1 and closes at p2; the flow's slope jumps up by
            // k (per cycle) at both
            let p1 = th * (1.0 / TAU);
            let p2 = 0.5 - p1;
            let k = TAU * th.cos() * open;
            // the flow's mean over a cycle, taken off at the source: a change of clip
            // level (a harder note) moves it, and the DC blocker alone would thump
            let mean = (2.0 * th.cos() - c * (PI - 2.0 * th)) * open * (1.0 / TAU);
            let (mut sl, mut sr_) = (0.0f32, 0.0f32);
            for j in 0..count {
                let hz = from.hz[j] + (to.hz[j] - from.hz[j]) * t;
                let dt = hz * flat / sr;
                let mut ph = v.phase[j] + dt;
                ph -= ph.floor();
                v.phase[j] = ph;
                let naive = ((TAU * ph).sin() - c).max(0.0) * open;
                let mut t1 = ph - p1;
                t1 -= t1.floor();
                let mut t2 = ph - p2;
                t2 -= t2.floor();
                let y = naive + k * dt * (blamp(t1, dt) + blamp(t2, dt)) - mean;
                let gl = from.gl[j] + (to.gl[j] - from.gl[j]) * t;
                let gr = from.gr[j] + (to.gr[j] - from.gr[j]) * t;
                sl += gl * y;
                sr_ += gr * y;
            }
            let swing = (from.swing + (to.swing - from.swing) * t) * v.onset;
            let air_amt = (from.air + (to.air - from.air) * t) * (air_steady + AIR_PUFF * (1.0 - v.onset));
            let mut seed = v.seed;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            v.seed = seed;
            let noise = (seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
            let breath = air_amt * v.air.tick_g(noise, air_g, AIR_K).bp;
            let mut out = [0.0f32; 2];
            for (ch, x) in [sl, sr_].into_iter().enumerate() {
                // what's left of the mean (ramps, Speak): block it, then the swing and the breath
                let y = x - v.dc[ch].0 + dc * v.dc[ch].1;
                v.dc[ch] = (x, flush(y));
                let y = swing * (y + breath);
                let f = &mut v.chamber[ch];
                out[ch] = match kind {
                    ACCORDION => y + chamber * (f[0].tick_g(y, acc_g, acc_k).lp - y),
                    HARMONICA => {
                        let p = HANDS[0].2 * f[0].tick_g(y, hands_g[0], HANDS[0].1).bp + HANDS[1].2 * f[1].tick_g(y, hands_g[1], HANDS[1].1).bp;
                        y * (1.0 - HANDS_THIN * chamber) + chamber * p
                    }
                    _ => {
                        let x = y + chamber * BOX.2 * f[0].tick_g(y, box_g, BOX.1).bp;
                        v.lp[ch] = x + box_lp * (v.lp[ch] - x);
                        v.lp[ch]
                    }
                };
            }
            *a = soft_limit(OUT * out[0]);
            *b = soft_limit(OUT * out[1]);
        }
        v.lp = v.lp.map(flush);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reversal_dips_at_each_turn_after_the_first_stroke() {
        assert_eq!(reversal(1.0, 2.0), 1.0);
        assert!(reversal(2.0, 2.0) < 0.6);
        assert!(reversal(4.0, 2.0) < 0.6);
        assert_eq!(reversal(3.0, 2.0), 1.0);
        assert_eq!(reversal(2.0, 0.0), 1.0);
    }

    #[test]
    fn the_bending_holes_are_the_draw_notes_of_holes_1_to_4_and_6() {
        assert_eq!(hole_bend(62, 0), 1.0);
        assert_eq!(hole_bend(71, 0), 3.0);
        assert_eq!(hole_bend(72, 0), 0.0);
        // a harp in A: hole 3 draw is G#4
        assert_eq!(hole_bend(68 + 12, 9), 3.0);
    }

    #[test]
    fn folding_keeps_the_pitch_class_in_its_octave() {
        assert_eq!(fold(36, BASS_LOW), 48.0);
        assert_eq!(fold(45, BASS_LOW), 45.0);
        assert_eq!(fold(67, CHORD_LOW), 55.0);
    }
}
