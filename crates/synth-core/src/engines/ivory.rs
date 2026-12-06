//! "Ivory": a physically modelled acoustic piano (D93). Built in milestones: so far
//! the strings and the hammer (1), the unisons coupled at the bridge (2), the body
//! (3: `ivory_body.rs`, run once per part through `post`, D94), and the dampers, the
//! pedal's depth and the sympathetic strings (4, D95).
//!
//! **The string is modal.** Each partial n is a damped resonator at the stiff string's
//! frequency `n f0 sqrt((1 + B n²) / (1 + B))` (so partial 1 is the note), decaying at
//! `σn = b1 + b3 (nπ/L)²` (Chaigne and Askenfelt's loss law: a flat loss plus one that
//! grows with the square of the wavenumber), with modal mass `ρL/2`. Its state is a
//! complex amplitude rotated once a sample; the displacement is its imaginary part.
//! This follows the modal real-time piano of Bank, Zambon and Fontana (2010).
//!
//! **The hammer is a mass on a nonlinear felt spring.** It flies at the string at a
//! speed set by velocity and pushes with `F = K d^p` while the felt is compressed by
//! `d` (hammer minus string at the strike point, `sin(nπβ)` of each mode), with a small
//! Hunt–Crossley loss so it lets go smoothly. The force drives every mode, the modes
//! push back on the hammer, and the contact ends when the string throws the hammer off.
//! So everything about the strike (its contact time, its brightness growing with
//! speed, the thump of the pulse) comes out of the physics, not from an envelope.
//!
//! **The unisons.** A key has one, two or three strings, each mistuned by a seeded
//! amount scaled by Unison. The bridge takes a share of every partial's loss, but only
//! from the strings' common motion: mode by mode, it removes part of their mean each
//! sample. Strings in tune move as one and die at one, faster rate; mistuned, they
//! drift apart into motion the bridge can't take, and the note falls fast and then
//! rings on (Weinreich's double decay and aftersound), with beating. The soft pedal
//! makes the hammer miss one string and strike with softer felt.
//!
//! **The output** is the force the strings put on the bridge, `T Σ (nπ/L)(−1)ⁿ qn`.
//!
//! **The tables** (string length, tension, inharmonicity B, the fundamental's T60, the
//! loss b3, strike point, hammer mass and felt) are smooth curves through values from
//! published measurements and models (Chaigne and Askenfelt 1994; Conklin 1996; Young
//! 1952; Bank et al. 2010), for a concert grand; the parlour grand and the upright
//! scale them (shorter, stiffer strings that ring less).

use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, MACROS};
use crate::engines::ivory_body::Body;
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::PI;

pub const MODELS: &[&str] = &["Concert", "Parlour", "Upright"];
pub const MICS: &[&str] = &["Player", "Close", "Audience"];
pub const LIDS: &[&str] = &["Closed", "Half", "Open"];

