//! Mesh, by ear: the fundamental lands on the note at every sample rate, the next modes
//! sit where the grid's formula puts them (and near a real membrane's), Shape, Stiffness
//! and Warp move them as they should, a centre hit leaves out the modes with a node
//! there, Decay and Damp highs set the ring times, Rub sustains, Pitch drop starts a hard
//! hit sharp, nothing blows up anywhere in the range, and moving the points never clicks.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::mesh::{Mesh, INFO};
use synth_core::engines::mesh_tuning as tuning;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Mesh.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, velocity: f32, rate: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note as u8, velocity, played_velocity: velocity, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: rate, sustain: false, soft: false }
}

/// One voice straight through the engine at `rate`, in 32-sample calls; `release` (s)
/// lets the key go. Returns the left channel.
fn drive_at(set: &[(&str, f32)], note: f32, velocity: f32, rate: f32, seconds: f32, release: Option<f32>) -> Vec<f32> {
    let mut e = Mesh::default();
    e.reset(rate, 256);
    let c = ctx(note, velocity, rate, set);
    e.start(0, &c);
    let total = (seconds * rate) as usize;
    let mut out = Vec::with_capacity(total + 32);
    let mut held = true;
    while out.len() < total {
        if held && release.is_some_and(|t| out.len() as f32 >= t * rate) {
            e.release(0);
            held = false;
        }
        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut l, &mut r);
        out.extend_from_slice(&l);
    }
    out.truncate(total);
    out
}

fn drive(set: &[(&str, f32)], note: f32, seconds: f32) -> Vec<f32> {
    drive_at(set, note, 1.0, SR, seconds, None)
}

/// The partial nearest `hz` (within ±`span` as a ratio) in Hz at `rate`: the strongest
/// bin of a Blackman-Harris spectrum, refined by a parabola through the log magnitudes.
fn peak_near(x: &[f32], hz: f32, span: f32, rate: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |f: f32| (f * n as f32 / rate) as usize;
    let (lo, hi) = (bin(hz / (1.0 + span)).max(1), bin(hz * (1.0 + span)).min(s.len() - 2));
    let k = (lo..=hi).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].max(1e-30).ln(), s[k].max(1e-30).ln(), s[k + 1].max(1e-30).ln());
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    (k as f32 + d) * rate / n as f32
}

/// The same peak, zero-padded: for short windows.
fn peak_near_padded(x: &[f32], hz: f32, span: f32) -> f32 {
    let mut y = vec![0.0f32; 1 << 17];
    // window first, so the padding doesn't truncate a ringing tone abruptly
    let n = x.len();
    for (i, v) in x.iter().enumerate() {
        let t = std::f32::consts::TAU * i as f32 / n as f32;
        y[i] = v * (0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos());
    }
    let (s, n) = {
        use realfft::RealFftPlanner;
        let n = y.len();
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(n);
        let mut spec = fft.make_output_vec();
        fft.process(&mut y, &mut spec).unwrap();
        (spec.iter().map(|c| c.norm()).collect::<Vec<_>>(), n)
    };
    let bin = |f: f32| (f * n as f32 / SR) as usize;
    let (lo, hi) = (bin(hz / (1.0 + span)), bin(hz * (1.0 + span)));
    let k = (lo..=hi).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    (k as f32 + d) * SR / n as f32
}

fn cents(a: f32, b: f32) -> f32 {
    1200.0 * (a / b).log2()
}

/// Mode (m, n)'s frequency by the scheme's formula, for an unwarped sheet at 48 kHz.
fn mode_hz(m: usize, n: usize, note: f32, size: usize, shape: usize, stiff: f64) -> f32 {
    let (nx, ny) = tuning::geometry(size, shape);
    let hz = note_hz(note) as f64;
    let (os, stiff) = tuning::choose(hz, SR as f64, size, shape, stiff, 0.0);
    let rate = SR as f64 * os as f64;
    let s11 = tuning::s(1, 1, nx, ny);
    let (l2, m2) = tuning::solve(tuning::r(hz, rate), stiff, s11, 1.0);
    (tuning::theta(tuning::s(m, n, nx, ny), l2, m2) * rate / std::f64::consts::TAU) as f32
}

