//! The instrument engine API. Every instrument (sine, analog, FM, sampler, …) is an
//! [`Instrument`]: it renders one voice at a time and names its own controls, the
//! [`MACROS`] macro knobs every part has.
//!
//! The part around it handles everything shared: which voice plays which note,
//! the amp envelope, velocity, level, pan and pitch bend.

/// Macro knobs per part. An engine uses the first `info().macros.len()`.
pub const MACROS: usize = 16;
/// Values an engine can hand the UI for its live backdrop (D54).
pub const SCOPE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MacroScale {
    Linear,
    /// Geometric between min and max (both > 0), e.g. Hz and seconds.
    Log,
    /// Whole numbers.
    Int,
    /// One of these names, numbered from 0.
    Choice(&'static [&'static str]),
    /// Continuous between named points numbered from 0 (Chorale's vowels): linear, shown
    /// as the nearest name, or the two it lies between ("a/e").
    Morph(&'static [&'static str]),
}

/// One macro knob as the engine sees it. Hosts store it normalized (0..1);
/// [`MacroSpec::map`] turns that into the engine's own value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacroSpec {
    /// Stable engine-local id, used in preset files: never rename.
    pub id: &'static str,
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: &'static str,
    pub scale: MacroScale,
    /// One plain sentence for the knob's tooltip: what turning it does.
    pub blurb: &'static str,
}

impl MacroSpec {
    pub const fn new(id: &'static str, name: &'static str, (min, max, default): (f32, f32, f32), unit: &'static str, scale: MacroScale) -> Self {
        Self { id, name, min, max, default, unit, scale, blurb: "" }
    }

    /// The same macro with its tooltip text.
    pub const fn with_blurb(mut self, blurb: &'static str) -> Self {
        self.blurb = blurb;
        self
    }

    /// Normalized 0..1 to the engine's value.
    pub fn map(&self, norm: f32) -> f32 {
        let t = norm.clamp(0.0, 1.0);
        match self.scale {
            MacroScale::Log => self.min * (self.max / self.min).powf(t),
            MacroScale::Linear | MacroScale::Morph(_) => self.min + (self.max - self.min) * t,
            MacroScale::Int | MacroScale::Choice(_) => (self.min + (self.max - self.min) * t).round(),
        }
    }

    /// The engine's value to normalized 0..1.
    pub fn unmap(&self, value: f32) -> f32 {
        let v = value.clamp(self.min.min(self.max), self.max.max(self.min));
        let t = match self.scale {
            MacroScale::Log => (v / self.min).ln() / (self.max / self.min).ln(),
            _ => (v - self.min) / (self.max - self.min),
        };
        if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 }
    }

    pub fn default_norm(&self) -> f32 {
        self.unmap(self.default)
    }

    /// Short text for a value, for knobs.
    pub fn format(&self, value: f32) -> String {
        match self.scale {
            MacroScale::Choice(names) => names[(value.round().max(0.0) as usize).min(names.len() - 1)].to_string(),
            MacroScale::Morph(names) => {
                let last = names.len() - 1;
                let v = value.clamp(0.0, last as f32);
                let near = v.round();
                if (v - near).abs() < 0.1 {
                    names[near as usize].to_string()
                } else {
                    let i = (v.floor() as usize).min(last - 1);
                    format!("{}/{}", names[i], names[i + 1])
                }
            }
            MacroScale::Int => format!("{value:.0}{}", self.unit),
            _ if self.unit == "%" => format!("{:.0}%", value * 100.0),
            _ if self.unit == "s" && value < 1.0 => format!("{:.0}ms", value * 1000.0),
            _ if value.abs() >= 100.0 => format!("{value:.0}{}", self.unit),
            _ if value.abs() >= 10.0 => format!("{value:.1}{}", self.unit),
            _ => format!("{value:.2}{}", self.unit),
        }
    }
}

/// What an engine is called and which macros it uses.
#[derive(Debug)]
pub struct EngineInfo {
    /// Stable id, used in preset files: never rename.
    pub id: &'static str,
    pub name: &'static str,
    /// One line for the UI and the docs.
    pub blurb: &'static str,
    /// At most [`MACROS`].
    pub macros: &'static [MacroSpec],
}

/// What a voice is playing, passed to every engine call.
#[derive(Clone, Copy, Debug)]
pub struct VoiceCtx {
    /// MIDI note, fractional, with glide, pitch bend, note tuning, pitch modulation and
    /// the A4 reference applied: `note_hz(note)` is the frequency to play.
    pub note: f32,
    /// The key as played, transposed, before glide, bend, tuning and pitch modulation:
    /// for engines where the key picks a sound (Kit's drums); `note - key` is the rest.
    pub key: u8,
    /// 0..1, after the part's velocity curve.
    pub velocity: f32,
    /// 0..1, as played, before the velocity curve: for engines that compare it with a
    /// threshold (Squelch's accent), whatever curve sets the loudness (D46).
    pub played_velocity: f32,
    /// The part's sample count at the start of this call (or at the note, in `start`),
    /// counted through silences too: for state an engine times across notes (D46).
    pub clock: u64,
    /// Mod wheel, 0..1, smoothed.
    pub mod_wheel: f32,
    /// The larger of channel and per-note pressure, 0..1, smoothed.
    pub pressure: f32,
    /// The larger of CC 74 and per-note brightness, 0..1, smoothed.
    pub brightness: f32,
    /// The part's macros for this voice, normalized 0..1, with the part's modulation
    /// applied (and clamped). Map them with `info().macros[i].map(..)`. They move at
    /// control rate: ramp a timbre control across a render call if it must not step.
    pub macros: [f32; MACROS],
    pub sample_rate: f32,
    /// The part's sustain pedal (CC 64) is down (D39): Hammer's open strings ring along.
    pub sustain: bool,
    /// The part's soft pedal (CC 67) is down (D59): Hammer strikes fewer strings, softer.
    pub soft: bool,
}

