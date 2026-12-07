//! Walnut, by ear and by circuit: every wave plays its note and Tune puts oscillator 2
//! where it says; at Age 0 every card is the same instrument, and with Age they spread
//! in pitch and cutoff, drift slowly and track a little apart up the keyboard; the
//! oscillators run free between notes; the waves have their shapes (the shark's even
//! harmonics half a saw's, the pulses' notches, a low square's drooping plateau) and
//! don't alias; the ladder falls 24 dB an octave, sings a near sine at its cutoff,
//! thins the bass under Emphasis, compresses and grows odd harmonics with Drive, and
//! the loop stays bounded; the contour charges, decays exponentially, releases at the
//! decay and retriggers from where it is; Keytrack moves the cutoff by its fraction of
//! the keyboard; notes rotate across the cards; and the call size, a second render and
//! the macros' extremes change nothing they shouldn't.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::walnut::{Walnut, CARDS, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Walnut.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// A clean tone: oscillator 1 alone, the filter wide open and still, no drive.
const CLEAN: [(&str, f32); 6] = [("lvl2", 0.0), ("lvl3", 0.0), ("cutoff", 20_000.0), ("contour", 0.0), ("emphasis", 0.0), ("drive", 0.0)];

fn with(base: &[(&'static str, f32)], more: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> {
    let mut v = base.to_vec();
    v.extend_from_slice(more);
    v
}

/// Plays notes on one engine: each `(start, note)` on its own voice slot, the clock
/// running through, in calls of `call` samples. Returns each note's output.
fn play_notes(e: &mut Walnut, set: &[(&str, f32)], notes: &[(f32, f32)], seconds: f32, call: usize) -> Vec<Vec<f32>> {
    let mut out = Vec::new();
    for (slot, &(start, note)) in notes.iter().enumerate() {
        let mut c = ctx(note, set);
        let mut clock = secs(start) as u64;
        c.clock = clock;
        e.start(slot, &c);
        let mut x = Vec::with_capacity(secs(seconds));
        let (mut a, mut b) = (vec![0.0f32; call], vec![0.0f32; call]);
        while x.len() < secs(seconds) {
            c.clock = clock;
            e.render(slot, &c, &mut a, &mut b);
            x.extend_from_slice(&a);
            clock += call as u64;
        }
        x.truncate(secs(seconds));
        out.push(x);
    }
    out
}

/// One note on a fresh engine, in calls of `call` samples.
fn run_calls(set: &[(&str, f32)], note: f32, seconds: f32, call: usize) -> Vec<f32> {
    let mut e = Walnut::default();
    e.reset(SR, 256);
    play_notes(&mut e, set, &[(0.0, note)], seconds, call).remove(0)
}

fn run(set: &[(&str, f32)], note: f32, seconds: f32) -> Vec<f32> {
    run_calls(set, note, seconds, 32)
}

/// The frequency of the strongest component within 3 % of `hz`, interpolated (Hz).
fn peak_near(x: &[f32], hz: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = hz * n as f32 / SR;
    let (lo, hi) = (((bin * 0.97) as usize).max(1), ((bin * 1.03) as usize + 1).min(s.len() - 2));
    let k = (lo..=hi).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    (k as f32 + d) * SR / n as f32
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// Eight notes of 1 s, one on each card in turn: oscillator 1's pitch on each (cents
/// from A4).
fn card_pitches(age: f32) -> Vec<f32> {
    let mut e = Walnut::default();
    e.reset(SR, 256);
    let set = with(&CLEAN, &[("age", age)]);
    let notes: Vec<(f32, f32)> = (0..CARDS).map(|k| (k as f32 * 1.2, 69.0)).collect();
    play_notes(&mut e, &set, &notes, 1.0, 32).iter().map(|x| cents(peak_near(&x[secs(0.1)..], 440.0), 440.0)).collect()
}

#[test]
fn every_wave_plays_its_note_and_tune_2_a_fifth_up() {
    for w in 0..6 {
        let x = run(&with(&CLEAN, &[("age", 0.0), ("wave1", w as f32)]), 69.0, 1.0);
        let c = cents(peak_near(&x[secs(0.1)..], 440.0), 440.0);
        assert!(c.abs() < 1.0, "wave {w}: {c:.2} cents");
    }
    let x = run(&[("age", 0.0), ("lvl3", 0.0), ("cutoff", 20_000.0), ("contour", 0.0), ("drive", 0.0), ("wave1", 0.0), ("tune2", 7.0), ("lvl2", 1.0)], 69.0, 1.0);
    let fifth = note_hz(76.0);
    let c = cents(peak_near(&x[secs(0.1)..], fifth), fifth);
    assert!(c.abs() < 1.0, "Tune 2 = 7: {c:.2} cents off a fifth");
}

#[test]
fn age_0_makes_every_card_the_same_and_age_spreads_them() {
    let ideal = card_pitches(0.0);
    assert!(ideal.iter().all(|c| c.abs() < 0.1), "Age 0: {ideal:.2?}");
    let kept = card_pitches(0.5);
    let spread = kept.iter().fold(f32::MIN, |m, &c| m.max(c)) - kept.iter().fold(f32::MAX, |m, &c| m.min(c));
    assert!((1.0..8.0).contains(&spread), "Age 0.5 spreads the cards {spread:.2} cents: {kept:.2?}");
    let tired = card_pitches(1.0);
    assert!(tired.iter().all(|c| c.abs() < 20.0), "Age 1: {tired:.2?}");
}

#[test]
fn age_spreads_the_cards_cutoffs() {
    // the same dark note on each card: the brightness (energy above the cutoff) differs
    let centroid = |age: f32| -> Vec<f32> {
        let mut e = Walnut::default();
        e.reset(SR, 256);
        let set = [("lvl2", 0.0), ("lvl3", 0.0), ("cutoff", 800.0), ("contour", 0.0), ("drive", 0.0), ("keytrack", 0.0), ("age", age)];
        let notes: Vec<(f32, f32)> = (0..CARDS).map(|k| (k as f32 * 0.6, 45.0)).collect();
        play_notes(&mut e, &set, &notes, 0.5, 32).iter().map(|x| db(band_peak(&x[secs(0.1)..], 1500.0, 3000.0) / band_peak(&x[secs(0.1)..], 100.0, 120.0))).collect()
    };
    let spread = |v: Vec<f32>| v.iter().fold(f32::MIN, |m, &c| m.max(c)) - v.iter().fold(f32::MAX, |m, &c| m.min(c));
    let (ideal, kept) = (spread(centroid(0.0)), spread(centroid(0.5)));
    assert!(ideal < 0.1, "Age 0: {ideal:.2} dB apart");
    assert!(kept > 0.5, "Age 0.5: {kept:.2} dB apart");
}

#[test]
fn oscillators_drift_slowly_with_age_and_not_at_all_without() {
    let wander = |age: f32| {
        let x = run(&with(&CLEAN, &[("age", age)]), 69.0, 10.0);
        let p: Vec<f32> = (0..9).map(|k| cents(peak_near(&x[secs(k as f32)..secs(k as f32 + 1.0)], 440.0), 440.0)).collect();
        p.iter().fold(f32::MIN, |m, &c| m.max(c)) - p.iter().fold(f32::MAX, |m, &c| m.min(c))
    };
    let (still, alive) = (wander(0.0), wander(0.5));
    assert!(still < 0.05, "Age 0 moves {still:.3} cents");
    assert!(alive > 0.3 && alive < 6.0, "Age 0.5 moves {alive:.2} cents over 10 s");
}

#[test]
fn the_oscillators_run_free_between_notes() {
    // card 0's first note, and its next after the seven other cards have played
    let mut e = Walnut::default();
    e.reset(SR, 256);
    let set = with(&CLEAN, &[("age", 0.0)]);
    let notes: Vec<(f32, f32)> = (0..=CARDS).map(|k| (k as f32 * 0.213, 57.0)).collect();
    let out = play_notes(&mut e, &set, &notes, 0.2, 32);
    let (first, again) = (&out[0][..64], &out[CARDS][..64]);
    let d = first.iter().zip(again).fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(d > 0.05, "the same card starts at another phase: {d}");
}

#[test]
fn tracking_spreads_the_oscillators_up_the_keyboard() {
    // oscillator 1 a triangle (odd harmonics) and oscillator 2 an octave up: osc 2 is
    // alone at 2 f, osc 1 alone at 3 f
    let apart = |note: f32| {
        let set = [("age", 1.0), ("wave1", 0.0), ("wave2", 0.0), ("tune2", 12.0), ("lvl2", 1.0), ("lvl3", 0.0), ("cutoff", 20_000.0), ("contour", 0.0), ("drive", 0.0)];
        let x = run(&set, note, 1.0);
        let f = note_hz(note);
        let one = peak_near(&x[secs(0.1)..], 3.0 * f) / 3.0;
        let two = peak_near(&x[secs(0.1)..], 2.0 * f) / 2.0;
        cents(two, one)
    };
    let (low, high) = (apart(48.0), apart(84.0));
    assert!((high - low).abs() > 1.0, "osc 2 against osc 1: {low:.2} cents at C3, {high:.2} at C6");
}

#[test]
fn the_shark_tooth_is_half_a_saw_on_its_even_harmonics() {
    let h = |wave: f32, n: f32| {
        let x = run(&with(&CLEAN, &[("age", 0.0), ("wave1", wave)]), 45.0, 1.0);
        partial(&x[secs(0.1)..], n * note_hz(45.0))
    };
    for n in [2.0, 4.0] {
        let d = db(h(1.0, n) / h(2.0, n));
        assert!((d + 6.02).abs() < 1.0, "harmonic {n}: the shark is {d:.2} dB against the saw");
    }
}

#[test]
fn the_pulses_have_their_notches() {
    let f = note_hz(45.0);
    for wave in [4.0, 5.0] {
        let x = run(&with(&CLEAN, &[("age", 0.0), ("wave1", wave)]), 45.0, 1.0);
        let h = |n: f32| partial(&x[secs(0.1)..], n * f);
        // both widths (30 % and 10 %) put a zero at the 10th harmonic
        assert!(db(h(10.0) / h(9.0)) < -20.0 && db(h(10.0) / h(11.0)) < -20.0, "wave {wave}: h10 {:.1} dB under h9", db(h(10.0) / h(9.0)));
    }
    // the narrow pulse's spectrum is flat at the bottom (h2 close to h1), the wide one's isn't
    let x = run(&with(&CLEAN, &[("age", 0.0), ("wave1", 5.0)]), 45.0, 1.0);
    let n2 = db(partial(&x[secs(0.1)..], 2.0 * f) / partial(&x[secs(0.1)..], f));
    assert!(n2 > -1.0, "narrow: h2 {n2:.1} dB against h1");
}

#[test]
fn a_low_square_droops_with_age() {
    let droop = |age: f32| {
        let x = run(&with(&CLEAN, &[("age", age), ("wave1", 3.0)]), 28.0, 1.0);
        // one high half-cycle, from 10 % to 90 % of its length
        let period = SR / note_hz(28.0);
        let w = &x[secs(0.5)..secs(0.5) + 2 * period as usize];
        let rise = (1..w.len()).find(|&i| w[i - 1] < 0.0 && w[i] >= 0.0).unwrap();
        let (a, b) = (w[rise + (0.1 * period / 2.0) as usize], w[rise + (0.9 * period / 2.0) as usize]);
        (a - b) / a
    };
    let (ideal, kept) = (droop(0.0), droop(0.5));
    assert!(ideal.abs() < 0.01, "Age 0 droops {:.1} %", 100.0 * ideal);
    assert!((0.03..0.15).contains(&kept), "Age 0.5 droops {:.1} %", 100.0 * kept);
}

/// The strongest component that isn't a harmonic of `f` (below 20 kHz), against the
/// fundamental, in dB.
fn aliases(x: &[f32], f: f32) -> f32 {
    let (s, n) = spectrum(x);
    let hz = |k: usize| k as f32 * SR / n as f32;
    let fund = partial(x, f);
    let worst = (1..s.len()).filter(|&k| hz(k) < 20_000.0 && hz(k) > 50.0).filter(|&k| {
        let h = hz(k) / f;
        (h - h.round()).abs() * f > 60.0
    });
    let worst = worst.map(|k| s[k]).fold(0.0f32, f32::max);
    // spectrum() and partial() share a scale for a pure tone
    db(worst / fund)
}

#[test]
fn nothing_aliases_at_the_top_or_when_driven() {
    let f = note_hz(107.0);
    let x = run(&with(&CLEAN, &[("age", 0.0)]), 107.0, 1.0);
    let a = aliases(&x[secs(0.2)..], f);
    assert!(a < -70.0, "a saw at {f:.0} Hz: aliases at {a:.1} dB");
    let set = [("age", 0.0), ("lvl2", 0.0), ("lvl3", 0.0), ("drive", 1.0), ("emphasis", 0.9), ("cutoff", 6_000.0), ("contour", 0.0)];
    // driven hard at 2× with the input pair's antiderivative: about −55 dB in the
    // middle of the keyboard, −45 at the top (D98)
    for (note, most) in [(71.0, -50.0), (95.0, -40.0)] {
        let f = note_hz(note);
        let a = aliases(&run(&set, note, 1.0)[secs(0.2)..], f);
        assert!(a < most, "driven and resonant at {f:.0} Hz: aliases at {a:.1} dB");
    }
}

#[test]
fn the_ladder_falls_24_db_an_octave() {
    let f = note_hz(36.0);
    let set = [("age", 0.0), ("lvl2", 0.0), ("lvl3", 0.0), ("cutoff", 400.0), ("contour", 0.0), ("emphasis", 0.0), ("drive", 0.0), ("keytrack", 0.0)];
    let x = run(&set, 36.0, 1.0);
    // a saw's harmonics fall as 1/n: take that out
    let h = |n: f32| partial(&x[secs(0.2)..], n * f) * n;
    let (a, b) = (h(31.0), h(62.0));
    let slope = db(b / a) / (62.0f32 / 31.0).log2();
    assert!((-27.0..-21.0).contains(&slope), "{slope:.1} dB an octave");
}

/// The self-oscillation (no oscillator to speak of: a sub-audible triangle, undriven)
/// for a note and keytrack: its frequency.
fn singing(note: f32, keytrack: f32) -> (f32, Vec<f32>) {
    let set = [("age", 0.0), ("wave1", 0.0), ("lvl2", 0.0), ("lvl3", 0.0), ("cutoff", 1_000.0), ("contour", 0.0), ("emphasis", 1.0), ("drive", 0.0), ("keytrack", keytrack)];
    let x = run(&set, note, 2.0);
    let tail = x[secs(1.0)..].to_vec();
    (peak_hz(&tail), tail)
}

#[test]
fn at_full_emphasis_it_sings_a_near_sine_at_the_cutoff() {
    // at note 48 keytrack does nothing (it is relative to C3)
    let (hz, tail) = singing(48.0, 0.0);
    assert!((hz / 1_000.0 - 1.0).abs() < 0.03, "{hz:.1} Hz");
    let thd = (partial(&tail, 2.0 * hz).powi(2) + partial(&tail, 3.0 * hz).powi(2)).sqrt() / partial(&tail, hz);
    assert!(thd < 0.05, "THD {:.1} %", 100.0 * thd);
}

#[test]
fn keytrack_moves_the_cutoff_by_its_share_of_the_keyboard() {
    for (k, want) in [(1.0, 4.0), (2.0, 8.0), (3.0, 12.0)] {
        let (lo, _) = singing(36.0, k);
        let (hi, _) = singing(48.0, k);
        let moved = 12.0 * (hi / lo).log2();
        assert!((moved - want).abs() < 0.5, "Keytrack {k}: {moved:.2} semitones an octave");
    }
}

#[test]
fn emphasis_thins_the_bass() {
    let low = |e: f32| {
        let set = [("age", 0.0), ("wave1", 0.0), ("lvl2", 0.0), ("lvl3", 0.0), ("cutoff", 2_000.0), ("contour", 0.0), ("emphasis", e), ("drive", 0.0), ("keytrack", 0.0)];
        partial(&run(&set, 43.0, 1.0)[secs(0.2)..], note_hz(43.0))
    };
    let loss = db(low(0.9) / low(0.0));
    assert!((-10.0..-4.0).contains(&loss), "{loss:.1} dB at 100 Hz");
}

#[test]
fn drive_compresses_and_grows_odd_harmonics() {
    let tone = |drive: f32, wave: f32| {
        let set = [("age", 0.0), ("wave1", wave), ("lvl2", 0.0), ("lvl3", 0.0), ("cutoff", 5_000.0), ("contour", 0.0), ("emphasis", 0.0), ("drive", drive)];
        run(&set, 45.0, 1.0)[secs(0.2)..].to_vec()
    };
    // Drive 0.2 to 0.65 is 12 dB more into the input pair (a square: the same level
    // all the time)
    let (soft, hard) = (tone(0.2, 3.0), tone(0.65, 3.0));
    let gain = db(rms(&hard) / rms(&soft));
    assert!(gain < 6.0, "+12 dB in, {gain:.1} dB out");
    let f = note_hz(45.0);
    let third = |x: &[f32]| db(partial(x, 3.0 * f) / partial(x, f));
    let (clean, driven) = (third(&tone(0.0, 0.0)), third(&tone(0.65, 0.0)));
    assert!(driven > clean + 3.0, "h3 of a triangle: {clean:.1} dB clean, {driven:.1} dB driven");
}

#[test]
fn the_loop_adds_growl_and_stays_bounded() {
    let set = |drive: f32| vec![("age", 0.5), ("lvl2", 1.0), ("lvl3", 1.0), ("drive", drive), ("emphasis", 1.0), ("contour", 4.0)];
    for note in [24.0, 45.0, 69.0, 96.0] {
        let x = run(&set(1.0), note, 2.0);
        assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 2.0), "note {note}");
    }
    let below = |drive: f32| {
        let x = run(&[("age", 0.0), ("lvl2", 1.0), ("lvl3", 0.0), ("drive", drive), ("emphasis", 0.3)], 57.0, 1.0);
        band_peak(&x[secs(0.2)..], 30.0, 180.0) / band_peak(&x[secs(0.2)..], 200.0, 240.0)
    };
    assert!(db(below(1.0) / below(0.75)) > 3.0, "the loop adds {:.1} dB under the note", db(below(1.0) / below(0.75)));
}

/// The contour, sampled once a sample through `steps` of the engine.
fn contour(set: &[(&str, f32)], seconds: f32, release_at: Option<f32>, restart_at: Option<f32>) -> Vec<f32> {
    let mut e = Walnut::default();
    e.reset(SR, 256);
    let mut c = ctx(57.0, set);
    e.start(0, &c);
    let (mut a, mut b) = ([0.0f32; 1], [0.0f32; 1]);
    (0..secs(seconds))
        .map(|i| {
            if release_at.is_some_and(|t| i == secs(t)) {
                e.release(0);
            }
            if restart_at.is_some_and(|t| i == secs(t)) {
                e.start(0, &c);
            }
            c.clock = i as u64;
            e.render(0, &c, &mut a, &mut b);
            e.contour(0)
        })
        .collect()
}

#[test]
fn the_contour_charges_like_a_capacitor() {
    let env = contour(&[("age", 0.0), ("fattack", 0.1), ("fdecay", 1.0), ("fsustain", 0.0)], 0.2, None, None);
    let top = env.iter().position(|&x| x >= 1.0).unwrap() as f32 / SR;
    assert!((top / 0.1 - 1.0).abs() < 0.03, "reaches the top at {top:.3} s");
    let at = env.iter().position(|&x| x >= 0.63).unwrap() as f32 / SR;
    assert!((0.30..0.45).contains(&(at / top)), "63 % at {:.0} % of the attack", 100.0 * at / top);
}

#[test]
fn the_contour_decays_and_releases_exponentially_at_the_decay_time() {
    let env = contour(&[("age", 0.0), ("fattack", 0.001), ("fdecay", 0.5), ("fsustain", 0.0)], 1.0, None, None);
    let rate = |a: f32, b: f32, x: &[f32]| (db(x[secs(b)]) - db(x[secs(a)])) / (b - a);
    let (early, late) = (rate(0.05, 0.15, &env), rate(0.25, 0.35, &env));
    assert!((early - late).abs() < 1.0 * 10.0 && (early / late - 1.0).abs() < 0.05, "{early:.1} and {late:.1} dB/s");
    assert!((early + 120.0).abs() < 6.0, "60 dB in 0.5 s: {early:.1} dB/s");
    let held = contour(&[("age", 0.0), ("fattack", 0.001), ("fdecay", 0.5), ("fsustain", 1.0)], 1.0, Some(0.3), None);
    let release = rate(0.4, 0.5, &held);
    assert!((release / early - 1.0).abs() < 0.05, "the release falls {release:.1} dB/s");
}

#[test]
fn a_retrigger_starts_the_contour_from_where_it_is() {
    let env = contour(&[("age", 0.0), ("fattack", 0.05), ("fdecay", 0.5), ("fsustain", 0.2)], 0.6, None, Some(0.3));
    let i = secs(0.3);
    assert!((env[i] - env[i - 1]).abs() < 0.01, "{} then {}", env[i - 1], env[i]);
    assert!(env[i] > 0.2, "mid-decay");
}

#[test]
fn notes_rotate_across_the_cards() {
    let mut e = Walnut::default();
    e.reset(SR, 256);
    let notes: Vec<(f32, f32)> = (0..CARDS + 2).map(|k| (k as f32 * 0.01, 60.0)).collect();
    play_notes(&mut e, &[], &notes, 0.01, 32);
    let cards: Vec<usize> = (0..notes.len()).map(|v| e.card_of(v)).collect();
    assert_eq!(cards, vec![0, 1, 2, 3, 4, 5, 6, 7, 0, 1]);
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Walnut;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.2 };
    p.voices = 32;
    s
}

