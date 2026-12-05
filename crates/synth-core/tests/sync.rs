//! The Rip (hard sync) engine, heard from outside: it plays the master's pitch whatever
//! Sync is, the sweep slides the peak down (or up) the harmonics, the resets don't
//! alias (a naive reset in the same test does), a swept Sync doesn't zipper, Sub, Ring
//! and the pulse do what they say, a legato step doesn't rip again, fast repeats don't
//! click, and nothing runs away.

mod common;
use common::*;
use synth_core::engines::sync::INFO;
use synth_core::envelope::Adsr;
use synth_core::modulation::{Dest, LfoShape, Route, Source};
use synth_core::{note_hz, EngineKind, PlayMode, Settings, Synth};

fn rip() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Sync;
    p.macros = EngineKind::Sync.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap()
}

fn play(s: &Settings, note: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, velocity)], seconds)
}

/// A static tone: no sweep, the filter wide open, no resonance.
fn still() -> Settings {
    let mut s = rip();
    set(&mut s, "sweep", 0.0);
    set(&mut s, "tone", 20_000.0);
    set(&mut s, "reso", 0.0);
    s
}

fn steady(x: &[f32]) -> &[f32] {
    &x[secs(0.3)..secs(0.3) + 32_768]
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// The strongest component that is not a harmonic of `f`, in dB under the strongest
/// harmonic, and where it is.
fn worst_inharmonic(x: &[f32], f: f32) -> (f32, f32) {
    let (spec, n) = spectrum(x);
    let hz = |k: usize| k as f32 * SR / n as f32;
    let strongest = spec.iter().cloned().fold(0.0, f32::max);
    let mut worst = (f32::MIN, 0.0);
    for (k, v) in spec.iter().enumerate() {
        let h = hz(k);
        if h < 40.0 || (h - (h / f).round() * f).abs() < 40.0 {
            continue;
        }
        let rel = db(v / strongest);
        if rel > worst.0 {
            worst = (rel, h);
        }
    }
    worst
}

/// The harmonic (from `lowest` up) of `f` with the most energy in a 1024-sample window
/// centred on `t` seconds.
fn loudest_harmonic(x: &[f32], f: f32, t: f32, lowest: usize) -> usize {
    let c = secs(t);
    let w = &x[c - 512..c + 512];
    (lowest..40).max_by(|&a, &b| partial(w, f * a as f32).total_cmp(&partial(w, f * b as f32))).unwrap()
}

#[test]
fn it_plays_the_masters_pitch_with_or_without_sync() {
    for sync in [0.0, 7.3] {
        let mut s = still();
        set(&mut s, "sync", sync);
        let out = play(&s, 69, 1.0, 1.2);
        let x = steady(&out);
        let hz = peak_in(x, 400.0, 480.0);
        let cents = 1200.0 * (hz / 440.0).log2();
        assert!(cents.abs() < 1.0, "Sync {sync}: {hz:.3} Hz, {cents:.2} ct");
        let (rel, at) = worst_inharmonic(x, 440.0);
        assert!(rel <= -50.0, "Sync {sync}: an inharmonic component at {at:.0} Hz, {rel:.1} dB");
    }
}

#[test]
fn the_sweep_slides_the_peak_down_the_harmonics() {
    let mut s = rip();
    set(&mut s, "sync", 12.0);
    set(&mut s, "sweep", 24.0);
    set(&mut s, "sdecay", 0.3);
    set(&mut s, "velsweep", 0.0);
    set(&mut s, "tone", 20_000.0);
    let out = play(&s, 45, 1.0, 1.8);
    let f = note_hz(45.0);
    let (early, late) = (loudest_harmonic(&out, f, 0.02, 2), loudest_harmonic(&out, f, 1.5, 2));
    assert!(early >= 6, "the peak at harmonic {early} at the start");
    assert!(late <= 3, "the peak at harmonic {late} 1.5 s in");
}

#[test]
fn a_negative_sweep_with_an_attack_rises_into_the_note() {
    let mut s = rip();
    set(&mut s, "sync", 12.0);
    set(&mut s, "sweep", -24.0);
    set(&mut s, "sattack", 0.5);
    set(&mut s, "velsweep", 0.0);
    set(&mut s, "tone", 20_000.0);
    let out = play(&s, 45, 1.0, 0.8);
    let f = note_hz(45.0);
    let (early, later) = (loudest_harmonic(&out, f, 0.02, 1), loudest_harmonic(&out, f, 0.4, 1));
    assert!(later < early, "harmonic {early} at the start, {later} 400 ms in");
}

/// A naive hard-synced saw at note 84, Sync 30, at 48 kHz: no corrections at all.
fn naive_sync() -> Vec<f32> {
    let f = note_hz(84.0);
    let (dt, sdt) = (f / SR, f * (30.0f32 / 12.0).exp2() / SR);
    let (mut pm, mut ps) = (0.0f32, 0.0f32);
    (0..secs(1.2))
        .map(|_| {
            pm += dt;
            ps += sdt;
            if pm >= 1.0 {
                pm -= 1.0;
                ps = pm / dt * sdt;
            }
            ps -= ps.floor();
            0.3 * (2.0 * ps - 1.0)
        })
        .collect()
}

#[test]
fn hard_sync_does_not_alias() {
    let f = note_hz(84.0);
    let (naive, _) = worst_inharmonic(steady(&naive_sync()), f);
    assert!(naive > -35.0, "the naive reset should alias: {naive:.1} dB");
    for (wave, limit) in [(0.0, -50.0), (2.0, -55.0)] {
        let mut s = still();
        set(&mut s, "wave", wave);
        set(&mut s, "sync", 30.0);
        let out = play(&s, 84, 1.0, 1.2);
        let (rel, at) = worst_inharmonic(steady(&out), f);
        assert!(rel <= limit, "wave {wave}: an inharmonic component at {at:.0} Hz, {rel:.1} dB (the naive one {naive:.1} dB)");
    }
}

#[test]
fn a_sync_swept_by_an_lfo_does_not_zipper() {
    let mut s = still();
    set(&mut s, "sync", 24.0);
    s.parts[0].lfo[0].shape = LfoShape::Triangle;
    s.parts[0].lfo[0].rate = 0.5;
    s.parts[0].matrix[0] = Route { source: Source::Lfo1, dest: Dest::Macro(index("sync") as u8), amount: 0.5 };
    let out = play(&s, 48, 1.0, 2.0);
    // the tone's own steepest steps over the swept range
    let own = (0..=12)
        .map(|k| {
            let mut t = still();
            set(&mut t, "sync", 4.0 * k as f32);
            max_step(steady(&play(&t, 48, 1.0, 1.2)))
        })
        .fold(0.0, f32::max);
    let swept = max_step(&out[secs(0.1)..]);
    assert!(swept < 1.1 * own + 0.02, "swept max step {swept:.3}, the static tones' {own:.3}");
}

#[test]
fn sub_adds_an_octave_below() {
    let f = note_hz(57.0);
    // Sync 0, so the fundamental is strong (at whole octaves of Sync it all but vanishes)
    let rel = |sub: f32| {
        let mut s = still();
        set(&mut s, "sync", 0.0);
        set(&mut s, "sub", sub);
        let out = play(&s, 57, 1.0, 1.2);
        let x = steady(&out);
        db(partial(x, 0.5 * f) / partial(x, f))
    };
    let (on_, off_) = (rel(1.0), rel(0.0));
    assert!(on_ >= -12.0, "Sub 1: f0/2 at {on_:.1} dB");
    assert!(off_ <= -60.0, "Sub 0: f0/2 at {off_:.1} dB");
}

#[test]
fn ring_changes_the_spectrum_without_dc() {
    let spec = |ring: f32| {
        let mut s = still();
        set(&mut s, "sync", 19.0);
        set(&mut s, "ring", ring);
        let out = play(&s, 57, 1.0, 1.2);
        let x = steady(&out).to_vec();
        let mean = x.iter().sum::<f32>() / x.len() as f32;
        (spectrum(&x).0, db(mean.abs()))
    };
    let ((a, _), (b, dc)) = (spec(0.0), spec(1.0));
    let dot: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    let norm = (a.iter().map(|x| x * x).sum::<f32>() * b.iter().map(|x| x * x).sum::<f32>()).sqrt();
    let corr = dot / norm;
    assert!(corr < 0.9, "Ring 1 against Ring 0: correlation {corr:.3}");
    assert!(dc < -40.0, "Ring 1: DC at {dc:.1} dB");
}

#[test]
fn a_square_pulse_has_no_even_harmonics() {
    let mut s = still();
    set(&mut s, "wave", 1.0);
    set(&mut s, "width", 0.5);
    set(&mut s, "sync", 0.0);
    let out = play(&s, 57, 1.0, 1.2);
    let x = steady(&out);
    let f = note_hz(57.0);
    let h1 = partial(x, f);
    for k in [2.0, 4.0, 6.0] {
        let rel = db(partial(x, k * f) / h1);
        assert!(rel <= -35.0, "harmonic {k}: {rel:.1} dB");
    }
}

#[test]
fn a_legato_step_glides_without_ripping_again() {
    let mut s = rip();
    set(&mut s, "sync", 12.0);
    set(&mut s, "sweep", 24.0);
    set(&mut s, "sdecay", 0.3);
    set(&mut s, "velsweep", 0.0);
    set(&mut s, "tone", 20_000.0);
    s.parts[0].mode = PlayMode::Legato;
    s.parts[0].glide = 0.1;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 45, 1.0), on(secs(1.0) as u32, 52, 1.0), off(secs(1.05) as u32, 45)], 1.8);
    let (f1, f2) = (note_hz(45.0), note_hz(52.0));
    let before = loudest_harmonic(&out, f1, 0.95, 2);
    let after = loudest_harmonic(&out, f2, 1.15, 2);
    assert!(after <= before, "the peak went from harmonic {before} to {after}: the sweep restarted");
    // the pitch glides: halfway through the glide it sits between the two notes
    let mid = peak_in(&out[secs(1.05) - 1024..secs(1.05) + 1024], f1 * 0.95, f2 * 1.05);
    let end = peak_in(&out[secs(1.3)..secs(1.3) + 16_384], f2 * 0.9, f2 * 1.1);
    assert!(mid > f1 * 1.03 && mid < f2 * 0.97, "50 ms into the glide at {mid:.1} Hz ({f1:.1} to {f2:.1})");
    assert!((1200.0 * (end / f2).log2()).abs() < 5.0, "it lands at {end:.1} Hz, not {f2:.1}");
}

