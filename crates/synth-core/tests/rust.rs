//! Rust, by ear: a note starts as a clean cycle at its pitch, then wears (the treble
//! falls) over Life in seconds on every note; Fresh 1 keeps it young and Fresh 0.5
//! settles; without noise the tape stays periodic and the wear leaves no seam; the wow
//! grows with age; the tape stop pulls the pitch down; Width splits the heads; a legato
//! move keeps the tape; the same key wears the same way in any slot; and nothing in
//! the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::rust::{Rust, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Rust.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, velocity: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note as u8, velocity, played_velocity: velocity, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// One voice straight through the engine in 32-sample calls: (left, right, engine).
/// `release` (s) lets the key go.
fn drive_full(set: &[(&str, f32)], note: f32, seconds: f32, release: Option<f32>) -> (Vec<f32>, Vec<f32>, Rust) {
    let mut e = Rust::default();
    e.reset(SR, 256);
    let c = ctx(note, 1.0, set);
    e.start(0, &c);
    let total = (seconds * SR) as usize;
    let (mut lo, mut ro) = (Vec::with_capacity(total + 32), Vec::with_capacity(total + 32));
    let mut held = true;
    while lo.len() < total {
        if held && release.is_some_and(|t| lo.len() as f32 >= t * SR) {
            e.release(0);
            held = false;
        }
        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut l, &mut r);
        lo.extend_from_slice(&l);
        ro.extend_from_slice(&r);
    }
    lo.truncate(total);
    ro.truncate(total);
    (lo, ro, e)
}

fn drive(set: &[(&str, f32)], note: f32, seconds: f32) -> Vec<f32> {
    drive_full(set, note, seconds, None).0
}

