//! Bends, transpose and tuning expressions can push a note far off the keyboard: every
//! engine stays finite and bounded there, with its macros at their defaults and at
//! both ends, and also at notes far above the keyboard.

mod common;
use common::*;
use synth_core::engine::{VoiceCtx, MACROS};
use synth_core::engines::EngineBank;
use synth_core::EngineKind;

fn ctx(note: f32, macros: [f32; MACROS]) -> VoiceCtx {
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: SR, sustain: false, soft: false }
}

#[test]
fn every_engine_stays_finite_on_notes_far_off_the_keyboard() {
    let mut bank = EngineBank::new(SR, 256);
    for kind in EngineKind::ALL {
        for macros in [kind.default_macros(), [0.0; MACROS], [1.0; MACROS]] {
            for note in [-60.0f32, -24.0, 160.0, 200.0] {
                let e = bank.get(kind);
                let c = ctx(note, macros);
                e.start(0, &c);
                let mut top = 0.0f32;
                for call in 0..secs(0.5) / 32 {
                    let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
                    let mut c = c;
                    c.clock = call as u64 * 32;
                    e.render(0, &c, &mut l, &mut r);
                    assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{kind:?} at note {note}, macros {:?}", &macros[..4]);
                    top = top.max(peak(&l)).max(peak(&r));
                }
                assert!(top < 8.0, "{kind:?} at note {note}: peak {top}");
            }
        }
    }
}
