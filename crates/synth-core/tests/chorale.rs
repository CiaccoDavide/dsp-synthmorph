//! The Chorale (formant voice) engine, heard from outside: the pitch, the formants of
//! "a" and "i" where the table puts them (found with an LPC envelope), formants that stay
//! put when the key moves, the vowel morph, a word walked on time, the delayed vibrato,
//! Size scaling the formants, and macros that stay finite and under 0 dBFS.

mod common;
use common::*;
use synth_core::engines::chorale::INFO;
use synth_core::engines::chorale_formants::vowel;
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Settings, Synth};

const MALE: f32 = 0.0;
const A: usize = 0;
const E: usize = 1;
const I: usize = 2;

/// Part 1 on Chorale, still and dry: no vibrato, Humanise, breath or ensemble.
fn chorale() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Chorale;
    p.macros = EngineKind::Chorale.default_macros();
    p.amp = Adsr { attack: 0.01, decay: 0.1, sustain: 1.0, release: 0.1 };
    set(&mut s, "vibrato", 0.0);
    set(&mut s, "jitter", 0.0);
    set(&mut s, "breath", 0.0);
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// The male voice on vowel knob `x`.
fn male(x: f32) -> Settings {
    let mut s = chorale();
    set(&mut s, "voice", MALE);
    set(&mut s, "vowel", x);
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 0.75)], seconds)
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

/// How far `got` is from `want`, as a fraction.
fn off(got: f32, want: f32) -> f32 {
    (got / want - 1.0).abs()
}

#[test]
fn a_note_sounds_at_its_pitch() {
    let mut s = chorale();
    set(&mut s, "vowel", A as f32);
    let out = play(&s, 57, 1.0);
    let hz = peak_in(&out[secs(0.2)..secs(0.2) + 32_768], 200.0, 240.0);
    assert!(cents(hz, 220.0).abs() < 2.0, "{hz:.2} Hz");
}

#[test]
fn the_male_a_and_i_put_f1_and_f2_where_the_table_says() {
    for v in [A, I] {
        let want = vowel(0, v);
        let out = play(&male(v as f32), 45, 1.0);
        let w = &out[secs(0.2)..secs(0.9)];
        for k in 0..2 {
            let got = formant_near(w, want.hz[k]);
            assert!(off(got, want.hz[k]) < 0.08, "vowel {v}: F{} at {got:.0} Hz, the table says {:.0} (peaks {:?})", k + 1, want.hz[k], formants(w));
        }
    }
    assert!(vowel(0, I).hz[1] > 2000.0, "the table's F2 of i");
}

#[test]
fn the_formants_stay_put_when_the_key_moves() {
    let f1 = |note: u8| formant_near(&play(&male(A as f32), note, 1.0)[secs(0.2)..secs(0.9)], vowel(0, A).hz[0]);
    let (low, high) = (f1(48), f1(60));
    assert!(off(high, low) < 0.08, "F1 at {low:.0} Hz on C3, {high:.0} Hz on C4");
}

#[test]
fn halfway_from_a_to_i_puts_f2_between_them() {
    // the knob runs a, e, i: halfway is e
    let f2 = |x: f32, near: f32| formant_near(&play(&male(x), 45, 1.0)[secs(0.2)..secs(0.9)], near);
    let (a, i) = (vowel(0, A).hz[1], vowel(0, I).hz[1]);
    let mid = f2(E as f32, vowel(0, E).hz[1]);
    assert!(mid > 1.1 * a && mid < 0.9 * i, "F2 halfway at {mid:.0} Hz, between {a:.0} and {i:.0}");
    // and off the table's points too: a quarter of the way from e to i
    let quarter = f2(1.5, (vowel(0, E).hz[1] * vowel(0, I).hz[1]).sqrt());
    assert!(quarter > 1.03 * mid && quarter < 0.97 * i, "F2 at 1.5 is {quarter:.0} Hz");
}