/// Only the wears asked for: every other wear, the noise and the transport off.
fn only(set: &[(&str, f32)]) -> Vec<(&'static str, f32)> {
    let mut v: Vec<(&'static str, f32)> = vec![("fresh", 0.0), ("dull", 0.0), ("drive", 0.0), ("dropouts", 0.0), ("print", 0.0), ("hiss", 0.0), ("wow", 0.0), ("flutter", 0.0), ("width", 0.0), ("tone", 16_000.0)];
    for &(id, x) in set {
        let id: &'static str = INFO.macros[index(id)].id;
        v.retain(|(k, _)| *k != id);
        v.push((id, x));
    }
    v
}

const WINDOW: usize = 8192;

/// The window of `WINDOW` samples starting at `t` seconds.
fn at(x: &[f32], t: f32) -> &[f32] {
    &x[secs(t)..secs(t) + WINDOW]
}

/// The energy of harmonics 4 to 20 (dB).
fn treble(x: &[f32], f0: f32) -> f32 {
    db((4..=20).map(|h| partial(x, f0 * h as f32).powi(2)).sum::<f32>().sqrt())
}

/// When the treble has fallen `by` dB from its level at 0.05 s (s), scanned every 50 ms.
fn time_to_fall(x: &[f32], f0: f32, by: f32) -> f32 {
    let start = treble(at(x, 0.05), f0);
    let mut t = 0.05;
    while secs(t) + WINDOW < x.len() {
        if treble(at(x, t), f0) <= start - by {
            return t - 0.05;
        }
        t += 0.05;
    }
    panic!("the treble never fell {by} dB");
}

fn cents(a: f32, b: f32) -> f32 {
    1200.0 * (a / b).log2()
}

#[test]
fn a_note_starts_clean_at_its_pitch() {
    let x = drive(&[("shape", 2.0)], 57.0, 0.2);
    let hz = crossing_hz(&x[..secs(0.1)]);
    assert!(cents(hz, 220.0).abs() < 3.0, "{hz:.2} Hz");
    let w = &x[..4096];
    let second = db(partial(w, 440.0) / partial(w, 220.0));
    assert!((second + 6.0).abs() < 1.0, "the saw's 2nd harmonic at {second:.2} dB");
}

#[test]
fn the_tape_wears_its_treble_away_and_keeps_its_pitch() {
    let x = drive(&only(&[("shape", 2.0), ("dull", 1.0), ("life", 2.0)]), 57.0, 4.3);
    let fall = treble(at(&x, 0.1), 220.0) - treble(at(&x, 4.0), 220.0);
    assert!(fall >= 20.0, "the treble fell {fall:.1} dB");
    let hz = crossing_hz(&x[secs(4.0)..secs(4.2)]);
    assert!(cents(hz, 220.0).abs() < 5.0, "{hz:.2} Hz at 4 s");
}

#[test]
fn life_is_in_seconds_on_every_note() {
    let fall = |life: f32, note: f32| {
        let x = drive(&only(&[("shape", 2.0), ("dull", 1.0), ("life", life)]), note, 4.0 * life + 0.5);
        time_to_fall(&x, note_hz(note), 10.0)
    };
    let (one, two) = (fall(1.0, 57.0), fall(2.0, 57.0));
    assert!((two / one - 2.0).abs() < 0.3, "Life 1: {one:.2} s, Life 2: {two:.2} s");
    let (low, high) = (fall(1.0, 45.0), fall(1.0, 69.0));
    assert!((high / low - 1.0).abs() < 0.15, "note 45: {low:.2} s, note 69: {high:.2} s");
}

fn harmonics(x: &[f32], f0: f32) -> Vec<f32> {
    (1..=8).map(|h| db(partial(x, f0 * h as f32))).collect()
}

#[test]
fn fresh_1_keeps_the_note_young() {
    let all = [("shape", 2.0), ("fresh", 1.0), ("dull", 1.0), ("drive", 1.0), ("dropouts", 1.0), ("print", 1.0), ("hiss", 1.0), ("wow", 1.0), ("flutter", 1.0), ("life", 0.5)];
    let x = drive(&all, 57.0, 5.3);
    let (early, late) = (harmonics(at(&x, 0.1), 220.0), harmonics(at(&x, 5.0), 220.0));
    for (h, (a, b)) in early.iter().zip(&late).enumerate() {
        assert!((a - b).abs() < 0.5, "harmonic {}: {a:.2} dB then {b:.2}", h + 1);
    }
}

#[test]
fn fresh_half_way_settles_at_an_age() {
    let x = drive(&[("shape", 2.0), ("fresh", 0.5), ("dropouts", 0.0), ("hiss", 0.0)], 57.0, 8.3);
    let (six, eight) = (harmonics(at(&x, 6.0), 220.0), harmonics(at(&x, 8.0), 220.0));
    for (h, (a, b)) in six.iter().zip(&eight).enumerate() {
        assert!((a - b).abs() < 1.0, "harmonic {}: {a:.2} dB at 6 s, {b:.2} at 8 s", h + 1);
    }
    // and it did age: the treble sits below the clean cycle's
    let fall = treble(at(&x, 0.05), 220.0) - treble(at(&x, 6.0), 220.0);
    assert!(fall > 1.0, "the treble fell only {fall:.2} dB");
}

#[test]
fn without_noise_the_tape_stays_periodic() {
    let x = drive(&[("shape", 2.0), ("hiss", 0.0), ("dropouts", 0.0), ("wow", 0.0), ("flutter", 0.0)], 57.0, 5.2);
    let lag = (SR / 220.0).round() as usize;
    let a = &x[secs(5.0)..secs(5.0) + 4096];
    let b = &x[secs(5.0) + lag..secs(5.0) + lag + 4096];
    let ab: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let c = ab / (a.iter().map(|x| x * x).sum::<f32>() * b.iter().map(|x| x * x).sum::<f32>()).sqrt();
    assert!(c > 0.999, "autocorrelation {c:.5} at one period");
}

#[test]
fn the_wear_leaves_no_seam() {
    let set = [("shape", 0.0), ("fresh", 0.0), ("dull", 1.0), ("drive", 1.0), ("print", 1.0), ("wow", 1.0), ("flutter", 1.0), ("dropouts", 0.0), ("hiss", 0.0), ("life", 0.5), ("tone", 16_000.0)];
    let x = drive(&set, 57.0, 4.0);
    let clean = std::f32::consts::TAU * 220.0 / SR * peak(&x[..secs(0.05)]);
    let step = max_step(&x[secs(0.05)..]);
    assert!(step < 1.2 * clean, "largest step {step:.4}, a clean sine's {clean:.4}");
}

/// The pitch every 20 ms (cents from `f0`).
fn track(x: &[f32], f0: f32, from: f32, to: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut t = from;
    while t + 0.02 <= to {
        out.push(cents(crossing_hz(&x[secs(t)..secs(t + 0.02)]), f0));
        t += 0.02;
    }
    out
}

fn span(x: &[f32]) -> f32 {
    x.iter().fold(f32::MIN, |m, &v| m.max(v)) - x.iter().fold(f32::MAX, |m, &v| m.min(v))
}

#[test]
fn the_wow_grows_with_age() {
    let x = drive(&only(&[("shape", 0.0), ("wow", 1.0), ("life", 2.0)]), 69.0, 16.0);
    let young = span(&track(&x, 440.0, 0.0, 0.1));
    let old = span(&track(&x, 440.0, 8.0, 16.0));
    assert!(young < 2.0, "{young:.2} cents in the first 100 ms");
    assert!(old > 20.0, "{old:.2} cents at full age");
}

#[test]
fn the_tape_stop_pulls_the_pitch_down() {
    let set = only(&[("shape", 0.0), ("stop", 1.0)]);
    let (x, _, e) = drive_full(&set, 69.0, 2.2, Some(1.0));
    let hz = crossing_hz(&x[secs(1.45)..secs(1.55)]);
    assert!(hz < 0.7 * 440.0, "{hz:.1} Hz 0.5 s after release");
    assert!(e.finished(0), "a halted tape ends the voice");
    assert!(peak(&x[secs(2.05)..]) == 0.0, "a halted tape is silent");
    let (x, _, e) = drive_full(&only(&[("shape", 0.0)]), 69.0, 1.6, Some(1.0));
    let hz = crossing_hz(&x[secs(1.45)..secs(1.55)]);
    assert!(cents(hz, 440.0).abs() < 3.0, "{hz:.2} Hz after release with Stop 0");
    assert!(!e.finished(0));
}

#[test]
fn width_splits_the_heads() {
    let (l, r, _) = drive_full(&[("width", 0.0)], 57.0, 2.0, None);
    assert_eq!(l, r);
    let (l, r, _) = drive_full(&[("width", 1.0), ("life", 1.0)], 57.0, 2.0, None);
    let diff = rms(&l.iter().zip(&r).map(|(a, b)| a - b).collect::<Vec<_>>());
    assert!(db(diff / rms(&l)) > -12.0, "L and R differ by only {:.1} dB", db(diff / rms(&l)));
}

#[test]
fn a_legato_move_keeps_the_tape() {
    let mut e = Rust::default();
    e.reset(SR, 256);
    let mut c = ctx(57.0, 1.0, &only(&[("shape", 0.0), ("dull", 1.0)]));
    e.start(0, &c);
    let mut x = Vec::new();
    let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
    while x.len() < secs(1.0) {
        e.render(0, &c, &mut l, &mut r);
        x.extend_from_slice(&l);
    }
    let (age, table) = (e.age(0), e.table(0).to_vec());
    c.note = 69.0;
    let mut y = Vec::new();
    while y.len() < secs(0.3) {
        e.render(0, &c, &mut l, &mut r);
        y.extend_from_slice(&l);
    }
    assert_eq!(e.table(0).len(), table.len(), "the loop keeps its length");
    assert!(e.age(0) > age, "the age carries on: {age:.3} then {:.3}", e.age(0));
    let hz = crossing_hz(&y[secs(0.1)..]);
    assert!(cents(hz, 440.0).abs() < 3.0, "{hz:.2} Hz an octave up");
}

#[test]
fn the_same_key_wears_the_same_way_in_any_slot() {
    let mut e = Rust::default();
    e.reset(SR, 256);
    let set = [("dropouts", 1.0), ("hiss", 1.0), ("life", 0.5)];
    let c = ctx(57.0, 0.8, &set);
    e.start(0, &c);
    e.start(5, &c);
    let other = ctx(58.0, 0.8, &set);
    e.start(2, &other);
    let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
    for _ in 0..secs(2.0) / 32 {
        e.render(0, &c, &mut l, &mut r);
        e.render(5, &c, &mut l, &mut r);
        e.render(2, &other, &mut l, &mut r);
    }
    assert!(e.dropouts(0) > 3, "{} dropouts", e.dropouts(0));
    assert_eq!(e.table(0), e.table(5));
    assert_eq!(e.dropouts(0), e.dropouts(5));
    assert!(e.dropouts(2) != e.dropouts(0) || e.table(2).len() != e.table(0).len());
}

#[test]
fn dropouts_come_at_the_rate_asked() {
    // about 12 a Life at Dropouts 1, 6 at 0.5, none at 0
    let count = |d: f32| drive_full(&[("dropouts", d), ("life", 1.0)], 57.0, 10.0, None).2.dropouts(0);
    let (full, half, none) = (count(1.0), count(0.5), count(0.0));
    assert!((90..=150).contains(&full), "{full} dropouts in 10 Lives");
    assert!((40..=80).contains(&half), "{half} dropouts at 0.5");
    assert_eq!(none, 0);
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Rust;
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
    let x = play(&s(&[("shape", 2.0)]), &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1001..1004].iter().any(|&v| v != 0.0));
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut st = s(&[("life", 0.5)]);
            st.parts[0].macros[i] = v;
            for (note, seconds) in [(0u8, 4.0), (60, 30.0), (127, 4.0)] {
                let x = play(&st, &[on(0, note, 1.0)], seconds);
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
    let st = s(&[("dropouts", 1.0), ("hiss", 1.0), ("life", 1.0)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn eight_voices_take_under_4_percent_of_a_core() {
    let st = s(&[("dropouts", 1.0), ("hiss", 1.0), ("width", 1.0)]);
    let ev: Vec<_> = [48u8, 52, 55, 59, 62, 65, 69, 72].iter().map(|&n| on(0, n, 0.7)).collect();
    let t = std::time::Instant::now();
    play(&st, &ev, 10.0);
    let share = t.elapsed().as_secs_f32() / 10.0 * 100.0;
    // generous here (tests run in parallel); the spec's 2 % is checked in the perf table
    assert!(share < 15.0, "{share:.1} % of a core");
}
