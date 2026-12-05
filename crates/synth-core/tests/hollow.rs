//! The Hollow (modal objects) engine, heard from outside: the pitch, the mode ratios of
//! wood, metal and the morph between, metal's high modes ringing longer, Size, the
//! centre cancelling every second mode, a bow that sustains (and stays stable), a
//! Material jump without a click, Release damp, and voices that free themselves.

mod common;
use common::*;
use synth_core::engines::hollow::INFO;
use synth_core::engines::hollow_modes::mode;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

const STRIKE: f32 = 0.0;
const BOW: f32 = 1.0;
const BLOW: f32 = 2.0;

/// Part 1 on Hollow; the amp envelope holds and a long release lets the engine end notes.
fn hollow() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Hollow;
    p.macros = EngineKind::Hollow.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 30.0 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn with(pairs: &[(&str, f32)]) -> Settings {
    let mut s = hollow();
    for &(id, v) in pairs {
        set(&mut s, id, v);
    }
    s
}

fn play(s: &Settings, note: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, velocity)], seconds)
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

/// A partial's ring time (to -60 dB) from its level in 4096-sample windows at `t0` and `t1`.
fn t60(x: &[f32], hz: f32, t0: f32, t1: f32) -> f32 {
    let level = |t: f32| db(partial(&x[secs(t)..secs(t) + 4096], hz));
    60.0 * (t1 - t0) / (level(t0) - level(t1))
}

/// The level in dB of 10 ms frames.
fn envelope(x: &[f32]) -> Vec<f32> {
    x.chunks(secs(0.01)).map(|c| db(rms(c))).collect()
}

#[test]
fn a_struck_wooden_note_sounds_at_its_pitch() {
    let out = play(&with(&[("material", 0.0)]), 57, 0.8, 1.0);
    let hz = peak_in(&out[secs(0.1)..secs(0.1) + 16_384], 200.0, 240.0);
    assert!(cents(hz, 220.0).abs() < 2.0, "{hz:.2} Hz");
}

#[test]
fn wood_metal_and_the_morph_put_the_modes_where_the_tables_say() {
    let f0 = note_hz(48.0);
    let found = |material: f32, k: usize, from: f32, len: usize| {
        let out = play(&with(&[("material", material), ("position", 0.1)]), 48, 0.8, from + 0.8);
        let want = f0 * mode(material, k).ratio;
        (peak_in(&out[secs(from)..secs(from) + len], 0.985 * want, 1.015 * want), want)
    };
    // wood: the 2nd mode of a free bar
    let (got, want) = found(0.0, 1, 0.01, 8192);
    assert!((want / f0 - 2.757).abs() < 0.01, "the wood table's 2nd mode");
    assert!((got / want - 1.0).abs() < 0.01, "wood: the 2nd mode at {got:.1} Hz, want {want:.1}");
    // metal: its 2nd and 3rd modes (the 3rd beside a 4th 1.2 % above: a long window)
    for k in [1, 2] {
        let (got, want) = found(1.0, k, 0.1, 32_768);
        assert!((got / want - 1.0).abs() < 0.01, "metal: mode {} at {got:.1} Hz, want {want:.1}", k + 1);
    }
    // a quarter of the way (wood to glass): between them
    let (got, _) = found(0.25, 1, 0.01, 8192);
    let (wood, glass) = (f0 * mode(0.0, 1).ratio, f0 * mode(0.5, 1).ratio);
    assert!(got < 0.97 * wood && got > 1.03 * glass, "at 0.25 the 2nd mode is {got:.1} Hz, between {glass:.1} and {wood:.1}");
}

#[test]
fn metal_rings_its_high_modes_far_longer_than_wood() {
    let f0 = note_hz(48.0);
    // each mode's ring time against the fundamental's
    let relative = |material: f32, (t0, t1): (f32, f32)| {
        let out = play(&with(&[("material", material), ("position", 0.1)]), 48, 0.8, t1 + 0.2);
        let high = f0 * mode(material, 1).ratio;
        t60(&out, high, t0, t1) / t60(&out, f0, t0, t1)
    };
    let (wood, metal) = (relative(0.0, (0.03, 0.2)), relative(1.0, (0.2, 1.5)));
    assert!(metal >= 3.0 * wood, "the 2nd mode rings {wood:.2} of the fundamental on wood, {metal:.2} on metal");
}

#[test]
fn a_big_object_rings_at_least_three_times_longer_than_a_small_one() {
    let f0 = note_hz(57.0);
    let ring = |size: f32| t60(&play(&with(&[("size", size)]), 57, 0.8, 1.6), f0, 0.1, 1.2);
    let (small, big) = (ring(0.0), ring(1.0));
    assert!(big >= 3.0 * small, "the fundamental rings {small:.2} s small, {big:.2} s big");
}

#[test]
fn striking_the_centre_cancels_every_second_mode() {
    let f0 = note_hz(48.0);
    let level = |position: f32, k: usize| {
        let out = play(&with(&[("material", 0.5), ("position", position)]), 48, 0.8, 0.4);
        db(partial(&out[secs(0.01)..secs(0.01) + 8192], f0 * mode(0.5, k).ratio))
    };
    for k in [1, 3] {
        let (edge, centre) = (level(0.1, k), level(0.5, k));
        assert!(edge - centre >= 20.0, "mode {}: {edge:.1} dB at 0.1, {centre:.1} dB at the centre", k + 1);
    }
    // and the fundamental stays
    assert!((level(0.1, 0) - level(0.5, 0)).abs() < 3.0);
}