/// A long ring at note 48 with everything struck from the corner.
fn ring(set: &[(&str, f32)]) -> Vec<f32> {
    let mut all = vec![("decay", 20.0), ("damphi", 0.0), ("hit", 1.0), ("hardness", 1.0), ("pdrop", 0.0)];
    all.extend_from_slice(set);
    drive(&all, 48.0, 2.0)
}

fn mesh(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Mesh;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn play(s: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, events, seconds)
}

#[test]
fn the_fundamental_is_the_note_at_every_rate() {
    let set = [("size", 8.0), ("stiff", 0.0), ("warp", 0.0), ("hit", 1.0), ("decay", 10.0), ("pdrop", 0.0)];
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        for note in [36.0, 57.0, 84.0, 108.0] {
            let x = drive_at(&set, note, 1.0, rate, 1.6, None);
            let hz = peak_near(&x[(0.1 * rate) as usize..], note_hz(note), 0.06, rate);
            let c = cents(hz, note_hz(note));
            assert!(c.abs() < 5.0, "note {note} at {rate} Hz: {hz:.2} Hz, {c:.1} cents");
        }
    }
}

#[test]
fn high_notes_run_oversampled() {
    let mut e = Mesh::default();
    e.reset(SR, 256);
    e.start(0, &ctx(48.0, 1.0, SR, &[]));
    e.start(1, &ctx(108.0, 1.0, SR, &[]));
    assert_eq!(e.oversampling(0), 1);
    assert!(e.oversampling(1) >= 4);
}

#[test]
fn the_next_modes_are_the_grids_and_close_to_a_membranes() {
    let x = ring(&[("size", 8.0), ("shape", 0.0), ("stiff", 0.0)]);
    let x = &x[secs(0.1)..];
    let f0 = note_hz(48.0);
    for ((m, n), membrane) in [((1, 2), 1.58), ((2, 2), 2.00), ((1, 3), 2.24)] {
        let want = mode_hz(m, n, 48.0, 8, 0, 0.0);
        let got = peak_near(x, want, 0.02, SR);
        assert!(cents(got, want).abs() < 10.0, "mode ({m},{n}): {got:.2} Hz, formula {want:.2}");
        let ratio = got / f0;
        assert!((ratio / membrane - 1.0).abs() < 0.05, "mode ({m},{n}): ratio {ratio:.3}, membrane {membrane}");
    }
}

#[test]
fn a_long_sheet_spaces_its_second_mode_differently() {
    let f0 = note_hz(48.0);
    let square = mode_hz(1, 2, 48.0, 8, 0, 0.0);
    let long = mode_hz(1, 2, 48.0, 8, 2, 0.0);
    assert!(cents(square, long).abs() >= 50.0, "square {square:.1} Hz, long {long:.1}");
    let x = ring(&[("size", 8.0), ("shape", 2.0)]);
    let got = peak_near(&x[secs(0.1)..], long, 0.02, SR);
    assert!(cents(got, long).abs() < 10.0, "long sheet's mode (1,2): {got:.2} Hz, formula {long:.2}");
    let low = peak_near(&x[secs(0.1)..], f0, 0.03, SR);
    assert!(cents(low, f0).abs() < 5.0, "long sheet's f0: {low:.2} Hz");
}

#[test]
fn stiffness_spreads_the_upper_modes_and_keeps_the_pitch() {
    let f0 = note_hz(48.0);
    let ratio = |stiff: f32| {
        let x = ring(&[("stiff", stiff)]);
        let x = &x[secs(0.1)..];
        let low = peak_near(x, f0, 0.03, SR);
        let want = mode_hz(2, 2, 48.0, 8, 0, stiff as f64);
        let m22 = peak_near(x, want, 0.02, SR);
        assert!(cents(m22, want).abs() < 10.0, "stiffness {stiff}: (2,2) at {m22:.2} Hz, formula {want:.2}");
        (low, m22 / low)
    };
    let (low0, r0) = ratio(0.0);
    let (low6, r6) = ratio(0.6);
    assert!(cents(low0, f0).abs() < 5.0 && cents(low6, f0).abs() < 5.0, "f0 {low0:.2} / {low6:.2} Hz");
    assert!(cents(r6, r0) >= 100.0, "(2,2) ratio {r0:.3} → {r6:.3}");
}

