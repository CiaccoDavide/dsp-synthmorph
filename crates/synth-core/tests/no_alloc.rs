//! The audio thread never allocates: a note storm on every part, every engine,
//! the pedal, bends and panics, all inside `assert_no_alloc` (debug builds only).
#![cfg(debug_assertions)]

use assert_no_alloc::{assert_no_alloc, AllocDisabler};
use synth_core::{EngineKind, Event, Msg, Settings, Synth, MACROS, PARTS};

#[global_allocator]
static A: AllocDisabler = AllocDisabler;

#[test]
fn processing_never_allocates() {
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        let max_block = 512;
        let mut synth = Synth::new(sr, max_block);
        let mut s = Settings::default();
        for (i, p) in s.parts.iter_mut().enumerate() {
            p.on = true;
            p.channel = 0;
            p.voices = 1 + i * 4;
            p.macros = [1.0; MACROS];
        }
        let mut events = Vec::with_capacity(256);
        let (mut l, mut r) = (vec![0.0f32; max_block], vec![0.0f32; max_block]);
        for block in 0..400u32 {
            events.clear();
            for k in 0..8u32 {
                let note = ((block * 7 + k * 13) % 100 + 10) as u8;
                let msg = match (block + k) % 6 {
                    0 | 1 => Msg::NoteOn { channel: (k % 4) as u8, note, velocity: 0.9 },
                    2 | 3 => Msg::NoteOff { channel: (k % 4) as u8, note },
                    4 => Msg::PitchBend { channel: 0, value: (k as f32 / 4.0) - 1.0 },
                    _ => Msg::Sustain { channel: 0, on: block % 2 == 0 },
                };
                events.push(Event::new(k * 50, msg));
            }
            if block % 97 == 0 {
                events.push(Event::new(480, Msg::AllNotesOff));
            }
            // switch engines and extremes on the fly
            for (i, p) in s.parts.iter_mut().enumerate() {
                p.engine = EngineKind::from_index((block as usize + i) % EngineKind::ALL.len());
                p.level = if block % 2 == 0 { 0.0 } else { 1.0 };
                p.pan = if block % 3 == 0 { -1.0 } else { 1.0 };
                p.amp.release = if block % 5 == 0 { 0.001 } else { 5.0 };
            }
            s.master = (block % 3) as f32 * 0.5;
            let n = if block % 2 == 0 { max_block } else { 37 };
            assert_no_alloc(|| synth.process(&events, &mut l[..n], &mut r[..n], &s));
        }
        assert_no_alloc(|| synth.reset());
        assert!(PARTS == s.parts.len());
    }
}
