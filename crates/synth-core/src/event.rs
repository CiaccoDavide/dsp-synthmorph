//! Timed musical events, already decoded from MIDI / CLAP by the host.

/// A message for the rack. Channels are 0..=15.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Msg {
    /// `id` is the host's note id (CLAP `note_id`, nih-plug `voice_id`), when it gives one:
    /// later [`Msg::NoteExpr`] messages can address the note by it.
    NoteOn { channel: u8, note: u8, velocity: f32, id: Option<i32> },
    /// `velocity` is the key's release speed, 0..1 (0.5 when the source has none).
    NoteOff { channel: u8, note: u8, velocity: f32 },
    /// Sustain pedal (CC 64), its depth 0..1: half-pedalling for the engines that use it
    /// (D95); every other engine sees the pedal down from 0.5.
    Sustain { channel: u8, depth: f32 },
    /// Pitch bend, -1..1 (full range is the part's bend range, or the MPE bend range
    /// on an MPE member channel).
    PitchBend { channel: u8, value: f32 },
    /// A channel-wide controller, 0..1: mod wheel (CC 1), channel pressure, brightness (CC 74).
    Control { channel: u8, ctl: Ctl, value: f32 },
    /// A per-note expression (CLAP note expressions, MIDI poly aftertouch). Addressed by
    /// `id` when given, otherwise by `channel` and `note`. Only held notes take it.
    NoteExpr { channel: u8, note: u8, id: Option<i32>, expr: Expr, value: f32 },
    /// Release every voice in every part at once, with a short fade (panic).
    AllNotesOff,
    /// Soft pedal, una corda (CC 67): engines read it in `VoiceCtx::soft` (D59).
    SoftPedal { channel: u8, on: bool },
}

/// Channel-wide controllers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ctl {
    /// CC 1, 0..1.
    ModWheel,
    /// Channel aftertouch, 0..1 (per note on an MPE member channel).
    Pressure,
    /// CC 74, 0..1 (MPE "timbre").
    Brightness,
}

/// Per-note expressions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expr {
    /// Pitch offset in semitones.
    Tuning,
    /// 0..1.
    Pressure,
    /// 0..1.
    Brightness,
}

impl Msg {
    /// A note-on without a host note id (MIDI, the on-screen keyboard, demo phrases).
    pub fn note_on(channel: u8, note: u8, velocity: f32) -> Self {
        Msg::NoteOn { channel, note, velocity, id: None }
    }

    /// A note-off with no release speed (0.5).
    pub fn note_off(channel: u8, note: u8) -> Self {
        Msg::NoteOff { channel, note, velocity: 0.5 }
    }

    /// The sustain pedal fully down or up.
    pub fn sustain(channel: u8, on: bool) -> Self {
        Msg::Sustain { channel, depth: if on { 1.0 } else { 0.0 } }
    }
}

/// A message at a sample offset inside the current block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub time: u32,
    pub msg: Msg,
}

impl Event {
    pub fn new(time: u32, msg: Msg) -> Self {
        Self { time, msg }
    }
}
