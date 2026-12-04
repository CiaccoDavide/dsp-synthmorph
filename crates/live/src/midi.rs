//! MIDI input from every port (or the ones matching `--midi NAME`), decoded into
//! rack messages and sent to the engine through the note ring.

use crate::shared::Shared;
use midir::{MidiInput, MidiInputConnection};
use std::sync::Arc;
use synth_core::Msg;

/// Open connections; dropping them closes the ports.
pub struct Midi {
    _connections: Vec<MidiInputConnection<()>>,
    pub ports: Vec<String>,
}

/// Decode one MIDI message (running status is resolved by the driver).
pub fn decode(bytes: &[u8]) -> Option<Msg> {
    let (&status, data) = bytes.split_first()?;
    let channel = status & 0x0f;
    let d = |i: usize| data.get(i).copied();
    match status & 0xf0 {
        0x90 if d(1)? > 0 => Some(Msg::NoteOn { channel, note: d(0)?, velocity: d(1)? as f32 / 127.0 }),
        0x80 | 0x90 => Some(Msg::NoteOff { channel, note: d(0)? }),
        0xb0 => match d(0)? {
            64 => Some(Msg::Sustain { channel, on: d(1)? >= 64 }),
            120 | 123 => Some(Msg::AllNotesOff),
            _ => None,
        },
        0xe0 => {
            let v = ((d(1)? as i32) << 7 | d(0)? as i32) - 8192;
            Some(Msg::PitchBend { channel, value: (v as f32 / 8192.0).clamp(-1.0, 1.0) })
        }
        _ => None,
    }
}

/// Connect to every input port whose name contains `filter` (all when `None`).
pub fn connect(filter: Option<&str>, shared: Arc<Shared>) -> Midi {
    let mut connections = Vec::new();
    let mut ports = Vec::new();
    let Ok(probe) = MidiInput::new("synthmorph-probe") else { return Midi { _connections: connections, ports } };
    let names: Vec<String> = probe.ports().iter().filter_map(|p| probe.port_name(p).ok()).collect();
    for name in names {
        if filter.is_some_and(|f| !name.to_lowercase().contains(&f.to_lowercase())) {
            continue;
        }
        let Ok(input) = MidiInput::new("synthmorph") else { continue };
        let Some(port) = input.ports().into_iter().find(|p| input.port_name(p).ok().as_deref() == Some(name.as_str())) else { continue };
        let sh = shared.clone();
        match input.connect(&port, "synthmorph-in", move |_, bytes, _| {
            if let Some(msg) = decode(bytes) {
                sh.send(msg);
            }
        }, ()) {
            Ok(c) => {
                connections.push(c);
                ports.push(name);
            }
            Err(e) => eprintln!("MIDI {name}: {e}"),
        }
    }
    Midi { _connections: connections, ports }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midi_bytes_become_rack_messages() {
        assert_eq!(decode(&[0x91, 60, 127]), Some(Msg::NoteOn { channel: 1, note: 60, velocity: 1.0 }));
        assert_eq!(decode(&[0x90, 60, 0]), Some(Msg::NoteOff { channel: 0, note: 60 }), "velocity 0 is a note-off");
        assert_eq!(decode(&[0x80, 60, 64]), Some(Msg::NoteOff { channel: 0, note: 60 }));
        assert_eq!(decode(&[0xb0, 64, 127]), Some(Msg::Sustain { channel: 0, on: true }));
        assert_eq!(decode(&[0xb0, 123, 0]), Some(Msg::AllNotesOff));
        assert_eq!(decode(&[0xe0, 0, 64]), Some(Msg::PitchBend { channel: 0, value: 0.0 }));
        assert_eq!(decode(&[0xe0, 127, 127]), Some(Msg::PitchBend { channel: 0, value: 8191.0 / 8192.0 }));
        assert_eq!(decode(&[0xe0, 0, 0]), Some(Msg::PitchBend { channel: 0, value: -1.0 }));
        assert_eq!(decode(&[0xf8]), None, "clock is ignored");
        assert_eq!(decode(&[0x90, 60]), None, "short messages are ignored");
    }
}
