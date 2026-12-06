//! Bloom, by ear: with no feedback it is a plain plucked string, in tune, decaying in
//! Sustain; below threshold the feedback only lengthens the note; above it the chosen
//! harmonic swells and holds, and Auto picks the harmonic the distance favours. It never
//! runs away (each of its three bounds holds alone), it settles where Bloom level says,
//! Onset delays it, Mute stops it, a Distance jump doesn't click, and Sway is repeatable.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::bloom::{amp, drive_k, Bloom, Bounds, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Bloom.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

/// The Harmonic choice index for harmonic `h` (0 is Auto).
fn harmonic(h: usize) -> f32 {
    [0, 1, 2, 3, 4, 5, 6, 8].iter().position(|&x| x == h).unwrap() as f32
}

fn ctx(note: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// One voice in 32-sample calls, with the bounds given; `then` replaces `set` from
/// `switch` seconds on.
fn run_with(bounds: Bounds, set: &[(&str, f32)], then: &[(&str, f32)], switch: f32, note: f32, seconds: f32) -> Vec<f32> {
    let mut e = Bloom::default();
    e.reset(SR, 256);
    e.bounds = bounds;
    let (a, b) = (ctx(note, set), ctx(note, then));
    e.start(0, &a);
    let total = secs(seconds);
    let mut out = Vec::with_capacity(total);
    while out.len() < total {
        let c = if out.len() >= secs(switch) { &b } else { &a };
        let (mut x, mut y) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, c, &mut x, &mut y);
        out.extend_from_slice(&x);
    }
    out
}

fn run(set: &[(&str, f32)], note: f32, seconds: f32) -> Vec<f32> {
    run_with(Bounds::default(), set, set, f32::MAX, note, seconds)
}

/// The amplitude of the component at `hz` in `x[from..from + len]` (a Hann-windowed
/// single-bin DFT, scaled so a sine of amplitude 1 reads 1).
fn level_at(x: &[f32], hz: f32, from: f32, len: f32) -> f32 {
    let (a, n) = (secs(from), secs(len));
    let w = std::f64::consts::TAU * hz as f64 / SR as f64;
    let (mut re, mut im, mut sum) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..n {
        let h = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
        let v = x[a + i] as f64 * h;
        re += v * (w * i as f64).cos();
        im += v * (w * i as f64).sin();
        sum += h;
    }
    (2.0 * (re * re + im * im).sqrt() / sum) as f32
}

fn cents(a: f32, b: f32) -> f32 {
    1200.0 * (a / b).log2()
}

#[test]
fn with_no_feedback_the_string_is_in_tune() {
    let x = run(&[("gain", 0.0)], 57.0, 1.5);
    let hz = peak_hz(&x[secs(0.2)..]);
    assert!(cents(hz, 220.0).abs() < 1.0, "{hz:.3} Hz");
}

#[test]
fn with_no_feedback_the_note_falls_60_db_in_sustain() {
    let x = run(&[("gain", 0.0), ("sustain", 2.0), ("drive", 0.0)], 57.0, 2.0);
    let (a, b) = (level_at(&x, 220.0, 0.2, 0.1), level_at(&x, 220.0, 1.2, 0.1));
    let drop = db(a) - db(b);
    assert!((25.5..=34.5).contains(&drop), "{drop:.1} dB in 1 s (30 expected)");
}

#[test]
fn below_threshold_the_harmonic_still_dies_away() {
    let x = run(&[("gain", 0.8), ("harmonic", harmonic(2)), ("onset", 0.05)], 45.0, 5.2);
    let (early, late) = (level_at(&x, 220.0, 0.5, 0.2), level_at(&x, 220.0, 5.0, 0.2));
    assert!(late < early, "2 f0: {:.1} dB at 0.5 s, {:.1} dB at 5 s", db(early), db(late));
}

#[test]
fn it_blooms_on_the_chosen_harmonic() {
    for h in [2usize, 3] {
        let x = run(&[("gain", 1.5), ("onset", 0.2), ("harmonic", harmonic(h))], 45.0, 4.0);
        let tail = &x[secs(3.0)..];
        let hz = peak_hz(tail);
        let want = h as f32 * 110.0;
        assert!(cents(hz, want).abs() < 3.0, "harmonic {h}: the peak is at {hz:.2} Hz");
        let (bloom, f0) = (level_at(&x, want, 3.0, 1.0), level_at(&x, 110.0, 3.0, 1.0));
        assert!(db(bloom) - db(f0) >= 20.0, "harmonic {h}: {:.1} dB over f0", db(bloom) - db(f0));
    }
}

#[test]
fn auto_lets_the_distance_pick_the_harmonic() {
    // 1.5 periods of 110 Hz: f0 and 3 f0 come back in anti-phase, 2 f0 in phase
    let d = 1.5 / 110.0 * 343.0;
    let x = run(&[("gain", 1.5), ("onset", 0.2), ("harmonic", harmonic(0)), ("tone", 10_000.0), ("distance", d), ("sway", 0.0)], 45.0, 4.0);
    let hz = peak_hz(&x[secs(3.0)..]);
    assert!(cents(hz, 220.0).abs() < 3.0, "the peak is at {hz:.2} Hz");
}

/// The settled RMS Bloom level asks for: a sine of amplitude 0.7 × level at the amp.
fn predicted_rms(level: f32, drive: f32) -> f32 {
    let k = drive_k(drive);
    let n = 1000;
    let s: f32 = (0..n).map(|i| amp(0.7 * level * (std::f32::consts::TAU * i as f32 / n as f32).sin(), k).powi(2)).sum();
    (s / n as f32).sqrt()
}

