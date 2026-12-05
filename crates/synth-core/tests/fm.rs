//! The Opal (four-operator FM) engine, heard from outside: the carrier at its pitch,
//! sidebands where Bessel says, every algorithm distinct, a modulator envelope that
//! darkens the note, fine tuning, op 4's fixed mode and carrier decay you can measure,
//! bounded feedback, clean repeats and macros that stay finite.

mod common;
use common::*;
use synth_core::engines::fm::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

/// Part 1 on Opal with its defaults; a flat amp envelope.
fn opal() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Fm;
    p.macros = EngineKind::Fm.default_macros();
    p.amp = Adsr { attack: 0.002, decay: 0.1, sustain: 1.0, release: 0.2 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// The index of `ratio` in the ratio choice list.
fn ratio(r: f32) -> f32 {
    let names = match INFO.macros[1].scale {
        synth_core::engine::MacroScale::Choice(n) => n,
        _ => unreachable!(),
    };
    names.iter().position(|n| n.trim_end_matches('×').parse::<f32>().unwrap() == r).unwrap_or_else(|| panic!("no ratio {r}")) as f32
}

/// Algorithm 8 (all carriers) with only op 1 sounding: a pure sine.
fn pure() -> Settings {
    let mut s = opal();
    for (id, v) in [("algo", 7.0), ("level2", 0.0), ("level3", 0.0), ("level4", 0.0), ("feedback", 0.0)] {
        set(&mut s, id, v);
    }
    s
}

/// Algorithm 5 as one pair: op 2 modulates op 1 at ratio 3 with a flat modulator
/// envelope; the op 3/4 pair silent.
fn pair(level2: f32) -> Settings {
    let mut s = opal();
    for (id, v) in [("algo", 4.0), ("level2", level2), ("level3", 0.0), ("level4", 0.0), ("msustain", 1.0), ("mdecay", 0.01)] {
        set(&mut s, id, v);
    }
    set(&mut s, "ratio1", ratio(1.0));
    set(&mut s, "ratio2", ratio(3.0));
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// Bessel function of the first kind, by its power series (fine for x < 10).
fn bessel(n: i32, x: f32) -> f32 {
    let (n, x) = (n as f64, x as f64);
    let mut sum = 0.0;
    let mut fact_k = 1.0;
    for k in 0..40 {
        if k > 0 {
            fact_k *= k as f64;
        }
        let gamma = (1..=(k + n as i32)).fold(1.0, |a, i| a * i as f64);
        sum += (-1.0f64).powi(k) / (fact_k * gamma) * (x / 2.0).powf(2.0 * k as f64 + n);
    }
    sum as f32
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
fn op_1_alone_sounds_at_the_note() {
    for note in [45u8, 69, 96] {
        let out = play(&pure(), note, 1.0);
        let c = cents(peak_hz(&out[4800..]), note_hz(note as f32));
        assert!(c.abs() < 1.0, "note {note}: {c:.2} cents off");
    }
}

#[test]
fn a_pair_puts_its_sidebands_where_bessel_says() {
    // level 0.25 is an index of 0.25 x 4 pi = pi radians
    let out = play(&pair(0.25), 45, 1.5);
    let w = &out[secs(0.2)..secs(0.2) + 32_768];
    let f = note_hz(45.0);
    let index = std::f32::consts::PI;
    // ratio 3: sideband n sits at f (1 + 3n); n = -1 folds to 2f, n = -2 to 5f
    // levels relative to the carrier (the part's level scales them all alike)
    let j0 = bessel(0, index).abs();
    let p0 = partial(w, f);
    for (n, mult) in [(1i32, 4.0f32), (-1, 2.0), (2, 7.0), (-2, 5.0)] {
        let want = db(bessel(n.abs(), index).abs()) - db(j0);
        let got = db(partial(w, f * mult)) - db(p0);
        assert!((got - want).abs() < 1.0, "sideband {n} ({mult}f): {got:.1} dB re the carrier, want {want:.1} dB");
    }
}

#[test]
fn every_algorithm_sounds_and_sounds_different() {
    let spectra: Vec<Vec<f32>> = (0..8)
        .map(|a| {
            let mut s = opal();
            set(&mut s, "algo", a as f32);
            set(&mut s, "msustain", 1.0);
            let out = play(&s, 57, 0.6);
            assert!(rms(&out[secs(0.2)..]) > 0.01, "algorithm {} is silent", a + 1);
            spectrum(&out[secs(0.2)..secs(0.2) + 16_384]).0
        })
        .collect();
    let corr = |a: &[f32], b: &[f32]| {
        let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
        dot / (na * nb)
    };
    for i in 0..8 {
        for j in i + 1..8 {
            let c = corr(&spectra[i], &spectra[j]);
            assert!(c < 0.99, "algorithms {} and {} correlate at {c:.3}", i + 1, j + 1);
        }
    }
}

#[test]
fn the_modulator_envelope_darkens_the_note() {
    let mut s = opal();
    for (id, v) in [("level2", 0.6), ("level3", 0.6), ("level4", 0.5), ("mdecay", 0.3), ("msustain", 0.05)] {
        set(&mut s, id, v);
    }
    let out = play(&s, 57, 1.5);
    let early = centroid(&out[secs(0.03)..secs(0.03) + 4096]);
    let late = centroid(&out[secs(1.0)..secs(1.0) + 4096]);
    assert!(early > 2.0 * late, "centroid {early:.0} Hz at 30 ms, {late:.0} Hz at 1 s");
}

#[test]
fn fine_tunes_its_operator() {
    // op 2 as a lone carrier (algorithm 8), 25 cents sharp
    let mut s = pure();
    for (id, v) in [("level2", 1.0), ("fine2", 25.0)] {
        set(&mut s, id, v);
    }
    set(&mut s, "ratio1", ratio(0.5));
    set(&mut s, "ratio2", ratio(2.0));
    let out = play(&s, 57, 1.0);
    let f2 = note_hz(57.0) * 2.0;
    let c = cents(peak_in(&out[4800..], 0.8 * f2, 1.25 * f2), f2);
    assert!((c - 25.0).abs() < 1.0, "op 2 is {c:.2} cents from 2f, want +25");
}

#[test]
fn op_4_fixed_ignores_the_key() {
    let mut s = pure();
    for (id, v) in [("level4", 1.0), ("fixed", 1.0)] {
        set(&mut s, id, v);
    }
    set(&mut s, "ratio1", ratio(0.5));
    set(&mut s, "ratio4", ratio(2.0));
    let a = peak_hz(&play(&s, 48, 1.0)[4800..]);
    let b = peak_hz(&play(&s, 72, 1.0)[4800..]);
    // ratio 2 reads as 2 x 400 Hz
    assert!(cents(a, 800.0).abs() < 2.0 && cents(b, 800.0).abs() < 2.0, "op 4 at {a:.1} and {b:.1} Hz, want 800");
}

#[test]
fn carrier_decay_fades_the_other_carriers_but_not_op_1() {
    let mut s = pure();
    for (id, v) in [("level2", 1.0), ("cdecay", 0.5)] {
        set(&mut s, id, v);
    }
    set(&mut s, "ratio2", ratio(3.0));
    let out = play(&s, 57, 1.5);
    let f = note_hz(57.0);
    let w = |t: f32| &out[secs(t)..secs(t) + 8192];
    let op2 = db(partial(w(1.0), 3.0 * f)) - db(partial(w(0.05), 3.0 * f));
    let op1 = db(partial(w(1.0), f)) - db(partial(w(0.05), f));
    assert!(op2 < -40.0, "op 2 fell only {op2:.1} dB in ~1 s with a 0.5 s decay");
    assert!(op1.abs() < 1.0, "op 1 moved {op1:.1} dB");
}

#[test]
fn feedback_at_maximum_stays_bounded_and_off_dc() {
    let mut s = opal();
    for (id, v) in [("algo", 7.0), ("level2", 0.0), ("level3", 0.0), ("level4", 1.0), ("feedback", 1.0)] {
        set(&mut s, id, v);
    }
    let out = play(&s, 33, 3.0);
    assert!(out.iter().all(|x| x.is_finite()));
    assert!(db(peak(&out)) < 0.0, "peak {:.1} dBFS", db(peak(&out)));
    let w = &out[secs(1.0)..secs(1.0) + 65_536];
    let dc = band_peak(w, 0.0, 20.0);
    assert!(db(dc) - db(peak(w)) < -40.0, "{:.1} dB below 20 Hz", db(dc) - db(peak(w)));
}

#[test]
fn a_one_to_one_pair_carries_no_dc() {
    // ratio 1:1 puts the lower sideband at 0 Hz; the output blocks it
    let mut s = pair(0.4);
    set(&mut s, "ratio2", ratio(1.0));
    let out = play(&s, 45, 3.0);
    let w = &out[secs(1.0)..secs(1.0) + 65_536];
    let mean = w.iter().sum::<f32>() / w.len() as f32;
    assert!(db(mean.abs()) - db(peak(w)) < -60.0, "DC {:.1} dB below the peak", db(mean.abs()) - db(peak(w)));
}

#[test]
fn a_detuned_one_to_one_pair_keeps_its_sub_audio_beat_down() {
    // detuning a 1:1 pair turns its 0 Hz sideband into a slow wobble below hearing
    let mut s = pair(0.4);
    set(&mut s, "ratio2", ratio(1.0));
    set(&mut s, "fine2", 3.0);
    let out = play(&s, 57, 4.0);
    let w = &out[secs(1.0)..secs(1.0) + 131_072];
    let low = band_peak(w, 0.0, 25.0);
    let top = band_peak(w, 100.0, 2_000.0);
    assert!(db(low) - db(top) < -40.0, "{:.1} dB below 25 Hz", db(low) - db(top));
}

#[test]
fn high_notes_keep_their_aliases_down() {
    // the default patch on note 84: every ratio is whole, so anything below f0 is an alias
    let out = play(&opal(), 84, 1.0);
    let w = &out[secs(0.1)..secs(0.1) + 32_768];
    let f = note_hz(84.0);
    let alias = band_peak(w, 30.0, 0.9 * f);
    let top = band_peak(w, 0.9 * f, 1.1 * f);
    assert!(db(alias) - db(top) < -50.0, "aliases {:.1} dB below the fundamental", db(top) - db(alias));
}

#[test]
fn fast_repeats_start_without_a_click() {
    let mut s = opal();
    s.parts[0].amp = Adsr { attack: 0.003, decay: 0.1, sustain: 1.0, release: 0.01 };
    set(&mut s, "level2", 0.8);
    let mut events = Vec::new();
    for k in 0..16u32 {
        events.push(on(k * 2400, 60, 1.0));
        events.push(off(k * 2400 + 1800, 60));
    }
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 1.0);
    // a bright FM tone has big steps of its own: the note starts add none beyond them
    let held = play(&s, 60, 0.5);
    let steady = max_step(&held[secs(0.1)..]);
    assert!(max_step(&out) < 1.1 * steady + 0.02, "max step {:.3}, the held tone's {steady:.3}", max_step(&out));
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = opal();
            s.parts[0].macros[i] = norm;
            let out = play(&s, 60, 0.5);
            assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}", spec.id);
            assert!(peak(&out) < 2.0, "{} at {norm}: peak {}", spec.id, peak(&out));
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    let out = play(&opal(), 48, 1.0);
    let p = db(peak(&out));
    assert!((-12.0..=0.0).contains(&p), "{p:.1} dBFS");
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &opal(), &[on(0, 48, 1.0), off(secs(0.5) as u32, 48)], 1.2);
    assert!(db(peak(&out[secs(0.75)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.75)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    // a released note followed by long silence: render time stays well under real time
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &opal(), &[on(0, 48, 1.0), off(secs(0.2) as u32, 48)], 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}
