//! The Fold (west-coast) engine, heard from outside: a bare carrier is a clean sine in
//! tune, folding brightens, Symmetry adds even harmonics, FM puts its sidebands where
//! Bessel says, the folds don't alias, the low-pass gate pings and closes with a slowing
//! tail, its three modes behave, Hold holds, harder hits open it further, fast repeats
//! don't click, and a pinged voice frees its slot on its own.

mod common;
use common::*;
use synth_core::engines::west::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn fold() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::West;
    p.macros = EngineKind::West.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 3.0 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn play(s: &Settings, note: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, velocity)], seconds)
}

/// The gate held wide open and flat (Hold, Gate mode, no velocity), at a level well
/// inside the limiter's linear range: for looking at the oscillator and the folder.
fn open() -> Settings {
    let mut s = fold();
    set(&mut s, "ping", 1.0);
    set(&mut s, "lpgmode", 2.0);
    set(&mut s, "velstrike", 0.0);
    set(&mut s, "strike", 0.6);
    set(&mut s, "fm", 0.0);
    s
}

/// A steady stretch of a held note.
fn steady(x: &[f32]) -> &[f32] {
    &x[secs(0.3)..secs(0.3) + 32_768]
}

fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (i, v) in s.iter().enumerate() {
        num += i as f32 * SR / n as f32 * v;
        den += v;
    }
    num / den
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// The level in dB of each 5 ms frame.
fn frames_db(x: &[f32]) -> Vec<f32> {
    x.chunks(secs(0.005)).map(|c| db(rms(c))).collect()
}

/// A 2048-sample window centred on `t` seconds.
fn at(x: &[f32], t: f32) -> &[f32] {
    let c = secs(t);
    &x[c - 1024..c + 1024]
}

/// The energy between `lo` and `hi` Hz, in dB.
fn band_db(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).max(1);
    db(s[bin(lo)..=bin(hi)].iter().map(|v| v * v).sum::<f32>().sqrt())
}

/// Bessel J_n(x) by its series.
fn bessel(n: i32, x: f64) -> f64 {
    let mut sum = 0.0;
    let mut term = (x / 2.0).powi(n) / (1..=n).map(f64::from).product::<f64>();
    for k in 0..40 {
        sum += term;
        let k = f64::from(k);
        term *= -(x * x / 4.0) / ((k + 1.0) * (k + 1.0 + f64::from(n)));
    }
    sum
}

#[test]
fn a_bare_carrier_is_a_clean_sine_in_tune() {
    let mut s = open();
    set(&mut s, "fold", 0.0);
    set(&mut s, "shape", 0.0);
    let out = play(&s, 69, 1.0, 1.2);
    let x = steady(&out);
    let hz = peak_in(x, 400.0, 480.0);
    let cents = 1200.0 * (hz / 440.0).log2();
    assert!(cents.abs() < 1.0, "{hz:.3} Hz, {cents:.2} ct");
    let h1 = partial(x, 440.0);
    for k in [2.0, 3.0] {
        let rel = db(partial(x, 440.0 * k) / h1);
        assert!(rel < -50.0, "harmonic {k}: {rel:.1} dB");
    }
}

#[test]
fn folding_brightens_the_tone() {
    let c = |amount: f32| {
        let mut s = open();
        set(&mut s, "fold", amount);
        centroid(steady(&play(&s, 48, 1.0, 1.2)))
    };
    let (soft, hard) = (c(0.2), c(1.0));
    assert!(hard >= 4.0 * soft, "Fold 0.2: {soft:.0} Hz, Fold 1: {hard:.0} Hz");
}

#[test]
fn symmetry_adds_even_harmonics() {
    let evens = |sym: f32| {
        let mut s = open();
        set(&mut s, "fold", 0.5);
        set(&mut s, "symmetry", sym);
        let out = play(&s, 57, 1.0, 1.2);
        let x = steady(&out);
        let f = note_hz(57.0);
        let h1 = partial(x, f);
        let worst = [2.0, 4.0, 6.0].iter().map(|k| db(partial(x, f * k) / h1)).fold(f32::MIN, f32::max);
        (worst, db(partial(x, 2.0 * f) / h1))
    };
    let (even0, _) = evens(0.0);
    assert!(even0 <= -40.0, "Symmetry 0: the strongest even harmonic at {even0:.1} dB");
    let (_, h2) = evens(0.5);
    assert!(h2 >= -20.0, "Symmetry 0.5: the 2nd harmonic at {h2:.1} dB");
}

