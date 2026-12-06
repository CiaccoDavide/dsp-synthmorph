//! Huddle, by ear: a locked group lands on the note; above half Sync the group locks
//! in its lock time, the same in seconds on every note, and suddenly rather than as a
//! fade; below half it never locks and keeps beating; at Sync 0 the oscillators sound
//! at their own pitches; the two Start modes, Swell, Let go and the stereo collapse do
//! what they say; a legato move keeps the lock; and nothing in the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::huddle::{lock_time, Huddle, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Huddle.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, key: u8, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// One voice through the engine in 32-sample calls, with its r and frequency range
/// after each call: (left, right, r, range Hz, engine). `release` lets the key go.
struct Run {
    l: Vec<f32>,
    r: Vec<f32>,
    order: Vec<f32>,
    range: Vec<f32>,
    span: f32,
}

fn run_key(set: &[(&str, f32)], note: f32, key: u8, seconds: f32, release: Option<f32>) -> Run {
    let mut e = Huddle::default();
    e.reset(SR, 256);
    let c = ctx(note, key, set);
    e.start(0, &c);
    let nat = e.naturals(0, note_hz(note));
    let span = nat.iter().fold(f32::MIN, |m, &f| m.max(f)) - nat.iter().fold(f32::MAX, |m, &f| m.min(f));
    let total = secs(seconds);
    let mut out = Run { l: Vec::with_capacity(total), r: Vec::with_capacity(total), order: Vec::new(), range: Vec::new(), span };
    let mut held = true;
    while out.l.len() < total {
        if held && release.is_some_and(|t| out.l.len() >= secs(t)) {
            e.release(0);
            held = false;
        }
        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut l, &mut r);
        out.l.extend_from_slice(&l);
        out.r.extend_from_slice(&r);
        out.order.push(e.order(0));
        out.range.push(e.range_hz(0));
    }
    out
}

fn run(set: &[(&str, f32)], note: f32, seconds: f32) -> Run {
    run_key(set, note, note as u8, seconds, None)
}

/// Seconds a call lasts.
const CALL: f32 = 32.0 / SR;

/// When the group locked for good (s): every frequency within 1 % of the spread.
fn locked_at(x: &Run) -> Option<f32> {
    let mut at = None;
    for (k, &w) in x.range.iter().enumerate() {
        if w < 0.01 * x.span {
            at.get_or_insert((k + 1) as f32 * CALL);
        } else {
            at = None;
        }
    }
    at
}

/// The strongest frequency between `lo` and `hi` Hz (interpolated).
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].max(1e-12).ln(), s[k].max(1e-12).ln(), s[k + 1].max(1e-12).ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

fn cents(a: f32, b: f32) -> f32 {
    1200.0 * (a / b).log2()
}

const CLEAN: [(&str, f32); 4] = [("shape", 0.0), ("count", 8.0), ("spread", 100.0), ("noise", 0.0)];