#[test]
fn at_full_feedback_it_never_runs_away_and_settles_at_bloom_level() {
    let want = db(predicted_rms(0.5, 1.0));
    for h in [0usize, 1, 2, 3, 4, 5, 6, 8] {
        for d in [0.3f32, 1.0, 3.0, 10.0] {
            let set = [("gain", 2.0), ("drive", 1.0), ("sway", 1.0), ("harmonic", harmonic(h)), ("distance", d)];
            let x = run(&set, 45.0, 30.0);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 2.0), "harmonic {h}, {d} m: peak {}", peak(&x));
            let got = db(rms(&x[secs(25.0)..]));
            assert!((got - want).abs() <= 1.5, "harmonic {h}, {d} m: settled at {got:.1} dB, {want:.1} expected");
        }
    }
}

#[test]
fn each_bound_alone_keeps_the_loop_finite() {
    let alone = [Bounds { tanh: true, agc: false, clip: false }, Bounds { tanh: false, agc: true, clip: false }, Bounds { tanh: false, agc: false, clip: true }];
    for bounds in alone {
        for h in [0usize, 1, 2, 3, 8] {
            for d in [0.3f32, 3.0, 10.0] {
                let set = [("gain", 2.0), ("drive", 1.0), ("sway", 1.0), ("harmonic", harmonic(h)), ("distance", d), ("sustain", 20.0)];
                let x = run_with(bounds, &set, &set, f32::MAX, 45.0, 30.0);
                assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 2.0), "{bounds:?}, harmonic {h}, {d} m: peak {}", peak(&x));
            }
        }
    }
}

#[test]
fn bloom_level_sets_where_it_settles() {
    let settled = |level: f32| rms(&run(&[("gain", 1.5), ("onset", 0.2), ("level", level), ("sway", 0.0)], 45.0, 8.0)[secs(6.0)..]);
    let diff = db(settled(0.5)) - db(settled(0.25));
    assert!((5.0..=7.0).contains(&diff), "{diff:.2} dB");
}

#[test]
fn onset_holds_the_bloom_back() {
    let x = run(&[("gain", 1.5), ("onset", 2.0), ("sway", 0.0)], 45.0, 4.5);
    let (at1, at4) = (level_at(&x, 220.0, 0.9, 0.2), level_at(&x, 220.0, 3.9, 0.2));
    assert!(db(at4) - db(at1) >= 15.0, "{:.1} dB at 1 s, {:.1} dB at 4 s", db(at1), db(at4));
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Bloom;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

#[test]
fn mute_stops_the_feedback_with_the_string() {
    let mut st = s(&[("gain", 1.5), ("onset", 0.2), ("mute", 0.1)]);
    st.parts[0].amp.release = 5.0;
    let up = secs(4.0);
    let x = play(&st, &[on(0, 45, 1.0), off(up as u32, 45)], 5.5);
    let before = peak(&x[up - secs(0.05)..up]);
    let after = peak(&x[up + secs(0.12)..]);
    assert!(db(before) - db(after) >= 60.0, "{:.1} dB before, {:.1} dB after", db(before), db(after));
}

#[test]
fn a_distance_jump_does_not_click() {
    let base = [("gain", 1.5), ("onset", 0.2), ("sway", 0.0)];
    let mut near = base.to_vec();
    near.push(("distance", 0.3));
    let mut far = base.to_vec();
    far.push(("distance", 10.0));
    let x = run_with(Bounds::default(), &near, &far, 3.0, 45.0, 4.0);
    let steady = max_step(&x[secs(2.5)..secs(3.0)]);
    let jump = max_step(&x[secs(3.0)..secs(3.5)]);
    assert!(jump < 1.5 * steady + 0.01, "{jump:.4} at the jump, {steady:.4} before");
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let st = s(&[("sway", 1.0), ("gain", 1.6)]);
    let ev = [on(0, 45, 1.0), on(1000, 52, 0.8), on(30_000, 57, 0.6), off(100_000, 45)];
    assert_eq!(play(&st, &ev, 4.0), play(&st, &ev, 4.0));
}

#[test]
fn a_note_starts_on_its_sample_without_a_click() {
    let x = play(&s(&[]), &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1000..1004].iter().any(|&v| v != 0.0));
    assert!(max_step(&x[990..1003]) < 0.1, "{:.3}", max_step(&x[990..1003]));
}

#[test]
fn a_released_note_falls_silent() {
    let x = play(&s(&[]), &[on(0, 57, 1.0), off(secs(2.0) as u32, 57)], 2.6);
    let tail = &x[secs(2.0 + 0.3 + 0.05)..];
    assert!(db(peak(tail)) < -80.0, "{:.1} dB", db(peak(tail)));
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut st = s(&[]);
            st.parts[0].macros[i] = v;
            for note in [24u8, 60, 100] {
                let x = play(&st, &[on(0, note, 1.0)], 10.0);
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
fn silence_after_a_note_costs_nothing() {
    let t = std::time::Instant::now();
    play(&s(&[]), &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}

#[test]
fn a_low_note_blooms_on_its_octave_too() {
    let x = run(&[("gain", 1.5), ("onset", 0.2)], 33.0, 5.0);
    let f0 = note_hz(33.0);
    let hz = peak_hz(&x[secs(4.0)..]);
    assert!(cents(hz, 2.0 * f0).abs() < 3.0, "the peak is at {hz:.2} Hz");
}