#[test]
fn fast_repeats_start_without_a_click() {
    let mut s = rip();
    s.parts[0].amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.01 };
    set(&mut s, "tone", 3000.0);
    let mut events = Vec::new();
    for k in 0..16u32 {
        events.push(on(k * 2400, 60, 1.0));
        events.push(off(k * 2400 + 1800, 60));
    }
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 1.0);
    let held = play(&s, 60, 1.0, 0.5);
    let steady = max_step(&held[secs(0.02)..]);
    assert!(max_step(&out) < 1.1 * steady + 0.02, "max step {:.3}, the held tone's {steady:.3}", max_step(&out));
}

#[test]
fn a_note_from_silence_starts_without_a_jump() {
    let mut s = rip();
    set(&mut s, "tone", 20_000.0);
    set(&mut s, "sub", 1.0);
    set(&mut s, "master", 1.0);
    // a first note, a gap long enough for the voice to end, and a second on the same slot
    let mut synth = Synth::new(SR, BLOCK);
    let gap = secs(1.0) as u32;
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.2) as u32, 60), on(gap, 60, 1.0)], 1.2);
    let first = out[gap as usize..gap as usize + 4].iter().map(|x| x.abs()).fold(0.0, f32::max);
    let held = max_step(&out[gap as usize + secs(0.05)..]);
    assert!(first < held, "the note's first samples reach {first:.3}; the held tone steps {held:.3}");
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for note in [36u8, 60, 84] {
        let p = db(peak(&play(&rip(), note, 1.0, 1.0)));
        assert!((-12.0..0.0).contains(&p), "note {note}: peak {p:.1} dBFS");
    }
}