/// An instrument engine. One instance per part owns the state of all its voices
/// (sized with [`crate::voice::SLOTS`]).
///
/// `reset` may allocate. `start`, `release` and `render` run on the audio thread:
/// they must not allocate, lock, log or make system calls.
pub trait Instrument: Send {
    fn info(&self) -> &'static EngineInfo;
    /// Size and clear everything for this sample rate and block size. May allocate.
    fn reset(&mut self, sample_rate: f32, max_block: usize);
    /// A note starts on `voice` (the slot may have played another note before).
    fn start(&mut self, voice: usize, ctx: &VoiceCtx);
    /// The key was released. The part's amp envelope handles the fade; engines with
    /// their own envelopes or release samples react here.
    fn release(&mut self, _voice: usize) {}
    /// True once `voice` has ended on its own (a one-shot's decay is over) and its output
    /// is already silent (under -90 dB): the part frees the slot then, key held or not,
    /// and a later note-off for it does nothing (D34).
    fn finished(&self, _voice: usize) -> bool {
        false
    }
    /// Once per chunk, before any voice renders it (D35): `len` samples follow, and
    /// `busy` says which slots will render. An engine that shares state between voices
    /// snapshots it here, and drops slots that stopped without a `release` (stolen or
    /// finished). Called on the part's engine every chunk, even when nothing sounds, and
    /// on any other engine kind that still has a busy voice.
    fn begin_chunk(&mut self, _len: usize, _busy: &[bool; crate::voice::SLOTS]) {}
    /// The longest chunk this engine wants to render at once (D79): an engine whose voices
    /// hear each other through `begin_chunk` asks for short chunks so the lag stays small
    /// at large host blocks. The part renders its engine in chunks no longer than this
    /// (and never shorter than [`crate::part::CONTROL`]).
    fn max_chunk(&self) -> usize {
        usize::MAX
    }
    /// Write (not add) `l.len()` samples of `voice` into `l` and `r`, before the amp
    /// envelope and velocity. Called only while the voice sounds.
    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]);
    /// A snapshot of `voice`'s state for the Engine card's live backdrop (D54), written
    /// into `out`; returns how many values it wrote (0: nothing to show). Called on the
    /// audio thread once a block, for the selected part's newest voice: it must not
    /// allocate. Each engine documents its layout.
    fn scope(&self, _voice: usize, _out: &mut [f32; SCOPE]) -> usize {
        0
    }
    /// Does the part scale this engine's voices by velocity (D93)? A physical model whose
    /// velocity sets a hammer's speed, and so its loudness, says no: the part's velocity
    /// curve still shapes `VoiceCtx::velocity`, but no gain follows it.
    fn velocity_is_loudness(&self) -> bool {
        true
    }

    /// Whether this engine runs a shared stage on its voices' sum (D94). An engine that
    /// says yes has its voices summed into a bus of their own, after the amp envelope
    /// and the voice gain, which `post` then processes in place before the part's Level
    /// and Pan: a piano's soundboard, which all its strings share.
    fn has_post(&self) -> bool {
        false
    }

    /// The shared stage (see `has_post`), on one chunk of the voices' sum. `macros` are
    /// the part's macro settings, unmodulated. Audio thread: no allocation.
    fn post(&mut self, _macros: &[f32; MACROS], _l: &mut [f32], _r: &mut [f32]) {}

    /// Whether the shared stage still rings with no voice sounding: the part keeps
    /// calling `post` (on silence) until it says no.
    fn post_ringing(&self) -> bool {
        false
    }

    /// Whether the engine handles the sustain pedal itself (D95). If so, the part tells
    /// it every key-up at once, pedal or not, through `key_up` (and never starts the amp
    /// envelope's release for it: the voice ends when the engine says it has
    /// `finished`), and passes the pedal's depth to `pedal`.
    fn owns_pedal(&self) -> bool {
        false
    }

    /// The sustain pedal's depth, 0..1, when it moves and before each note starts (only
    /// for an engine that `owns_pedal`).
    fn pedal(&mut self, _depth: f32) {}

    /// A key let go of `voice` at release speed `velocity` (0..1), for an engine that
    /// `owns_pedal`.
    fn key_up(&mut self, voice: usize, _velocity: f32) {
        self.release(voice);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_under_a_second_read_in_milliseconds() {
        let t = MacroSpec::new("t", "T", (0.001, 10.0, 0.005), "s", MacroScale::Log);
        assert_eq!(t.format(0.002), "2ms");
        assert_eq!(t.format(0.25), "250ms");
        assert_eq!(t.format(1.2), "1.20s");
        assert_eq!(t.format(12.0), "12.0s");
    }

    #[test]
    fn a_morph_reads_as_the_nearest_name_or_the_pair_between() {
        const NAMES: [&str; 3] = ["a", "e", "i"];
        let v = MacroSpec::new("v", "V", (0.0, 2.0, 0.0), "", MacroScale::Morph(&NAMES));
        assert_eq!(v.format(0.0), "a");
        assert_eq!(v.format(1.05), "e");
        assert_eq!(v.format(0.5), "a/e");
        assert_eq!(v.format(1.7), "e/i");
        assert_eq!(v.format(2.0), "i");
        // continuous, not stepped
        assert!((v.map(0.25) - 0.5).abs() < 1e-6);
    }
}
