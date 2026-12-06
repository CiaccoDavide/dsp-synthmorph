//! Haze, by ear: at Bandwidth 0 it is pure sine partials on the note; the bands are as
//! wide as Bandwidth says and fill in at 1; the move from tone to noise keeps its
//! loudness; Tilt and Focus shape the partials; Onset haze breathes then clears; Width
//! makes the sides independent; nothing folds back below the note; a Bandwidth jump
//! doesn't click; and nothing in the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::haze::{Haze, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Haze.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// One voice in 32-sample calls; from `switch` seconds on, `then` replaces `set`.
fn run_switch(set: &[(&str, f32)], then: &[(&str, f32)], switch: f32, note: f32, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut e = Haze::default();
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

/// A Welch power spectrum: Hann windows of 8192 with half overlap, averaged. Bin k is
/// k × SR / 8192 Hz.
fn welch(x: &[f32]) -> Vec<f32> {
    const N: usize = 8192;
    let mut acc = vec![0.0f32; N / 2 + 1];
    let mut count = 0;
    let mut at = 0;
    while at + N <= x.len() {
        let w: Vec<f32> = (0..N).map(|i| x[at + i] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())).collect();
        let (s, _) = spectrum_raw(&w);
        for (a, v) in acc.iter_mut().zip(s) {
            *a += v * v;
        }
        count += 1;
        at += N / 2;
    }
    acc.iter().map(|a| a / count as f32).collect()
}

/// The plain (unwindowed) FFT amplitudes of `x`.
fn spectrum_raw(x: &[f32]) -> (Vec<f32>, usize) {
    use realfft::RealFftPlanner;
    let n = x.len();
    let mut planner = RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let mut input = x.to_vec();
    let mut out = fft.make_output_vec();
    fft.process(&mut input, &mut out).unwrap();
    (out.iter().map(|c| c.norm()).collect(), n)
}

fn bin(hz: f32) -> usize {
    (hz * 8192.0 / SR).round() as usize
}

#[test]
fn one_partial_sounds_at_the_note() {
    let (l, _) = run(&[("bandwidth", 0.0), ("partials", 1.0)], 69.0, 1.0);
    let hz = peak_hz(&l[secs(0.2)..]);
    assert!((1200.0 * (hz / 440.0).log2()).abs() < 1.0, "{hz:.2} Hz");
}

#[test]
fn at_bandwidth_0_the_partials_are_pure() {
    let (l, _) = run(&[("bandwidth", 0.0), ("partials", 16.0)], 57.0, 2.0);
    let w = &l[secs(0.3)..];
    let gap = db(partial(w, 4.0 * 220.0)) - db(partial(w, 4.5 * 220.0));
    assert!(gap >= 60.0, "{gap:.1} dB between partial 4 and halfway to 5");
}

#[test]
fn a_band_is_as_wide_as_bandwidth_says() {
    // Bandwidth 0.8: noise only, w = 0.25 f0 = 55 Hz on 220
    let (l, _) = run(&[("bandwidth", 0.8), ("partials", 8.0), ("tilt", 0.0)], 57.0, 4.5);
    let p = welch(&l[secs(0.3)..]);
    // smooth over 5 bins (29 Hz would blur it; 5 bins are 29 Hz, so smooth over 3)
    let s: Vec<f32> = (0..p.len()).map(|k| if k == 0 || k + 1 >= p.len() { p[k] } else { (p[k - 1] + p[k] + p[k + 1]) / 3.0 }).collect();
    let c = bin(880.0);
    let top = s[c - 4..=c + 4].iter().fold(0.0f32, |m, &v| m.max(v));
    let mut lo = c;
    while s[lo] > 0.5 * top {
        lo -= 1;
    }
    let mut hi = c;
    while s[hi] > 0.5 * top {
        hi += 1;
    }
    let width = (hi - lo) as f32 * SR / 8192.0;
    assert!((width / 55.0 - 1.0).abs() < 0.2, "a −3 dB width of {width:.1} Hz");
}

