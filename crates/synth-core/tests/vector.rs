//! The Compass (vector) engine: it sounds at its pitch and East plays at Interval, each
//! corner plays only its own source, the centre is a quarter of a corner, a Circle path
//! swings the blend at its rate, Once stops and Bounce comes back, the fastest paths
//! never click, Wander differs from note to note, high notes don't alias, Noise follows
//! the key, velocity opens the filter, and every macro's ends stay finite and under
//! full scale.

mod common;
use common::*;
use synth_core::engines::vector::{m, INFO, LOOPS, PATHS, WAVES};
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Event, Settings, Synth};

fn wave(name: &str) -> f32 {
    WAVES.iter().position(|w| *w == name).unwrap() as f32
}
fn path(name: &str) -> f32 {
    PATHS.iter().position(|w| *w == name).unwrap() as f32
}
fn looping(name: &str) -> f32 {
    LOOPS.iter().position(|w| *w == name).unwrap() as f32
}

/// Part 1 on Compass, the amp envelope holding; every source Off, no detune, the filter
/// wide open with no resonance or velocity, the position held at the centre, unless
/// `pairs` say otherwise.
fn compass(pairs: &[(usize, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Vector;
    p.macros = EngineKind::Vector.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.2 };
    let base = [
        (m::NORTH, 0.0),
        (m::EAST, 0.0),
        (m::SOUTH, 0.0),
        (m::WEST, 0.0),
        (m::DETUNE, 0.0),
        (m::CUTOFF, 20_000.0),
        (m::RESO, 0.0),
        (m::VELCUT, 0.0),
        (m::PATH, 0.0),
    ];
    for (i, v) in base.into_iter().chain(pairs.iter().copied()) {
        p.macros[i] = INFO.macros[i].unmap(v);
    }
    s
}

fn play(s: &Settings, events: &[Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, events, seconds)
}

fn note(s: &Settings, n: u8, seconds: f32) -> Vec<f32> {
    play(s, &[on(0, n, 0.8)], seconds)
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The amplitude of the component at exactly `hz` (a Hann-windowed projection).
fn amp_at(x: &[f32], hz: f32) -> f32 {
    let n = x.len();
    let (mut re, mut im, mut wsum) = (0.0f64, 0.0f64, 0.0f64);
    for (i, &v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
        let ph = std::f64::consts::TAU * hz as f64 * i as f64 / SR as f64;
        re += w * v as f64 * ph.cos();
        im += w * v as f64 * ph.sin();
        wsum += w;
    }
    (2.0 * (re * re + im * im).sqrt() / wsum) as f32
}

/// The level of the component at `hz` in frames of `frame` seconds, from `from` to `to`.
fn levels(x: &[f32], hz: f32, frame: f32, from: f32, to: f32) -> Vec<f32> {
    let len = secs(frame);
    let mut out = Vec::new();
    let mut at = secs(from);
    while at + len <= secs(to).min(x.len()) {
        out.push(amp_at(&x[at..at + len], hz));
        at += len;
    }
    out
}

/// The spectral centroid of `x`, in Hz.
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, v) in s.iter().enumerate() {
        num += v * k as f32 * SR / n as f32;
        den += v;
    }
    num / den.max(1e-12)
}

/// The strongest component outside `hz` ± 40 Hz, relative to the strongest overall, in dB.
fn others(x: &[f32], hz: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |f: f32| (f * n as f32 / SR) as usize;
    let all = s.iter().fold(0.0f32, |m, &v| m.max(v));
    let rest = s.iter().enumerate().filter(|(k, _)| *k < bin(hz - 40.0) || *k > bin(hz + 40.0)).fold(0.0f32, |m, (_, &v)| m.max(v));
    db(rest / all)
}

