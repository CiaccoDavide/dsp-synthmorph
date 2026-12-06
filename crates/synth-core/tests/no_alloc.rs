//! The audio thread never allocates: a note storm on every part, every engine, every
//! play mode with glide, MPE, key and velocity ranges, transpose, mute and solo, the pedal, bends, controllers, note expressions and
//! panics, every modulation source and destination in a full matrix, and the master
//! effects at their extremes in every order, all inside
//! `assert_no_alloc` (debug builds only).
#![cfg(debug_assertions)]

use assert_no_alloc::{assert_no_alloc, AllocDisabler};
use synth_core::envelope::Adsr;
use synth_core::fx::{FxOrder, FX};
use synth_core::modulation::{Dest, LfoMode, LfoShape, Route, Source, Sync, DESTS};
use synth_core::{Ctl, EngineKind, Event, Expr, GlideMode, Msg, PlayMode, Settings, Synth, VelCurve, MACROS, PARTS};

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
        let mut scope = [0.0f32; synth_core::SCOPE];
        let mut events = Vec::with_capacity(256);
        // twice max_block: an oversized block must play (its part outputs are only kept up to max_block)
        let (mut l, mut r) = (vec![0.0f32; 2 * max_block], vec![0.0f32; 2 * max_block]);
        for block in 0..400u32 {
            events.clear();
            for k in 0..8u32 {
                let note = ((block * 7 + k * 13) % 100 + 10) as u8;
                let channel = (k % 4) as u8;
                let x = (k as f32 / 4.0) - 1.0;
                let msg = match (block + k) % 9 {
                    0 | 1 => Msg::NoteOn { channel, note, velocity: 0.9, id: Some((block * 8 + k) as i32) },
                    2 | 3 => Msg::note_off(channel, note),
                    4 => Msg::PitchBend { channel, value: x },
                    5 => Msg::Control { channel, ctl: [Ctl::ModWheel, Ctl::Pressure, Ctl::Brightness][k as usize % 3], value: x.abs() },
                    6 => Msg::NoteExpr { channel, note, id: None, expr: Expr::Pressure, value: x.abs() },
                    7 => Msg::NoteExpr { channel, note: 0, id: Some((block * 8 + k) as i32 - 9), expr: Expr::Tuning, value: x * 24.0 },
                    _ if k % 2 == 0 => Msg::SoftPedal { channel: 0, on: block % 3 == 0 },
                    // every pedal depth, half-pedalling included (D95)
                    _ => Msg::Sustain { channel: 0, depth: (block % 5) as f32 / 4.0 },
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
                p.mode = [PlayMode::Poly, PlayMode::Mono, PlayMode::Legato][(block as usize / 7 + i) % 3];
                p.glide = [0.0, 0.002, 0.3, 10.0][(block as usize / 3 + i) % 4];
                p.glide_mode = if block % 4 < 2 { GlideMode::Always } else { GlideMode::Legato };
                p.vel_curve = [VelCurve::Soft, VelCurve::Linear, VelCurve::Hard, VelCurve::Flat][block as usize % 4];
                p.mpe = (block / 11 + i as u32).is_multiple_of(2);
                p.mpe_bend = if block.is_multiple_of(2) { 96.0 } else { 0.0 };
                p.key_lo = [0, 40, 90][(block as usize + i) % 3];
                p.key_hi = [127, 70, 20][(block as usize / 5 + i) % 3];
                p.vel_lo = [1, 64][(block as usize + i) % 2];
                p.vel_hi = [127, 100][(block as usize / 3) % 2];
                p.transpose = [-24, 0, 24][(block as usize + i) % 3];
                p.mute = (block + i as u32).is_multiple_of(7);
                p.solo = (block / 13 + i as u32).is_multiple_of(5);
                // a full matrix: every source and destination, extreme amounts
                for (k, r) in p.matrix.iter_mut().enumerate() {
                    let n = block as usize + i * 8 + k;
                    *r = Route { source: Source::ALL[n % Source::ALL.len()], dest: Dest::from_index((n * 7) % DESTS), amount: [1.0, -1.0, 0.5][n % 3] };
                }
                for (k, l) in p.lfo.iter_mut().enumerate() {
                    l.shape = LfoShape::ALL[(block as usize + k) % LfoShape::ALL.len()];
                    l.rate = [0.0, 0.1, 30.0, 100.0][(block as usize / 3 + k) % 4];
                    l.sync = Sync::ALL[(block as usize + i) % Sync::ALL.len()];
                    l.mode = if (block + k as u32).is_multiple_of(2) { LfoMode::Voice } else { LfoMode::Global };
                }
                // sends on and off, so effects wake, ring out and go idle
                for (u, send) in p.sends.iter_mut().enumerate() {
                    *send = if (block as usize / 11 + i + u).is_multiple_of(3) { 0.0 } else { 1.0 };
                }
                for e in &mut p.mod_env {
                    *e = Adsr { attack: [0.0, 0.001, 3.0][block as usize % 3], decay: 0.01, sustain: (block % 2) as f32, release: [0.0, 9.0][block as usize % 2] };
                }
            }
            let hi = block % 2 == 0;
            s.fx.order = FxOrder((block as usize / 5 % FxOrder::COUNT) as u8);
            s.fx.chorus.on = block % 13 != 0;
            s.fx.delay.on = block % 17 != 0;
            s.fx.reverb.on = block % 19 != 0;
            s.fx.chorus.rate = if hi { 20.0 } else { 0.0 };
            s.fx.chorus.depth = if hi { 1.0 } else { 0.0 };
            s.fx.delay.time = if hi { 4.0 } else { 0.0 };
            s.fx.delay.sync = Sync::ALL[block as usize % Sync::ALL.len()];
            s.fx.delay.feedback = if hi { 0.95 } else { 0.0 };
            s.fx.delay.damp = if hi { 1.0 } else { 0.0 };
            s.fx.delay.pingpong = block % 4 < 2;
            s.fx.reverb.size = if hi { 1.0 } else { 0.0 };
            s.fx.reverb.decay = if hi { 60.0 } else { 0.0 };
            s.fx.reverb.damp = if hi { 1.0 } else { 0.0 };
            s.fx.reverb.predelay = if hi { 0.2 } else { 0.0 };
            for level in [&mut s.fx.chorus.level, &mut s.fx.delay.level, &mut s.fx.reverb.level] {
                *level = (block % 3) as f32 * 0.5;
            }
            const { assert!(FX == 3) };
            s.tempo = [20.0, 120.0, 999.0][block as usize % 3];
            s.tuning.a4 = [415.0, 440.0, 466.0][block as usize % 3];
            s.tuning.scale[(block % 128) as usize] = 0.5;
            s.master = (block % 3) as f32 * 0.5;
            let n = [max_block, 37, 2 * max_block][block as usize % 3];
            assert_no_alloc(|| {
                synth.process(&events, &mut l[..n], &mut r[..n], &s);
                // what the meters and the coloured spectrogram read after each block
                let mut sum = 0.0;
                for part in 0..PARTS {
                    sum += synth.part_output(part).iter().sum::<f32>();
                    sum += synth.keys_down(part)[0] as f32;
                    sum += synth.scope(part, &mut scope) as f32 + scope[0];
                }
                assert!(sum.is_finite());
            });
        }
        assert_no_alloc(|| synth.reset());
        assert!(PARTS == s.parts.len());
    }
}
