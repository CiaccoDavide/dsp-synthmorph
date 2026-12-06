//! Bounce, by ear and by clock: impacts land where the closed-form physics puts them,
//! their gaps and speeds fall by Bounciness, slower hits are duller as well as quieter,
//! each surface rings at its table's modes with mode 1 on the note, the balls come to
//! rest (or are caught), several balls interleave without flams, and nothing blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::bounce::{Bounce, INFO, SURFACE_TABLE};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Bounce.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

/// One voice driven straight through the engine in 32-sample calls: its left channel,
/// the engine (for its impact log) and the most impacts any call scheduled.
fn drive(set: &[(&str, f32)], note: f32, seconds: f32, release_at: Option<f32>) -> (Vec<f32>, Bounce, usize) {
    let mut e = Bounce::default();
    e.reset(SR, 256);
    let ctx = VoiceCtx { note, key: note as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false };
    e.start(0, &ctx);
    let mut out = Vec::with_capacity(secs(seconds));
    let mut most = 0;
    let mut released = false;
    while out.len() < secs(seconds) {
        if let Some(t) = release_at {
            if !released && out.len() >= secs(t) {
                e.release(0);
                released = true;
            }
        }
        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &ctx, &mut l, &mut r);
        most = most.max(e.impacts_last_call(0));
        out.extend_from_slice(&l);
    }
    (out, e, most)
}

fn impacts_s(e: &Bounce) -> Vec<f64> {
    e.impacts(0).iter().map(|t| t / SR as f64).collect()
}

fn bounce_settings(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Bounce;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn play(s: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, events, seconds)
}

#[test]
fn the_first_impact_lands_on_the_note_on_sample() {
    let x = play(&bounce_settings(&[]), &[on(1000, 57, 1.0)], 0.1);
    let first = x.iter().position(|v| v.abs() > 1e-6).unwrap();
    assert!((1000..=1001).contains(&first), "first sound at {first}");
}

#[test]
fn impacts_land_where_the_physics_puts_them() {
    let (_, e, _) = drive(&[("ring", 0.05)], 57.0, 2.5, None);
    let t = impacts_s(&e);
    for (k, want) in [0.0, 0.6773, 1.1853, 1.5663, 1.8520, 2.0663].iter().enumerate() {
        assert!((t[k] - want).abs() < 0.001, "impact {k} at {:.4} s, not {want}", t[k]);
    }
}

#[test]
fn the_gaps_shrink_by_bounciness() {
    for e_val in [0.6, 0.75, 0.9] {
        let (_, e, _) = drive(&[("bounce", e_val), ("roll", 0.0)], 57.0, 8.0, None);
        let t = impacts_s(&e);
        for k in 1..10 {
            let ratio = (t[k + 1] - t[k]) / (t[k] - t[k - 1]);
            assert!((ratio / e_val as f64 - 1.0).abs() < 0.01, "e {e_val}: gap {k} ratio {ratio:.4}");
        }
    }
}

#[test]
fn each_impact_is_quieter_by_bounciness() {
    let (x, e, _) = drive(&[("ring", 0.05), ("hardness", 0.0)], 57.0, 2.5, None);
    let t = e.impacts(0).to_vec();
    let peaks: Vec<f32> = (0..6).map(|k| db(peak(&x[t[k] as usize..t[k] as usize + secs(0.1)]))).collect();
    let want = 20.0 * 0.75f32.log10();
    for k in 1..6 {
        let step = peaks[k] - peaks[k - 1];
        assert!((step - want).abs() < 1.0, "impact {k}: {step:.2} dB, not {want:.2} ({peaks:.1?})");
    }
}

fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut a, mut b) = (0.0, 0.0);
    for (k, &m) in s.iter().enumerate() {
        let p = m * m;
        a += p * k as f32 * SR / n as f32;
        b += p;
    }
    a / b
}

#[test]
fn slower_impacts_are_duller() {
    // glass, whose upper modes ring as long as the first, so the pulse's colour shows
    let (x, e, _) = drive(&[("surface", 1.0), ("ring", 0.05), ("hardness", 1.0)], 69.0, 2.5, None);
    let t = e.impacts(0).to_vec();
    // over each impact's first 21 ms, its attack
    let c = |k: usize| centroid(&x[t[k] as usize..t[k] as usize + 1024]);
    let (first, fifth) = (c(0), c(4));
    assert!(fifth < 0.75 * first, "centroid {first:.0} Hz at the first impact, {fifth:.0} at the fifth");
}