#[test]
fn a_note_sounds_at_its_pitch_and_east_at_its_interval() {
    let x = note(&compass(&[(m::NORTH, wave("Sine")), (m::Y, 1.0)]), 69, 1.2);
    let hz = peak_hz(&x[secs(0.2)..]);
    assert!(cents(hz, 440.0).abs() < 1.0, "North on note 69 measured {hz:.2} Hz");
    let x = note(&compass(&[(m::EAST, wave("Sine")), (m::INTERVAL, 12.0), (m::X, 1.0)]), 69, 1.2);
    let hz = peak_hz(&x[secs(0.2)..]);
    assert!(cents(hz, 880.0).abs() < 1.0, "East at Interval 12 measured {hz:.2} Hz");
}

#[test]
fn each_corner_plays_only_its_own_source() {
    // the Sine goes round the corners, the others are Saws (East and West a fifth up)
    let corners = [(m::NORTH, 0.0, 1.0, 0.0), (m::EAST, 1.0, 0.0, 7.0), (m::SOUTH, 0.0, -1.0, 0.0), (m::WEST, -1.0, 0.0, 7.0)];
    for &(sine, x, y, st) in &corners {
        let mut pairs: Vec<(usize, f32)> = corners.iter().map(|&(c, ..)| (c, wave(if c == sine { "Sine" } else { "Saw" }))).collect();
        pairs.extend([(m::INTERVAL, 7.0), (m::X, x), (m::Y, y)]);
        let out = note(&compass(&pairs), 69, 1.2);
        let hz = synth_core::note_hz(69.0 + st);
        let r = others(&out[secs(0.2)..], hz);
        assert!(r < -80.0, "at corner {sine}, something besides the {hz:.0} Hz sine is at {r:.1} dB");
    }
}

#[test]
fn the_centre_plays_a_corner_at_a_quarter() {
    let corner = note(&compass(&[(m::NORTH, wave("Sine")), (m::Y, 1.0)]), 69, 1.0);
    let centre = note(&compass(&[(m::NORTH, wave("Sine"))]), 69, 1.0);
    let d = db(rms(&centre[secs(0.2)..]) / rms(&corner[secs(0.2)..]));
    assert!((d + 12.04).abs() < 0.1, "the centre is {d:.2} dB from the corner");
}

#[test]
fn related_waves_do_not_dip_in_the_middle() {
    // the same Saw at every corner: wherever the position is, the level holds
    let all: Vec<(usize, f32)> = [m::NORTH, m::EAST, m::SOUTH, m::WEST].iter().map(|&c| (c, wave("Saw"))).chain([(m::INTERVAL, 0.0)]).collect();
    let at = |x: f32, y: f32| {
        let mut p = all.clone();
        p.extend([(m::X, x), (m::Y, y)]);
        rms(&note(&compass(&p), 57, 0.8)[secs(0.2)..])
    };
    let corner = at(0.0, 1.0);
    for (x, y) in [(0.0, 0.0), (0.5, 0.5), (-0.3, -0.2)] {
        let d = db(at(x, y) / corner);
        assert!(d.abs() < 0.1, "({x}, {y}) is {d:.2} dB from a corner");
    }
}

#[test]
fn a_circle_swings_the_blend_at_its_rate() {
    let s = compass(&[(m::NORTH, wave("Sine")), (m::PATH, path("Circle")), (m::PATHTIME, 1.0), (m::SIZE, 1.0), (m::LOOP, looping("Loop"))]);
    let x = note(&s, 69, 4.2);
    let corner = rms(&note(&compass(&[(m::NORTH, wave("Sine")), (m::Y, 1.0)]), 69, 1.0)[secs(0.2)..]) * std::f32::consts::SQRT_2;
    // 5 ms frames: the blend peaks sharply as the path rounds the corner, and a longer
    // frame averages the top of that peak away
    let frame = 0.005;
    let env = levels(&x, 440.0, frame, 0.2, 4.2);
    let (top, bottom) = env.iter().fold((0.0f32, 1.0f32), |(a, b), &v| (a.max(v), b.min(v)));
    assert!(db(top / corner).abs() < 0.3, "the top of the swing is {:.2} dB from the corner", db(top / corner));
    assert!(db(bottom / corner) < -60.0, "the bottom of the swing is only {:.1} dB down", db(bottom / corner));
    // its rate: the strongest swing between 0.5 and 2 Hz
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let mut best = (0.0, 0.0);
    let mut f = 0.5;
    while f < 2.0 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in env.iter().enumerate() {
            let ph = std::f32::consts::TAU * f * i as f32 * frame;
            re += (v - mean) * ph.cos();
            im += (v - mean) * ph.sin();
        }
        if re * re + im * im > best.1 {
            best = (f, re * re + im * im);
        }
        f += 0.001;
    }
    assert!((best.0 - 1.0f32).abs() < 0.02, "the blend swings at {:.3} Hz", best.0);
}

