//! Spiral, by ear: the note is the lowest partial on every series; each series puts its
//! partials where its definition says; Morph and Fold move them as they should; Tilt and
//! Decay shape them; nothing folds back below the note; a Morph jump doesn't click;
//! Shimmer detunes left and right apart; and nothing in the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::spiral::{Spiral, INFO, TABLES};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Spiral.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

fn run_switch(set: &[(&str, f32)], then: &[(&str, f32)], switch: f32, note: f32, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut e = Spiral::default();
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

fn cents(a: f32, b: f32) -> f32 {
    1200.0 * (a / b).log2()
}

/// The strongest frequency within ±3 % of `hz`, interpolated.
fn peak_near(x: &[f32], hz: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |f: f32| (f * n as f32 / SR).round() as usize;
    let (lo, hi) = (bin(hz * 0.97), bin(hz * 1.03));
    let k = (lo..=hi).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap_or(lo);
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    (k as f32 + d) * SR / n as f32
}

#[test]
fn the_tables_are_their_series() {
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let mut primes = vec![1u32];
    let mut n = 2;
    while primes.len() < 32 {
        if (2..n).take_while(|d| d * d <= n).all(|d| n % d != 0) {
            primes.push(n);
        }
        n += 1;
    }
    let mut fib = vec![1u64, 2];
    while fib.len() < 32 {
        fib.push(fib[fib.len() - 1] + fib[fib.len() - 2]);
    }
    for k in 0..32 {
        let close = |a: f32, b: f64| ((a as f64) / b - 1.0).abs() < 1e-6;
        assert!(close(TABLES[0][k], (k + 1) as f64));
        assert!(close(TABLES[1][k], primes[k] as f64));
        assert!(close(TABLES[2][k], fib[k] as f64));
        assert!(close(TABLES[3][k], phi.powf(k as f64 / 2.0)), "golden {k}");
        assert!(close(TABLES[4][k], ((k + 1) as f64).sqrt()), "root {k}");
    }
}

#[test]
fn one_partial_sounds_at_the_note_on_every_series() {
    for series in 0..5 {
        let (l, _) = run(&[("seriesa", series as f32), ("count", 1.0)], 69.0, 1.0);
        let hz = peak_hz(&l[secs(0.2)..]);
        assert!(cents(hz, 440.0).abs() < 1.0, "series {series}: {hz:.2} Hz");
    }
}

#[test]
fn each_series_puts_its_partials_where_it_says() {
    let f0 = note_hz(45.0);
    let check = |series: f32, at: &[f32]| {
        let (l, _) = run(&[("seriesa", series), ("count", 16.0), ("tilt", 0.5)], 45.0, 2.0);
        let w = &l[secs(0.3)..];
        for &ratio in at {
            let hz = peak_near(w, ratio * f0);
            assert!(cents(hz, ratio * f0).abs() < 2.0, "series {series}: {hz:.2} Hz for {ratio} f0");
        }
        l
    };
    check(0.0, &[6.0]);
    let prime = check(1.0, &[5.0, 11.0]);
    let w = &prime[secs(0.3)..];
    assert!(db(partial(w, 4.0 * f0)) < db(partial(w, 5.0 * f0)) - 60.0, "Prime has a partial at 4 f0");
    check(2.0, &[8.0]);
    check(3.0, &[1.618_034]);
    check(4.0, &[std::f32::consts::SQRT_2, 3.0]);
}

#[test]
fn morph_slides_partials_in_log_frequency() {
    let (l, _) = run(&[("seriesa", 0.0), ("seriesb", 4.0), ("morph", 0.5), ("count", 2.0), ("tilt", 0.0)], 45.0, 2.0);
    let want = (2.0f32 * 2f32.sqrt()).sqrt() * note_hz(45.0);
    let hz = peak_near(&l[secs(0.3)..], want);
    assert!(cents(hz, want).abs() < 2.0, "{hz:.2} Hz for {want:.2}");
}

#[test]
fn fold_drops_partials_into_an_octave() {
    let f0 = note_hz(45.0);
    let (l, _) = run(&[("seriesa", 1.0), ("fold", 1.0), ("count", 16.0), ("tilt", 0.3)], 45.0, 2.0);
    let w = &l[secs(0.3)..];
    let hz = peak_near(w, 1.25 * f0);
    assert!(cents(hz, 1.25 * f0).abs() < 2.0, "{hz:.2} Hz for 1.25 f0");
    let top = db(peak_near_level(w, f0));
    // from 2.05 f0: the window's main lobe around the partial at 2 f0 reaches past 2.02 f0
    let above = band_peak(w, 2.05 * f0, 20.0 * f0);
    assert!(db(above) < top - 60.0, "{:.1} dB above 2 f0", db(above) - top);
}

fn peak_near_level(x: &[f32], hz: f32) -> f32 {
    partial(x, hz)
}

#[test]
fn tilt_sets_the_slope() {
    let f0 = 150.0 * SR / 65_536.0;
    let note = 69.0 + 12.0 * (f0 / 440.0).log2();
    let (l, _) = run(&[("seriesa", 0.0), ("count", 16.0), ("tilt", 1.0)], note, 2.0);
    let w = &l[secs(0.3)..secs(0.3) + 65_536];
    let p1 = db(partial(w, f0));
    for k in [2.0f32, 4.0, 8.0] {
        let d = db(partial(w, k * f0)) - p1 + 20.0 * k.log10();
        assert!(d.abs() < 0.5, "partial {k}: {d:.2} dB off −20 log k");
    }
}

/// How long partial `ratio` takes to fall 60 dB, from its level at two times.
fn t60(x: &[f32], hz: f32, t1: f32, t2: f32) -> f32 {
    let at = |t: f32| db(partial(&x[secs(t)..secs(t) + 16_384], hz));
    60.0 * (t2 - t1) / (at(t1) - at(t2))
}

#[test]
fn decay_sets_how_long_each_partial_rings() {
    let f0 = note_hz(45.0);
    let (l, _) = run(&[("seriesa", 0.0), ("count", 4.0), ("tilt", 0.0), ("decay", 2.0), ("decaytilt", 0.0)], 45.0, 2.5);
    let t = t60(&l, f0, 0.2, 1.2);
    assert!((t / 2.0 - 1.0).abs() < 0.1, "partial 1: T60 {t:.2} s");
    let (l, _) = run(&[("seriesa", 0.0), ("count", 4.0), ("tilt", 0.0), ("decay", 2.0), ("decaytilt", 1.0)], 45.0, 1.0);
    let t = t60(&l, 4.0 * f0, 0.05, 0.35);
    assert!((t / 0.5 - 1.0).abs() < 0.1, "partial 4: T60 {t:.2} s");
}

#[test]
fn nothing_folds_back_below_the_note() {
    let (l, _) = run(&[("seriesa", 4.0), ("count", 32.0), ("tilt", 0.0)], 100.0, 2.0);
    let f0 = note_hz(100.0);
    let w = &l[secs(0.3)..];
    let top = db(partial(w, f0));
    let below = band_peak(w, 40.0, 0.95 * f0);
    assert!(db(below) < top - 90.0, "{:.1} dB below the note", db(below) - top);
}

#[test]
fn a_morph_jump_does_not_click() {
    let base = [("seriesa", 0.0), ("seriesb", 3.0), ("count", 16.0)];
    let steady = |m: f32| max_step(&run(&[base.as_slice(), &[("morph", m)]].concat(), 57.0, 1.0).0[secs(0.3)..]);
    let calm = steady(0.0).max(steady(1.0));
    for (from, to) in [(0.0, 1.0), (1.0, 0.0)] {
        let (l, _) = run_switch(&[base.as_slice(), &[("morph", from)]].concat(), &[base.as_slice(), &[("morph", to)]].concat(), 0.5, 57.0, 1.0);
        let jump = max_step(&l[secs(0.45)..secs(0.55)]);
        assert!(jump < 1.2 * calm, "{from} to {to}: {jump:.4} (steady {calm:.4})");
    }
}

#[test]
fn shimmer_detunes_left_and_right_apart() {
    let (l, r) = run(&[("shimmer", 0.0), ("spread", 0.0)], 57.0, 1.0);
    assert_eq!(l, r);
    let (l, r) = run(&[("shimmer", 10.0), ("count", 1.0)], 57.0, 3.0);
    let (a, b) = (peak_hz(&l[secs(0.2)..]), peak_hz(&r[secs(0.2)..]));
    let apart = cents(a, b).abs();
    assert!(apart > 0.5 && apart <= 20.0, "{apart:.2} cents apart");
    let f0 = note_hz(57.0);
    assert!((cents(a, f0) + cents(b, f0)).abs() < 0.5, "not opposite: {:.2} and {:.2}", cents(a, f0), cents(b, f0));
    let (l2, _) = run(&[("shimmer", 10.0), ("count", 1.0)], 57.0, 3.0);
    assert_eq!(l, l2);
}

#[test]
fn spread_sends_odd_partials_left() {
    let (l, r) = run(&[("seriesa", 0.0), ("spread", 1.0), ("count", 4.0), ("tilt", 0.0)], 45.0, 2.0);
    let f0 = note_hz(45.0);
    let (wl, wr) = (&l[secs(0.3)..], &r[secs(0.3)..]);
    assert!(db(partial(wl, f0)) > db(partial(wr, f0)) + 40.0);
    assert!(db(partial(wr, 2.0 * f0)) > db(partial(wl, 2.0 * f0)) + 40.0);
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Spiral;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

#[test]
fn a_note_starts_on_its_sample_without_a_click() {
    let x = play(&s(&[("count", 32.0), ("tilt", 0.0)]), &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1000..1004].iter().any(|&v| v != 0.0));
    // the attack steps no more than the steady sound does
    let steady = max_step(&x[secs(0.05)..]);
    assert!(max_step(&x[995..1100]) < 1.1 * steady, "{:.3} against {steady:.3}", max_step(&x[995..1100]));
}

#[test]
fn a_released_note_falls_silent() {
    let x = play(&s(&[]), &[on(0, 57, 1.0), off(secs(0.5) as u32, 57)], 1.2);
    let tail = &x[secs(0.5 + 0.3 + 0.05)..];
    assert!(db(peak(tail)) < -80.0, "{:.1} dB", db(peak(tail)));
}

#[test]
fn every_macro_at_its_extremes_stays_bounded_on_every_pair() {
    for a in 0..5 {
        for b in 0..5 {
            for (i, spec) in INFO.macros.iter().enumerate().skip(2) {
                for v in [0.0, 1.0] {
                    let mut st = s(&[("seriesa", a as f32), ("seriesb", b as f32)]);
                    st.parts[0].macros[i] = v;
                    for note in [0u8, 127] {
                        let x = play(&st, &[on(0, note, 1.0)], 1.0);
                        assert!(x.iter().all(|v| v.is_finite()), "{a}/{b}: {} at {v}, note {note}", spec.id);
                        assert!(peak(&x) < 1.0, "{a}/{b}: {} at {v}, note {note}: peak {:.2}", spec.id, peak(&x));
                    }
                }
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
    let st = s(&[("shimmer", 6.0), ("spread", 0.5), ("decay", 3.0)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn silence_after_a_note_costs_nothing() {
    let t = std::time::Instant::now();
    play(&s(&[]), &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}
