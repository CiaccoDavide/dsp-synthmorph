//! The live scope hook (D54) that feeds the Engine card's backdrop: every engine's
//! scope is finite and fits, the new ideas report live data while a note sounds and
//! none after it has faded, Swarm's scope is its flock, and Orbit's trail moves on a
//! chaotic note and stays inside the attractor's box.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::swarm::{Swarm, BIRDS};
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Settings, Synth, SCOPE};

/// The engines that draw a live backdrop (their skins have one).
const LIVE: [EngineKind; 24] = [EngineKind::Prism, EngineKind::Glyph, EngineKind::Chorale, EngineKind::Hollow, EngineKind::Swarm, EngineKind::Orbit, EngineKind::Undertow, EngineKind::Fern, EngineKind::Ratchet, EngineKind::Bounce, EngineKind::Life, EngineKind::Mesh, EngineKind::Sympathy, EngineKind::Squall, EngineKind::Rust, EngineKind::Huddle, EngineKind::Shard, EngineKind::Drip, EngineKind::Haze, EngineKind::Spiral, EngineKind::Helix, EngineKind::Bloom, EngineKind::Just, EngineKind::Cicada];

fn on_engine(kind: EngineKind) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = kind;
    p.macros = kind.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn scope_of(synth: &Synth) -> ([f32; SCOPE], usize) {
    let mut out = [f32::NAN; SCOPE];
    let len = synth.scope(0, &mut out);
    (out, len)
}

#[test]
fn every_engine_scope_is_finite_and_the_new_ideas_report_one() {
    for kind in EngineKind::ALL {
        let s = on_engine(kind);
        let mut synth = Synth::new(SR, BLOCK);
        render(&mut synth, &s, &[on(0, 57, 0.8)], 0.3);
        let (out, len) = scope_of(&synth);
        assert!(len <= SCOPE, "{kind:?}: {len} values");
        assert!(out[..len].iter().all(|v| v.is_finite()), "{kind:?}: {:?}", &out[..len]);
        if LIVE.contains(&kind) {
            assert!(len > 0, "{kind:?} draws a backdrop, so it reports a scope");
            assert!(out[..len].iter().any(|v| *v != 0.0), "{kind:?}: an all-zero scope while a note sounds");
        } else {
            assert_eq!(len, 0, "{kind:?} has no backdrop");
        }
    }
}

#[test]
fn the_scope_goes_quiet_once_the_note_has_faded() {
    for kind in LIVE {
        let s = on_engine(kind);
        let mut synth = Synth::new(SR, BLOCK);
        render(&mut synth, &s, &[on(0, 57, 0.8), off(secs(0.2) as u32, 57)], 3.0);
        assert_eq!(scope_of(&synth).1, 0, "{kind:?}: a scope with nothing sounding");
        synth.reset();
        assert_eq!(scope_of(&synth).1, 0, "{kind:?}: a scope after a reset");
    }
}

#[test]
fn swarm_scope_is_its_flock() {
    let s = on_engine(EngineKind::Swarm);
    let mut macros = [0.0; MACROS];
    macros.copy_from_slice(&s.parts[0].macros);
    let ctx = VoiceCtx { note: 57.0, key: 57, velocity: 0.8, played_velocity: 0.8, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: SR, sustain: false, soft: false };
    let mut engine = Swarm::default();
    engine.reset(SR, 32);
    engine.start(0, &ctx);
    let (mut l, mut r) = ([0.0; 32], [0.0; 32]);
    for _ in 0..500 {
        engine.render(0, &ctx, &mut l, &mut r);
    }
    let mut out = [0.0; SCOPE];
    assert_eq!(engine.scope(0, &mut out), 3 * BIRDS);
    for (i, off) in engine.offsets(0).iter().enumerate() {
        assert_eq!(out[3 * i], *off, "bird {i}'s offset");
        assert!((-1.0..=1.0).contains(&out[3 * i + 1]), "bird {i}'s pan {}", out[3 * i + 1]);
        assert!((0.0..=1.0).contains(&out[3 * i + 2]), "bird {i}'s level {}", out[3 * i + 2]);
    }
}

#[test]
fn orbit_trail_moves_and_stays_in_the_box() {
    let s = on_engine(EngineKind::Orbit);
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 45, 0.8)], 0.5);
    let (a, len) = scope_of(&synth);
    assert_eq!(len, 64);
    render(&mut synth, &s, &[], 0.013);
    let (b, _) = scope_of(&synth);
    let moved = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
    assert!(moved > 0.05, "the trail hardly moved: {moved}");
    assert!(b.iter().all(|v| v.abs() < 3.0), "a trail point far outside the attractor: {b:?}");
    let spread = b.iter().step_by(2).fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(spread > 0.3, "the trail is a dot: {spread}");
}
