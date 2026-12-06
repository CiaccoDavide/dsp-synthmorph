//! "Ivory": a physically modelled acoustic piano (D93). Built in milestones; this one
//! is the string and the hammer.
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
//! **The output** is the force the string puts on the bridge, `T Σ (nπ/L)(−1)ⁿ qn`.
//!
//! **The tables** (string length, tension, inharmonicity B, the fundamental's T60, the
//! loss b3, strike point, hammer mass and felt) are smooth curves through values from
//! published measurements and models (Chaigne and Askenfelt 1994; Conklin 1996; Young
//! 1952; Bank et al. 2010), for a concert grand; the parlour grand and the upright
//! scale them (shorter, stiffer strings that ring less).

use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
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
    pub const HAMMER: usize = 3;
    pub const DYNAMICS: usize = 4;
    pub const STRETCH: usize = 6;
    pub const DECAY: usize = 7;
    pub const DAMPER: usize = 8;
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
    /// the keyboard (measured on the concert model, Hammer and Dynamics at default).
    pub const VOICE: &[(f32, f32)] = &[(21.0, 0.181), (27.0, 0.202), (33.0, 0.263), (36.0, 0.322), (45.0, 0.369), (48.0, 0.403), (60.0, 0.413), (72.0, 0.406), (84.0, 0.425), (96.0, 0.42), (105.0, 0.42), (108.0, 0.9)];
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

/// A voice: one string's modes, the hammer, and the damper.
#[derive(Clone, Debug)]
struct Voice {
    modes: usize,
    /// Complex mode state (displacement is `zi`), and the per-sample rotation as
    /// `r cos`, `r sin`, with `cos`, `sin`, `r` kept to rescale on a damper change.
    zr: Vec<f32>,
    zi: Vec<f32>,
    cr: Vec<f32>,
    ci: Vec<f32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
    sigma: Vec<f32>,
    /// The force's push on each mode, its shape at the strike point, and its pull on
    /// the bridge (scaled to the output).
    gain: Vec<f32>,
    phi: Vec<f32>,
    bridge: Vec<f32>,
    /// The string's give under the hammer (m/N), see `rotate`.
    give: f32,
    /// The note the modes are tuned for, and the sample period.
    note: f32,
    dt: f32,
    key: KeyModel,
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
    /// The loudest output of the last call, for `finished`.
    level: f32,
}

impl Voice {
    fn new() -> Self {
        let v = || vec![0.0f32; MAX_MODES];
        Self {
            modes: 0,
            zr: v(),
            zi: v(),
            cr: v(),
            ci: v(),
            cos: v(),
            sin: v(),
            sigma: v(),
            gain: v(),
            phi: v(),
            bridge: v(),
            give: 0.0,
            note: f32::NAN,
            dt: 1.0 / 48_000.0,
            key: KeyModel::default(),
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
            released: false,
            level: 0.0,
        }
    }

    /// Tune the modes for `note` (with stretch already in it), keeping their state.
    fn tune(&mut self, note: f32, sr: f32) {
        self.note = note;
        let f0 = note_hz(note);
        let top = MAX_HZ.min(MAX_NYQUIST * sr);
        let key = &self.key;
        let rho = key.density(f0);
        let modal_mass = 0.5 * rho * key.length;
        let dt = 1.0 / sr;
        self.dt = dt;
        let mut count = 0;
        for n in 1..=MAX_MODES {
            let f = f0 * key.ratio(n);
            if f >= top {
                break;
            }
            let i = n - 1;
            let w = 2.0 * PI * f;
            let (s, c) = (w * dt).sin_cos();
            self.cos[i] = c;
            self.sin[i] = s;
            self.sigma[i] = key.sigma(n, self.decay);
            let phi = (n as f32 * PI * key.strike).sin();
            self.phi[i] = phi;
            // an impulse of force F dt starts the mode at amplitude phi F dt / (m w)
            self.gain[i] = phi * dt / (modal_mass * w);
            let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
            self.bridge[i] = sign * key.voice * key.tension * n as f32 * PI / key.length;
            count = n;
        }
        for i in count..self.modes {
            self.zr[i] = 0.0;
            self.zi[i] = 0.0;
        }
        self.modes = count;
        self.rotate();
    }

    /// The per-sample rotations from the frequencies, decays and the damper, and the
    /// string's give under the hammer: how far a force F applied this sample moves the
    /// strike point by the sample's end (`F × give`).
    fn rotate(&mut self) {
        let mut give = 0.0;
        for i in 0..self.modes {
            let r = (-(self.sigma[i] + self.damp * damper_weight(i)) * self.dt).exp();
            self.cr[i] = r * self.cos[i];
            self.ci[i] = r * self.sin[i];
            give += self.phi[i] * self.gain[i] * self.ci[i];
        }
        self.give = give;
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
}

impl Default for Ivory {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), stretch: [[0.0; 128]; 3] }
    }
}

