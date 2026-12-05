//! The Prism (additive) engine, heard from outside: one partial at its pitch, the tilt
//! slope, odd-only spectra, stretched partials where the formula puts them, nothing
//! folded below the note, comb notches where they're predicted and moving with Shift,
//! a brightness decay you can measure, drift that stays in bounds, and no steps when
//! a macro jumps.

mod common;
use common::*;
use synth_core::engines::prism::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

/// Part 1 on Prism with its defaults; a flat amp envelope.
fn prism() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Prism;
    p.macros = EngineKind::Prism.default_macros();
    p.amp = Adsr { attack: 0.002, decay: 0.1, sustain: 1.0, release: 0.2 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// The spectral centroid of `x`, in Hz.
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, &a) in s.iter().enumerate() {
        num += a * k as f32 * SR / n as f32;
        den += a;
    }
    num / den.max(1e-12)
}

#[test]
fn one_partial_sounds_at_the_note() {
    let mut s = prism();
    set(&mut s, "partials", 1.0);
    for note in [45u8, 69, 96] {
        let out = play(&s, note, 1.0);
        let c = cents(peak_hz(&out[4800..]), note_hz(note as f32));
        assert!(c.abs() < 1.0, "note {note}: {c:.2} cents off");
    }
}

#[test]
fn tilt_one_falls_like_a_saw() {
    let out = play(&prism(), 45, 1.0);
    let w = &out[secs(0.2)..secs(0.2) + 32_768];
    let f = note_hz(45.0);
    let p1 = db(partial(w, f));
    for k in [2.0f32, 4.0, 8.0] {
        let got = db(partial(w, k * f)) - p1;
        let want = -20.0 * k.log10();
        assert!((got - want).abs() < 0.5, "partial {k}: {got:.2} dB re the first, want {want:.2}");
    }
}

#[test]
fn odd_only_leaves_out_the_even_partials() {
    let mut s = prism();
    set(&mut s, "oddeven", -1.0);
    let out = play(&s, 45, 1.0);
    let w = &out[secs(0.2)..secs(0.2) + 32_768];
    let f = note_hz(45.0);
    for k in [2.0, 4.0, 6.0, 10.0] {
        let even = db(partial(w, k * f));
        let odd = db(partial(w, (k + 1.0) * f));
        assert!(even < odd - 60.0, "partial {k}: {even:.1} dB, its odd neighbour {odd:.1} dB");
    }
}

#[test]
fn stretch_moves_the_tenth_partial_where_the_formula_says() {
    let mut s = prism();
    set(&mut s, "stretch", 0.05);
    set(&mut s, "tilt", 0.0);
    let out = play(&s, 45, 1.0);
    let f = note_hz(45.0);
    let want = f * 10f32.powf(1.05);
    let got = peak_in(&out[secs(0.2)..secs(0.2) + 32_768], 0.97 * want, 1.03 * want);
    assert!(cents(got, want).abs() < 5.0, "partial 10 at {got:.1} Hz, want {want:.1}");
}

#[test]
fn high_notes_fold_nothing_below_the_fundamental() {
    let mut s = prism();
    set(&mut s, "partials", 64.0);
    set(&mut s, "tilt", 0.0);
    let out = play(&s, 100, 1.0);
    let w = &out[secs(0.1)..secs(0.1) + 32_768];
    let f = note_hz(100.0);
    let below = band_peak(w, 20.0, 0.9 * f);
    let top = band_peak(w, 0.9 * f, 1.1 * f);
    assert!(db(below) - db(top) < -90.0, "{:.1} dB below the fundamental", db(below) - db(top));
}

#[test]
fn the_comb_cuts_a_notch_where_predicted_and_shift_moves_it() {
    // one partial, density 1 per octave: a notch sits on 440 Hz; Shift 0.5 moves it to 311 Hz
    let level = |note: u8, depth: f32, shift: f32| {
        let mut s = prism();
        set(&mut s, "partials", 1.0);
        set(&mut s, "combdens", 1.0);
        set(&mut s, "combdepth", depth);
        set(&mut s, "combshift", shift);
        db(rms(&play(&s, note, 0.5)[secs(0.1)..]))
    };
    let at_440 = level(69, 1.0, 0.0) - level(69, 0.0, 0.0);
    assert!(at_440 < -30.0, "the notch on 440 Hz is only {at_440:.1} dB deep");
    // note 63 is 311 Hz, half an octave under 440
    let before = level(63, 1.0, 0.0) - level(63, 0.0, 0.0);
    let after = level(63, 1.0, 0.5) - level(63, 0.0, 0.5);
    assert!(before > -1.0, "311 Hz is cut {before:.1} dB with no shift");
    assert!(after < -30.0, "Shift 0.5 cuts 311 Hz only {after:.1} dB");
}