#[test]
fn a_chord_of_nine_shares_a_card_cleanly() {
    let chord = |n: u8| {
        let mut synth = Synth::new(SR, BLOCK);
        let events: Vec<_> = (0..n).map(|k| on(0, 48 + 3 * k, 0.8)).collect();
        render(&mut synth, &s(&[]), &events, 1.0)
    };
    let (eight, nine) = (chord(8), chord(9));
    assert!(nine.iter().all(|v| v.is_finite()));
    // the ninth note, on card 0 again, adds no more of a jump than another note would
    assert!(max_step(&nine[100..]) < 1.5 * max_step(&eight[100..]), "step {} against {}", max_step(&nine[100..]), max_step(&eight[100..]));
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for note in [36u8, 60, 84] {
        let mut synth = Synth::new(SR, BLOCK);
        let x = render(&mut synth, &s(&[]), &[on(0, note, 1.0)], 1.0);
        let p = db(peak(&x));
        assert!((-12.0..0.0).contains(&p), "note {note}: {p:.1} dBFS");
    }
}

#[test]
fn a_released_note_falls_silent() {
    let mut synth = Synth::new(SR, BLOCK);
    let x = render(&mut synth, &s(&[]), &[on(0, 60, 1.0), off(secs(0.3) as u32, 60)], 1.0);
    assert!(rms(&x[secs(0.3 + 0.2 + 0.05)..]) < 1e-4, "{:.1} dB", db(rms(&x[secs(0.55)..])));
}

