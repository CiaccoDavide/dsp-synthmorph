//! The plugin's audio-thread wrapper (`Engine::process`: the rack, the meters, the
//! keys mask and the spectrogram analyzer with and without part colours) never
//! allocates. Debug builds only: `assert_no_alloc` checks nothing in release.
#![cfg(debug_assertions)]

use assert_no_alloc::{assert_no_alloc, AllocDisabler};
use std::sync::Arc;
use synth_core::{EngineKind, Event, Msg, Settings, PARTS};
use synthmorph::{Engine, Meters};

#[global_allocator]
static A: AllocDisabler = AllocDisabler;

#[test]
fn the_engine_never_allocates_with_or_without_part_colours() {
    let (tx, mut columns) = rtrb::RingBuffer::new(8);
    let (mut notes, rx) = rtrb::RingBuffer::new(64);
    let meters = Arc::new(Meters::default());
    let max_block = 512;
    let mut e = Engine::new(48_000.0, max_block, Some(tx), meters.clone(), Some(rx));
    let mut s = Settings::default();
    // the last engines (the ones with a live scope) on the parts
    for (i, p) in s.parts.iter_mut().enumerate() {
        p.on = true;
        p.engine = EngineKind::ALL[EngineKind::ALL.len() - 1 - i % EngineKind::ALL.len()];
    }
    let (mut l, mut r) = (vec![0.0; 2 * max_block], vec![0.0; 2 * max_block]);
    for block in 0..300u32 {
        meters.set_part_colours(block % 50 < 30);
        let _ = notes.push(Msg::note_on((block % 3) as u8, (block % 90 + 20) as u8, 0.7));
        let events = [
            Event::new(5, Msg::note_on(0, (block % 60 + 30) as u8, 0.9)),
            Event::new(200, Msg::NoteOff { channel: 0, note: ((block + 50) % 60 + 30) as u8 }),
        ];
        // 2 x max_block too: the analyzer must cope with a block longer than the part outputs
        let n = [max_block, 64, 2 * max_block][block as usize % 3];
        // the ring fills up (nobody reads it every block): full rings drop columns
        if block % 4 == 0 {
            while columns.pop().is_ok() {}
        }
        // the scope of each part in turn, as the UI's part choice changes
        meters.set_scope_part(block as usize % PARTS);
        assert_no_alloc(|| e.process(&events, &mut l[..n], &mut r[..n], &s, true));
    }
    assert!((0..PARTS).any(|p| meters.voices(p) > 0));
}
