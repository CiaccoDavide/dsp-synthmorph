//! Timed musical events, already decoded from MIDI / CLAP by the host.

/// A message for the rack. Channels are 0..=15.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Msg {
    NoteOn { channel: u8, note: u8, velocity: f32 },
    NoteOff { channel: u8, note: u8 },
    /// Sustain pedal (CC 64).
    Sustain { channel: u8, on: bool },
    /// Pitch bend, -1..1 (full range is the part's bend range).
    PitchBend { channel: u8, value: f32 },
    /// Release every voice in every part at once, with a short fade (panic).
    AllNotesOff,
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