#[test]
fn warp_stays_in_tune_and_moves_the_modes() {
    let f0 = note_hz(48.0);
    // the first four distinct modes: the strongest peak in each of four bands around the
    // unwarped (1,2), (2,2), (1,3) and (2,3)
    let modes = |warp: f32| {
        let x = ring(&[("warp", warp)]);
        let x = &x[secs(0.1)..];
        let low = peak_near(x, f0, 0.15, SR);
        let rest: Vec<f32> = [(1, 2), (2, 2), (1, 3), (2, 3)].iter().map(|&(m, n)| peak_near(x, mode_hz(m, n, 48.0, 8, 0, 0.0), 0.06, SR) / low).collect();
        (low, rest)
    };
    let (_, flat) = modes(0.0);
    for warp in [-1.0, 1.0] {
        let (low, rest) = modes(warp);
        assert!(cents(low, f0).abs() < 20.0, "warp {warp}: f0 {low:.2} Hz, {:.1} cents", cents(low, f0));
        let moved = rest.iter().zip(&flat).filter(|(a, b)| cents(**a, **b).abs() >= 30.0).count();
        assert!(moved >= 2, "warp {warp}: ratios {rest:?} against {flat:?}");
    }
}

#[test]
fn a_centre_hit_leaves_out_the_modes_with_a_node_there() {
    let level = |hit: f32| {
        let x = ring(&[("hit", hit), ("listen", 0.7)]);
        db(partial(&x[secs(0.1)..secs(0.1) + 65_536], mode_hz(1, 2, 48.0, 8, 0, 0.0)))
    };
    let (centre, corner) = (level(0.0), level(1.0));
    assert!(corner - centre >= 30.0, "mode (1,2): {centre:.1} dB from the centre, {corner:.1} from the corner");
}

/// T60 of the partial at `hz`, from its level in two windows `gap` seconds apart.
fn t60(x: &[f32], hz: f32, from: f32, gap: f32, window: usize) -> f32 {
    let a = db(partial(&x[secs(from)..secs(from) + window], hz));
    let b = db(partial(&x[secs(from + gap)..secs(from + gap) + window], hz));
    60.0 * gap / (a - b)
}

#[test]
fn decay_sets_the_fundamentals_ring_and_damp_highs_shortens_the_top() {
    let note = 57.0;
    let f0 = note_hz(note);
    let set = [("decay", 2.0), ("damphi", 0.0), ("hit", 1.0), ("hardness", 1.0), ("pdrop", 0.0)];
    let x = drive(&set, note, 2.5);
    let t = t60(&x, f0, 0.2, 1.0, 16_384);
    assert!((t / 2.0 - 1.0).abs() < 0.1, "T60 {t:.2} s for Decay 2");
    // the mode nearest 4 × f0, with Damp highs at 1
    let (mut best, mut near) = ((1, 1), f32::MAX);
    for m in 1..=8 {
        for n in m..=8 {
            let hz = mode_hz(m, n, note, 8, 0, 0.0);
            if (hz / (4.0 * f0)).ln().abs() < near {
                near = (hz / (4.0 * f0)).ln().abs();
                best = (m, n);
            }
        }
    }
    let damp = [("decay", 2.0), ("damphi", 1.0), ("hit", 1.0), ("hardness", 1.0), ("pdrop", 0.0)];
    let x = drive(&damp, note, 2.5);
    let low = t60(&x, f0, 0.2, 1.0, 16_384);
    let top = t60(&x, mode_hz(best.0, best.1, note, 8, 0, 0.0), 0.05, 0.15, 4096);
    assert!((low / 2.0 - 1.0).abs() < 0.1, "T60 {low:.2} s for Decay 2 with Damp highs 1");
    assert!(top <= low / 3.0, "mode {best:?}: T60 {top:.3} s, fundamental {low:.2}");
}