impl Ivory {
    /// For tests: how many times the hammer has struck `voice`'s string, and how many
    /// samples the first contact lasted.
    pub fn contacts(&self, voice: usize) -> (u32, u32) {
        let v = &self.voices[voice];
        (v.contacts, v.contact_len)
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
    }

    fn velocity_is_loudness(&self) -> bool {
        false
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let model = (mac(m::MODEL).round() as usize).min(2);
        let key = KeyModel::new(model, ctx.key as f32);
        let stretch = self.stretch[model][ctx.key.min(127) as usize] * mac(m::STRETCH);
        let v = &mut self.voices[voice];
        v.model = model;
        v.key = key;
        v.decay = mac(m::DECAY);
        v.damp = 0.0;
        v.damp_to = 0.0;
        v.released = false;
        for i in 0..MAX_MODES {
            v.zr[i] = 0.0;
            v.zi[i] = 0.0;
        }
        v.modes = 0;
        v.tune(ctx.note + stretch / 100.0, sr);
        // the hammer: its speed from velocity over the Dynamics range, its felt from
        // the table scaled by Hammer (softer felt is less stiff and less nonlinear)
        let hard = mac(m::HAMMER);
        let low = V_LOW_NARROW + (V_LOW_WIDE - V_LOW_NARROW) * mac(m::DYNAMICS);
        v.vh = low * (V_TOP / low).powf(ctx.velocity.clamp(0.0, 1.0));
        v.yh = 0.0;
        v.hmass = key.mass;
        v.hk = key.stiff * (8.0f32).powf(hard - 0.5);
        v.hp = key.exponent + 0.4 * (hard - 0.5);
        v.flying = true;
        v.last_d = 0.0;
        v.contacts = 0;
        v.contact_len = 0;
        v.in_contact = false;
        v.level = 1.0;
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        v.released = true;
    }

    fn finished(&self, voice: usize) -> bool {
        let v = &self.voices[voice];
        !v.flying && v.level < 1e-5
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let stretch = self.stretch[self.voices[voice].model][ctx.key.min(127) as usize] * mac(m::STRETCH);
        let v = &mut self.voices[voice];
        let note = ctx.note + stretch / 100.0;
        if (note - v.note).abs() > 1e-4 {
            v.tune(note, sr);
        }
        // the damper: a released key below the undamped top lands its damper
        if v.released && ctx.key < 89 {
            let t = 0.02 + 0.5 * (1.0 - mac(m::DAMPER));
            v.damp_to = 6.908 / t;
        }
        if v.damp != v.damp_to {
            // land over about 40 ms
            let step = v.damp_to * l.len() as f32 / (0.04 * sr);
            v.damp = if v.damp < v.damp_to { (v.damp + step).min(v.damp_to) } else { v.damp_to };
            v.rotate();
        }
        let dt = 1.0 / sr;
        let n = v.modes;
        let mut level = 0.0f32;
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            let mut force = 0.0;
            if v.flying {
                // where the string's strike point and the hammer would be at the sample's
                // end with no force, and how much a force F closes the gap by then: the
                // string gives F × give, the hammer F dt² / m. Solving F = K d^p for the
                // compression d at the end keeps the stiff felt stable at any speed.
                let free: f32 = (0..n).map(|i| v.phi[i] * (v.zr[i] * v.ci[i] + v.zi[i] * v.cr[i])).sum();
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
            // the modes, in lanes of 8 so the loop vectorises (the sum's order is fixed)
            let mut lanes = [0.0f32; 8];
            let (zr, zi) = (&mut v.zr[..n], &mut v.zi[..n]);
            let (cr, ci, gain, bridge) = (&v.cr[..n], &v.ci[..n], &v.gain[..n], &v.bridge[..n]);
            for (j, (((((zr, zi), cr), ci), gain), bridge)) in zr.iter_mut().zip(zi.iter_mut()).zip(cr).zip(ci).zip(gain).zip(bridge).enumerate() {
                let a = *zr + gain * force;
                let b = *zi;
                *zr = a * cr - b * ci;
                *zi = a * ci + b * cr;
                lanes[j & 7] += *zi * bridge;
            }
            let out: f32 = lanes.iter().sum();
            let y = OUT * out;
            level = level.max(y.abs());
            *a = y;
            *b = y;
        }
        v.level = level;
        // flush tiny modes so a dying string never runs into denormals
        for i in 0..n {
            if v.zr[i].abs() < 1e-20 {
                v.zr[i] = 0.0;
            }
            if v.zi[i].abs() < 1e-20 {
                v.zi[i] = 0.0;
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