#[test]
fn a_word_walks_its_vowels_on_time() {
    let mut s = male(A as f32);
    set(&mut s, "word", 6.0); // a-i
    set(&mut s, "wordtime", 0.3);
    let out = play(&s, 45, 1.0);
    let (a, i) = (vowel(0, A).hz[1], vowel(0, I).hz[1]);
    // 3072 samples (64 ms) around each moment
    let at = |t: f32| formant_near(&out[secs(t) - 1536..secs(t) + 1536], (a * i).sqrt());
    let (early, late) = (at(0.1), at(0.5));
    assert!(off(early, a) < 0.12, "F2 at 100 ms is {early:.0} Hz, the a is {a:.0}");
    assert!(off(late, i) < 0.12, "F2 at 500 ms is {late:.0} Hz, the i is {i:.0}");
}

#[test]
fn the_vibrato_waits_for_its_delay() {
    let mut s = male(A as f32);
    set(&mut s, "vibrato", 40.0);
    set(&mut s, "vibdelay", 0.4);
    set(&mut s, "vibrate", 5.0);
    let out = fundamental(&play(&s, 45, 2.2));
    // the fundamental's pitch, one 80 ms window at a time
    let track = |from: f32, to: f32| {
        let mut t = from;
        let mut dev = Vec::new();
        while t + 0.08 <= to + 1e-4 {
            dev.push(cents(crossing_hz(&out[secs(t)..secs(t + 0.08)]), 110.0));
            t += 0.02;
        }
        dev
    };
    let early = track(0.1, 0.3);
    let still = early.iter().fold(0.0f32, |m, c| m.max(c.abs()));
    assert!(still < 3.0, "the first 300 ms move {still:.1} cents: {early:?}");
    let late = track(1.0, 2.0);
    let (lo, hi) = late.iter().fold((f32::MAX, f32::MIN), |(a, b), &c| (a.min(c), b.max(c)));
    assert!((hi - lo) / 2.0 >= 20.0, "between 1 and 2 s the vibrato is +-{:.1} cents", (hi - lo) / 2.0);
}

/// The A2 fundamental (110 Hz) alone: the whole signal through four 12 dB low-passes
/// at 140 Hz, so the 2nd harmonic is about 40 dB down and zero crossings read the pitch.
fn fundamental(x: &[f32]) -> Vec<f32> {
    let mut f = [synth_core::dsp::svf::Svf::default(); 4];
    let k = synth_core::dsp::svf::damping(0.0);
    x.iter().map(|&s| f.iter_mut().fold(s, |y, f| f.tick(y, 140.0, k, SR).lp)).collect()
}

#[test]
fn size_raises_the_formants_by_its_factor() {
    let f = |size: f32, k: usize| {
        let mut s = male(A as f32);
        set(&mut s, "size", size);
        // A1: harmonics every 55 Hz, close enough that the envelope's peaks don't snap to one
        formant_near(&play(&s, 33, 1.0)[secs(0.2)..secs(0.9)], vowel(0, A).hz[k] * size)
    };
    for k in 0..2 {
        let ratio = f(1.2, k) / f(1.0, k);
        assert!((ratio - 1.2).abs() < 0.03 * 1.2, "F{} moves by {ratio:.3}", k + 1);
    }
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = chorale();
            set(&mut s, "ensemble", 1.0);
            set(&mut s, "breath", 1.0);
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
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for (voice, vowel, ensemble) in [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0), (2.0, 2.0, 0.0), (1.0, 5.0, 1.0), (0.0, 6.0, 0.0)] {
        let mut s = chorale();
        set(&mut s, "voice", voice);
        set(&mut s, "vowel", vowel);
        set(&mut s, "ensemble", ensemble);
        let mut synth = Synth::new(SR, BLOCK);
        let p = db(peak(&render(&mut synth, &s, &[on(0, 57, 1.0)], 1.0)));
        assert!((-12.0..=0.0).contains(&p), "voice {voice}, vowel {vowel}, ensemble {ensemble}: {p:.1} dBFS");
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &chorale(), &[on(0, 57, 1.0), off_at(0.4, 57)], 1.0);
    assert!(db(peak(&out[secs(0.6)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.6)..])));
}

fn off_at(t: f32, note: u8) -> synth_core::Event {
    common::off(secs(t) as u32, note)
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &chorale(), &[on(0, 57, 1.0), off_at(0.2, 57)], 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}
