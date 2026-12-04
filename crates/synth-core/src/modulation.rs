//! Each part's shared modulation: two extra envelopes and two LFOs per voice (or per
//! part), and an 8-slot matrix routing sources to destinations with an amount from
//! -1 to 1. Every engine gets it for free: the part evaluates the matrix per voice at
//! control rate and hands the engine modulated macros and pitch (see `part.rs`).
//!
//! The order of [`Source::ALL`], [`Dest`] indices, [`LfoShape::ALL`], [`LfoMode`] and
//! [`Sync::ALL`] is stored by hosts and presets as choice values: append only.

use crate::engine::MACROS;

pub const ENVS: usize = 2;
pub const LFOS: usize = 2;
pub const ROUTES: usize = 8;
/// Semitones for a Pitch amount of 1 (D26).
pub const PITCH_RANGE: f32 = 12.0;
/// Octaves of time for an envelope-time amount of 1: x16 or /16.
pub const TIME_OCTAVES: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LfoShape {
    #[default]
    Sine,
    Triangle,
    /// Ramps up.
    Saw,
    Square,
    /// A new random value each cycle, held.
    SampleHold,
}

impl LfoShape {
    pub const ALL: [LfoShape; 5] = [LfoShape::Sine, LfoShape::Triangle, LfoShape::Saw, LfoShape::Square, LfoShape::SampleHold];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LfoMode {
    /// One LFO per voice, restarting with each note.
    #[default]
    Voice,
    /// One LFO for the whole part, running free.
    Global,
}

/// Tempo sync: the length of one LFO cycle, or Off (the Rate knob, in Hz).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sync {
    #[default]
    Off,
    FourBars,
    TwoBars,
    Bar,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    HalfTriplet,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
    HalfDotted,
    QuarterDotted,
    EighthDotted,
}

impl Sync {
    pub const ALL: [Sync; 16] = [
        Sync::Off,
        Sync::FourBars,
        Sync::TwoBars,
        Sync::Bar,
        Sync::Half,
        Sync::Quarter,
        Sync::Eighth,
        Sync::Sixteenth,
        Sync::ThirtySecond,
        Sync::HalfTriplet,
        Sync::QuarterTriplet,
        Sync::EighthTriplet,
        Sync::SixteenthTriplet,
        Sync::HalfDotted,
        Sync::QuarterDotted,
        Sync::EighthDotted,
    ];
    /// Names for the UI, in [`Sync::ALL`] order.
    pub const NAMES: [&'static str; 16] = ["Off", "4 bars", "2 bars", "1 bar", "1/2", "1/4", "1/8", "1/16", "1/32", "1/2T", "1/4T", "1/8T", "1/16T", "1/2D", "1/4D", "1/8D"];

    /// Beats (quarter notes) per cycle, or `None` when off.
    pub fn beats(self) -> Option<f32> {
        Some(match self {
            Sync::Off => return None,
            Sync::FourBars => 16.0,
            Sync::TwoBars => 8.0,
            Sync::Bar => 4.0,
            Sync::Half => 2.0,
            Sync::Quarter => 1.0,
            Sync::Eighth => 0.5,
            Sync::Sixteenth => 0.25,
            Sync::ThirtySecond => 0.125,
            Sync::HalfTriplet => 4.0 / 3.0,
            Sync::QuarterTriplet => 2.0 / 3.0,
            Sync::EighthTriplet => 1.0 / 3.0,
            Sync::SixteenthTriplet => 1.0 / 6.0,
            Sync::HalfDotted => 3.0,
            Sync::QuarterDotted => 1.5,
            Sync::EighthDotted => 0.75,
        })
    }
}

/// One LFO's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lfo {
    pub shape: LfoShape,
    /// Hz, used when `sync` is Off.
    pub rate: f32,
    pub sync: Sync,
    pub mode: LfoMode,
}

impl Default for Lfo {
    fn default() -> Self {
        Self { shape: LfoShape::Sine, rate: 2.0, sync: Sync::Off, mode: LfoMode::Voice }
    }
}

impl Lfo {
    /// Cycles per second at `tempo` (BPM).
    pub fn hz(&self, tempo: f32) -> f32 {
        match self.sync.beats() {
            Some(b) => tempo.clamp(20.0, 999.0) / 60.0 / b,
            None => self.rate.clamp(0.0, 100.0),
        }
    }
}

