//! Drip, by ear: a drop lands on the note, starts on the note's first sample without a
//! click, and rises in pitch, centred at its half-life; small drops die faster by the
//! model's ratio; drops fall as often and as regularly as Rate and Regular say, at any
//! sample rate; their pitches spread and snap as Pitches says; the pool rings as long as
//! Pool says; a brook is about as loud as a drip; no drop falls after release; Width
//! spreads them; a hard note splashes; and nothing in the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::drip::{drop_pitch, Drip, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Drip.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

/// One clean drop and nothing else.
const ONE: &[(&str, f32)] = &[("rate", 0.5), ("regular", 1.0), ("spread", 0.0), ("pool", 0.0), ("splash", 0.0), ("width", 0.0), ("tone", 16_000.0)];

fn with(base: &[(&str, f32)], more: &[(&str, f32)]) -> Vec<(&'static str, f32)> {
    base.iter().chain(more).map(|&(k, x)| (INFO.macros[index(k)].id, x)).collect()
}

struct Run {
    l: Vec<f32>,
    r: Vec<f32>,
    /// (sample in the note, heard Hz)
    drops: Vec<(u64, f32)>,
}

fn run_at(set: &[(&str, f32)], note: f32, velocity: f32, seconds: f32, sr: f32, release: Option<f32>) -> Run {
    let mut e = Drip::default();
    e.reset(sr, 256);
    let c = VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity, played_velocity: velocity, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: sr, sustain: false, soft: false };
    e.start(0, &c);
    let total = (seconds * sr) as usize;
    let (mut l, mut r) = (Vec::with_capacity(total), Vec::with_capacity(total));
    let mut held = true;
    while l.len() < total {
        if held && release.is_some_and(|t| l.len() as f32 >= t * sr) {
            e.release(0);
            held = false;
        }
        let (mut a, mut b) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut a, &mut b);
        l.extend_from_slice(&a);
        r.extend_from_slice(&b);
    }
    Run { l, r, drops: e.drops().iter().map(|&(_, t, hz)| (t, hz)).collect() }
}

fn run(set: &[(&str, f32)], note: f32, seconds: f32) -> Run {
    run_at(set, note, 0.5, seconds, SR, None)
}

/// The pitch between successive upward zero crossings: (time in s, Hz).
fn crossings(x: &[f32]) -> Vec<(f32, f32)> {
    let mut t = Vec::new();
    for i in 1..x.len() {
        if x[i - 1] < 0.0 && x[i] >= 0.0 {
            t.push((i - 1) as f32 + x[i - 1] / (x[i - 1] - x[i]));
        }
    }
    t.windows(2).map(|w| (0.5 * (w[0] + w[1]) / SR, SR / (w[1] - w[0]))).collect()
}

fn cents(a: f32, b: f32) -> f32 {
    1200.0 * (a / b).log2()
}

#[test]
fn one_drop_lands_on_the_note() {
    let x = run(&with(ONE, &[("chirp", 0.0), ("damp", 0.25)]), 69.0, 0.1);
    let hz = crossing_hz(&x.l[..secs(0.05)]);
    assert!(cents(hz, 440.0).abs() < 5.0, "{hz:.2} Hz");
}

#[test]
fn the_first_drop_starts_on_the_first_sample_without_a_click() {
    for note in [40.0f32, 69.0, 96.0] {
        let x = run(ONE, note, 0.1);
        assert_eq!(x.drops[0].0, 0);
        assert!(x.l[0].abs() < 0.05);
        // no step beyond the steady drop's own slope (0.8 × 2π f / sr) plus 0.05
        let slope = 0.8 * std::f32::consts::TAU * note_hz(note) / SR;
        assert!(max_step(&x.l[..9]) < slope + 0.05, "note {note}: {:.3}", max_step(&x.l[..9]));
        assert!(peak(&x.l[..secs(0.02)]) > 0.2, "note {note}: no drop");
    }
}

#[test]
fn a_drop_rises_and_is_heard_on_the_note_at_its_half_life() {
    let (damp, chirp) = (0.25, 1.0);
    let f0 = note_hz(57.0);
    let x = run(&with(ONE, &[("chirp", chirp), ("damp", damp)]), 57.0, 0.5);
    let (_, d) = drop_pitch(f0, chirp, damp);
    let half = std::f32::consts::LN_2 / d;
    let p = crossings(&x.l);
    let early: Vec<_> = p.iter().filter(|&&(t, _)| t > 0.003 && t < half).collect();
    assert!(early.len() > 3);
    for w in early.windows(2) {
        assert!(w[1].1 > w[0].1 - 0.5, "the pitch falls from {:.1} to {:.1} Hz", w[0].1, w[1].1);
    }
    let at = |time: f32| p.iter().min_by(|a, b| (a.0 - time).abs().total_cmp(&(b.0 - time).abs())).map_or(0.0, |q| q.1);
    assert!(cents(at(half), f0).abs() < 10.0, "{:.1} Hz at the half-life", at(half));
    assert!(at(3.0 * half) > 1.05 * p[0].1, "{:.1} Hz at 3 half-lives, {:.1} at the start", at(3.0 * half), p[0].1);
}