#[test]
fn a_held_bow_sustains_where_a_strike_dies_away() {
    let tail = |exciter: f32| {
        let e = envelope(&play(&with(&[("exciter", exciter)]), 57, 0.8, 3.2));
        let top = e.iter().cloned().fold(f32::MIN, f32::max);
        top - e[300]
    };
    let (bow, strike) = (tail(BOW), tail(STRIKE));
    assert!(bow < 20.0, "the bow is {bow:.1} dB under its peak after 3 s");
    assert!(strike > 30.0, "the strike is only {strike:.1} dB down after 3 s");
}

#[test]
fn a_bowed_or_blown_note_sounds_at_its_pitch() {
    for exciter in [BOW, BLOW] {
        for material in [0.0, 0.5, 1.0] {
            let out = play(&with(&[("exciter", exciter), ("material", material)]), 57, 0.8, 2.0);
            let w = &out[secs(1.0)..secs(1.0) + 32_768];
            let hz = peak_hz(w);
            // a bow pulls the pitch a little flat, more so pressed hard on wood
            assert!(cents(hz, 220.0).abs() < 10.0, "exciter {exciter}, material {material}: the strongest partial is {hz:.1} Hz");
        }
    }
}

#[test]
fn more_bow_pressure_is_brighter() {
    for material in [0.0, 0.5, 1.0] {
        let highs = |pressure: f32| {
            let out = play(&with(&[("exciter", BOW), ("material", material), ("pressure", pressure)]), 57, 0.8, 2.0);
            let w = &out[secs(1.0)..secs(1.0) + 32_768];
            db(band_peak(w, 1500.0, 8000.0)) - db(partial(w, 220.0))
        };
        let (light, hard) = (highs(0.0), highs(1.0));
        assert!(hard - light >= 15.0, "material {material}: the highs come up only {:.1} dB", hard - light);
    }
}

#[test]
fn a_hard_bow_stays_finite_and_under_0_dbfs_on_every_material() {
    for material in [0.0, 0.25, 0.5, 0.75, 1.0] {
        for note in [36u8, 60, 84] {
            let out = play(&with(&[("exciter", BOW), ("pressure", 1.0), ("material", material), ("decay", 10.0)]), note, 1.0, 10.0);
            assert!(out.iter().all(|x| x.is_finite()), "material {material}, note {note}");
            assert!(peak(&out) < 1.0, "material {material}, note {note}: peak {}", peak(&out));
        }
    }
}

#[test]
fn a_full_material_jump_does_not_click() {
    for exciter in [STRIKE, BOW] {
        let (a, b) = (with(&[("exciter", exciter), ("material", 0.0), ("decay", 4.0)]), with(&[("exciter", exciter), ("material", 1.0), ("decay", 4.0)]));
        let mut synth = Synth::new(SR, BLOCK);
        let mut out = render(&mut synth, &a, &[on(0, 57, 0.8)], 0.5);
        out.extend(render(&mut synth, &b, &[], 0.3));
        let steady = max_step(&out[secs(0.4)..secs(0.49)]).max(max_step(&out[secs(0.52)..secs(0.7)]));
        let jump = max_step(&out[secs(0.49)..secs(0.52)]);
        assert!(jump < 1.1 * steady + 0.02, "exciter {exciter}: a step of {jump:.3} at the jump, {steady:.3} around it");
    }
}

#[test]
fn release_damp_stops_the_ringing_or_lets_it_be() {
    let after = |damp: f32| {
        let s = with(&[("damp", damp), ("material", 1.0)]);
        let mut synth = Synth::new(SR, BLOCK);
        let e = envelope(&render(&mut synth, &s, &[on(0, 60, 0.8), off(secs(0.5) as u32, 60)], 0.9));
        (e[49], e[80])
    };
    let (held, later) = after(1.0);
    assert!(held - later >= 60.0, "Release damp 1: only {:.1} dB down 300 ms after key-up", held - later);
    let (held, later) = after(0.0);
    assert!(held - later < 6.0, "Release damp 0: {:.1} dB lost in 300 ms", held - later);
}

#[test]
fn a_damped_note_frees_its_voice() {
    let s = with(&[("damp", 1.0)]);
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 60, 0.8), off(secs(0.2) as u32, 60)], 0.3);
    assert_eq!(synth.active_voices(0), 1);
    render(&mut synth, &s, &[], 1.5);
    assert_eq!(synth.active_voices(0), 0, "the note is silent but holds its voice (the part's release is 30 s)");
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            for exciter in [STRIKE, BOW, BLOW] {
                let mut s = with(&[("exciter", exciter)]);
                s.parts[0].macros[i] = norm;
                for note in [24u8, 60, 108] {
                    let out = play(&s, note, 1.0, 0.5);
                    assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, exciter {exciter}, note {note}", spec.id);
                    assert!(peak(&out) < 1.0, "{} at {norm}, exciter {exciter}, note {note}: peak {}", spec.id, peak(&out));
                }
            }
        }
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for exciter in [STRIKE, BOW, BLOW] {
        for material in [0.0, 0.5, 1.0] {
            let p = db(peak(&play(&with(&[("exciter", exciter), ("material", material)]), 60, 1.0, 1.5)));
            assert!((-12.0..=0.0).contains(&p), "exciter {exciter}, material {material}: {p:.1} dBFS");
        }
    }
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let s = with(&[("damp", 1.0)]);
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), off(secs(0.2) as u32, 57)], 5.0);
    assert!(out[secs(1.5)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}
