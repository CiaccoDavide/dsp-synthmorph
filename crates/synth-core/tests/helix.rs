//! Helix, by ear: Twist is a binaural offset, L above and R below the note; unguarded,
//! the mono sum vanishes once a turn, and Guard holds it at its own level while L and R
//! still turn; Swing swings back without turning round; a saw's harmonics turn faster;
//! strands sit on their harmonics at their levels; Fan spreads a chord's start angles;
//! a jump of Twist or Direction doesn't click; and nothing in the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::helix::{Helix, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Helix.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

fn run_switch(set: &[(&str, f32)], then: &[(&str, f32)], switch: f32, note: f32, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut e = Helix::default();
    e.reset(SR, 256);
    let (a, b) = (ctx(note, set), ctx(note, then));
    e.start(0, &a);
    let total = secs(seconds);
    let (mut l, mut r) = (Vec::with_capacity(total), Vec::with_capacity(total));
    while l.len() < total {
        let c = if l.len() >= secs(switch) { &b } else { &a };
        let (mut x, mut y) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, c, &mut x, &mut y);
        l.extend_from_slice(&x);
        r.extend_from_slice(&y);
    }
    (l, r)
}

fn run(set: &[(&str, f32)], note: f32, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    run_switch(set, set, f32::MAX, note, seconds)
}

/// The mono sum's level in frames of `frame` samples, in dB.
fn mono_frames(l: &[f32], r: &[f32], frame: usize) -> Vec<f32> {
    let m: Vec<f32> = l.iter().zip(r).map(|(a, b)| 0.5 * (a + b)).collect();
    m.chunks_exact(frame).map(|c| db(rms(c))).collect()
}

/// The phase of `x` at `hz` over a frame (degrees).
fn phase_at(x: &[f32], hz: f32, start: usize) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, &v) in x.iter().enumerate() {
        let a = std::f64::consts::TAU * hz as f64 * (start + i) as f64 / SR as f64;
        re += v as f64 * a.cos();
        im -= v as f64 * a.sin();
    }
    im.atan2(re).to_degrees() as f32
}

/// L's phase minus R's at `hz`, unwrapped, in 100 ms frames.
fn phase_difference(l: &[f32], r: &[f32], hz: f32) -> Vec<f32> {
    let frame = 4800;
    let mut out: Vec<f32> = Vec::new();
    let mut at = 0;
    while at + frame <= l.len() {
        let mut d = phase_at(&l[at..at + frame], hz, at) - phase_at(&r[at..at + frame], hz, at);
        if let Some(&prev) = out.last() {
            while d - prev > 180.0 {
                d -= 360.0;
            }
            while d - prev < -180.0 {
                d += 360.0;
            }
        } else {
            d = (d + 180.0).rem_euclid(360.0) - 180.0;
        }
        out.push(d);
        at += frame;
    }
    out
}

#[test]
fn one_strand_sounds_at_the_note() {
    // a slow Twist: at Width 0 the mid channel turns with θ (a guarded one shifts its pitch
    // by up to Twist/2, an unguarded one splits into two lines Twist/2 apart)
    let (l, _) = run(&[("width", 0.0), ("twist", 0.01)], 69.0, 2.0);
    let hz = peak_hz(&l[secs(0.2)..]);
    assert!((1200.0 * (hz / 440.0).log2()).abs() < 1.0, "{hz:.2} Hz");
}

#[test]
fn twist_puts_left_above_and_right_below() {
    let set = [("twist", 2.0), ("guard", 0.0), ("width", 1.0)];
    let (l, r) = run(&set, 69.0, 10.0);
    let (a, b) = (peak_hz(&l), peak_hz(&r));
    assert!((a - 441.0).abs() < 0.05 && (b - 439.0).abs() < 0.05, "L {a:.3} Hz, R {b:.3} Hz");
    let (l, r) = run(&[set.as_slice(), &[("direction", 1.0)]].concat(), 69.0, 10.0);
    let (a, b) = (peak_hz(&l), peak_hz(&r));
    assert!((a - 439.0).abs() < 0.05 && (b - 441.0).abs() < 0.05, "Counter: L {a:.3} Hz, R {b:.3} Hz");
}