/// The level-weighted peak frequency between `lo` and `hi`, interpolated.
fn peak_between(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

#[test]
fn mode_1_sits_on_the_note_on_every_surface() {
    for surface in 0..4 {
        let (x, _, _) = drive(&[("surface", surface as f32), ("ring", 1.0), ("height", 4.0), ("gravity", 1.0)], 57.0, 1.5, None);
        let hz = peak_between(&x[..65_536], 200.0, 240.0);
        let cents = 1200.0 * (hz / 220.0).log2();
        assert!(cents.abs() < 5.0, "surface {surface}: {hz:.2} Hz");
    }
}

#[test]
fn each_surface_rings_at_its_table_modes() {
    for (i, table) in SURFACE_TABLE.iter().enumerate() {
        let f0 = note_hz(69.0);
        let (x, _, _) = drive(&[("surface", i as f32), ("ring", 2.0), ("hardness", 1.0), ("height", 4.0), ("gravity", 1.0)], 69.0, 1.5, None);
        let (s, n) = spectrum(&x[..65_536]);
        // the three strongest local maxima
        let mut peaks: Vec<usize> = (2..s.len() - 2).filter(|&k| s[k] > s[k - 1] && s[k] >= s[k + 1] && s[k] > s[k - 2] && s[k] >= s[k + 2]).collect();
        peaks.sort_by(|&a, &b| s[b].total_cmp(&s[a]));
        for &k in &peaks[..3] {
            let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
            let hz = (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32;
            let off = table.ratios.iter().map(|r| (1200.0 * (hz / (f0 * r)).log2()).abs()).fold(f32::MAX, f32::min);
            assert!(off < 10.0, "surface {i}: a peak at {hz:.1} Hz is {off:.1} cents from every mode");
        }
    }
}

#[test]
fn the_balls_come_to_rest_and_fall_silent() {
    let ring = 0.05;
    let (x, e, _) = drive(&[("roll", 0.0), ("ring", ring)], 57.0, 5.0, None);
    let t = e.impacts(0);
    let last = *t.last().unwrap() as usize;
    // the roll threshold: the gap after the last impact would be under 2 ms
    let gaps: Vec<f64> = t.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.last().unwrap() * 0.75 < 0.002 * SR as f64 * 1.01, "stopped at a gap of {} samples", gaps.last().unwrap());
    assert!(db(peak(&x[last + secs(5.0 * ring)..])) < -90.0);
    assert!(e.finished(0), "the voice should report finished");
}

#[test]
fn catch_stops_the_balls_and_the_surface_rings_out() {
    let ring = 0.4;
    let (x, e, _) = drive(&[("catch", 1.0), ("ring", ring), ("roll", 0.0)], 57.0, 2.0, Some(1.0));
    assert!(impacts_s(&e).iter().all(|&t| t < 1.0), "an impact after the catch");
    // the tail decays at 60 dB per Ring (mode 1 outlasts the shorter ones)
    let env: Vec<f32> = x[secs(1.1)..secs(1.5)].chunks_exact(secs(0.02)).map(|c| db(peak(c))).collect();
    let slope = (env[env.len() - 1] - env[0]) / (0.02 * (env.len() - 1) as f32);
    let want = -60.0 / ring;
    assert!((slope / want - 1.0).abs() < 0.1, "decays at {slope:.1} dB/s, not {want:.1}");
    // Keep bouncing: the same impacts as a held note
    let (_, kept, _) = drive(&[("ring", ring)], 57.0, 3.0, Some(1.0));
    let (_, held, _) = drive(&[("ring", ring)], 57.0, 3.0, None);
    assert_eq!(kept.impacts(0), held.impacts(0));
}

#[test]
fn several_balls_interleave_without_flams() {
    let count = |balls: f32| {
        let (_, e, _) = drive(&[("balls", balls), ("scatter", 0.5)], 57.0, 2.0, None);
        let mut t = impacts_s(&e);
        t.sort_by(f64::total_cmp);
        t
    };
    let (one, four) = (count(1.0), count(4.0));
    assert!(four.len() >= 3 * one.len(), "{} impacts with four balls, {} with one", four.len(), one.len());
    for w in four.windows(2) {
        assert!(w[1] - w[0] >= 0.0005, "impacts at {:.5} and {:.5} s", w[0], w[1]);
    }
}

#[test]
fn doubling_gravity_shortens_every_gap_by_root_2() {
    let gaps = |g: f32| {
        let (_, e, _) = drive(&[("gravity", g)], 57.0, 3.0, None);
        impacts_s(&e).windows(2).map(|w| w[1] - w[0]).take(8).collect::<Vec<_>>()
    };
    let (a, b) = (gaps(9.81), gaps(19.62));
    for k in 0..8 {
        let ratio = a[k] / b[k];
        assert!((ratio / 2f64.sqrt() - 1.0).abs() < 0.01, "gap {k}: ratio {ratio:.4}");
    }
}

#[test]
fn a_hail_of_balls_on_a_long_ring_stays_bounded() {
    for surface in 0..4 {
        let set = [("bounce", 0.98), ("gravity", 100.0), ("height", 0.05), ("balls", 8.0), ("surface", surface as f32), ("ring", 5.0)];
        let (x, _, most) = drive(&set, 60.0, 10.0, None);
        assert!(x.iter().all(|v| v.is_finite()), "surface {surface}");
        assert!(peak(&x) < 1.0, "surface {surface}: peak {:.3}", peak(&x));
        assert!(most <= 8, "surface {surface}: {most} impacts in one call");
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for surface in 0..4 {
        let s = bounce_settings(&[("surface", surface as f32)]);
        let level = db(peak(&play(&s, &[on(0, 57, 1.0)], 1.0)));
        assert!((-12.0..=0.0).contains(&level), "surface {surface}: {level:.1} dBFS");
    }
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut s = bounce_settings(&[]);
            s.parts[0].macros[i] = v;
            let x = play(&s, &[on(0, 60, 1.0), on(100, 67, 1.0), on(200, 127, 1.0), on(300, 0, 1.0), off(10_000, 60)], 1.0);
            assert!(x.iter().all(|v| v.is_finite()), "{} at {v}", spec.id);
        }
    }
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let s = bounce_settings(&[("balls", 5.0), ("scatter", 0.8), ("roll", 1.0)]);
    let ev = [on(0, 57, 1.0), on(1000, 64, 0.8), on(30_000, 60, 0.6), off(40_000, 57)];
    assert_eq!(play(&s, &ev, 3.0), play(&s, &ev, 3.0));
}

#[test]
fn a_finished_bounce_frees_its_voice_with_the_key_held() {
    let s = bounce_settings(&[("ring", 0.05), ("bounce", 0.5)]);
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 57, 1.0)], 4.0);
    assert_eq!(synth.active_voices(0), 0, "the voice should end on its own");
    let t = std::time::Instant::now();
    render(&mut synth, &s, &[], 10.0);
    assert!(t.elapsed().as_secs_f32() < 2.0);
}