#[test]
fn fm_puts_its_sidebands_where_bessel_says() {
    // ratio 2: the carrier at f and its sidebands at f ± 2kf. The lower ones fold over 0,
    // so 3f holds J1 and the folded J2 (opposite sign), f holds J0 and the folded J1
    let mut s = open();
    set(&mut s, "fold", 0.0);
    set(&mut s, "ratio", 4.0);
    set(&mut s, "fm", 0.3);
    let out = play(&s, 57, 1.0, 1.2);
    let x = steady(&out);
    let f = note_hz(57.0);
    let beta = 0.3 * 2.0 * std::f64::consts::TAU;
    let want = 20.0 * ((bessel(1, beta) - bessel(2, beta)).abs() / (bessel(0, beta) + bessel(1, beta)).abs()).log10();
    let got = db(partial(x, 3.0 * f) / partial(x, f)) as f64;
    assert!((got - want).abs() < 1.0, "3f against f: {got:.2} dB, Bessel says {want:.2} dB");
}

#[test]
fn hard_folds_at_high_notes_do_not_alias() {
    let mut s = open();
    set(&mut s, "fold", 1.0);
    let out = play(&s, 96, 1.0, 1.2);
    let x = steady(&out);
    let f = note_hz(96.0);
    let (spec, n) = spectrum(x);
    let hz = |k: usize| k as f32 * SR / n as f32;
    let strongest = spec.iter().cloned().fold(0.0, f32::max);
    let mut worst = (f32::MIN, 0.0);
    for (k, v) in spec.iter().enumerate() {
        let h = hz(k);
        let near = (h / f).round() * f;
        if h < 40.0 || (h - near).abs() < 40.0 {
            continue;
        }
        let rel = db(v / strongest);
        if rel > worst.0 {
            worst = (rel, h);
        }
    }
    assert!(worst.0 <= -50.0, "an inharmonic component at {:.0} Hz, {:.1} dB", worst.1, worst.0);
}

/// A pinged note (Decay 0.6 s, Gate mode so the level is the vactrol's alone): its 5 ms frame levels, the peak frame and its level.
fn ping() -> (Vec<f32>, usize, f32) {
    let mut s = fold();
    set(&mut s, "decay", 0.6);
    set(&mut s, "strike", 1.0);
    set(&mut s, "lpgmode", 2.0);
    let out = play(&s, 60, 1.0, 4.0);
    let f = frames_db(&out);
    let (i, top) = f.iter().enumerate().fold((0, f32::MIN), |b, (i, &v)| if v > b.1 { (i, v) } else { b });
    (f, i, top)
}

/// The first frame after `from` that falls `drop` dB under `top`, in seconds.
fn falls(f: &[f32], from: usize, top: f32, drop: f32) -> f32 {
    let i = f[from..].iter().position(|&v| v < top - drop).expect("never fell") + from;
    i as f32 * 0.005
}

#[test]
fn a_ping_peaks_at_once_and_closes_over_decay() {
    let (f, i, top) = ping();
    assert!(i as f32 * 0.005 <= 0.010, "peak at {:.1} ms", i as f32 * 5.0);
    let t40 = falls(&f, i, top, 40.0);
    let want = 4.0 * 0.6;
    assert!((t40 - want).abs() <= 0.25 * want, "40 dB down after {t40:.2} s, want {want:.2} ± 25 %");
}

#[test]
fn the_gate_closes_slower_as_it_empties() {
    let (f, i, top) = ping();
    let t20 = falls(&f, i, top, 20.0);
    let t40 = falls(&f, i, top, 40.0);
    let first = t20 - i as f32 * 0.005;
    let second = t40 - t20;
    assert!(second >= 1.5 * first, "peak to -20 dB: {first:.3} s, -20 to -40 dB: {second:.3} s");
}

fn pinged(mode: f32, note: u8) -> Vec<f32> {
    let mut s = fold();
    set(&mut s, "decay", 0.6);
    set(&mut s, "strike", 1.0);
    set(&mut s, "lpgmode", mode);
    play(&s, note, 1.0, 1.0)
}

#[test]
fn both_mode_darkens_as_it_closes() {
    let out = pinged(0.0, 48);
    let (early, late) = (centroid(at(&out, 0.05)), centroid(at(&out, 0.4)));
    assert!(early >= 2.0 * late, "centroid 50 ms in {early:.0} Hz, 400 ms in {late:.0} Hz");
}

#[test]
fn gate_mode_keeps_its_colour_as_it_closes() {
    let out = pinged(2.0, 48);
    let (early, late) = (centroid(at(&out, 0.05)), centroid(at(&out, 0.4)));
    assert!((early / late - 1.0).abs() <= 0.1, "centroid 50 ms in {early:.0} Hz, 400 ms in {late:.0} Hz");
}

#[test]
fn filter_mode_keeps_its_low_end_level() {
    let out = pinged(1.0, 36);
    let (early, late) = (band_db(at(&out, 0.05), 20.0, 200.0), band_db(at(&out, 0.4), 20.0, 200.0));
    assert!((early - late).abs() <= 6.0, "under 200 Hz: {early:.1} dB at 50 ms, {late:.1} dB at 400 ms");
}