#[test]
fn a_once_path_stops_at_its_end() {
    let s = compass(&[(m::NORTH, wave("Sine")), (m::SOUTH, wave("Saw")), (m::PATH, path("N to S")), (m::PATHTIME, 0.5), (m::LOOP, looping("Once"))]);
    let x = note(&s, 57, 1.2);
    let frame = |t: f32| spectrum(&x[secs(t)..secs(t) + 4096]).0;
    let diff = |a: &[f32], b: &[f32]| {
        let d: f32 = a.iter().zip(b).map(|(p, q)| (p - q) * (p - q)).sum();
        let e: f32 = a.iter().map(|p| p * p).sum();
        10.0 * (d / e).log10()
    };
    let (a, b, c) = (frame(0.05), frame(0.6), frame(1.0));
    assert!(diff(&a, &b) > -20.0, "the path didn't move: {:.1} dB", diff(&a, &b));
    assert!(diff(&b, &c) < -60.0, "after its end the spectrum still changes by {:.1} dB", diff(&b, &c));
}

#[test]
fn a_bounce_comes_back_after_two_trips() {
    let s = compass(&[(m::NORTH, wave("Sine")), (m::PATH, path("N to S")), (m::PATHTIME, 1.0), (m::LOOP, looping("Bounce"))]);
    let x = note(&s, 69, 2.6);
    let env = levels(&x, 440.0, 0.005, 1.5, 2.5);
    let (i, _) = env.iter().enumerate().fold((0, 0.0f32), |b, (i, &v)| if v > b.1 { (i, v) } else { b });
    let t = 1.5 + (i as f32 + 0.5) * 0.005;
    assert!((t - 2.0).abs() <= 0.02, "North is loudest again at {t:.3} s");
}

#[test]
fn the_fastest_paths_never_click() {
    // two sines in phase: whatever the blend does, no step may be much steeper than the
    // sine's own; a looping sweep jumps back once a trip, and glides instead
    let sine_step = (std::f32::consts::TAU * 440.0 / SR).sin();
    for (name, lp) in [("Circle", "Loop"), ("N to S", "Loop"), ("Eight", "Bounce")] {
        let s = compass(&[(m::NORTH, wave("Sine")), (m::EAST, wave("Sine")), (m::INTERVAL, 0.0), (m::PATH, path(name)), (m::PATHTIME, 0.05), (m::LOOP, looping(lp))]);
        let x = note(&s, 69, 1.0);
        let step = max_step(&x[secs(0.05)..]);
        assert!(step < 1.25 * sine_step, "{name}: a step of {step:.4}, the sine's own is {sine_step:.4}");
    }
}

#[test]
fn wander_takes_a_different_road_each_note() {
    let s = compass(&[(m::NORTH, wave("Sine")), (m::PATH, path("Wander")), (m::PATHTIME, 2.0)]);
    let x = play(&s, &[on(0, 69, 0.8), off(secs(2.0) as u32, 69), on(secs(3.0) as u32, 69, 0.8)], 5.0);
    let a = levels(&x, 440.0, 0.02, 0.1, 2.0);
    let b = levels(&x, 440.0, 0.02, 3.1, 5.0);
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let (ma, mb) = (mean(a), mean(b));
    let cov: f32 = a.iter().zip(b).map(|(p, q)| (p - ma) * (q - mb)).sum();
    let va: f32 = a.iter().map(|p| (p - ma) * (p - ma)).sum();
    let vb: f32 = b.iter().map(|q| (q - mb) * (q - mb)).sum();
    let r = cov / (va * vb).sqrt();
    assert!(va > 0.0 && vb > 0.0, "Wander didn't move");
    assert!(r < 0.9, "two notes wandered alike: correlation {r:.2}");
}