/// Harmonic peaks against the valleys halfway between them, averaged in dB, 200 Hz–4 kHz.
fn peak_to_valley(x: &[f32], f0: f32) -> f32 {
    let p = welch(x);
    let mut sum = 0.0;
    let mut count = 0.0;
    let mut k = (200.0 / f0).ceil();
    while (k + 1.0) * f0 < 4000.0 {
        let peak = p[bin(k * f0)];
        let valley = p[bin((k + 0.5) * f0)];
        sum += 10.0 * (peak / valley.max(1e-30)).log10();
        count += 1.0;
        k += 1.0;
    }
    sum / count
}

#[test]
fn at_bandwidth_1_the_spectrum_fills_in() {
    let (wide, _) = run(&[("bandwidth", 1.0), ("partials", 32.0), ("tilt", 0.0)], 57.0, 4.5);
    let (pure, _) = run(&[("bandwidth", 0.0), ("partials", 32.0), ("tilt", 0.0)], 57.0, 4.5);
    let w = peak_to_valley(&wide[secs(0.3)..], 220.0);
    let p = peak_to_valley(&pure[secs(0.3)..], 220.0);
    assert!(w < 4.0, "Bandwidth 1: {w:.1} dB peak to valley");
    assert!(p > 60.0, "Bandwidth 0: {p:.1} dB peak to valley");
}

#[test]
fn tone_to_noise_keeps_its_loudness() {
    // a narrow band's level over 2 s varies (it holds only a few independent cycles of
    // its envelope), so average the power over five notes, each with its own noise
    let level = |b: f32| {
        let notes = [55.0, 57.0, 59.0, 60.0, 62.0];
        let power: f32 = notes.iter().map(|&k| rms(&run(&[("bandwidth", b), ("partials", 16.0), ("tilt", 1.0)], k, 2.5).0[secs(0.5)..]).powi(2)).sum();
        10.0 * (power / notes.len() as f32).log10()
    };
    let base = level(0.0);
    for b in [0.3, 0.6, 1.0] {
        let d = level(b) - base;
        assert!(d.abs() < 1.5, "Bandwidth {b}: {d:.2} dB from Bandwidth 0");
    }
}

#[test]
fn tilt_sets_the_slope() {
    // f0 is 150 bins of a 65 536-point FFT, so every harmonic lands on a bin
    let f0 = 150.0 * SR / 65_536.0;
    let note = 69.0 + 12.0 * (f0 / 440.0).log2();
    let (l, _) = run(&[("bandwidth", 0.0), ("partials", 16.0), ("tilt", 1.0)], note, 2.0);
    let w = &l[secs(0.3)..secs(0.3) + 65_536];
    let p1 = db(partial(w, f0));
    for k in [2.0f32, 4.0, 8.0] {
        let d = db(partial(w, k * f0)) - p1 + 20.0 * k.log10();
        assert!(d.abs() < 0.5, "partial {k}: {d:.2} dB off −20 log k");
    }
}

#[test]
fn focus_brings_a_partial_out_of_the_haze() {
    let set = [("bandwidth", 0.5), ("partials", 16.0), ("focusat", 5.0), ("focuswidth", 1.0), ("tilt", 0.0)];
    let (on, _) = run(&[set.as_slice(), &[("focusamt", 1.0)]].concat(), 69.0, 3.0);
    let (off, _) = run(&[set.as_slice(), &[("focusamt", 0.0)]].concat(), 69.0, 3.0);
    let w = &on[secs(0.3)..];
    let p5 = db(partial(w, 5.0 * 440.0));
    for k in [2.0, 10.0] {
        assert!(p5 - db(partial(w, k * 440.0)) >= 20.0, "partial 5 only {:.1} dB over partial {k}", p5 - db(partial(w, k * 440.0)));
    }
    let skirt = |x: &[f32]| {
        let (s, n) = spectrum(&x[secs(0.3)..secs(0.3) + 65_536]);
        let at = |hz: f32| s[(hz * n as f32 / SR).round() as usize];
        db(at(2200.0)) - db(at(2200.0 + 0.02 * 440.0))
    };
    let (a, b) = (skirt(&on), skirt(&off));
    assert!(a - b >= 25.0, "peak to skirt: {a:.1} dB focused, {b:.1} dB not");
}