#[test]
fn the_brightness_decay_closes_the_top_partials() {
    let mut s = prism();
    set(&mut s, "brightdecay", 0.2);
    set(&mut s, "tilt", 0.5);
    let out = play(&s, 45, 1.3);
    let early = centroid(&out[secs(0.02)..secs(0.02) + 4096]);
    let late = centroid(&out[secs(1.0)..secs(1.0) + 4096]);
    assert!(early > 4.0 * late, "centroid {early:.0} Hz at 20 ms, {late:.0} Hz at 1 s");
}

#[test]
fn drift_stays_still_at_zero_and_in_bounds_when_up() {
    let wander = |drift: f32| {
        let mut s = prism();
        set(&mut s, "partials", 1.0);
        set(&mut s, "drift", drift);
        set(&mut s, "driftrate", 2.0);
        let out = play(&s, 69, 2.5);
        (0..8)
            .map(|i| {
                let t = secs(0.3 + 0.25 * i as f32);
                cents(crossing_hz(&out[t..t + secs(0.25)]), 440.0)
            })
            .collect::<Vec<f32>>()
    };
    let still = wander(0.0);
    assert!(still.iter().all(|c| c.abs() < 0.1), "Drift 0: {still:?} cents");
    let moving = wander(20.0);
    let (lo, hi) = moving.iter().fold((f32::MAX, f32::MIN), |(a, b), &c| (a.min(c), b.max(c)));
    assert!(moving.iter().all(|c| c.abs() <= 20.5), "Drift 20: {moving:?} cents");
    assert!(hi - lo > 5.0, "Drift 20 hardly moves: {moving:?} cents");
}

#[test]
fn a_comb_shift_jump_makes_no_step() {
    let mut a = prism();
    set(&mut a, "combdepth", 1.0);
    let mut b = a;
    set(&mut b, "combshift", 0.5);
    let mut synth = Synth::new(SR, BLOCK);
    let mut out = render(&mut synth, &a, &[on(0, 45, 1.0)], 0.3);
    out.extend(render(&mut synth, &b, &[], 0.3));
    let held = max_step(&out[secs(0.1)..secs(0.29)]);
    let jump = max_step(&out[secs(0.29)..secs(0.32)]);
    assert!(jump < 1.3 * held, "max step {jump:.4} at the jump, {held:.4} before it");
}

#[test]
fn spread_sends_odd_partials_left_and_even_right() {
    let mut s = prism();
    set(&mut s, "spread", 1.0);
    let mut synth = Synth::new(SR, BLOCK);
    let (mut l, mut r) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for i in 0..(secs(0.5) / BLOCK) {
        let ev = if i == 0 { vec![on(0, 45, 1.0)] } else { vec![] };
        synth.process(&ev, &mut l, &mut r, &s);
        left.extend_from_slice(&l);
        right.extend_from_slice(&r);
    }
    let f = note_hz(45.0);
    let w = |x: &[f32], k: f32| db(partial(&x[secs(0.1)..secs(0.1) + 16_384], k * f));
    // the 3rd (odd) partial is left only, the 2nd (even) right only; the fundamental both
    assert!(w(&right, 3.0) < w(&left, 3.0) - 60.0, "partial 3 is in the right channel");
    assert!(w(&left, 2.0) < w(&right, 2.0) - 60.0, "partial 2 is in the left channel");
    assert!((w(&left, 1.0) - w(&right, 1.0)).abs() < 0.5, "the fundamental is off centre");
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = prism();
            s.parts[0].macros[i] = norm;
            for note in [24u8, 60, 108] {
                let out = play(&s, note, 0.4);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, note {note}", spec.id);
                assert!(peak(&out) < 1.0, "{} at {norm}, note {note}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for (tilt, partials) in [(1.0, 32.0), (0.0, 64.0), (0.0, 1.0), (3.0, 64.0)] {
        let mut s = prism();
        set(&mut s, "tilt", tilt);
        set(&mut s, "partials", partials);
        let p = db(peak(&play(&s, 48, 1.0)));
        assert!((-12.0..=0.0).contains(&p), "Tilt {tilt}, {partials} partials: {p:.1} dBFS");
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &prism(), &[on(0, 48, 1.0), off(secs(0.5) as u32, 48)], 1.2);
    assert!(db(peak(&out[secs(0.75)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.75)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &prism(), &[on(0, 48, 1.0), off(secs(0.2) as u32, 48)], 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}