/// An LFO's value at `phase` (0..1), from -1 to 1. Sample & hold returns `held`.
pub fn wave(shape: LfoShape, phase: f32, held: f32) -> f32 {
    let p = phase - phase.floor();
    match shape {
        LfoShape::Sine => (std::f32::consts::TAU * p).sin(),
        // starts at 0, rising, like the sine
        LfoShape::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        LfoShape::Saw => 2.0 * p - 1.0,
        LfoShape::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoShape::SampleHold => held,
    }
}

/// A running LFO: its phase and its held random value.
#[derive(Clone, Copy, Debug, Default)]
pub struct LfoState {
    pub phase: f32,
    pub held: f32,
}

impl LfoState {
    /// Start again from phase 0 with a fresh held value.
    pub fn restart(&mut self, rng: &mut Rng) {
        self.phase = 0.0;
        self.held = rng.bipolar();
    }

    pub fn value(&self, shape: LfoShape) -> f32 {
        wave(shape, self.phase, self.held)
    }

    /// Move on by `inc` cycles; a new held value on each new cycle.
    pub fn advance(&mut self, inc: f32, rng: &mut Rng) {
        self.phase += inc.max(0.0);
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
            self.held = rng.bipolar();
        }
    }
}

/// What a matrix slot reads. Append only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    Off,
    /// 0..1, after the velocity curve.
    Velocity,
    /// The note, centred on C4: (note - 60) / 60, -1..1.
    Key,
    /// 0..1, the voice's channel (and the MPE master).
    Wheel,
    /// 0..1, channel or per-note.
    Pressure,
    /// 0..1, CC 74 or per-note.
    Brightness,
    /// -1..1.
    Lfo1,
    Lfo2,
    /// 0..1.
    Env1,
    Env2,
    /// -1..1, one value per note.
    Random,
}

pub const SOURCES: usize = 11;

impl Source {
    pub const ALL: [Source; SOURCES] = [
        Source::Off,
        Source::Velocity,
        Source::Key,
        Source::Wheel,
        Source::Pressure,
        Source::Brightness,
        Source::Lfo1,
        Source::Lfo2,
        Source::Env1,
        Source::Env2,
        Source::Random,
    ];
    pub const NAMES: [&'static str; SOURCES] = ["Off", "Velocity", "Key", "Wheel", "Pressure", "Bright", "LFO 1", "LFO 2", "Env 1", "Env 2", "Random"];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL[i.min(SOURCES - 1)]
    }
}

/// Where a matrix slot goes. Stored as an index: Off 0, macros 1..=16, then Level,
/// Pan, Pitch, Attack, Decay, Release. Append only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Dest {
    #[default]
    Off,
    /// A macro (0-based), in normalized units, clamped to 0..1.
    Macro(u8),
    /// The voice's amplitude, x(1 + v), 0..2.
    Level,
    /// The voice's pan, added, -1..1.
    Pan,
    /// The voice's pitch, v x [`PITCH_RANGE`] semitones.
    Pitch,
    /// Amp envelope times, x 2^(v x [`TIME_OCTAVES`]).
    Attack,
    Decay,
    Release,
}

pub const DESTS: usize = 1 + MACROS + 6;

impl Dest {
    pub fn index(self) -> usize {
        match self {
            Dest::Off => 0,
            Dest::Macro(m) => 1 + (m as usize).min(MACROS - 1),
            Dest::Level => MACROS + 1,
            Dest::Pan => MACROS + 2,
            Dest::Pitch => MACROS + 3,
            Dest::Attack => MACROS + 4,
            Dest::Decay => MACROS + 5,
            Dest::Release => MACROS + 6,
        }
    }

    pub fn from_index(i: usize) -> Self {
        match i {
            0 => Dest::Off,
            i if i <= MACROS => Dest::Macro((i - 1) as u8),
            i => [Dest::Level, Dest::Pan, Dest::Pitch, Dest::Attack, Dest::Decay, Dest::Release][(i - MACROS - 1).min(5)],
        }
    }

    /// Names for hosts, in index order (the UI shows the engine's macro names instead).
    pub fn name(self) -> &'static str {
        const MACRO_NAMES: [&str; MACROS] =
            ["Macro 1", "Macro 2", "Macro 3", "Macro 4", "Macro 5", "Macro 6", "Macro 7", "Macro 8", "Macro 9", "Macro 10", "Macro 11", "Macro 12", "Macro 13", "Macro 14", "Macro 15", "Macro 16"];
        match self {
            Dest::Off => "Off",
            Dest::Macro(m) => MACRO_NAMES[(m as usize).min(MACROS - 1)],
            Dest::Level => "Level",
            Dest::Pan => "Pan",
            Dest::Pitch => "Pitch",
            Dest::Attack => "Attack",
            Dest::Decay => "Decay",
            Dest::Release => "Release",
        }
    }
}