#[test]
fn rub_sustains_and_dies_after_release() {
    let set = [("excite", 1.0), ("decay", 0.5), ("hardness", 0.5)];
    let x = drive_at(&set, 57.0, 1.0, SR, 5.0, Some(3.2));
    let level = |t: f32| db(rms(&x[secs(t)..secs(t + 0.2)]));
    let (early, late) = (level(0.5), level(3.0));
    assert!((early - late).abs() < 3.0, "{early:.1} dB at 0.5 s, {late:.1} at 3 s");
    let held = db(peak(&x[secs(2.5)..secs(3.2)]));
    let after = db(peak(&x[secs(3.2 + 0.5 * 1.2)..]));
    assert!(held - after >= 60.0, "held {held:.1} dB, {after:.1} after Decay × 1.2");
}

#[test]
fn pitch_drop_starts_a_hard_hit_sharp() {
    let note = 81.0;
    let shift = |pdrop: f32| {
        let set = [("pdrop", pdrop), ("hit", 0.0), ("listen", 0.0), ("hardness", 1.0), ("decay", 1.0), ("damphi", 0.0)];
        let x = drive(&set, note, 1.2);
        let early = peak_near_padded(&x[..secs(0.03)], note_hz(note), 0.12);
        let late = peak_near_padded(&x[secs(1.0)..secs(1.0) + secs(0.03)], note_hz(note), 0.12);
        cents(early, late)
    };
    let (on, off) = (shift(1.0), shift(0.0));
    assert!(on >= 50.0, "Pitch drop 1: {on:.1} cents sharp at first");
    assert!(off.abs() < 2.0, "Pitch drop 0: {off:.2} cents");
}