/// The drop's decay rate (per second), from its peaks a cycle wide at two times.
fn decay_rate(x: &[f32], hz: f32, t1: f32, t2: f32) -> f32 {
    let w = (SR / hz) as usize + 2;
    let a = |t: f32| peak(&x[secs(t)..secs(t) + w]);
    (a(t1) / a(t2)).ln() / (t2 - t1)
}

#[test]
fn small_drops_die_faster_by_the_models_ratio() {
    let set = with(ONE, &[("chirp", 0.0), ("damp", 0.5)]);
    let lo = run(&set, 60.0, 0.3);
    let hi = run(&set, 84.0, 0.3);
    let (_, d_lo) = drop_pitch(note_hz(60.0), 0.0, 0.5);
    let (_, d_hi) = drop_pitch(note_hz(84.0), 0.0, 0.5);
    let m_lo = decay_rate(&lo.l, note_hz(60.0), 0.005, 0.005 + 1.0 / d_lo);
    let m_hi = decay_rate(&hi.l, note_hz(84.0), 0.002, 0.002 + 1.0 / d_hi);
    assert!(m_hi > m_lo);
    let ratio = (m_hi / m_lo) / (d_hi / d_lo);
    assert!((ratio - 1.0).abs() < 0.15, "measured {:.2}, model {:.2}", m_hi / m_lo, d_hi / d_lo);
}

#[test]
fn drops_fall_as_often_as_rate_says() {
    let x = run(&[("rate", 50.0), ("regular", 0.0)], 60.0, 10.0);
    let n = x.drops.len() as f32;
    assert!((n - 500.0).abs() < 50.0, "{n} drops in 10 s");
}

#[test]
fn regular_1_is_a_steady_tap() {
    let x = run(&[("rate", 50.0), ("regular", 1.0)], 60.0, 2.0);
    assert!(x.drops.len() > 90);
    for w in x.drops.windows(2) {
        let gap = (w[1].0 - w[0].0) as i64;
        assert!((gap - 960).abs() <= 1, "an interval of {gap} samples");
    }
}

#[test]
fn the_rate_is_the_same_at_any_sample_rate() {
    let set = [("rate", 200.0), ("regular", 0.0)];
    let a = run_at(&set, 60.0, 0.5, 10.0, 44_100.0, None).drops.len() as f32;
    let b = run_at(&set, 60.0, 0.5, 10.0, 96_000.0, None).drops.len() as f32;
    assert!((a / b - 1.0).abs() < 0.1, "{a} drops at 44.1 kHz, {b} at 96 kHz");
}

fn drop_cents(x: &Run, f0: f32) -> Vec<f32> {
    x.drops.iter().skip(1).map(|&(_, hz)| cents(hz, f0)).collect()
}

#[test]
fn free_spreads_the_drops_by_spread() {
    let x = run(&[("rate", 150.0), ("spread", 600.0), ("pitches", 0.0)], 48.0, 10.0);
    let c = drop_cents(&x, note_hz(48.0));
    let mean = c.iter().sum::<f32>() / c.len() as f32;
    let sd = (c.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / c.len() as f32).sqrt();
    assert!(c.len() > 1000);
    assert!((sd / 600.0 - 1.0).abs() < 0.15, "a standard deviation of {sd:.0} cents");
}

#[test]
fn octaves_and_harmonics_snap_every_drop() {
    let f0 = note_hz(48.0);
    let oct = run(&[("rate", 100.0), ("spread", 1200.0), ("pitches", 2.0)], 48.0, 3.0);
    for c in drop_cents(&oct, f0) {
        assert!((c - (c / 1200.0).round() * 1200.0).abs() < 1.0, "{c:.1} cents");
    }
    let harm = run(&[("rate", 100.0), ("spread", 1200.0), ("pitches", 4.0)], 48.0, 3.0);
    let mut seen = [false; 9];
    for &(_, hz) in &harm.drops {
        let k = (hz / f0).round();
        assert!((1.0..=8.0).contains(&k) && cents(hz, k * f0).abs() < 1.0, "{hz:.2} Hz");
        seen[k as usize] = true;
    }
    assert!(seen[1] && seen[2] && seen[3], "the low harmonics all appear");
    let fifths = run(&[("rate", 100.0), ("spread", 1200.0), ("pitches", 3.0)], 48.0, 3.0);
    for c in drop_cents(&fifths, f0) {
        let r = c.rem_euclid(1200.0);
        assert!(r < 1.0 || (r - 702.0).abs() < 1.0 || r > 1199.0, "{c:.1} cents");
    }
    let note = run(&[("rate", 100.0), ("spread", 1200.0), ("pitches", 1.0)], 48.0, 1.0);
    assert!(drop_cents(&note, f0).iter().all(|c| c.abs() < 0.5));
}