/// One matrix slot.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Route {
    pub source: Source,
    pub dest: Dest,
    /// -1..1.
    pub amount: f32,
}

/// The matrix's result for one voice: offsets to add, per destination.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Mods {
    /// Normalized offsets for each macro.
    pub macros: [f32; MACROS],
    pub level: f32,
    pub pan: f32,
    /// In matrix units: x [`PITCH_RANGE`] for semitones.
    pub pitch: f32,
    pub attack: f32,
    pub decay: f32,
    pub release: f32,
}

impl Mods {
    /// The part's macros with these offsets, clamped to 0..1.
    pub fn macros(&self, base: &[f32; MACROS]) -> [f32; MACROS] {
        let mut m = [0.0; MACROS];
        for ((out, b), d) in m.iter_mut().zip(base).zip(&self.macros) {
            *out = (b + d).clamp(0.0, 1.0);
        }
        m
    }

    /// Amplitude factor, 0..2.
    pub fn gain(&self) -> f32 {
        (1.0 + self.level).clamp(0.0, 2.0)
    }

    pub fn semitones(&self) -> f32 {
        self.pitch * PITCH_RANGE
    }

    /// Multiplier for an envelope time offset.
    pub fn time(offset: f32) -> f32 {
        (offset * TIME_OCTAVES).clamp(-8.0, 8.0).exp2()
    }
}

/// Evaluate the matrix for source values indexed by [`Source::index`].
pub fn apply(matrix: &[Route; ROUTES], sources: &[f32; SOURCES]) -> Mods {
    let mut m = Mods::default();
    for r in matrix {
        if r.source == Source::Off || r.dest == Dest::Off || r.amount == 0.0 {
            continue;
        }
        let v = sources[r.source.index()] * r.amount.clamp(-1.0, 1.0);
        if !v.is_finite() {
            continue;
        }
        match r.dest {
            Dest::Off => {}
            Dest::Macro(k) => m.macros[(k as usize).min(MACROS - 1)] += v,
            Dest::Level => m.level += v,
            Dest::Pan => m.pan += v,
            Dest::Pitch => m.pitch += v,
            Dest::Attack => m.attack += v,
            Dest::Decay => m.decay += v,
            Dest::Release => m.release += v,
        }
    }
    m
}

/// A small, fast random source for the audio thread (xorshift32).
#[derive(Clone, Copy, Debug)]
pub struct Rng(u32);

impl Default for Rng {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// Uniform in -1..1.
    pub fn bipolar(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 23) as f32 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dest_indices_round_trip() {
        for i in 0..DESTS {
            assert_eq!(Dest::from_index(i).index(), i);
        }
        assert_eq!(Dest::from_index(1), Dest::Macro(0));
        assert_eq!(Dest::from_index(DESTS - 1), Dest::Release);
        for (i, s) in Source::ALL.iter().enumerate() {
            assert_eq!(s.index(), i);
        }
    }

    #[test]
    fn synced_rates_follow_the_tempo() {
        let lfo = |sync| Lfo { sync, ..Lfo::default() };
        assert_eq!(lfo(Sync::Quarter).hz(120.0), 2.0);
        assert_eq!(lfo(Sync::Bar).hz(120.0), 0.5);
        assert!((lfo(Sync::EighthTriplet).hz(120.0) - 6.0).abs() < 1e-5);
        assert_eq!(lfo(Sync::Off).hz(120.0), 2.0);
        assert_eq!(Sync::NAMES.len(), Sync::ALL.len());
    }

    #[test]
    fn random_values_cover_the_range() {
        let mut r = Rng::default();
        let xs: Vec<f32> = (0..10_000).map(|_| r.bipolar()).collect();
        assert!(xs.iter().all(|x| (-1.0..1.0).contains(x)));
        let mean = xs.iter().sum::<f32>() / xs.len() as f32;
        assert!(mean.abs() < 0.05 && xs.iter().any(|&x| x > 0.9) && xs.iter().any(|&x| x < -0.9));
    }
}