fn with(base: &[(&str, f32)], more: &[(&str, f32)]) -> Vec<(&'static str, f32)> {
    let mut v: Vec<(&'static str, f32)> = base.iter().map(|&(k, x)| (INFO.macros[index(k)].id, x)).collect();
    for &(id, x) in more {
        let id: &'static str = INFO.macros[index(id)].id;
        v.retain(|(k, _)| *k != id);
        v.push((id, x));
    }
    v
}

#[test]
fn a_locked_group_lands_on_the_note() {
    let x = run(&with(&CLEAN, &[("sync", 1.0), ("noise", 0.1)]), 57.0, 2.0);
    let w = &x.l[secs(0.5)..secs(0.5) + 65_536];
    let hz = peak_in(w, 200.0, 240.0);
    assert!(cents(hz, 220.0).abs() < 1.0, "{hz:.3} Hz");
    let (s, n) = spectrum(w);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let energy = |lo: f32, hi: f32| s[bin(lo)..=bin(hi)].iter().map(|a| a * a).sum::<f32>();
    let share = energy(218.0, 222.0) / energy(200.0, 240.0);
    assert!(share >= 0.95, "{:.1} % of 200-240 Hz within 2 Hz of 220", share * 100.0);
}

#[test]
fn above_half_the_group_locks_in_its_time() {
    for sync in [1.0, 0.75] {
        let t = lock_time(sync);
        for key in [50u8, 51, 52] {
            let x = run_key(&with(&CLEAN, &[("sync", sync)]), 57.0, key, 2.0 * t + 0.5, None);
            let at = locked_at(&x).unwrap_or(f32::INFINITY);
            assert!((at / t - 1.0).abs() <= 0.25, "Sync {sync}: locked at {at:.3} s, its time is {t:.3} s");
            assert!(*x.order.last().unwrap() >= 0.99, "Sync {sync}: r {:.3} once locked", x.order.last().unwrap());
        }
    }
}

#[test]
fn the_lock_time_is_in_seconds_on_every_note() {
    let at = |note: f32| locked_at(&run(&with(&CLEAN, &[("sync", 0.75)]), note, 3.0)).unwrap();
    let (low, high) = (at(45.0), at(81.0));
    assert!((high / low - 1.0).abs() <= 0.2, "note 45 locks at {low:.3} s, note 81 at {high:.3} s");
}

fn std_dev(x: &[f32]) -> f32 {
    let m = x.iter().sum::<f32>() / x.len() as f32;
    (x.iter().map(|v| (v - m).powi(2)).sum::<f32>() / x.len() as f32).sqrt()
}

#[test]
fn below_half_it_never_locks_and_keeps_beating() {
    let x = run(&with(&CLEAN, &[("sync", 0.25), ("noise", 0.1)]), 57.0, 10.0);
    let longest = x.order.split(|&r| r <= 0.9).map(|s| s.len()).max().unwrap_or(0) as f32 * CALL;
    assert!(longest <= 0.1, "r stayed above 0.9 for {longest:.3} s");
    let sd = std_dev(&x.order[x.order.len() / 10..]);
    assert!(sd > 0.05, "r's standard deviation {sd:.3}");
    assert!(locked_at(&x).is_none(), "it locked");
    // just under half it still never locks
    let x = run(&with(&CLEAN, &[("sync", 0.49)]), 57.0, 10.0);
    assert!(locked_at(&x).is_none(), "Sync 0.49 locked");
}

#[test]
fn at_sync_0_each_oscillator_sounds_at_its_own_pitch() {
    let set = [("shape", 0.0), ("count", 4.0), ("spread", 1200.0), ("jitter", 0.0), ("sync", 0.0), ("noise", 0.0)];
    let mut e = Huddle::default();
    e.reset(SR, 256);
    e.start(0, &ctx(57.0, 57, &set));
    let nat = e.naturals(0, 220.0);
    // laid out 400 cents apart, their mean frequency on the note
    for pair in nat.windows(2) {
        assert!((cents(pair[1], pair[0]) - 400.0).abs() < 0.5, "{pair:?}");
    }
    assert!((nat.iter().sum::<f32>() / 4.0 - 220.0).abs() < 0.01);
    let x = run(&set, 57.0, 2.0);
    let w = &x.l[secs(0.5)..secs(0.5) + 32_768];
    for &f in &nat {
        let hz = peak_in(w, f * 0.95, f * 1.05);
        assert!(cents(hz, f).abs() < 5.0, "a peak at {hz:.2} Hz for {f:.2}");
    }
}

#[test]
fn the_lock_is_sudden() {
    for key in [50u8, 51, 52] {
        let x = run_key(&with(&CLEAN, &[("sync", 0.7)]), 57.0, key, 3.0, None);
        // the final rise: from the last time r was under 0.5 (a beating cluster touches
        // 0.5 now and then) to 0.95
        let most = x.order.iter().position(|&r| r >= 0.95).unwrap();
        let below = x.order[..most].iter().rposition(|&r| r < 0.5).unwrap();
        let (half, most) = ((below + 1) as f32 * CALL, (most + 1) as f32 * CALL);
        assert!(most - half < half / 3.0, "r took {:.3} s from 0.5 to 0.95, {half:.3} s to reach 0.5", most - half);
    }
}

#[test]
fn start_together_or_scattered() {
    let x = run(&with(&CLEAN, &[("start", 1.0)]), 57.0, 0.01);
    assert!(x.order[0] >= 0.99, "Together: r {:.3}", x.order[0]);
    for key in 40..60u8 {
        let x = run_key(&CLEAN, 57.0, key, 0.005, None);
        let top = x.order.iter().fold(0.0f32, |m, &r| m.max(r));
        assert!(top <= 0.5, "Scattered, key {key}: r {top:.3}");
    }
}

#[test]
fn swell_sets_how_much_louder_the_lock_is() {
    let gain = |swell: f32| {
        // the cluster's level over its first 0.3 s (its r swings with the beating, so a
        // shorter window catches wherever the swing is), long before a 0.7 s lock
        let x = run(&with(&CLEAN, &[("sync", 0.75), ("swell", swell), ("width", 0.0)]), 57.0, 2.0);
        db(rms(&x.l[secs(1.5)..]) / rms(&x.l[..secs(0.3)]))
    };
    let (one, zero) = (gain(1.0), gain(0.0));
    assert!(one >= 6.0, "Swell 1: the lock is {one:.1} dB louder");
    assert!(zero.abs() <= 2.0, "Swell 0: the lock is {zero:.1} dB louder");
}

#[test]
fn let_go_drifts_apart_after_release() {
    let x = run_key(&with(&CLEAN, &[("sync", 1.0), ("let_go", 1.0)]), 57.0, 57, 1.6, Some(1.0));
    let r = x.order[((1.5 / CALL) as usize).min(x.order.len() - 1)];
    assert!(x.order[(0.95 / CALL) as usize] >= 0.99);
    assert!(r <= 0.7, "r {r:.3} 500 ms after release");
    let x = run_key(&with(&CLEAN, &[("sync", 1.0), ("let_go", 0.0)]), 57.0, 57, 1.6, Some(1.0));
    assert!(*x.order.last().unwrap() >= 0.99, "Let go 0 keeps the lock");
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let ab: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let aa: f32 = a.iter().map(|x| x * x).sum();
    let bb: f32 = b.iter().map(|x| x * x).sum();
    ab / (aa * bb).sqrt()
}

#[test]
fn the_stereo_image_collapses_as_it_locks() {
    let x = run(&with(&CLEAN, &[("width", 0.0), ("noise", 0.1)]), 57.0, 1.0);
    assert_eq!(x.l, x.r);
    // a wide cluster, so each side holds its own pitches before the lock
    let x = run(&with(&CLEAN, &[("width", 1.0), ("sync", 0.9), ("spread", 600.0)]), 57.0, 1.5);
    let (early, late) = (correlation(&x.l[..secs(0.1)], &x.r[..secs(0.1)]), correlation(&x.l[secs(1.0)..], &x.r[secs(1.0)..]));
    assert!(early < 0.8, "L/R correlation {early:.3} at first");
    assert!(late > 0.95, "L/R correlation {late:.3} once locked");
}

#[test]
fn a_legato_move_keeps_the_lock() {
    let mut e = Huddle::default();
    e.reset(SR, 256);
    let mut c = ctx(57.0, 57, &with(&CLEAN, &[("sync", 0.9)]));
    e.start(0, &c);
    let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
    for _ in 0..secs(1.0) / 32 {
        e.render(0, &c, &mut l, &mut r);
    }
    c.note = 64.0;
    let mut y = Vec::new();
    let mut widest = 0.0f32;
    for _ in 0..secs(0.5) / 32 {
        e.render(0, &c, &mut l, &mut r);
        y.extend_from_slice(&l);
        widest = widest.max(e.range_hz(0));
    }
    assert!(widest < 0.5, "the group came apart: {widest:.2} Hz");
    let hz = peak_in(&y[secs(0.1)..secs(0.1) + 16_384], 300.0, 360.0);
    assert!(cents(hz, note_hz(64.0)).abs() < 3.0, "{hz:.2} Hz");
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Huddle;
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
    let x = play(&s(&[("start", 1.0)]), &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1000..1004].iter().any(|&v| v != 0.0));
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut st = s(&[("count", 16.0)]);
            st.parts[0].macros[i] = v;
            for note in [0u8, 60, 127] {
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
fn the_same_phrase_renders_the_same_twice() {
    let st = s(&[("noise", 0.5)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn eight_voices_of_16_take_under_6_percent_of_a_core() {
    let st = s(&[("count", 16.0), ("shape", 2.0)]);
    let ev: Vec<_> = [48u8, 52, 55, 59, 62, 65, 69, 72].iter().map(|&n| on(0, n, 0.7)).collect();
    let t = std::time::Instant::now();
    play(&st, &ev, 10.0);
    let share = t.elapsed().as_secs_f32() / 10.0 * 100.0;
    // generous here (tests run in parallel); the spec's 6 % is checked in the perf table
    assert!(share < 25.0, "{share:.1} % of a core");
}