#[test]
fn high_notes_do_not_alias() {
    let all: Vec<(usize, f32)> = [m::NORTH, m::EAST, m::SOUTH, m::WEST].iter().map(|&c| (c, wave("Saw"))).chain([(m::INTERVAL, 0.0), (m::X, 0.2), (m::Y, 0.1)]).collect();
    let x = note(&compass(&all), 96, 1.0);
    let x = &x[secs(0.2)..];
    let f0 = synth_core::note_hz(96.0);
    let below = band_peak(x, 20.0, 0.95 * f0);
    assert!(db(below / peak(x)) < -60.0, "{:.1} dB below f0", db(below / peak(x)));
}

#[test]
fn noise_follows_the_key() {
    let s = compass(&[(m::NORTH, wave("Noise")), (m::Y, 1.0)]);
    let low = centroid(&note(&s, 60, 1.0)[secs(0.1)..]);
    let high = centroid(&note(&s, 84, 1.0)[secs(0.1)..]);
    // two octaves apart, the filter's cutoffs are 4× apart; the low note's tail lifts its
    // centroid and the high note's is pressed under Nyquist, so allow 1.5 octaves (D58)
    assert!((high / low).log2() >= 1.5, "Noise's centroid moved only from {low:.0} to {high:.0} Hz");
}

#[test]
fn velocity_opens_the_filter() {
    let s = compass(&[(m::NORTH, wave("Saw")), (m::Y, 1.0), (m::CUTOFF, 400.0), (m::VELCUT, 1.0)]);
    let at = |vel: f32| centroid(&play(&s, &[on(0, 45, vel)], 0.8)[secs(0.2)..]);
    let (soft, hard) = (at(0.2), at(1.0));
    assert!((hard / soft).log2() >= 0.7, "Vel cutoff 1: the centroid moved only from {soft:.0} to {hard:.0} Hz");
}

#[test]
fn every_macro_at_either_end_stays_finite_and_under_full_scale() {
    for i in 0..INFO.macros.len() {
        for end in [0.0, 1.0] {
            let mut s = Settings::default();
            s.parts[0].engine = EngineKind::Vector;
            s.parts[0].macros = EngineKind::Vector.default_macros();
            s.parts[0].macros[m::RESO] = 1.0;
            s.parts[0].macros[i] = end;
            for n in [24u8, 60, 108] {
                let x = play(&s, &[on(0, n, 1.0)], 0.5);
                assert!(x.iter().all(|v| v.is_finite()), "{} at {end}, note {n}: not finite", INFO.macros[i].name);
                assert!(peak(&x) < 1.0, "{} at {end}, note {n}: peaks at {:.2} dBFS", INFO.macros[i].name, db(peak(&x)));
            }
        }
    }
}

#[test]
fn a_note_sounds_at_a_sensible_level() {
    let mut s = Settings::default();
    s.parts[0].engine = EngineKind::Vector;
    s.parts[0].macros = EngineKind::Vector.default_macros();
    let x = play(&s, &[on(0, 57, 1.0)], 1.0);
    let p = db(peak(&x[secs(0.1)..]));
    assert!((-12.0..0.0).contains(&p), "the default sound peaks at {p:.1} dBFS");
}

#[test]
fn a_released_note_fades_to_silence_quickly_and_cheaply() {
    let t = std::time::Instant::now();
    let s = compass(&[(m::NORTH, wave("Saw")), (m::SOUTH, wave("Noise")), (m::PATH, path("Circle"))]);
    let x = play(&s, &[on(0, 57, 0.8), off(secs(0.5) as u32, 57)], 6.0);
    assert!(db(peak(&x[secs(0.5 + 0.25)..])) < -80.0, "still sounding after the release");
    assert!(t.elapsed().as_secs_f32() < 3.0, "the silent tail rendered slowly (denormals?)");
}
