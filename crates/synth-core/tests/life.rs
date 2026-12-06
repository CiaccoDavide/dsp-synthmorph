//! Life, by ear: the automaton's rows can be read back from the audio cell by cell, the
//! steps fall on the exact sample their rate puts them with no drift, each key and
//! velocity grows its own pattern, cells switch without clicks, Revive keeps a dying
//! rule sounding, and the level holds between one cell and a full row.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::life::{Life, INFO};
use synth_core::engines::life_rule::{self, Edges};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Life.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, velocity: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note as u8, velocity, played_velocity: velocity, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// One voice straight through the engine, in 32-sample calls; `row` replaces the seed.
/// Returns the left channel and the row after each call.
fn drive(set: &[(&str, f32)], note: f32, seconds: f32, row: Option<u32>) -> (Vec<f32>, Vec<u32>) {
    let mut e = Life::default();
    e.reset(SR, 256);
    let c = ctx(note, 0.8, set);
    e.start(0, &c);
    if let Some(row) = row {
        e.set_row(0, row);
    }
    let mut out = Vec::with_capacity(secs(seconds));
    let mut rows = Vec::new();
    while out.len() < secs(seconds) {
        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut l, &mut r);
        out.extend_from_slice(&l);
        rows.push(e.row(0));
    }
    (out, rows)
}

fn life(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Life;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn play(s: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, events, seconds)
}

#[test]
fn the_rows_can_be_read_back_from_the_sound() {
    // note 72 (not 60): neighbouring cells 2 st apart stay six FFT bins apart at the bottom
    let set = [("rule", 90.0), ("seed", 0.0), ("layout", 2.0), ("spacing", 2.0), ("rate", 4.0), ("fade", 0.001), ("trail", 0.001), ("width", 0.0), ("tilt", 0.0)];
    let (x, _) = drive(&set, 72.0, 4.2, None);
    let f0 = note_hz(72.0);
    let mut row = life_rule::single(32);
    let step = secs(0.25);
    for k in 0..16 {
        let window = &x[k * step + secs(0.02)..(k + 1) * step - secs(0.02)];
        let levels: Vec<f32> = (0..32).map(|i| db(partial(window, f0 * (i as f32 * 2.0 / 12.0).exp2()).max(1e-12))).collect();
        let live = (0..32).filter(|&i| row >> i & 1 == 1).map(|i| levels[i]).fold(f32::MAX, f32::min);
        let dead = (0..32).filter(|&i| row >> i & 1 == 0).map(|i| levels[i]).fold(f32::MIN, f32::max);
        assert!(live - dead >= 30.0, "step {k}: live cells down to {live:.1} dB, dead ones up to {dead:.1}");
        row = life_rule::step(row, 90, 32, Edges::Ring);
    }
}

#[test]
fn one_harmonic_cell_sounds_at_the_note() {
    let (x, _) = drive(&[("rule", 204.0), ("revive", 0.0), ("layout", 0.0)], 57.0, 1.0, Some(1));
    let hz = peak_hz(&x[secs(0.2)..]);
    let cents = 1200.0 * (hz / note_hz(57.0)).log2();
    assert!(cents.abs() < 5.0, "{hz:.2} Hz");
}

#[test]
fn steps_fall_on_their_samples_without_drift() {
    // Rule 170 moves the row up a cell every step: the row changes on every step
    let mut e = Life::default();
    e.reset(SR, 256);
    let c = ctx(60.0, 0.8, &[("rule", 170.0), ("rate", 10.0), ("revive", 0.0)]);
    e.start(0, &c);
    let mut last = e.row(0);
    let mut changes = Vec::new();
    let (mut l, mut r) = ([0.0f32; 1], [0.0f32; 1]);
    for s in 0..4800usize * 201 {
        e.render(0, &c, &mut l, &mut r);
        if e.row(0) != last {
            changes.push(s);
            last = e.row(0);
        }
    }
    assert!(changes.len() >= 200);
    for (k, &s) in changes.iter().take(200).enumerate() {
        let want = 4800 * (k + 1);
        assert!(s.abs_diff(want) <= 1, "step {} at sample {s}, not {want}", k + 1);
    }
}

#[test]
fn each_key_and_velocity_grows_its_own_row() {
    let rows: Vec<u32> = (0..128u8).map(|k| life_rule::keyed(32, k, 0.8)).collect();
    let mut sorted = rows.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 128, "two keys share a row");
    assert_eq!(life_rule::keyed(32, 60, 0.8), rows[60]);
    assert_ne!(life_rule::keyed(32, 60, 0.2), life_rule::keyed(32, 60, 0.9));
    // and the engine uses it
    let mut e = Life::default();
    e.reset(SR, 256);
    e.start(0, &ctx(60.0, 0.8, &[("seed", 1.0)]));
    assert_eq!(e.row(0), rows[60]);
}