#[test]
fn the_call_size_changes_nothing_and_renders_repeat() {
    let a = run_calls(&[], 57.0, 0.5, 32);
    for call in [1, 7] {
        let b = run_calls(&[], 57.0, 0.5, call);
        let d = a.iter().zip(&b).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(d < 1e-5, "{call}-sample calls differ by {d}");
    }
    assert_eq!(a, run_calls(&[], 57.0, 0.5, 32));
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [spec.min, spec.max] {
            for note in [12.0, 60.0, 120.0] {
                let x = run(&[(spec.id, v)], note, 0.3);
                assert!(x.iter().all(|y| y.is_finite() && y.abs() <= 2.0), "macro {i} ({}) at {v}, note {note}", spec.id);
            }
        }
    }
}

#[test]
fn silence_after_a_note_costs_nothing() {
    let mut synth = Synth::new(SR, BLOCK);
    let x = render(&mut synth, &s(&[]), &[on(0, 60, 1.0), off(4800, 60)], 6.0);
    assert!(x[secs(5.0)..].iter().all(|&v| v == 0.0), "exact silence once the voice ends");
}

#[test]
fn a_held_note_carries_no_dc() {
    for set in [vec![], vec![("emphasis", 0.9), ("cutoff", 700.0), ("keytrack", 3.0)], vec![("age", 0.0)]] {
        let mut synth = Synth::new(SR, BLOCK);
        let x = render(&mut synth, &s(&set), &[on(0, 60, 1.0)], 1.0);
        let held = &x[secs(0.2)..];
        let mean = held.iter().sum::<f32>() / held.len() as f32;
        assert!(mean.abs() < 0.03 * rms(held), "{set:?}: mean {mean:.4} against rms {:.4}", rms(held));
    }
}