#[test]
fn onset_haze_breathes_then_clears() {
    let (l, _) = run(&[("bandwidth", 0.0), ("onset", 1.0), ("settle", 0.2), ("partials", 8.0)], 57.0, 1.2);
    let between = |at: usize| {
        let (s, n) = spectrum(&l[at..at + 2048]);
        (1..8).map(|k| s[((k as f32 + 0.5) * 220.0 * n as f32 / SR).round() as usize].powi(2)).sum::<f32>()
    };
    let gap = 10.0 * (between(0) / between(secs(1.0)).max(1e-30)).log10();
    assert!(gap >= 30.0, "only {gap:.1} dB more between the harmonics at the start");
}

#[test]
fn width_makes_the_sides_independent() {
    let (l, r) = run(&[("width", 0.0), ("bandwidth", 0.6)], 57.0, 1.0);
    assert_eq!(l, r);
    let (l, r) = run(&[("width", 1.0), ("bandwidth", 1.0)], 57.0, 2.0);
    let (a, b) = (&l[secs(0.1)..], &r[secs(0.1)..]);
    let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
    for (&x, &y) in a.iter().zip(b) {
        ab += x as f64 * y as f64;
        aa += x as f64 * x as f64;
        bb += y as f64 * y as f64;
    }
    let c = ab / (aa * bb).sqrt();
    assert!(c.abs() < 0.3, "correlation {c:.2}");
}

#[test]
fn nothing_folds_back_below_the_note() {
    // the partials that would pass 0.45 × the sample rate are left out, so 32 partials put
    // nothing below the note that the fundamental's own band doesn't
    let f0 = note_hz(100.0);
    let below = |p: f32| {
        let (l, _) = run(&[("bandwidth", 0.5), ("partials", p), ("tilt", 0.0)], 100.0, 4.0);
        let w = welch(&l[secs(0.3)..]);
        let top = w.iter().fold(0.0f32, |m, &v| m.max(v));
        let low: f32 = w[bin(40.0)..bin(0.5 * f0)].iter().sum();
        10.0 * (low / top).log10()
    };
    let (one, all) = (below(1.0), below(32.0));
    assert!(all - one < 1.0, "32 partials: {all:.1} dB below f0 / 2, one partial: {one:.1} dB");
}

#[test]
fn a_bandwidth_jump_does_not_click() {
    let base = [("partials", 1.0), ("width", 0.0)];
    let steady = |b: f32| max_step(&run(&[base.as_slice(), &[("bandwidth", b)]].concat(), 57.0, 1.0).0[secs(0.3)..]);
    let calm = steady(0.0).max(steady(1.0));
    for (from, to) in [(0.0, 1.0), (1.0, 0.0)] {
        let (l, _) = run_switch(&[base.as_slice(), &[("bandwidth", from)]].concat(), &[base.as_slice(), &[("bandwidth", to)]].concat(), 0.5, 57.0, 1.5);
        let jump = max_step(&l[secs(0.45)..]);
        assert!(jump < 2.0 * calm, "{from} to {to}: a step of {jump:.4} (steady {calm:.4})");
        assert!(peak(&l[secs(0.5)..]) < 1.0);
    }
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Haze;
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
    let x = play(&s(&[]), &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1000..1004].iter().any(|&v| v != 0.0));
    assert!(max_step(&x[990..1040]) < 0.1, "{:.3}", max_step(&x[990..1040]));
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
            let mut st = s(&[]);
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
    let st = s(&[("onset", 0.6), ("focusamt", 0.5)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn silence_after_a_note_costs_nothing() {
    let t = std::time::Instant::now();
    play(&s(&[]), &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}

#[test]
fn sixteen_voices_of_32_bands_take_little_of_a_core() {
    let st = s(&[("partials", 32.0), ("width", 1.0)]);
    let ev: Vec<_> = (0..16u8).map(|k| on(0, 36 + 2 * k, 0.7)).collect();
    let mut st = st;
    st.parts[0].voices = 16;
    let t = std::time::Instant::now();
    play(&st, &ev, 10.0);
    let share = t.elapsed().as_secs_f32() / 10.0 * 100.0;
    // generous here (tests run in parallel); the real figure is in the perf table
    assert!(share < 40.0, "{share:.1} % of a core");
}
