//! The Fern (fractal waveform) engine, heard from outside: the note sounds at its pitch
//! in both modes, Fronds stacks the seed's family at every Ratio step, each copy quieter
//! by Roughness, Leaf's harmonics repeat themselves three times higher, Roughness
//! flattens the spectrum, nothing aliases, Zoom wraps without a seam, Unfurl grows the
//! detail in, shape changes don't click, the level holds, and every render is the same.

mod common;
use common::*;
use synth_core::engines::fern::INFO;
use synth_core::engines::fern_math::Table;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn fern() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Fern;
    p.macros = EngineKind::Fern.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// Centred (Width 0), so the left channel holds every partial at its level.
fn plain(mode: f32) -> Settings {
    let mut s = fern();
    set(&mut s, "mode", mode);
    set(&mut s, "width", 0.0);
    set(&mut s, "tone", 20_000.0);
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

/// Render while `change` edits the settings before each block (at its start time, s).
fn play_changing(s: &Settings, note: u8, seconds: f32, mut change: impl FnMut(&mut Settings, f32)) -> Vec<f32> {
    let mut s = *s;
    let mut synth = Synth::new(SR, BLOCK);
    let total = secs(seconds);
    let mut out = Vec::with_capacity(total);
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    while out.len() < total {
        let n = BLOCK.min(total - out.len());
        change(&mut s, out.len() as f32 / SR);
        let ev = [on(0, note, 1.0)];
        synth.process(if out.is_empty() { &ev } else { &[] }, &mut l[..n], &mut r[..n], &s);
        out.extend_from_slice(&l[..n]);
    }
    out
}

fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

fn steady(x: &[f32]) -> &[f32] {
    &x[secs(0.2)..secs(0.2) + 32_768]
}

#[test]
fn the_note_sounds_at_its_pitch_in_both_modes() {
    for mode in [0.0, 1.0] {
        let mut s = plain(mode);
        set(&mut s, "depth", 1.0);
        let out = play(&s, 57, 1.0);
        let c = cents(peak_in(steady(&out), 200.0, 240.0), 220.0);
        assert!(c.abs() < 5.0, "mode {mode}: {c:+.2} cents");
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for mode in [0.0, 1.0] {
        let p = db(peak(&play(&plain(mode), 57, 0.5)));
        assert!((-12.0..0.0).contains(&p), "mode {mode}: peak {p:.1} dBFS");
    }
}

#[test]
fn fronds_stack_the_seed_family_at_every_ratio_step() {
    let mut s = plain(0.0);
    set(&mut s, "ratio", 2.5);
    set(&mut s, "depth", 4.0);
    let out = play(&s, 57, 1.0);
    let x = steady(&out);
    for n in 0..4 {
        for k in 1..=3 {
            let want = 220.0 * k as f32 * 2.5f32.powi(n);
            let c = cents(peak_in(x, want * 0.98, want * 1.02), want);
            assert!(c.abs() < 5.0, "generation {n}, partial {k}: {c:+.2} cents");
        }
    }
    // each generation's first partial is g = 0.05 + 0.9 × 0.5 quieter than the last
    let step = 20.0 * (0.05f32 + 0.9 * 0.5).log10();
    for n in 1..4 {
        let (a, b) = (partial(x, 220.0 * 2.5f32.powi(n - 1)), partial(x, 220.0 * 2.5f32.powi(n)));
        let got = db(b / a);
        assert!((got - step).abs() < 1.0, "generation {n} is {got:+.2} dB from the last, not {step:+.2}");
    }
}

/// Harmonic levels (dB) of `x` at `f`, for k = 1..=`count`: each the loudest bin near
/// k × f, its peak found by a parabola through the dB of it and its neighbours, so a
/// partial between two bins reads at its level.
fn harmonics(x: &[f32], f: f32, count: usize) -> Vec<f32> {
    let (s, n) = spectrum(x);
    (1..=count)
        .map(|k| {
            let c = (k as f32 * f * n as f32 / SR).round() as usize;
            let i = (c - 2..=c + 2).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
            let (a, b, cc) = (db(s[i - 1]), db(s[i]), db(s[i + 1]));
            let den = a - 2.0 * b + cc;
            let delta = if den.abs() > 1e-9 { 0.5 * (a - cc) / den } else { 0.0 };
            b - 0.25 * (a - cc) * delta
        })
        .collect()
}

#[test]
fn leaf_harmonics_repeat_three_times_higher() {
    let mut s = plain(1.0);
    set(&mut s, "branches", 3.0);
    set(&mut s, "rough", 0.9);
    set(&mut s, "depth", 8.0);
    let out = play(&s, 45, 1.0);
    let h = harmonics(steady(&out), 110.0, 60);
    // F(3k) = Ŝ(3k) + d F(k): harmonic 3k is harmonic k, d quieter, plus the seed's own
    // harmonic 3k, which shows where the Arch's spectrum dips. Each ratio heard must be
    // the exact recursion's, and their median must be d.
    let d = 0.05f32 + 0.9 * 0.9;
    let want = 20.0 * d.log10();
    let t = Table::new(0, 3);
    let level = |k: usize| {
        let c = t.leaf(k - 1, 8, d, 1.0);
        10.0 * (c.0 * c.0 + c.1 * c.1).log10()
    };
    let mut heard: Vec<f32> = Vec::new();
    for k in 8..=20 {
        let got = h[3 * k - 1] - h[k - 1];
        if level(k) < -80.0 || level(3 * k) < -80.0 {
            // the Arch's corners sit on multiples of 1/20: its harmonic 20 is nil
            continue;
        }
        let exact = level(3 * k) - level(k);
        assert!((got - exact).abs() < 1.0, "harmonic {} is {got:+.2} dB from harmonic {k}; the recursion says {exact:+.2}", 3 * k);
        heard.push(got);
    }
    heard.sort_by(f32::total_cmp);
    let median = heard[heard.len() / 2];
    assert!((median - want).abs() < 1.0, "harmonic 3k sits a median {median:+.2} dB from k, not {want:+.2}");
}

/// The slope (dB per octave) of the spectrum's envelope: the loudest harmonic in each
/// octave from 2 to 63, by least squares. (With equal branch scales Leaf copies harmonic
/// k up to Nk, N²k…, so roughness lifts those and leaves the rest at the seed's level.)
fn slope(h: &[f32]) -> f32 {
    let pts: Vec<(f32, f32)> = (1..6).map(|o| (o as f32 + 0.5, (1 << o..2 << o).map(|k| h[k - 1]).fold(f32::MIN, f32::max))).collect();
    let n = pts.len() as f32;
    let (mx, my) = (pts.iter().map(|p| p.0).sum::<f32>() / n, pts.iter().map(|p| p.1).sum::<f32>() / n);
    let num: f32 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let den: f32 = pts.iter().map(|p| (p.0 - mx) * (p.0 - mx)).sum();
    num / den
}

#[test]
fn roughness_flattens_the_leaf_spectrum() {
    let at = |rough: f32| {
        let mut s = plain(1.0);
        set(&mut s, "rough", rough);
        set(&mut s, "depth", 8.0);
        slope(&harmonics(steady(&play(&s, 45, 1.0)), 110.0, 63))
    };
    let (smooth, rough) = (at(0.1), at(0.9));
    assert!(rough - smooth >= 6.0, "slopes: {smooth:.1} dB/octave at 0.1, {rough:.1} at 0.9");
}

#[test]
fn nothing_aliases_on_the_top_note() {
    for mode in [0.0, 1.0] {
        let mut s = plain(mode);
        set(&mut s, "depth", 8.0);
        set(&mut s, "rough", 0.95);
        let out = play(&s, 108, 1.0);
        let (sp, n) = spectrum(steady(&out));
        let f = note_hz(108.0);
        let top = sp.iter().copied().fold(0.0, f32::max);
        for k in 2..sp.len() - 1 {
            let hz = k as f32 * SR / n as f32;
            if sp[k] > sp[k - 1] && sp[k] >= sp[k + 1] && db(sp[k] / top) > -80.0 && hz > 20.0 {
                let h = hz / f;
                assert!((h - h.round()).abs() < 0.01 && h.round() >= 1.0, "mode {mode}: a peak at {hz:.0} Hz ({:.1} dB) is not a harmonic", db(sp[k] / top));
                assert!(hz < 0.45 * SR + 50.0, "mode {mode}: a peak at {hz:.0} Hz above the top");
            }
        }
    }
}

#[test]
fn zoom_wraps_onto_itself() {
    let levels = |zoom: f32| {
        let mut s = plain(0.0);
        set(&mut s, "zoom", zoom);
        harmonics(steady(&play(&s, 45, 1.0)), 110.0, 16)
    };
    let (a, b) = (levels(0.0), levels(0.999));
    for k in 0..16 {
        if a[k] > -80.0 {
            assert!((a[k] - b[k]).abs() < 0.5, "harmonic {}: {:.2} dB at Zoom 0, {:.2} at 0.999", k + 1, a[k], b[k]);
        }
    }
    // a sweep from 0 to 1 over 2 s holds its level
    let s = plain(0.0);
    let zi = INFO.macros.iter().position(|m| m.id == "zoom").unwrap();
    let out = play_changing(&s, 45, 2.2, |s, t| s.parts[0].macros[zi] = (t / 2.0).min(1.0) * 0.999);
    let env: Vec<f32> = out[secs(0.1)..secs(2.1)].chunks_exact(secs(0.05)).map(|c| db(rms(c))).collect();
    let (lo, hi) = (env.iter().copied().fold(f32::MAX, f32::min), env.iter().copied().fold(f32::MIN, f32::max));
    assert!(hi - lo < 3.0, "the sweep's level moves {:.2} dB", hi - lo);
}

#[test]
fn a_saw_lfo_on_zoom_lifts_the_frond_family() {
    use synth_core::modulation::{Dest, LfoMode, LfoShape, Route, Source};
    // Endless Frond's patch: a slow global saw from Zoom 0 upward, Ratio 2
    let mut s = plain(0.0);
    set(&mut s, "ratio", 2.0);
    set(&mut s, "zoom", 0.5);
    let zi = INFO.macros.iter().position(|m| m.id == "zoom").unwrap();
    let p = &mut s.parts[0];
    p.lfo[0].shape = LfoShape::Saw;
    p.lfo[0].rate = 0.05;
    p.lfo[0].mode = LfoMode::Global;
    p.matrix[0] = Route { source: Source::Lfo1, dest: Dest::Macro(zi as u8), amount: 0.5 };
    let out = play(&s, 45, 6.5);
    let at = |t: f32| peak_in(&out[secs(t)..secs(t) + 32_768], 100.0, 160.0);
    let (early, late) = (at(0.5), at(5.5));
    // Zoom climbs 0.05 a second, so the note's own partial rises 2^0.25 in 5 s
    let want = 1200.0 * 0.25;
    assert!((cents(late, early) - want).abs() < 40.0, "the partial moved {:.0} cents ({early:.1} Hz to {late:.1}), not {want:.0}", cents(late, early));
}

#[test]
fn unfurl_grows_the_detail_in() {
    let mut s = plain(0.0);
    set(&mut s, "unfurl", 2.0);
    set(&mut s, "depth", 6.0);
    set(&mut s, "ratio", 2.5);
    // a little less rough, so the RMS normalisation moves generation 0 by under 1 dB
    set(&mut s, "rough", 0.4);
    let out = play(&s, 45, 2.7);
    let at = |t: f32, hz: f32| db(partial(&out[secs(t)..secs(t) + 8192], hz));
    let top = 110.0 * 2.5f32.powi(5);
    let grew = at(2.5, top) - at(0.2, top);
    assert!(grew >= 30.0, "the top generation grows {grew:.1} dB");
    let moved = at(2.5, 110.0) - at(0.2, 110.0);
    assert!(moved.abs() < 1.0, "generation 0 moves {moved:+.2} dB");
}

#[test]
fn depth_and_roughness_jumps_do_not_click() {
    let di = INFO.macros.iter().position(|m| m.id == "depth").unwrap();
    let ri = INFO.macros.iter().position(|m| m.id == "rough").unwrap();
    for mode in [0.0, 1.0] {
        let mut s = plain(mode);
        set(&mut s, "depth", 2.0);
        set(&mut s, "rough", 0.0);
        let (d8, r1) = (INFO.macros[di].unmap(8.0), 1.0);
        let out = play_changing(&s, 57, 1.5, |s, t| {
            if t >= 0.5 {
                s.parts[0].macros[di] = d8;
            }
            if t >= 0.8 {
                s.parts[0].macros[ri] = r1;
            }
        });
        let across = max_step(&out[secs(0.45)..secs(1.0)]);
        let after = max_step(&out[secs(1.1)..secs(1.5)]);
        assert!(across < 1.5 * after, "mode {mode}: steps of {across:.4} across the jumps, {after:.4} after");
    }
}

#[test]
fn the_level_holds_across_depth_and_roughness() {
    for mode in [0.0, 1.0] {
        let level = |depth: f32, rough: f32| {
            let mut s = plain(mode);
            set(&mut s, "depth", depth);
            set(&mut s, "rough", rough);
            db(rms(steady(&play(&s, 57, 1.0))))
        };
        let base = level(1.0, 0.5);
        for depth in 1..=8 {
            for rough in [0.0, 0.5, 1.0] {
                let d = level(depth as f32, rough) - base;
                assert!(d.abs() < 3.0, "mode {mode}, Depth {depth}, Roughness {rough}: {d:+.2} dB from Depth 1");
            }
        }
    }
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for i in 0..INFO.macros.len() {
        for v in [0.0, 1.0] {
            let mut s = fern();
            s.parts[0].macros[i] = v;
            for note in [0u8, 60, 127] {
                let out = play(&s, note, 0.3);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {v}, note {note}", INFO.macros[i].id);
                assert!(peak(&out) < 1.0, "{} at {v}, note {note}: peak {}", INFO.macros[i].id, peak(&out));
            }
        }
    }
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let s = fern();
    let events = [on(0, 57, 0.8), on(100, 60, 0.7), on(200, 64, 0.9), off(secs(1.0) as u32, 60)];
    let take = || render(&mut Synth::new(SR, BLOCK), &s, &events, 2.0);
    assert!(take() == take(), "two renders differ");
}

#[test]
fn a_released_note_falls_silent_and_stays_fast() {
    let s = fern();
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), off(secs(0.3) as u32, 57)], 1.0);
    assert!(db(peak(&out[secs(0.5)..])) < -80.0);
    let t = std::time::Instant::now();
    let _ = render(&mut synth, &s, &[], 5.0);
    assert!(t.elapsed().as_secs_f32() < 1.0);
}