#[test]
fn pool_sets_how_long_the_body_rings() {
    let level = |pool: f32, t: f32| {
        let x = run(&with(ONE, &[("pool", pool)]), 57.0, 1.5);
        db(peak(&x.l[secs(t)..secs(t + 0.05)]) / peak(&x.l[..secs(0.05)]))
    };
    assert!(level(1.0, 1.1) > -60.0, "Pool 1: {:.1} dB after 1.1 s", level(1.0, 1.1));
    assert!(level(0.0, 0.2) < -60.0, "Pool 0: {:.1} dB after 0.2 s", level(0.0, 0.2));
}

#[test]
fn a_brook_is_about_as_loud_as_a_drip() {
    let slow = run(&[("rate", 20.0)], 60.0, 6.0);
    let fast = run(&[("rate", 400.0)], 60.0, 6.0);
    let gap = db(rms(&fast.l[secs(1.0)..])) - db(rms(&slow.l[secs(1.0)..]));
    assert!(gap.abs() < 6.0, "Rate 400 is {gap:.1} dB from Rate 20");
    for x in [&slow, &fast] {
        assert!(peak(&x.l) < 1.0 && peak(&x.r) < 1.0);
    }
}

#[test]
fn a_dense_stream_carries_no_dc() {
    for note in [36.0f32, 60.0] {
        let x = run(&[("rate", 300.0), ("pool", 0.6)], note, 4.0);
        let w = &x.l[secs(1.0)..];
        let dc = w.iter().sum::<f32>() / w.len() as f32;
        assert!(dc.abs() < 0.02 * rms(w), "note {note}: DC {dc:.4} on rms {:.3}", rms(w));
    }
}

#[test]
fn no_drop_falls_after_release() {
    let x = run_at(&[("rate", 100.0)], 60.0, 0.5, 2.0, SR, Some(0.5));
    let cut = secs(0.5) as u64 + 32;
    assert!(x.drops.len() > 20);
    assert!(x.drops.iter().all(|&(t, _)| t < cut), "a drop after release");
}

#[test]
fn width_spreads_the_drops() {
    let mono = run(&[("width", 0.0), ("rate", 50.0)], 60.0, 2.0);
    assert_eq!(mono.l, mono.r);
    let wide = run(&[("width", 1.0), ("rate", 50.0), ("pool", 0.0)], 60.0, 2.0);
    let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
    for (&a, &b) in wide.l.iter().zip(&wide.r) {
        ab += a as f64 * b as f64;
        aa += a as f64 * a as f64;
        bb += b as f64 * b as f64;
    }
    let c = ab / (aa * bb).sqrt();
    assert!(c < 0.8, "correlation {c:.2}");
}

#[test]
fn a_hard_note_splashes() {
    let first = |v: f32| run_at(&[("rate", 0.5), ("regular", 1.0)], 60.0, v, 0.1, SR, None).drops.iter().filter(|d| d.0 < secs(0.031) as u64).count();
    assert_eq!(first(0.5), 1);
    assert_eq!(first(1.0), 4);
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Drip;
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
    let x = play(&s(&[("rate", 100.0)]), &[on(0, 57, 1.0), off(secs(0.5) as u32, 57)], 1.2);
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
    let st = s(&[("rate", 80.0), ("splash", 0.6)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn silence_after_a_note_costs_nothing() {
    let st = s(&[("pool", 1.0)]);
    let t = std::time::Instant::now();
    play(&st, &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}

#[test]
fn eight_voices_at_rate_400_take_little_of_a_core() {
    let st = s(&[("rate", 400.0), ("splash", 1.0), ("pool", 1.0)]);
    let ev: Vec<_> = [48u8, 52, 55, 59, 62, 65, 69, 72].iter().map(|&n| on(0, n, 0.7)).collect();
    let t = std::time::Instant::now();
    play(&st, &ev, 10.0);
    let share = t.elapsed().as_secs_f32() / 10.0 * 100.0;
    // generous here (tests run in parallel); the real figure is in the perf table
    assert!(share < 25.0, "{share:.1} % of a core");
}