#[test]
fn cells_switch_without_clicks() {
    // the steps' worst sample step, against a still row's (Rule 204, no Revive, which
    // would reseed a row that never changes), both relative to their level
    let ratio = |rule: f32| {
        let set = [("rule", rule), ("seed", 2.0), ("rate", 50.0), ("fade", 0.005), ("trail", 0.005), ("mutation", if rule == 204.0 { 0.0 } else { 0.3 }), ("revive", if rule == 204.0 { 0.0 } else { 1.0 })];
        let (x, _) = drive(&set, 48.0, 2.0, None);
        let x = &x[secs(0.1)..];
        max_step(x) / rms(x)
    };
    let (moving, still) = (ratio(30.0), ratio(204.0));
    assert!(moving < 1.5 * still, "steps of {moving:.3} × RMS while stepping, {still:.3} still");
}

#[test]
fn revive_keeps_a_dying_rule_sounding() {
    let rms_env = |revive: f32| {
        let (x, _) = drive(&[("rule", 0.0), ("revive", revive), ("trail", 0.04)], 60.0, 5.0, None);
        x.chunks_exact(secs(0.05)).map(|c| db(rms(c))).collect::<Vec<_>>()
    };
    let on = rms_env(1.0);
    let quietest = on[1..].iter().copied().fold(f32::MAX, f32::min);
    assert!(quietest > -40.0, "Revive On fell to {quietest:.1} dB");
    // Off: silent after the first step (1/6 s) and the trail
    let (x, _) = drive(&[("rule", 0.0), ("revive", 0.0), ("trail", 0.04)], 60.0, 2.0, None);
    assert!(db(peak(&x[secs(1.0 / 6.0 + 0.04 + 0.02)..])) < -90.0);
}

#[test]
fn a_full_row_and_one_cell_sound_about_as_loud() {
    let level = |row: u32| {
        let (x, _) = drive(&[("rule", 204.0), ("revive", 0.0)], 60.0, 1.0, Some(row));
        db(rms(&x[secs(0.3)..]))
    };
    let (one, full) = (level(life_rule::single(32)), level(u32::MAX));
    assert!((one - full).abs() < 6.0, "one cell {one:.1} dB, a full row {full:.1}");
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for (rule, seed) in [(90.0, 0.0), (30.0, 2.0), (204.0, 2.0)] {
        let s = life(&[("rule", rule), ("seed", seed)]);
        let level = db(peak(&play(&s, &[on(0, 60, 1.0)], 2.0)));
        assert!((-12.0..=0.0).contains(&level), "rule {rule}: {level:.1} dBFS");
    }
}

#[test]
fn nothing_aliases_on_a_high_note() {
    let (x, _) = drive(&[("rule", 204.0), ("revive", 0.0), ("layout", 0.0), ("tilt", 0.0)], 100.0, 1.0, Some(u32::MAX));
    let (s, n) = spectrum(&x[secs(0.2)..secs(0.2) + 32_768]);
    let f0 = note_hz(100.0);
    let top = s.iter().copied().fold(0.0, f32::max);
    for (k, &m) in s.iter().enumerate() {
        if db(m / top) > -80.0 {
            let hz = k as f32 * SR / n as f32;
            let h = (hz / f0).round();
            assert!(h >= 1.0 && (hz - h * f0).abs() < 30.0 && h * f0 < 0.45 * SR, "a peak at {hz:.0} Hz is no partial under Nyquist");
        }
    }
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut s = life(&[]);
            s.parts[0].macros[i] = v;
            let x = play(&s, &[on(0, 60, 1.0), on(100, 67, 1.0), on(200, 127, 1.0), on(300, 0, 1.0)], 1.0);
            assert!(x.iter().all(|v| v.is_finite()), "{} at {v}", spec.id);
            assert!(peak(&x) < 4.0, "{} at {v}: peak {}", spec.id, peak(&x));
        }
    }
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let s = life(&[("rule", 30.0), ("seed", 2.0), ("mutation", 0.5), ("rate", 20.0)]);
    let ev = [on(0, 57, 1.0), on(1000, 64, 0.8), on(30_000, 60, 0.6), off(40_000, 57)];
    assert_eq!(play(&s, &ev, 2.0), play(&s, &ev, 2.0));
}

#[test]
fn a_released_note_falls_silent_and_stays_fast() {
    let s = life(&[]);
    let x = play(&s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 3.0);
    assert!(db(peak(&x[secs(0.5 + 0.05 + 0.05)..])) < -80.0);
    let t = std::time::Instant::now();
    play(&s, &[on(0, 60, 1.0), off(100, 60)], 10.0);
    assert!(t.elapsed().as_secs_f32() < 2.0);
}

