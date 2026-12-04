//! Deterministic MIDI phrases for demos, screenshots and listening tests: the synth
//! plays them the way a keyboard player would. All on channel 1 unless noted.

use synth_core::Msg;

/// The phrases by name.
pub const PHRASES: [&str; 4] = ["chords", "bass", "lead", "arp"];

/// A timed message, in seconds from the start.
pub type Timed = (f32, Msg);

fn note(out: &mut Vec<Timed>, start: f32, len: f32, note: u8, velocity: f32) {
    out.push((start, Msg::NoteOn { channel: 0, note, velocity }));
    out.push((start + len, Msg::NoteOff { channel: 0, note }));
}

/// The named phrase, sorted by time; `None` for an unknown name.
pub fn phrase(name: &str) -> Option<Vec<Timed>> {
    let mut out = Vec::new();
    match name {
        // Am – F – C – G, a chord a second, then a long final chord
        "chords" => {
            let chords: [[u8; 4]; 5] = [[57, 60, 64, 69], [53, 57, 60, 65], [48, 55, 60, 64], [55, 59, 62, 67], [57, 60, 64, 69]];
            for (k, c) in chords.iter().enumerate() {
                let len = if k == 4 { 2.0 } else { 0.9 };
                for (j, &n) in c.iter().enumerate() {
                    note(&mut out, k as f32 + 0.008 * j as f32, len, n, 0.75 - 0.05 * j as f32);
                }
            }
        }
        // eighths at 110 BPM, root–octave movement
        "bass" => {
            let line = [33u8, 33, 45, 33, 36, 36, 48, 38, 29, 29, 41, 29, 31, 31, 43, 35];
            let eighth = 60.0 / 110.0 / 2.0;
            for (k, &n) in line.iter().enumerate() {
                note(&mut out, k as f32 * eighth, eighth * 0.8, n, if k % 2 == 0 { 0.9 } else { 0.7 });
            }
        }
        // a short melody with a held last note and a pitch-bend scoop
        "lead" => {
            let melody = [(76u8, 0.4f32), (74, 0.2), (72, 0.2), (74, 0.4), (76, 0.4), (79, 0.6), (77, 0.2), (76, 1.4)];
            let mut t = 0.0;
            for (n, len) in melody {
                note(&mut out, t, len * 0.95, n, 0.8);
                t += len;
            }
            out.push((t - 1.4, Msg::PitchBend { channel: 0, value: -0.5 }));
            out.push((t - 1.2, Msg::PitchBend { channel: 0, value: 0.0 }));
        }
        // sixteenths at 120 BPM over four chords
        "arp" => {
            let chords: [[u8; 4]; 4] = [[57, 60, 64, 69], [53, 57, 60, 65], [55, 59, 62, 67], [52, 56, 59, 64]];
            let six = 60.0 / 120.0 / 4.0;
            let mut k = 0;
            for c in chords {
                for step in [0usize, 1, 2, 3, 2, 1, 2, 3] {
                    note(&mut out, k as f32 * six, six * 0.9, c[step] + 12, 0.7);
                    k += 1;
                }
            }
        }
        _ => return None,
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(out)
}

/// The phrase's length, including a little tail room.
pub fn length(phrase: &[Timed]) -> f32 {
    phrase.last().map_or(0.0, |e| e.0) + 1.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrases_are_sorted_and_balanced() {
        for name in PHRASES {
            let p = phrase(name).unwrap();
            assert!(p.windows(2).all(|w| w[0].0 <= w[1].0), "{name} sorted");
            let ons = p.iter().filter(|e| matches!(e.1, Msg::NoteOn { .. })).count();
            let offs = p.iter().filter(|e| matches!(e.1, Msg::NoteOff { .. })).count();
            assert_eq!(ons, offs, "{name}: every note ends");
            assert!(length(&p) < 9.0, "{name} fits a 10 s demo");
        }
        assert!(phrase("kazoo").is_none());
    }
}