#[test]
fn it_stays_stable_across_the_whole_range() {
    // every grid size, shape, stiffness and warp corner, low to top notes bent up two
    // octaves, at three rates: rubbed hard for a second (an unstable scheme blows up in
    // milliseconds)
    let mut worst = 0.0f32;
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        for size in [4.0, 8.0, 12.0] {
            for shape in [0.0, 1.0, 2.0] {
                for (stiff, warp) in [(0.0, -1.0), (0.0, 1.0), (0.9, -1.0), (0.9, 1.0)] {
                    for note in [0.0, 60.0, 103.0, 127.0] {
                        let set = [("size", size), ("shape", shape), ("stiff", stiff), ("warp", warp), ("excite", 1.0), ("hardness", 1.0), ("decay", 20.0), ("damphi", 0.0)];
                        let mut e = Mesh::default();
                        e.reset(rate, 256);
                        e.start(0, &ctx(note, 1.0, rate, &set));
                        let bent = ctx(note + 24.0, 1.0, rate, &set);
                        for _ in 0..(rate as usize / 32) {
                            let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
                            e.render(0, &bent, &mut l, &mut r);
                            for v in l.iter().chain(&r) {
                                assert!(v.is_finite(), "{set:?} note {note} at {rate}");
                                worst = worst.max(v.abs());
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(worst < 1.0, "peak {worst}");
}

#[test]
fn moving_the_points_while_it_rings_never_clicks() {
    let mut e = Mesh::default();
    e.reset(SR, 256);
    let base = [("hit", 0.0), ("listen", 0.0), ("decay", 3.0)];
    e.start(0, &ctx(57.0, 1.0, SR, &base));
    let mut x = Vec::new();
    let calls = secs(0.6) / 32;
    for k in 0..calls {
        // still for 0.3 s, then both points swept 0 → 1 over 100 ms
        let t = ((k as f32 * 32.0 / SR - 0.3) / 0.1).clamp(0.0, 1.0);
        let c = ctx(57.0, 1.0, SR, &[("hit", t), ("listen", t), ("decay", 3.0)]);
        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut l, &mut r);
        x.extend_from_slice(&l);
    }
    let still = max_step(&x[secs(0.2)..secs(0.3)]) / rms(&x[secs(0.2)..secs(0.3)]);
    let moving = max_step(&x[secs(0.3)..secs(0.4)]) / rms(&x[secs(0.3)..secs(0.4)]);
    assert!(moving < 2.0 * still.max(0.05), "steps of {moving:.3} × RMS while moving, {still:.3} still");
}

#[test]
fn small_and_large_sheets_strike_about_as_loud() {
    let levels: Vec<f32> = [4.0, 8.0, 12.0].iter().map(|&size| db(peak(&play(&mesh(&[("size", size)]), &[on(0, 57, 1.0)], 1.0)))).collect();
    let (lo, hi) = (levels.iter().copied().fold(f32::MAX, f32::min), levels.iter().copied().fold(f32::MIN, f32::max));
    assert!(hi - lo <= 8.0, "levels {levels:?}");
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for set in [vec![], vec![("excite", 1.0)], vec![("stiff", 0.9), ("size", 12.0)]] {
        let level = db(peak(&play(&mesh(&set), &[on(0, 57, 1.0)], 2.0)));
        assert!((-12.0..=0.0).contains(&level), "{set:?}: {level:.1} dBFS");
    }
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut s = mesh(&[]);
            s.parts[0].macros[i] = v;
            let x = play(&s, &[on(0, 60, 1.0), on(100, 67, 1.0), on(200, 127, 1.0), on(300, 0, 1.0)], 1.0);
            assert!(x.iter().all(|v| v.is_finite()), "{} at {v}", spec.id);
            assert!(peak(&x) < 4.0, "{} at {v}: peak {}", spec.id, peak(&x));
        }
    }
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let s = mesh(&[("excite", 1.0), ("warp", 0.5)]);
    let ev = [on(0, 57, 1.0), on(1000, 64, 0.8), on(30_000, 60, 0.6), off(40_000, 57)];
    assert_eq!(play(&s, &ev, 2.0), play(&s, &ev, 2.0));
}

#[test]
fn a_released_note_falls_silent_and_stays_fast() {
    let s = mesh(&[]);
    let x = play(&s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 3.0);
    assert!(db(peak(&x[secs(0.5 + 0.05 + 0.05)..])) < -80.0);
    let t = std::time::Instant::now();
    play(&s, &[on(0, 60, 1.0), off(100, 60)], 10.0);
    assert!(t.elapsed().as_secs_f32() < 2.0);
}

#[test]
#[ignore]
fn eight_voices_of_an_8x8_sheet_run_12_times_faster_than_real_time() {
    let s = mesh(&[("decay", 20.0)]);
    let ev: Vec<_> = [48u8, 52, 55, 59, 62, 65, 69, 72].iter().map(|&n| on(0, n, 1.0)).collect();
    let t = std::time::Instant::now();
    play(&s, &ev, 10.0);
    let speed = 10.0 / t.elapsed().as_secs_f32();
    eprintln!("8 voices of 8 × 8: {speed:.1} × real time");
    assert!(speed > 12.0);
}

#[test]
fn warp_moving_on_a_note_bent_past_the_top_never_blows_up() {
    // Above the note + 12 range the substeps cover, λ sits on the stability bound. A Warp
    // that raises the peak tension must pull the start of the next ramp under the bound
    // too, or the first substeps of the call run unstable and the sheet explodes. An LFO
    // up to 60 Hz on Warp, a rubbed sheet, notes bent far past the top.
    for hz in [2.0f32, 20.0, 60.0] {
    for rate in [44_100.0, 96_000.0] {
        for (start, top) in [(48.0, 60.0), (84.0, 96.0), (110.0, 160.0), (127.0, 190.0)] {
            let mut m = Mesh::default();
            m.reset(rate, 512);
            let mut c = ctx(start, 1.0, rate, &[("excite", 1.0), ("decay", 20.0), ("stiff", 0.6)]);
            m.start(0, &c);
            let w = index("warp");
            let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
            let mut out = Vec::new();
            for call in 0..600 {
                c.note = start + (top - start) * (call as f32 / 200.0).min(1.0);
                c.macros[w] = 0.5 + 0.5 * (std::f32::consts::TAU * hz * call as f32 * 32.0 / rate).sin();
                m.render(0, &c, &mut l, &mut r);
                out.extend_from_slice(&l);
                out.extend_from_slice(&r);
            }
            assert!(out.iter().all(|x| x.is_finite()), "{rate} Hz, {start} → {top}: not finite");
            // the guard would silence an explosion: the rubbed sheet must still sound, below full scale
            let tail = &out[out.len() - 2 * 32 * 100..];
            assert!(peak(tail) < 0.9 && rms(tail) > 1e-4, "lfo {hz}: {rate} Hz, {start} → {top}: peak {} rms {}", peak(tail), rms(tail));
        }
    }
    }
}