/// Modes per string at most, and the highest mode frequency (Hz, and of the rate).
pub const MAX_MODES: usize = 96;
const MAX_HZ: f32 = 12_000.0;
const MAX_NYQUIST: f32 = 0.42;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const MODEL: usize = 0;
    pub const MIC: usize = 1;
    pub const LID: usize = 2;
    pub const BODY: usize = 10;
    pub const RESONANCE: usize = 9;
    pub const KNOCK: usize = 11;
    pub const MECHANICS: usize = 12;
    pub const CHARACTER: usize = 13;
    pub const HAMMER: usize = 3;
    pub const DYNAMICS: usize = 4;
    pub const STRETCH: usize = 6;
    pub const DECAY: usize = 7;
    pub const DAMPER: usize = 8;
    pub const UNISON: usize = 5;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "ivory",
    name: "Ivory",
    blurb: "A physically modelled acoustic piano: felt hammers on real strings, a soundboard, dampers, pedals and the whole instrument resonating",
    macros: &[
        MacroSpec::new("model", "Piano", (0.0, 2.0, 0.0), "", MacroScale::Choice(MODELS)).with_blurb("The instrument: a concert grand, a parlour grand or an upright"),
        MacroSpec::new("mic", "Mic", (0.0, 2.0, 0.0), "", MacroScale::Choice(MICS)).with_blurb("Where you listen from: the bench, inside the lid, or the hall"),
        MacroSpec::new("lid", "Lid", (0.0, 2.0, 2.0), "", MacroScale::Choice(LIDS)).with_blurb("The lid: closed is darker and closer, open is brighter and wider"),
        MacroSpec::new("hammer", "Hammer", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The felt: soft and mellow to hard and bright"),
        MacroSpec::new("dynamics", "Dynamics", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How wide a range of hammer speeds your velocity covers"),
        MacroSpec::new("unison", "Unison", (0.0, 3.0, 1.0), "×", MacroScale::Linear).with_blurb("How far each note's strings are out of tune with each other"),
        MacroSpec::new("stretch", "Stretch", (0.0, 1.5, 1.0), "×", MacroScale::Linear).with_blurb("The octave stretch a tuner gives a piano's stiff strings"),
        MacroSpec::new("decay", "Sustain", (0.5, 2.0, 1.0), "×", MacroScale::Log).with_blurb("Scales how long the strings ring"),
        MacroSpec::new("damper", "Damper", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How fast and firmly the dampers stop a note"),
        MacroSpec::new("resonance", "Resonance", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much the piano rings with itself: open strings and the duplex"),
        MacroSpec::new("body", "Soundboard", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much the body colours and lengthens the sound"),
        MacroSpec::new("phantom", "Knock", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The metallic bite of loud bass notes"),
        MacroSpec::new("mechanics", "Mechanics", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Key, damper and pedal noises"),
        MacroSpec::new("character", "Character", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("Key-to-key unevenness: a perfect machine to a worn piano"),
    ],
};

/// A smooth curve through `(key, value)` points, interpolated in log value (every
/// table here is positive and spans decades), clamped at both ends.
fn curve(points: &[(f32, f32)], key: f32) -> f32 {
    let (k0, v0) = points[0];
    if key <= k0 {
        return v0;
    }
    for w in points.windows(2) {
        let ((ka, va), (kb, vb)) = (w[0], w[1]);
        if key <= kb {
            let t = (key - ka) / (kb - ka);
            return (va.ln() + (vb.ln() - va.ln()) * t).exp();
        }
    }
    points[points.len() - 1].1
}

/// The concert grand's strings and hammers along the keyboard (MIDI keys).
mod concert {
    /// Speaking length (m).
    pub const LENGTH: &[(f32, f32)] = &[(21.0, 2.0), (36.0, 1.9), (48.0, 1.2), (60.0, 0.62), (72.0, 0.33), (84.0, 0.17), (96.0, 0.09), (108.0, 0.05)];
    /// Tension (N).
    pub const TENSION: &[(f32, f32)] = &[(21.0, 1500.0), (36.0, 750.0), (60.0, 670.0), (96.0, 750.0), (108.0, 700.0)];
    /// Inharmonicity B.
    pub const B: &[(f32, f32)] = &[(21.0, 2.8e-4), (33.0, 1.6e-4), (45.0, 1.4e-4), (57.0, 2.6e-4), (69.0, 5.0e-4), (81.0, 1.1e-3), (93.0, 3.0e-3), (105.0, 9.0e-3), (108.0, 1.3e-2)];
    /// The fundamental's T60 on one string (s).
    pub const T60: &[(f32, f32)] = &[(21.0, 30.0), (33.0, 25.0), (45.0, 18.0), (57.0, 12.0), (69.0, 8.0), (81.0, 4.0), (93.0, 1.8), (105.0, 0.8), (108.0, 0.6)];
    /// The loss that grows with the wavenumber squared, b3 (m²/s).
    pub const B3: &[(f32, f32)] = &[(21.0, 9.0e-4), (36.0, 7.5e-4), (48.0, 5.5e-4), (60.0, 3.0e-4), (96.0, 2.1e-3), (108.0, 3.0e-3)];
    /// The strike point, as a share of the length from the agraffe.
    pub const STRIKE: &[(f32, f32)] = &[(21.0, 0.125), (60.0, 0.12), (96.0, 0.09), (108.0, 0.08)];
    /// Hammer mass (kg), felt stiffness K and exponent p.
    pub const MASS: &[(f32, f32)] = &[(21.0, 6.5e-3), (36.0, 4.9e-3), (60.0, 2.97e-3), (96.0, 2.2e-3), (108.0, 2.0e-3)];
    pub const STIFF: &[(f32, f32)] = &[(21.0, 2.0e8), (36.0, 4.0e8), (60.0, 4.5e9), (96.0, 1.0e11), (108.0, 3.0e11)];
    pub const EXPONENT: &[(f32, f32)] = &[(21.0, 2.2), (36.0, 2.3), (60.0, 2.5), (96.0, 3.0), (108.0, 3.2)];
    /// The voicer's gain on each key, so a full-speed blow peaks near −6 dBFS along
    /// the keyboard (measured on the concert model with its unisons, every macro at
    /// its default; it steps where the strings per key change, at 29 and 48).
    pub const VOICE: &[(f32, f32)] = &[(21.0, 0.183), (24.0, 0.187), (28.0, 0.205), (29.0, 0.167), (33.0, 0.188), (36.0, 0.206), (45.0, 0.221), (47.0, 0.222), (48.0, 0.181), (51.0, 0.192), (60.0, 0.185), (78.0, 0.186), (84.0, 0.21), (90.0, 0.228), (96.0, 0.257), (99.0, 0.313), (102.0, 0.313), (105.0, 0.35), (108.0, 0.739)];
}

/// One key's string and hammer, for one piano model.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KeyModel {
    pub length: f32,
    pub tension: f32,
    pub b: f32,
    pub t60: f32,
    pub b3: f32,
    pub strike: f32,
    pub mass: f32,
    pub stiff: f32,
    pub exponent: f32,
    pub voice: f32,
}

impl KeyModel {
    /// Key `key` (MIDI, fractional) of piano `model` (0 concert, 1 parlour, 2 upright).
    pub fn new(model: usize, key: f32) -> Self {
        let k = key.clamp(21.0, 108.0);
        let mut s = Self {
            length: curve(concert::LENGTH, k),
            tension: curve(concert::TENSION, k),
            b: curve(concert::B, k),
            t60: curve(concert::T60, k),
            b3: curve(concert::B3, k),
            strike: curve(concert::STRIKE, k),
            mass: curve(concert::MASS, k),
            stiff: curve(concert::STIFF, k),
            exponent: curve(concert::EXPONENT, k),
            voice: curve(concert::VOICE, k),
        };
        // the smaller pianos: shorter bass strings, stiffer and ringing less, the more
        // so the lower the key (the scale is the same from the middle up)
        let bass = ((60.0 - k) / 39.0).clamp(0.0, 1.0);
        let (short, stiffer, ring) = match model {
            1 => (0.8, 1.6, 0.85),
            2 => (0.6, 2.6, 0.7),
            _ => (1.0, 1.0, 1.0),
        };
        s.length *= 1.0 + (short - 1.0) * bass;
        s.b *= 1.0 + (stiffer - 1.0) * bass.max(0.25);
        s.t60 *= ring;
        s
    }

    /// The string's mass per metre for frequency `f0`: `T / (4 L² f0²)`.
    pub fn density(&self, f0: f32) -> f32 {
        self.tension / (4.0 * self.length * self.length * f0 * f0)
    }

    /// Partial n's frequency over the fundamental's.
    pub fn ratio(&self, n: usize) -> f32 {
        let n = n as f32;
        n * ((1.0 + self.b * n * n) / (1.0 + self.b)).sqrt()
    }

    /// Partial n's decay rate (1/s) at Sustain `decay`: the fundamental's T60 sets b1.
    pub fn sigma(&self, n: usize, decay: f32) -> f32 {
        let k1 = PI / self.length;
        let b1 = (6.908 / self.t60 - self.b3 * k1 * k1).max(0.02);
        let kn = n as f32 * k1;
        (b1 + self.b3 * kn * kn) / decay
    }
}

/// The stretch a tuner gives each key (cents from equal temperament, A4 = 0), from the
/// strings' stiffness: from A4 up each octave is widened until the lower note's 2nd
/// partial meets the upper's fundamental; from A3 down each lower note is tuned so its
/// 6th partial meets the upper note's 3rd (how bass octaves are tuned by ear). A3–A4 is
/// the temperament octave, spread evenly.
pub fn stretch_table(model: usize) -> [f32; 128] {
    let mut c = [0.0f32; 128];
    let km = |k: usize| KeyModel::new(model, k as f32);
    let cents = |r: f32| 1200.0 * r.log2();
    // how far the octave from key k up is tuned wide (cents): an aural tuner matches
    // lower partial 4 with upper partial 2 from the middle up, and 6 with 3 in the bass
    let wide = |k: usize| {
        if k >= 57 {
            cents(km(k).ratio(4) / (2.0 * km(k + 12).ratio(2)))
        } else {
            cents(km(k).ratio(6) / (2.0 * km(k + 12).ratio(3)))
        }
    };
    // spread each octave's widening over its twelve steps, from A4 out
    for k in 70..128 {
        c[k] = c[k - 1] + wide(k - 12) / 12.0;
    }
    for k in (0..69).rev() {
        c[k] = c[k + 1] - wide(k) / 12.0;
    }
    c
}

/// The hammer's speed range (m/s): the top, and the bottom at Dynamics 0 and 1.
const V_TOP: f32 = 6.0;
const V_LOW_NARROW: f32 = 1.5;
const V_LOW_WIDE: f32 = 0.2;
/// The felt's loss (Hunt–Crossley, s/m).
const FELT_LOSS: f32 = 0.2;
/// The output's scale.
const OUT: f32 = 0.06;

/// The share of the fundamental's loss that goes into the bridge: the strings of a
/// key moving together lose it `strings` times over, against each other not at all.
pub const BRIDGE_LOSS: f32 = 0.6;
/// The unisons' spread at Unison 1 (cents, the farthest string from the mean).
const UNISON_CENTS: f32 = 0.6;
/// How much softer the felt is where the shifted hammer meets the strings (una corda).
const SOFT_FELT: f32 = 0.7;

/// Strings per key on a concert grand: one in the lowest bass, then two, then three.
pub fn strings_for(key: f32) -> usize {
    if key < 29.0 {
        1
    } else if key < 48.0 {
        2
    } else {
        3
    }
}

/// A seeded number in −1..1 for `key`'s string `s` on piano `model`.
fn unit(model: usize, key: u8, s: usize) -> f32 {
    let mut x = (model as u64) << 32 | (key as u64) << 8 | s as u64;
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// Each string's mistuning (cents) for `key` at Unison `unison`: seeded, with the mean
/// taken out so the note stays in tune, the farthest at `UNISON_CENTS × unison`.
fn unison_cents(model: usize, key: u8, strings: usize, unison: f32) -> [f32; 3] {
    let mut c = [0.0f32; 3];
    if strings < 2 {
        return c;
    }
    for (s, v) in c.iter_mut().enumerate().take(strings) {
        // never two strings in the same place: an even spread, jittered
        *v = s as f32 - 0.5 * (strings - 1) as f32 + 0.35 * unit(model, key, s);
    }
    let mean = c[..strings].iter().sum::<f32>() / strings as f32;
    let far = c[..strings].iter().fold(0.0f32, |m, v| m.max((v - mean).abs()));
    for v in c[..strings].iter_mut() {
        *v = (*v - mean) / far * UNISON_CENTS * unison;
    }
    c
}

/// A voice: the key's strings as modes, the hammer, and the damper. Each string's
/// state sits at `s × MAX_MODES` in the per-string arrays.
#[derive(Clone, Debug)]
struct Voice {
    modes: usize,
    strings: usize,
    /// Strings the hammer meets: all, or one fewer under the soft pedal.
    struck: usize,
    /// Complex mode state per string (displacement is `zi`), and the per-sample
    /// rotation as `r cos`, `r sin`; `cos`, `sin` per string, kept to rescale on a
    /// damper change.
    zr: Vec<f32>,
    zi: Vec<f32>,
    cr: Vec<f32>,
    ci: Vec<f32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
    /// Each mode's own loss (the string's, without the bridge's share when coupled),
    /// and how much of the strings' common motion the bridge takes each sample.
    sigma: Vec<f32>,
    couple: Vec<f32>,
    /// The force's push on each mode, its shape at the strike point, and its pull on
    /// the bridge (scaled to the output).
    gain: Vec<f32>,
    phi: Vec<f32>,
    bridge: Vec<f32>,
    /// The struck strings' give under the hammer (m/N), see `rotate`.
    give: f32,
    /// The note the modes are tuned for, Unison, and the sample period.
    note: f32,
    unison: f32,
    dt: f32,
    key: KeyModel,
    key_number: u8,
    model: usize,
    decay: f32,
    /// Hammer: position, speed (m, m/s), mass, felt, and whether it still flies.
    yh: f32,
    vh: f32,
    hmass: f32,
    hk: f32,
    hp: f32,
    flying: bool,
    /// The felt's last compression (for its loss), contacts so far and samples in
    /// contact (for tests).
    last_d: f32,
    contacts: u32,
    contact_len: u32,
    in_contact: bool,
    /// Damping added by the damper, now and its target (1/s), and the ramp per sample.
    damp: f32,
    damp_to: f32,
    released: bool,
    /// How fast the key came up (0..1): a quick release lands the damper sooner.
    release_speed: f32,
    /// The key's own unevenness (Character): extra cents and a level.
    cents: f32,
    loudness: f32,
    /// Knock: the phantom partials' gain, and the longitudinal ring (its state and
    /// per-sample rotation), both driven by the square of the bridge force.
    knock: f32,
    long_z: (f32, f32),
    long_c: (f32, f32),
    /// The longitudinal ring's input weight (it peaks at 1).
    long_in: f32,
    /// How far the knock has faded in after the blow (0..1).
    knock_in: f32,
    /// Two one-pole high-passes on the square (output, input).
    long_hp: [(f32, f32); 2],
    /// When the voice started (the engine's note count), to find the newest on a key.
    order: u64,
    /// The loudest output of the last call, for `finished`.
    level: f32,
}

impl Voice {
    fn new() -> Self {
        let v = || vec![0.0f32; MAX_MODES];
        let s = || vec![0.0f32; 3 * MAX_MODES];
        Self {
            modes: 0,
            strings: 1,
            struck: 1,
            zr: s(),
            zi: s(),
            cr: s(),
            ci: s(),
            cos: s(),
            sin: s(),
            sigma: v(),
            couple: v(),
            gain: v(),
            phi: v(),
            bridge: v(),
            give: 0.0,
            note: f32::NAN,
            unison: f32::NAN,
            dt: 1.0 / 48_000.0,
            key: KeyModel::default(),
            key_number: 60,
            model: 0,
            decay: 1.0,
            yh: 0.0,
            vh: 0.0,
            hmass: 1.0,
            hk: 0.0,
            hp: 2.5,
            flying: false,
            last_d: 0.0,
            contacts: 0,
            contact_len: 0,
            in_contact: false,
            damp: 0.0,
            damp_to: 0.0,
            // a slot no note has used holds no key
            released: true,
            release_speed: 0.5,
            cents: 0.0,
            loudness: 1.0,
            knock: 0.0,
            long_z: (0.0, 0.0),
            long_c: (0.0, 0.0),
            long_hp: [(0.0, 0.0); 2],
            knock_in: 0.0,
            long_in: 0.0,
            order: 0,
            level: 0.0,
        }
    }

    /// Tune the modes for `note` (with stretch already in it) and Unison, keeping
    /// their state.
    fn tune(&mut self, note: f32, unison: f32, sr: f32) {
        self.note = note;
        self.unison = unison;
        let f0 = note_hz(note);
        let top = MAX_HZ.min(MAX_NYQUIST * sr);
        let key = &self.key;
        let rho = key.density(f0);
        let modal_mass = 0.5 * rho * key.length;
        let dt = 1.0 / sr;
        self.dt = dt;
        let strings = self.strings;
        let detune = unison_cents(self.model, self.key_number, strings, unison).map(|c| (c / 1200.0).exp2());
        // the bridge's share of the loss, the same for every partial (it is the flat
        // part, b1), taken by the strings' common motion
        let bridge_loss = if strings > 1 { BRIDGE_LOSS * key.sigma(1, self.decay) } else { 0.0 };
        let couple = 1.0 - (-(strings as f32) * bridge_loss * dt).exp();
        let mut count = 0;
        for n in 1..=MAX_MODES {
            let f = f0 * key.ratio(n) * detune[..strings].iter().fold(1.0f32, |m, &d| m.max(d));
            if f >= top {
                break;
            }
            let i = n - 1;
            let f = f0 * key.ratio(n);
            let w = 2.0 * PI * f;
            for (s, d) in detune.iter().enumerate().take(strings) {
                let (sn, cs) = (w * d * dt).sin_cos();
                self.cos[s * MAX_MODES + i] = cs;
                self.sin[s * MAX_MODES + i] = sn;
            }
            self.sigma[i] = key.sigma(n, self.decay) - bridge_loss;
            self.couple[i] = couple;
            let phi = (n as f32 * PI * key.strike).sin();
            self.phi[i] = phi;
            // an impulse of force F dt starts the mode at amplitude phi F dt / (m w)
            self.gain[i] = phi * dt / (modal_mass * w);
            let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
            self.bridge[i] = sign * key.voice * key.tension * n as f32 * PI / key.length;
            count = n;
        }
        for s in 0..3 {
            for i in count..MAX_MODES {
                self.zr[s * MAX_MODES + i] = 0.0;
                self.zi[s * MAX_MODES + i] = 0.0;
            }
        }
        self.modes = count;
        self.rotate();
    }

    /// The per-sample rotations from the frequencies, decays and the damper, and the
    /// struck strings' give under the hammer: how far a force F, shared among them,
    /// moves their mean strike point by the sample's end (`F × give`).
    fn rotate(&mut self) {
        let mut give = 0.0;
        for i in 0..self.modes {
            let r = (-(self.sigma[i] + self.damp * damper_weight(i)) * self.dt).exp();
            for s in 0..self.strings {
                let j = s * MAX_MODES + i;
                self.cr[j] = r * self.cos[j];
                self.ci[j] = r * self.sin[j];
                if s < self.struck {
                    give += self.phi[i] * self.gain[i] * self.ci[j];
                }
            }
        }
        let k = self.struck as f32;
        self.give = give / (k * k);
    }
}

/// The bridge takes `couple` of the strings' common motion from each of them, mode by
/// mode: strings moving together lose energy into it, strings moving against each
/// other don't (Weinreich). It only ever removes energy, so it is always stable.
fn couple_strings(z: &mut [f32], couple: &[f32], strings: usize, n: usize) {
    let (a, rest) = z.split_at_mut(MAX_MODES);
    let (b, c) = rest.split_at_mut(MAX_MODES);
    if strings == 2 {
        for ((a, b), k) in a[..n].iter_mut().zip(&mut b[..n]).zip(&couple[..n]) {
            let m = 0.5 * (*a + *b) * k;
            *a -= m;
            *b -= m;
        }
    } else if strings == 3 {
        for (((a, b), c), k) in a[..n].iter_mut().zip(&mut b[..n]).zip(&mut c[..n]).zip(&couple[..n]) {
            let m = (*a + *b + *c) * (k / 3.0);
            *a -= m;
            *b -= m;
            *c -= m;
        }
    }
}

/// The felt's force when the hammer would compress it by `ahead` with no force, a force
/// F takes `c F` of that back, and the felt pushes `k d^p`: the root of
/// `F = k (ahead − c F)^p`, by Newton's method from the side where it converges.
fn felt_force(ahead: f32, c: f32, k: f32, p: f32) -> f32 {
    if k <= 0.0 {
        return 0.0;
    }
    // F lies between 0 and ahead / c; g(F) = F − k (ahead − c F)^p rises in F
    let top = ahead / c;
    let mut f = top.min(k * ahead.powf(p));
    for _ in 0..20 {
        let d = (ahead - c * f).max(0.0);
        let g = f - k * d.powf(p);
        let slope = 1.0 + k * p * c * d.powf(p - 1.0);
        let next = (f - g / slope).clamp(0.0, top);
        if (next - f).abs() <= 1e-6 * f.max(1e-9) {
            return next;
        }
        f = next;
    }
    f
}

/// The damper takes the high partials faster: weight by mode index.
fn damper_weight(i: usize) -> f32 {
    1.0 + 0.05 * i as f32
}

pub struct Ivory {
    sample_rate: f32,
    voices: Vec<Voice>,
    stretch: [[f32; 128]; 3],
    body: Body,
    sympathy: Sympathy,
    mechanics: Mechanics,
    /// The sustain pedal's depth (D95), and the notes started so far.
    pedal: f32,
    notes: u64,
}

impl Default for Ivory {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), stretch: [[0.0; 128]; 3], body: Body::default(), sympathy: Sympathy::default(), mechanics: Mechanics::new(48_000.0), pedal: 0.0, notes: 0 }
    }
}

/// How far the dampers are lifted off the strings at pedal depth `d`: they clear the
/// strings between a quarter and three quarters of the travel (half-pedalling lives in
/// between).
fn lift(d: f32) -> f32 {
    let t = ((d - 0.25) / 0.5).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The lowest and highest keys with strings, and the top of the dampers.
const FIRST_KEY: usize = 21;
const KEYS: usize = 88;
const UNDAMPED: u8 = 89;
/// Partials per key in the sympathetic bank, and its coupling at Resonance 1.
const SYMPATHY_PARTIALS: usize = 8;
const SYMPATHY_GAIN: f32 = 1.0;
/// A voice louder than this is its key's strings, and the sympathetic bank leaves the
/// key out.
const AUDIBLE: f32 = 1e-4;
/// Character at 1: how far a key may stray (cents, dB, share of the strike point, and
/// Hammer).
const CHARACTER_CENTS: f32 = 3.0;
const CHARACTER_DB: f32 = 1.5;
const CHARACTER_STRIKE: f32 = 0.06;
const CHARACTER_HARD: f32 = 0.15;
/// Knock at 1: the gain on the squared bridge force through the longitudinal ring, and
/// the ring's time (s: short, so it passes the phantoms near it).
const KNOCK_GAIN: f32 = 60.0;
/// The knock's ceiling (output units, about −30 dBFS).
const KNOCK_CEILING: f32 = 2.0;
/// The high-pass pole on the square (about 500 Hz at 48 kHz).
const LONG_HP: f32 = 0.937;
const LONG_T60: f32 = 0.05;
/// Below this velocity the hammer never reaches the strings.
pub const SILENT: f32 = 0.02;
/// A closed key's strings: the damper's loss (1/s).
const SHUT: f32 = 140.0;

/// The undamped strings of every key that is not being played, answering the bridge
/// (D95): each key's first partials as resonators, open while its key is held, the
/// pedal lifts its damper, or it has none. They hear the voices' bridge force and give
/// theirs back to the board, one way (they don't drive each other).
struct Sympathy {
    /// `[key × SYMPATHY_PARTIALS]`: state, rotation (as `cos`, `sin`, and the open
    /// string's loss), and each key's openness and whether it still rings.
    zr: Vec<f32>,
    zi: Vec<f32>,
    cr: Vec<f32>,
    ci: Vec<f32>,
    /// Each partial's input weight, from the open string's loss.
    win: Vec<f32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
    sigma: Vec<f32>,
    open: Vec<f32>,
    live: Vec<bool>,
    /// The model and stretch the bank is tuned for, and the sample period.
    model: usize,
    stretch: f32,
    dt: f32,
}

impl Default for Sympathy {
    fn default() -> Self {
        let v = || vec![0.0f32; KEYS * SYMPATHY_PARTIALS];
        Self { zr: v(), zi: v(), cr: v(), ci: v(), win: v(), cos: v(), sin: v(), sigma: v(), open: vec![-1.0; KEYS], live: vec![false; KEYS], model: usize::MAX, stretch: f32::NAN, dt: 1.0 / 48_000.0 }
    }
}

impl Sympathy {
    /// Tune every key's partials for `model` and the stretch (the table times Stretch).
    fn tune(&mut self, model: usize, stretch: f32, table: &[f32; 128], sr: f32) {
        if model == self.model && stretch == self.stretch {
            return;
        }
        self.model = model;
        self.stretch = stretch;
        self.dt = 1.0 / sr;
        for k in 0..KEYS {
            let key = (FIRST_KEY + k) as f32;
            let km = KeyModel::new(model, key);
            let f0 = note_hz(key + table[FIRST_KEY + k] * stretch / 100.0);
            for n in 0..SYMPATHY_PARTIALS {
                let j = k * SYMPATHY_PARTIALS + n;
                let f = f0 * km.ratio(n + 1);
                let w = if f < MAX_NYQUIST * sr { 2.0 * PI * f / sr } else { 0.0 };
                let (s, c) = w.sin_cos();
                self.cos[j] = c;
                self.sin[j] = s;
                // a silent partial (above the rate) dies at once
                self.sigma[j] = if w > 0.0 { km.sigma(n + 1, 1.0) } else { 1e4 };
            }
            // force the rotations to be worked out again
            self.open[k] = -1.0;
        }
    }

    /// Set key `k`'s openness (0 damped .. 1 free) and its rotations if it changed.
    fn set_open(&mut self, k: usize, open: f32) {
        if (open - self.open[k]).abs() < 1e-3 {
            return;
        }
        self.open[k] = open;
        for n in 0..SYMPATHY_PARTIALS {
            let j = k * SYMPATHY_PARTIALS + n;
            let r = (-(self.sigma[j] + (1.0 - open) * SHUT * (1.0 + 0.1 * n as f32)) * self.dt).exp();
            self.cr[j] = r * self.cos[j];
            self.ci[j] = r * self.sin[j];
            // the bridge drives a string by its own loss (as a resonance's peak of 1),
            // not by the damper's: a damper stops a string, it doesn't make it listen
            self.win[j] = 1.0 - (-self.sigma[j] * self.dt).exp();
        }
    }

    /// One chunk: `l` and `r` hold the voices' bridge force (bass and treble); every
    /// ringing key adds its own, at coupling `gain`.
    fn process(&mut self, gain: f32, l: &mut [f32], r: &mut [f32]) {
        let drive = l.iter().chain(r.iter()).fold(0.0f32, |m, x| m.max(x.abs())) * gain;
        for k in 0..KEYS {
            // an open key wakes when anything drives it
            if !self.live[k] && self.open[k] > 0.0 && drive > 1e-9 {
                self.live[k] = true;
            }
            if !self.live[k] {
                continue;
            }
            let zone = ((FIRST_KEY + k) as f32 - 28.0) / 60.0;
            let zone = zone.clamp(0.0, 1.0);
            let o = k * SYMPATHY_PARTIALS;
            // the key's partials as fixed-size lanes, kept in registers for the chunk
            const P: usize = SYMPATHY_PARTIALS;
            let lane = |v: &[f32]| -> [f32; P] { v[o..o + P].try_into().unwrap() };
            let (mut zr, mut zi) = (lane(&self.zr), lane(&self.zi));
            let (cr, ci, win) = (lane(&self.cr), lane(&self.ci), lane(&self.win));
            let mut loud = 0.0f32;
            for (a, b) in l.iter_mut().zip(r.iter_mut()) {
                let x = (*a + *b) * gain;
                let mut out = [0.0f32; P];
                for n in 0..P {
                    let p = zr[n] + x * win[n];
                    let q = zi[n];
                    zr[n] = p * cr[n] - q * ci[n];
                    zi[n] = p * ci[n] + q * cr[n];
                    // the bridge hears odd and even partials with opposite signs
                    out[n] = if n % 2 == 0 { -zi[n] } else { zi[n] };
                }
                let y: f32 = out.iter().sum();
                loud = loud.max(y.abs());
                *a += y * (1.0 - zone);
                *b += y * zone;
            }
            self.zr[o..o + P].copy_from_slice(&zr);
            self.zi[o..o + P].copy_from_slice(&zi);
            // a key that has fallen silent, with nothing driving it, stops costing anything
            if loud < 1e-9 && drive <= 1e-9 {
                self.live[k] = false;
                for j in o..o + SYMPATHY_PARTIALS {
                    self.zr[j] = 0.0;
                    self.zi[j] = 0.0;
                }
            }
        }
    }

    /// Whether any key still rings.
    fn ringing(&self) -> bool {
        self.live.iter().any(|&l| l)
    }
}

/// The action's own noises (Mechanics, D96), through the board: the key hitting the
/// keybed, the damper's felt landing back on its strings, the pedal's thump, and the
/// rush of every string freed at once as the pedal lifts the dampers. Each is queued by
/// the event (note, key-up, pedal) and played by `post`.
struct Mechanics {
    /// Low resonators (state, rotation, input weight): the keybed (bass and treble side)
    /// and the pedal (centred).
    keybed: [(f32, f32); 2],
    keybed_c: (f32, f32, f32),
    trap: (f32, f32),
    trap_c: (f32, f32, f32),
    /// Kicks waiting for the next `post`: keybed per side, the pedal's.
    kick: [f32; 2],
    trap_kick: f32,
    /// Noise bursts: the damper felt (level and decay per sample, per side) and the
    /// whoosh (level and decay), with their band-pass states and the noise seed.
    felt: [f32; 2],
    felt_decay: f32,
    felt_bp: [(f32, f32); 2],
    felt_c: (f32, f32),
    whoosh: f32,
    whoosh_decay: f32,
    seed: u32,
    /// The Mechanics setting, from the `post` that plays the queued noises.
    amount: f32,
    level: f32,
}

/// A two-pole resonance at `hz` ringing for `t60`: (r cos, r sin, input 1 − r).
fn ring(hz: f32, t60: f32, sr: f32) -> (f32, f32, f32) {
    let r = (-6.908 / (t60 * sr)).exp();
    let (s, c) = (2.0 * PI * hz / sr).sin_cos();
    (r * c, r * s, 1.0 - r)
}

impl Mechanics {
    fn new(sr: f32) -> Self {
        // the damper felt's band: a state-variable band-pass at 2.5 kHz, Q 1
        let g = (PI * 2500.0 / sr).tan();
        Self {
            keybed: [(0.0, 0.0); 2],
            keybed_c: ring(110.0, 0.035, sr),
            trap: (0.0, 0.0),
            trap_c: ring(60.0, 0.08, sr),
            kick: [0.0; 2],
            trap_kick: 0.0,
            felt: [0.0; 2],
            felt_decay: (-6.908 / (0.04 * sr)).exp(),
            felt_bp: [(0.0, 0.0); 2],
            felt_c: (g, 1.0),
            whoosh: 0.0,
            whoosh_decay: (-6.908 / (0.25 * sr)).exp(),
            seed: 0x2545_f491,
            amount: 0.3,
            level: 0.0,
        }
    }

    fn noise(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f32 / 2_147_483_648.0 - 1.0
    }

    /// Whether anything is queued or still sounding.
    fn ringing(&self) -> bool {
        self.level > 1e-7 || self.kick.iter().any(|&k| k != 0.0) || self.trap_kick != 0.0 || self.felt.iter().any(|&f| f > 1e-6) || self.whoosh > 1e-6
    }

    /// Add the noises to the bridge force in `l` and `r` (bass and treble side).
    fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let (kc, tc) = (self.keybed_c, self.trap_c);
        let amount = self.amount;
        let mut level = 0.0f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let mut out = [0.0f32; 2];
            for (side, o) in out.iter_mut().enumerate() {
                // the keybed: a short low knock, kicked on the chunk's first sample
                let x = if i == 0 { self.kick[side] * amount } else { 0.0 };
                let (p, q) = self.keybed[side];
                let p = p + x;
                self.keybed[side] = (p * kc.0 - q * kc.1, p * kc.1 + q * kc.0);
                *o += self.keybed[side].1;
                // the damper felt: a band of noise dying in 40 ms
                if self.felt[side] > 1e-6 {
                    let n = self.noise() * self.felt[side] * amount;
                    self.felt[side] *= self.felt_decay;
                    // a state-variable band-pass (s1 the band state, s2 the low)
                    let (s1, s2) = self.felt_bp[side];
                    let (g, k) = self.felt_c;
                    let hp = (n - (k + g) * s1 - s2) / (1.0 + g * (g + k));
                    let bp = g * hp + s1;
                    let lp = g * bp + s2;
                    self.felt_bp[side] = (bp + g * hp, lp + g * bp);
                    *o += bp;
                }
            }
            // the pedal: a centred thump, and the strings' rush as the dampers lift
            let x = if i == 0 { self.trap_kick * amount } else { 0.0 };
            let (p, q) = self.trap;
            let p = p + x;
            self.trap = (p * tc.0 - q * tc.1, p * tc.1 + q * tc.0);
            let mut centre = self.trap.1;
            if self.whoosh > 1e-6 {
                centre += self.noise() * self.whoosh * amount;
                self.whoosh *= self.whoosh_decay;
            }
            *a += out[0] + 0.5 * centre;
            *b += out[1] + 0.5 * centre;
            level = level.max(out[0].abs()).max(out[1].abs()).max(centre.abs());
        }
        self.kick = [0.0; 2];
        self.trap_kick = 0.0;
        self.level = level;
        for z in self.keybed.iter_mut().chain(self.felt_bp.iter_mut()).chain(std::iter::once(&mut self.trap)) {
            if z.0.abs() < 1e-20 {
                z.0 = 0.0;
            }
            if z.1.abs() < 1e-20 {
                z.1 = 0.0;
            }
        }
    }
}

/// Mechanics at 1: the keybed's knock at full velocity, the damper felt's noise at the
/// fastest release, the pedal's thump and its strings' rush (bridge force units).
const KEYBED: f32 = 0.1;
const FELT: f32 = 0.04;
const TRAP: f32 = 0.02;
const WHOOSH: f32 = 0.002;

impl Ivory {
    /// For tests: how many times the hammer has struck `voice`'s string, and how many
    /// samples the first contact lasted.
    pub fn contacts(&self, voice: usize) -> (u32, u32) {
        let v = &self.voices[voice];
        (v.contacts, v.contact_len)
    }

    /// For tests: how many strings `voice` has, and how many the hammer meets.
    pub fn strings(&self, voice: usize) -> (usize, usize) {
        let v = &self.voices[voice];
        (v.strings, v.struck)
    }

    /// For tests: the body's modes (Hz) on piano `model`.
    pub fn body_modes(&self, model: usize) -> &[f32] {
        self.body.mode_hz(model)
    }

    /// For tests: run the body alone on `l` and `r` (the bass and treble bridge forces).
    pub fn body_run(&mut self, macros: &[f32; MACROS], l: &mut [f32], r: &mut [f32]) {
        for (a, b) in l.chunks_mut(32).zip(r.chunks_mut(32)) {
            self.post(macros, a, b);
        }
    }

    /// For tests: the stretch of `key` (cents) on piano `model`.
    pub fn stretch_cents(&self, model: usize, key: u8) -> f32 {
        self.stretch[model.min(2)][key as usize]
    }
}

impl Instrument for Ivory {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = (0..SLOTS).map(|_| Voice::new()).collect();
        self.stretch = [stretch_table(0), stretch_table(1), stretch_table(2)];
        self.body = Body::new(sample_rate);
        self.mechanics = Mechanics::new(sample_rate);
        self.sympathy = Sympathy::default();
    }

    fn velocity_is_loudness(&self) -> bool {
        false
    }

    fn has_post(&self) -> bool {
        true
    }

    fn post(&mut self, macros: &[f32; MACROS], l: &mut [f32], r: &mut [f32]) {
        let mac = |i: usize| INFO.macros[i].map(macros[i]);
        let choice = |i: usize| mac(i).round().max(0.0) as usize;
        let model = choice(m::MODEL).min(2);
        let resonance = mac(m::RESONANCE);
        self.mechanics.amount = mac(m::MECHANICS);
        self.mechanics.process(l, r);
        if resonance > 0.0 {
            // which keys are open: held, lifted by the pedal, or without dampers. A key
            // whose voice sounds is left out: that voice is its strings.
            let lifted = lift(self.pedal);
            let mut held = [false; KEYS];
            let mut sounding = [false; KEYS];
            for v in &self.voices {
                let k = v.key_number as usize;
                if !(FIRST_KEY..FIRST_KEY + KEYS).contains(&k) {
                    continue;
                }
                if !v.released {
                    held[k - FIRST_KEY] = true;
                }
                if v.flying || v.level > AUDIBLE {
                    sounding[k - FIRST_KEY] = true;
                }
            }
            self.sympathy.tune(model, mac(m::STRETCH), &self.stretch[model], self.sample_rate);
            for k in 0..KEYS {
                let free = if held[k] || FIRST_KEY + k >= UNDAMPED as usize { 1.0 } else { lifted };
                self.sympathy.set_open(k, if sounding[k] { 0.0 } else { free });
            }
            self.sympathy.process(SYMPATHY_GAIN * resonance, l, r);
        }
        self.body.process(model, choice(m::MIC), choice(m::LID), mac(m::BODY), l, r);
    }

    fn post_ringing(&self) -> bool {
        self.body.ringing() || self.sympathy.ringing() || self.mechanics.ringing()
    }

    fn owns_pedal(&self) -> bool {
        true
    }

    fn pedal(&mut self, depth: f32) {
        let depth = depth.clamp(0.0, 1.0);
        let (was, now) = (lift(self.pedal), lift(depth));
        let mech = &mut self.mechanics;
        // the trapwork thumps as the dampers lift off or fall back, by how far they move;
        // lifting them frees every string at once
        if (now - was).abs() > 0.05 {
            mech.trap_kick += TRAP * (now - was).abs() * if now > was { 1.0 } else { 0.6 };
            if now > was {
                mech.whoosh = WHOOSH * (now - was);
            }
        }
        self.pedal = depth;
    }

    fn key_up(&mut self, voice: usize, velocity: f32) {
        let v = &mut self.voices[voice];
        v.released = true;
        v.release_speed = velocity.clamp(0.0, 1.0);
        // the damper's felt lands on the strings (unless the pedal holds it up)
        if v.key_number < UNDAMPED && lift(self.pedal) < 0.5 {
            let zone = ((v.key_number as f32 - 28.0) / 60.0).clamp(0.0, 1.0);
            let felt = FELT * (0.3 + 0.7 * v.release_speed);
            self.mechanics.felt[0] += felt * (1.0 - zone);
            self.mechanics.felt[1] += felt * zone;
        }
    }

    fn begin_chunk(&mut self, _len: usize, busy: &[bool; SLOTS]) {
        // a voice the part let go of without a key-up (stolen, all notes off) no
        // longer holds its key
        for (v, &b) in self.voices.iter_mut().zip(busy) {
            if !b {
                v.released = true;
            }
        }
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let model = (mac(m::MODEL).round() as usize).min(2);
        let key = KeyModel::new(model, ctx.key as f32);
        let stretch = self.stretch[model][ctx.key.min(127) as usize] * mac(m::STRETCH);
        // the key bottoms on the keybed (a silent press too, softly)
        let zone = ((ctx.key as f32 - 28.0) / 60.0).clamp(0.0, 1.0);
        let kick = KEYBED * ctx.velocity.clamp(0.0, 1.0);
        self.mechanics.kick[0] += kick * (1.0 - zone);
        self.mechanics.kick[1] += kick * zone;
        // a key struck again while its strings still ring: the hammer meets them moving.
        // The newest voice on the key hands its strings over (to itself when the part
        // reuses the slot), and any other falls silent: a key has one set of strings.
        self.notes += 1;
        let alive = |v: &Voice| v.flying || v.level > 0.0;
        let from = (0..self.voices.len())
            .filter(|&u| self.voices[u].key_number == ctx.key && self.voices[u].model == model && alive(&self.voices[u]))
            .max_by_key(|&u| self.voices[u].order);
        if let Some(u) = from {
            if u != voice {
                let (a, b) = if u < voice { let (x, y) = self.voices.split_at_mut(voice); (&mut x[u], &mut y[0]) } else { let (x, y) = self.voices.split_at_mut(u); (&mut y[0], &mut x[voice]) };
                b.zr.copy_from_slice(&a.zr);
                b.zi.copy_from_slice(&a.zi);
                b.modes = a.modes;
                b.note = a.note;
                b.unison = a.unison;
            }
        }
        for u in 0..self.voices.len() {
            if u != voice && self.voices[u].key_number == ctx.key && alive(&self.voices[u]) {
                let o = &mut self.voices[u];
                o.zr.fill(0.0);
                o.zi.fill(0.0);
                o.flying = false;
                o.level = 0.0;
                o.released = true;
            }
        }
        let keep = from.is_some();
        let v = &mut self.voices[voice];
        v.order = self.notes;
        v.model = model;
        v.key = key;
        v.key_number = ctx.key;
        v.decay = mac(m::DECAY);
        v.damp = 0.0;
        v.damp_to = 0.0;
        v.released = false;
        v.release_speed = 0.5;
        if !keep {
            v.zr.fill(0.0);
            v.zi.fill(0.0);
            v.modes = 0;
        }
        v.strings = strings_for(ctx.key as f32);
        // the soft pedal shifts the action: the hammer misses one string
        v.struck = if ctx.soft && v.strings > 1 { v.strings - 1 } else { v.strings };
        // Character: this key's own small faults, the same every time it is played
        let worn = mac(m::CHARACTER);
        let fault = |i: usize| unit(model, ctx.key, 10 + i) * worn;
        v.cents = CHARACTER_CENTS * fault(0);
        v.loudness = 10.0f32.powf(CHARACTER_DB * fault(1) / 20.0);
        v.key.strike *= 1.0 + CHARACTER_STRIKE * fault(2);
        v.tune(ctx.note + (stretch + v.cents) / 100.0, mac(m::UNISON), sr);
        // Knock: the longitudinal ring sits where a lengthwise wave crosses the string
        // and back (wound bass strings carry it slower)
        v.knock = KNOCK_GAIN * mac(m::KNOCK);
        let speed = if ctx.key < 48 { 3500.0 } else { 5100.0 };
        let f = (speed / (2.0 * v.key.length)).min(MAX_NYQUIST * sr);
        let (sn, cs) = (2.0 * PI * f / sr).sin_cos();
        let r = (-6.908 / (LONG_T60 * sr)).exp();
        v.long_c = (r * cs, r * sn);
        v.long_in = 1.0 - r;
        v.long_z = (0.0, 0.0);
        v.long_hp = [(0.0, 0.0); 2];
        v.knock_in = 0.0;
        // the hammer: its speed from velocity over the Dynamics range, its felt from
        // the table scaled by Hammer (softer felt is less stiff and less nonlinear)
        let hard = (mac(m::HAMMER) + CHARACTER_HARD * fault(3)).clamp(0.0, 1.0);
        let low = V_LOW_NARROW + (V_LOW_WIDE - V_LOW_NARROW) * mac(m::DYNAMICS);
        v.vh = low * (V_TOP / low).powf(ctx.velocity.clamp(0.0, 1.0));
        v.yh = 0.0;
        v.hmass = key.mass;
        // and meets the strings with the felt's softer, less worn part
        v.hk = key.stiff * (8.0f32).powf(hard - 0.5) * if ctx.soft { SOFT_FELT } else { 1.0 };
        v.hp = key.exponent + 0.4 * (hard - 0.5);
        // a key pressed slowly enough never throws its hammer (the escapement lets it fall
        // back): it lifts its damper silently, and its strings ring only in sympathy
        v.flying = ctx.velocity >= SILENT;
        v.last_d = 0.0;
        v.contacts = 0;
        v.contact_len = 0;
        v.in_contact = false;
        v.level = if v.flying { 1.0 } else { 0.0 };
    }

    fn release(&mut self, voice: usize) {
        self.key_up(voice, 0.5);
    }

    fn finished(&self, voice: usize) -> bool {
        // a held key keeps its voice (and its open strings), however quiet
        let v = &self.voices[voice];
        v.released && !v.flying && v.level < 1e-5
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let stretch = self.stretch[self.voices[voice].model][ctx.key.min(127) as usize] * mac(m::STRETCH);
        let pedal = self.pedal;
        let v = &mut self.voices[voice];
        let note = ctx.note + (stretch + v.cents) / 100.0;
        let unison = mac(m::UNISON);
        if (note - v.note).abs() > 1e-4 || (unison - v.unison).abs() > 1e-4 {
            v.tune(note, unison, sr);
        }
        // the damper: on a released key below the undamped top, as far down as the
        // pedal lets it; it is felt, slower to stop the heavy bass strings
        let bass = ((60.0 - ctx.key as f32) / 39.0).clamp(0.0, 1.0);
        let down = if v.released && ctx.key < UNDAMPED { 1.0 - lift(pedal) } else { 0.0 };
        let t = (0.02 + 0.5 * (1.0 - mac(m::DAMPER))) * (1.0 + 1.5 * bass);
        v.damp_to = down * 6.908 / t;
        if v.damp != v.damp_to {
            // it lands over 20 ms for a fast release to 80 ms for a slow one (longer in
            // the bass), and lifts at once
            let land = (0.08 - 0.06 * v.release_speed) * (1.0 + bass);
            let step = v.damp_to * l.len() as f32 / (land * sr);
            v.damp = if v.damp < v.damp_to { (v.damp + step).min(v.damp_to) } else { v.damp_to };
            v.rotate();
        }
        let dt = 1.0 / sr;
        let n = v.modes;
        // where the key's strings cross the board: the bass bridge up to key 28, then
        // along the treble bridge, whose far end the top octaves share
        let zone = ((ctx.key as f32 - 28.0) / 60.0).clamp(0.0, 1.0);
        let mut level = 0.0f32;
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            let mut force = 0.0;
            if v.flying {
                // where the string's strike point and the hammer would be at the sample's
                // end with no force, and how much a force F closes the gap by then: the
                // string gives F × give, the hammer F dt² / m. Solving F = K d^p for the
                // compression d at the end keeps the stiff felt stable at any speed.
                let free = (0..v.struck)
                    .map(|st| {
                        let o = st * MAX_MODES;
                        (0..n).map(|i| v.phi[i] * (v.zr[o + i] * v.ci[o + i] + v.zi[o + i] * v.cr[o + i])).sum::<f32>()
                    })
                    .sum::<f32>()
                    / v.struck as f32;
                let ahead = v.yh + v.vh * dt - free;
                if ahead > 0.0 {
                    let c = v.give + dt * dt / v.hmass;
                    // the felt's loss stiffens it while it is being squeezed (Hunt–Crossley)
                    let rate = (ahead - v.last_d) / dt;
                    let k = v.hk * (1.0 + FELT_LOSS * rate).max(0.0);
                    force = felt_force(ahead, c, k, v.hp);
                    if !v.in_contact {
                        v.in_contact = true;
                        v.contacts += 1;
                    }
                    if v.contacts == 1 {
                        v.contact_len += 1;
                    }
                    v.last_d = ahead - c * force;
                } else {
                    v.in_contact = false;
                    v.last_d = 0.0;
                    // the hammer has fallen well back: it is gone
                    if v.vh < 0.0 && ahead < -0.005 {
                        v.flying = false;
                    }
                }
                v.yh += v.vh * dt - force * dt * dt / v.hmass;
                v.vh -= force / v.hmass * dt;
            }
            // the modes, in lanes of 8 so the loop vectorises (the sum's order is fixed);
            // the struck strings share the force
            let mut lanes = [0.0f32; 8];
            let each = force / v.struck as f32;
            for st in 0..v.strings {
                let push = if st < v.struck { each } else { 0.0 };
                let o = st * MAX_MODES;
                let (zr, zi) = (&mut v.zr[o..o + n], &mut v.zi[o..o + n]);
                let (cr, ci, gain, bridge) = (&v.cr[o..o + n], &v.ci[o..o + n], &v.gain[..n], &v.bridge[..n]);
                for (j, (((((zr, zi), cr), ci), gain), bridge)) in zr.iter_mut().zip(zi.iter_mut()).zip(cr).zip(ci).zip(gain).zip(bridge).enumerate() {
                    let a = *zr + gain * push;
                    let b = *zi;
                    *zr = a * cr - b * ci;
                    *zi = a * ci + b * cr;
                    lanes[j & 7] += *zi * bridge;
                }
            }
            couple_strings(&mut v.zr, &v.couple, v.strings, n);
            couple_strings(&mut v.zi, &v.couple, v.strings, n);
            let out: f32 = lanes.iter().sum();
            let mut y = OUT * out * v.loudness;
            if v.knock > 0.0 {
                // the string stretches as it swings: the square of its slope at the bridge
                // pulls lengthwise, at the sums and differences of its partials (the
                // phantoms) and through the longitudinal ring
                // (high-passed twice: the lengthwise pull matters high up; its DC and
                // low products only stretch the string a little)
                let mut sq = y * y;
                for h in v.long_hp.iter_mut() {
                    let x = sq;
                    sq = x - h.1 + LONG_HP * h.0;
                    *h = (sq, x);
                }
                let (p, q) = (v.long_z.0 + sq * v.long_in, v.long_z.1);
                v.long_z = (p * v.long_c.0 - q * v.long_c.1, p * v.long_c.1 + q * v.long_c.0);
                // the felt's blow itself, squared, would be far louder than any knock: the
                // pull fades in over 5 ms once the felt has left the strings, under a
                // safety ceiling
                if v.contacts > 0 && !v.in_contact {
                    v.knock_in = (v.knock_in + 1.0 / (0.005 * sr)).min(1.0);
                }
                // the pull drives the lengthwise modes, which pass the products of the
                // partials near them: the phantom partials gather around the knock
                let pull = v.knock * v.knock_in * v.long_z.1;
                y += pull / (1.0 + pull.abs() / KNOCK_CEILING);
            }
            level = level.max(y.abs());
            // the force reaches the board along the bridge: bass left, treble right
            *a = y * (1.0 - zone);
            *b = y * zone;
        }
        v.level = level;
        // once the hammer has gone, stop computing the top modes as they die out (the
        // treble partials go within a second): a mode under −160 dB at the output on
        // every string is dropped, and a retune brings it back at zero
        if !v.flying {
            while v.modes > 1 {
                let i = v.modes - 1;
                let quiet = (0..v.strings).all(|st| {
                    let j = st * MAX_MODES + i;
                    OUT * v.bridge[i].abs() * (v.zr[j].abs() + v.zi[j].abs()) < 1e-8
                });
                if !quiet {
                    break;
                }
                for st in 0..v.strings {
                    v.zr[st * MAX_MODES + i] = 0.0;
                    v.zi[st * MAX_MODES + i] = 0.0;
                }
                v.modes = i;
            }
        }
        // flush tiny modes so a dying string never runs into denormals
        for z in v.zr.iter_mut().chain(v.zi.iter_mut()) {
            if z.abs() < 1e-20 {
                *z = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_felt_force_solves_its_equation() {
        for (ahead, c, k, p) in [(1e-3f32, 1e-6f32, 4.5e9f32, 2.5f32), (2e-4, 3e-7, 1e11, 3.0), (5e-3, 2e-5, 2e8, 2.2)] {
            let f = felt_force(ahead, c, k, p);
            let want = k * (ahead - c * f).max(0.0).powf(p);
            assert!((f - want).abs() <= 1e-3 * want.max(1e-6), "{f} vs {want}");
        }
    }

    #[test]
    fn unisons_are_centred_and_spread_by_unison() {
        for key in [30u8, 50, 90] {
            for strings in [2, 3] {
                let c = unison_cents(0, key, strings, 2.0);
                let mean: f32 = c[..strings].iter().sum::<f32>() / strings as f32;
                let far = c[..strings].iter().fold(0.0f32, |m, v| m.max(v.abs()));
                assert!(mean.abs() < 1e-5 && (far - 2.0 * UNISON_CENTS).abs() < 1e-5, "{c:?}");
            }
        }
        assert_eq!(unison_cents(0, 60, 3, 0.0), [0.0; 3]);
    }

    #[test]
    fn the_curves_pass_through_their_points_and_clamp() {
        assert!((curve(concert::B, 69.0) - 5.0e-4).abs() < 1e-9);
        assert_eq!(curve(concert::B, 0.0), 2.8e-4);
        assert_eq!(curve(concert::B, 127.0), 1.3e-2);
    }

    #[test]
    fn the_concert_c4_string_has_the_published_tension() {
        let k = KeyModel::new(0, 60.0);
        let rho = k.density(note_hz(60.0));
        // Chaigne and Askenfelt's C4: 0.62 m, 3.93 g
        assert!((rho * k.length * 1000.0 - 3.93).abs() < 0.2, "{} g", rho * k.length * 1000.0);
    }

    #[test]
    fn the_stretch_widens_the_treble_and_lowers_the_bass() {
        let s = stretch_table(0);
        assert_eq!(s[69], 0.0);
        assert!(s[100] > 10.0, "top {:.1}", s[100]);
        assert!(s[24] < -8.0, "bass {:.1}", s[24]);
        for k in 22..108 {
            assert!(s[k] >= s[k - 1] - 0.01, "key {k}");
        }
    }
}