#[test]
fn unguarded_the_mono_sum_vanishes_once_a_turn() {
    // one-cycle frames: a 10 ms frame averages across the null and reads only about −35 dB
    let frame = 109;
    let (l, r) = run(&[("twist", 1.0), ("guard", 0.0), ("width", 1.0)], 69.0, 4.2);
    let f = mono_frames(&l, &r, frame);
    let top = f.iter().fold(f32::MIN, |m, &v| m.max(v));
    // frames at least 40 dB down, grouped into dips
    let mut dips = Vec::new();
    for (i, &v) in f.iter().enumerate() {
        if v < top - 40.0 && dips.last().is_none_or(|&d: &usize| i > d + 40) {
            dips.push(i);
        }
    }
    assert!(dips.len() >= 4, "{} dips in 4 s", dips.len());
    for w in dips.windows(2) {
        let gap = (w[1] - w[0]) as f32 * frame as f32 / SR;
        assert!((gap - 1.0).abs() < 0.03, "dips {gap:.3} s apart");
    }
}

#[test]
fn guard_holds_the_mono_sum_at_its_level() {
    for g in [0.3f32, 0.6, 1.0] {
        let (l, r) = run(&[("twist", 1.0), ("guard", g), ("width", 1.0)], 69.0, 4.2);
        let f = &mono_frames(&l, &r, 480)[5..];
        let top = f.iter().fold(f32::MIN, |m, &v| m.max(v));
        let low = f.iter().fold(f32::MAX, |m, &v| m.min(v));
        let floor = 20.0 * g.log10();
        assert!(low - top >= floor - 0.5, "Guard {g}: the mono sum dips {:.2} dB (floor {floor:.2})", low - top);
        if g == 1.0 {
            assert!(top - low < 0.5, "Guard 1: {:.2} dB of movement", top - low);
        } else {
            assert!(low - top <= floor + 0.5, "Guard {g}: the dip only reaches {:.2} dB", low - top);
        }
    }
}

#[test]
fn guard_keeps_the_spin() {
    let (l, r) = run(&[("twist", 1.0), ("guard", 0.6), ("width", 1.0)], 69.0, 1.6);
    let d = phase_difference(&l[secs(0.3)..], &r[secs(0.3)..], 440.0);
    let span = d.iter().fold(f32::MIN, |m, &v| m.max(v)) - d.iter().fold(f32::MAX, |m, &v| m.min(v));
    assert!(span > 300.0, "the L/R phase covers {span:.0}° in a turn");
}

#[test]
fn swing_never_turns_round() {
    let (l, r) = run(&[("twist", 0.5), ("motion", 1.0), ("guard", 0.0), ("width", 1.0)], 69.0, 4.2);
    let d = phase_difference(&l, &r, 440.0);
    assert!(d.iter().all(|v| v.abs() <= 181.0), "beyond 180°");
    // back to 0 every 2 s: a 20 ms frame centred on the moment
    for t in [2.0f32, 4.0] {
        let (a, b) = (secs(t) - 480, secs(t) + 480);
        let near = (phase_at(&l[a..b], 440.0, a) - phase_at(&r[a..b], 440.0, a) + 180.0).rem_euclid(360.0) - 180.0;
        assert!(near.abs() < 5.0, "{near:.1}° at {t} s");
    }
    assert!(d.iter().any(|v| v.abs() > 150.0), "never swings out");
}

#[test]
fn width_0_is_mono_at_any_guard() {
    for g in [0.0, 0.5, 1.0] {
        let (l, r) = run(&[("width", 0.0), ("guard", g), ("strands", 3.0), ("wave", 2.0)], 57.0, 1.0);
        assert_eq!(l, r);
    }
}

#[test]
fn guard_makes_neither_side_louder() {
    let p = |g: f32| {
        let (l, r) = run(&[("twist", 1.0), ("guard", g), ("width", 1.0)], 57.0, 3.0);
        peak(&l).max(peak(&r))
    };
    assert!(db(p(1.0)) <= db(p(0.0)) + 0.1, "{:.2} dB against {:.2}", db(p(1.0)), db(p(0.0)));
}