#[test]
fn hold_stays_open_until_the_key_lifts() {
    let mut s = fold();
    set(&mut s, "ping", 1.0);
    set(&mut s, "decay", 0.3);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(1.2) as u32, 60)], 2.5);
    let levels: Vec<f32> = out[secs(0.1)..secs(1.1)].chunks(secs(0.05)).map(|c| db(rms(c))).collect();
    let (lo, hi) = levels.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(hi - lo <= 1.0, "held level moves {:.2} dB", hi - lo);
    let after = db(rms(&out[secs(2.2)..secs(2.4)]));
    assert!(after < hi - 20.0, "after key-up {after:.1} dB, held {hi:.1} dB");
}

#[test]
fn harder_hits_open_the_gate_further() {
    let mut s = fold();
    set(&mut s, "velstrike", 1.0);
    set(&mut s, "strike", 1.0);
    let soft = play(&s, 48, 0.3, 0.5);
    let hard = play(&s, 48, 1.0, 0.5);
    // the part scales the level by velocity itself: take that out
    let engine_soft = db(peak(&soft)) - db(0.3);
    let gap = db(peak(&hard)) - engine_soft;
    assert!(gap >= 6.0, "velocity 0.3 only {gap:.1} dB under velocity 1 at the engine");
    let (cs, ch) = (centroid(at(&soft, 0.05)), centroid(at(&hard, 0.05)));
    assert!(cs < ch, "centroid soft {cs:.0} Hz, hard {ch:.0} Hz");
}

#[test]
fn fast_repeats_start_without_a_click() {
    let mut s = fold();
    s.parts[0].amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.01 };
    set(&mut s, "strike", 1.0);
    let mut events = Vec::new();
    for k in 0..16u32 {
        events.push(on(k * 2400, 60, 1.0));
        events.push(off(k * 2400 + 1800, 60));
    }
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 1.0);
    // the same sound held open: its own steepest steps
    let mut held = s;
    set(&mut held, "ping", 1.0);
    let held = play(&held, 60, 1.0, 0.5);
    let steady = max_step(&held[secs(0.1)..]);
    assert!(max_step(&out) < 1.1 * steady + 0.02, "max step {:.3}, the held tone's {steady:.3}", max_step(&out));
}

#[test]
fn a_note_on_a_voice_that_ended_starts_from_silence() {
    // a held note cut off by a short release (the gate still open), then the same note
    // again on the same slot: nothing of the old note's last value comes back
    let mut s = fold();
    s.parts[0].amp.release = 0.02;
    set(&mut s, "ping", 1.0);
    set(&mut s, "strike", 1.0);
    let mut synth = Synth::new(SR, BLOCK);
    let gap = secs(0.6);
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.3) as u32, 60), on(gap as u32, 60, 1.0)], 0.8);
    let first = out[gap..gap + 16].iter().map(|x| x.abs()).fold(0.0, f32::max);
    assert!(first < 0.05, "the new note's first samples reach {first:.3}");
}

#[test]
fn a_pinged_voice_frees_its_slot_while_a_held_one_keeps_it() {
    let mut s = fold();
    set(&mut s, "decay", 0.2);
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 60, 1.0)], 4.0);
    assert_eq!(synth.active_voices(0), 0, "a pinged voice is still playing with the key down");
    set(&mut s, "ping", 1.0);
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 60, 1.0)], 3.0);
    assert_eq!(synth.active_voices(0), 1, "a held voice let go of its slot");
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for note in [36u8, 60, 84] {
        let p = db(peak(&play(&fold(), note, 1.0, 1.0)));
        assert!((-12.0..0.0).contains(&p), "note {note}: peak {p:.1} dBFS");
    }
}

#[test]
fn every_macro_at_each_end_stays_finite() {
    for m in INFO.macros {
        for v in [m.min, m.max] {
            for note in [24u8, 69, 108] {
                let mut s = fold();
                set(&mut s, "ping", 1.0);
                set(&mut s, m.id, v);
                let out = play(&s, note, 1.0, 0.6);
                assert!(out.iter().all(|x| x.is_finite()), "{} = {v}, note {note}: not finite", m.id);
                assert!(peak(&out) < 1.0, "{} = {v}, note {note}: peak {}", m.id, peak(&out));
            }
        }
    }
}

#[test]
fn the_same_notes_render_the_same() {
    let s = fold();
    assert_eq!(play(&s, 60, 0.8, 0.5), play(&s, 60, 0.8, 0.5));
}

#[test]
fn the_tail_falls_silent_and_stays_fast() {
    let mut s = fold();
    set(&mut s, "ping", 1.0);
    let mut synth = Synth::new(SR, BLOCK);
    let start = std::time::Instant::now();
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 12.0);
    let took = start.elapsed().as_secs_f32();
    let tail = db(peak(&out[secs(8.0)..]));
    assert!(tail < -80.0, "tail at {tail:.0} dB");
    assert!(took < 4.0, "12 s took {took:.2} s to render");
}