#[test]
fn everything_at_full_stays_finite_and_under_full_scale() {
    for wave in [0.0, 1.0, 2.0] {
        for mwave in [0.0, 1.0] {
            for note in [24u8, 60, 108] {
                let mut s = rip();
                for (id, v) in [("drive", 1.0), ("reso", 1.0), ("ring", 1.0), ("sub", 1.0), ("master", 1.0), ("sync", 48.0), ("sweep", 48.0)] {
                    set(&mut s, id, v);
                }
                set(&mut s, "wave", wave);
                set(&mut s, "mwave", mwave);
                let out = play(&s, note, 1.0, 0.6);
                assert!(out.iter().all(|x| x.is_finite()), "wave {wave}, master {mwave}, note {note}: not finite");
                assert!(peak(&out) < 1.0, "wave {wave}, master {mwave}, note {note}: peak {}", peak(&out));
            }
        }
    }
}

#[test]
fn every_macro_at_each_end_stays_finite() {
    for m in INFO.macros {
        for v in [m.min, m.max] {
            for note in [24u8, 69, 108] {
                let mut s = rip();
                set(&mut s, m.id, v);
                let out = play(&s, note, 1.0, 0.5);
                assert!(out.iter().all(|x| x.is_finite()), "{} = {v}, note {note}: not finite", m.id);
                assert!(peak(&out) < 1.0, "{} = {v}, note {note}: peak {}", m.id, peak(&out));
            }
        }
    }
}

#[test]
fn the_same_notes_render_the_same() {
    let s = rip();
    assert_eq!(play(&s, 60, 0.8, 0.5), play(&s, 60, 0.8, 0.5));
}

#[test]
fn the_tail_falls_silent_and_stays_fast() {
    let s = rip();
    let mut synth = Synth::new(SR, BLOCK);
    let start = std::time::Instant::now();
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 8.0);
    let took = start.elapsed().as_secs_f32();
    let tail = db(peak(&out[secs(2.0)..]));
    assert!(tail < -80.0, "tail at {tail:.0} dB");
    assert!(took < 3.0, "8 s took {took:.2} s to render");
}