#[test]
fn a_saws_second_harmonic_turns_twice_as_fast() {
    let (l, r) = run(&[("twist", 1.0), ("wave", 2.0), ("guard", 0.0), ("width", 1.0)], 57.0, 4.3);
    let d = phase_difference(&l[secs(0.3)..], &r[secs(0.3)..], 440.0);
    let rate = (d[d.len() - 1] - d[0]) / ((d.len() - 1) as f32 * 0.1);
    assert!((rate.abs() / 720.0 - 1.0).abs() < 0.02, "{rate:.1}°/s at the 2nd harmonic");
}

#[test]
fn strands_sit_on_their_harmonics_at_their_levels() {
    let (l, _) = run(&[("twist", 0.01), ("strands", 3.0), ("harmonics", 1.0), ("tilt", 1.0), ("width", 0.0), ("ratio", 1.0)], 45.0, 2.0);
    let w = &l[secs(0.3)..];
    let f0 = note_hz(45.0);
    let p1 = db(partial(w, f0));
    for (k, want) in [(2.0f32, -6.02), (4.0, -9.54)] {
        let d = db(partial(w, k * f0)) - p1;
        assert!((d - want).abs() < 0.5, "{k} f0 at {d:.2} dB");
    }
}

#[test]
fn fan_spreads_a_chords_start_angles() {
    for (fan, want) in [(1.0f32, 137.5f32), (0.0, 0.0)] {
        let mut e = Helix::default();
        e.reset(SR, 256);
        let c = ctx(60.0, &[("fan", fan)]);
        for v in 0..3 {
            e.start(v, &c);
        }
        for v in 1..3 {
            let d = (e.angle(v) - e.angle(v - 1)).rem_euclid(360.0);
            assert!((d - want).abs() < 1.0 || (d - want).abs() > 359.0, "Fan {fan}: notes {:.1}° apart", d);
        }
    }
}

#[test]
fn a_jump_of_twist_or_direction_does_not_click() {
    let base = [("guard", 0.3), ("width", 1.0), ("wave", 0.0)];
    let calm = max_step(&run(&base, 57.0, 1.0).0[secs(0.3)..]);
    type Set = &'static [(&'static str, f32)];
    let cases: [(Set, Set); 3] = [(&[("twist", 0.01)], &[("twist", 20.0)]), (&[("direction", 0.0), ("twist", 5.0)], &[("direction", 1.0), ("twist", 5.0)]), (&[("motion", 0.0), ("twist", 3.0)], &[("motion", 1.0), ("twist", 3.0)])];
    for (a, b) in cases {
        let (l, r) = run_switch(&[base.as_slice(), a].concat(), &[base.as_slice(), b].concat(), 0.5, 57.0, 1.0);
        let jump = max_step(&l[secs(0.45)..secs(0.6)]).max(max_step(&r[secs(0.45)..secs(0.6)]));
        assert!(jump < 1.3 * calm, "{a:?} to {b:?}: {jump:.4} (steady {calm:.4})");
    }
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Helix;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

#[test]
fn a_note_starts_on_its_sample() {
    let x = play(&s(&[]), &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1000..1004].iter().any(|&v| v != 0.0));
}

#[test]
fn a_released_note_falls_silent() {
    let x = play(&s(&[]), &[on(0, 57, 1.0), off(secs(0.5) as u32, 57)], 1.2);
    let tail = &x[secs(0.5 + 0.3 + 0.05)..];
    assert!(db(peak(tail)) < -80.0, "{:.1} dB", db(peak(tail)));
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut st = s(&[("strands", 6.0), ("wave", 2.0)]);
            st.parts[0].macros[i] = v;
            for note in [0u8, 60, 127] {
                let x = play(&st, &[on(0, note, 1.0)], 4.0);
                assert!(x.iter().all(|v| v.is_finite()), "{} at {v}, note {note}", spec.id);
                assert!(peak(&x) < 1.0, "{} at {v}, note {note}: peak {:.2}", spec.id, peak(&x));
            }
        }
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    let level = db(peak(&play(&s(&[]), &[on(0, 57, 1.0)], 3.0)));
    assert!((-12.0..=0.0).contains(&level), "{level:.1} dBFS");
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let st = s(&[("fan", 1.0), ("strands", 3.0), ("twist", 3.0)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn silence_after_a_note_costs_nothing() {
    let t = std::time::Instant::now();
    play(&s(&[]), &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}
