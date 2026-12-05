//! The Velvet (string machine) engine: it sounds at its pitch, Cello an octave down,
//! its registers are phase-locked and sound different, the ensemble moves the
//! harmonics at its slow rate (and Speed scales it) without an audible vibrato, Width
//! spreads it, Tone darkens it, it doesn't alias, it stays under full scale and
//! finite at every macro's ends, and it fades to silence.

mod common;
use common::*;
use synth_core::engines::strings::{m, INFO};
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Event, Settings, Synth};

/// Part 1 on Velvet, the amp envelope holding.
fn velvet(pairs: &[(usize, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Strings;
    p.macros = EngineKind::Strings.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.3 };
    for &(i, v) in pairs {
        p.macros[i] = INFO.macros[i].unmap(v);
    }
    s
}

/// One register alone, the ensemble off.
fn alone(register: usize) -> Settings {
    let mut pairs = vec![(m::VIOLIN, 0.0), (m::VIOLA, 0.0), (m::CELLO, 0.0), (m::ENSEMBLE, 0.0), (m::BODY, 0.0)];
    pairs.push((register, 1.0));
    velvet(&pairs)
}

/// Left and right of `events` through the rack.
fn stereo(s: &Settings, events: &[Event], seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut synth = Synth::new(SR, BLOCK);
    let total = (seconds * SR) as usize;
    let (mut outl, mut outr) = (Vec::with_capacity(total), Vec::with_capacity(total));
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut pos = 0;
    while pos < total {
        let n = BLOCK.min(total - pos);
        let block: Vec<Event> = events.iter().filter(|e| (e.time as usize) >= pos && (e.time as usize) < pos + n).map(|e| Event::new(e.time - pos as u32, e.msg)).collect();
        synth.process(&block, &mut l[..n], &mut r[..n], s);
        outl.extend_from_slice(&l[..n]);
        outr.extend_from_slice(&r[..n]);
        pos += n;
    }
    (outl, outr)
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    stereo(s, &[on(0, note, 0.8)], seconds).0
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let (ma, mb) = (a.iter().sum::<f32>() / a.len() as f32, b.iter().sum::<f32>() / b.len() as f32);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma) * (x - ma);
        bb += (y - mb) * (y - mb);
    }
    ab / (aa * bb).sqrt().max(1e-12)
}

/// The level (dB) of the partial at `hz` in 2048-sample frames (about 43 ms: shorter
/// frames let the window's main lobe catch the neighbouring harmonics), from `start`
/// seconds on.
fn track(x: &[f32], hz: f32, start: f32) -> Vec<f32> {
    x[secs(start)..].as_chunks::<FRAME>().0.iter().map(|f| db(partial(f, hz))).collect()
}

const FRAME: usize = 2048;

fn swing(levels: &[f32]) -> f32 {
    levels.iter().fold(f32::MIN, |a, &b| a.max(b)) - levels.iter().fold(f32::MAX, |a, &b| a.min(b))
}

/// The strongest rate (Hz) in a level series sampled every `FRAME` samples, 0.2–3 Hz.
fn dominant_rate(levels: &[f32]) -> f32 {
    let mean = levels.iter().sum::<f32>() / levels.len() as f32;
    let fs = SR / FRAME as f32;
    let mut best = (0.0, 0.0);
    let mut f = 0.2;
    while f < 3.0 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in levels.iter().enumerate() {
            let ph = std::f32::consts::TAU * f * i as f32 / fs;
            re += (v - mean) * ph.cos();
            im += (v - mean) * ph.sin();
        }
        let p = re * re + im * im;
        if p > best.1 {
            best = (f, p);
        }
        f += 0.01;
    }
    best.0
}

/// The pitch of a frame near `hz` (±10 %): the lag of its strongest normalized
/// autocorrelation, refined by a parabola. It follows the whole waveform's period, as
/// the ear does, where one FFT bin can be pulled by the chorus's sidebands while the
/// taps briefly cancel the fundamental.
fn pitch(x: &[f32], hz: f32) -> f32 {
    let ac = |lag: usize| {
        let (a, b) = (&x[..x.len() - lag], &x[lag..]);
        let ab: f32 = a.iter().zip(b).map(|(p, q)| p * q).sum();
        let aa: f32 = a.iter().map(|p| p * p).sum();
        let bb: f32 = b.iter().map(|q| q * q).sum();
        ab / (aa * bb).sqrt().max(1e-12)
    };
    let (lo, hi) = ((SR / (1.1 * hz)) as usize, (SR / (0.9 * hz)) as usize + 1);
    let k = (lo..=hi).max_by(|&a, &b| ac(a).total_cmp(&ac(b))).unwrap();
    let (a, b, c) = (ac(k - 1), ac(k), ac(k + 1));
    SR / (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c))
}

#[test]
fn a_note_sounds_at_its_pitch() {
    let x = play(&alone(m::VIOLIN), 69, 1.2);
    let hz = peak_hz(&x[secs(0.2)..]);
    assert!(cents(hz, 440.0).abs() < 1.0, "Violin on note 69 measured {hz:.2} Hz");
}

#[test]
fn cello_sounds_an_octave_down_with_nothing_below() {
    let x = play(&alone(m::CELLO), 69, 1.2);
    let x = &x[secs(0.2)..];
    let hz = peak_hz(x);
    assert!(cents(hz, 220.0).abs() < 1.0, "Cello on note 69 measured {hz:.2} Hz");
    let top = band_peak(x, 200.0, 240.0);
    let below = band_peak(x, 25.0, 190.0);
    assert!(db(below / top) < -60.0, "something {:.1} dB below the cello's fundamental", db(below / top));
}

#[test]
fn the_registers_are_phase_locked_and_never_beat() {
    // 11 periods of 220 Hz are exactly 2400 samples at 48 kHz
    let s = velvet(&[(m::VIOLIN, 1.0), (m::VIOLA, 0.0), (m::CELLO, 1.0), (m::ENSEMBLE, 0.0)]);
    let x = play(&s, 69, 1.5);
    let a = &x[secs(0.3)..secs(0.3) + secs(1.0)];
    let b = &x[secs(0.3) + 2400..secs(0.3) + 2400 + secs(1.0)];
    let c = correlation(a, b);
    assert!(c > 0.99, "the output one 16′ cycle later correlates only {c:.4}");
}

#[test]
fn each_register_has_its_own_spectrum() {
    let spec = |r| {
        let x = play(&alone(r), 57, 1.0);
        spectrum(&x[secs(0.2)..]).0
    };
    let (v, va, c) = (spec(m::VIOLIN), spec(m::VIOLA), spec(m::CELLO));
    for (name, a, b) in [("violin/viola", &v, &va), ("violin/cello", &v, &c), ("viola/cello", &va, &c)] {
        let k = correlation(a, b);
        assert!(k < 0.95, "{name}: spectra correlate {k:.3}");
    }
}

#[test]
fn the_ensemble_moves_the_harmonics_and_off_it_is_static() {
    for (hz, name) in [(220.0, "fundamental"), (880.0, "4th harmonic")] {
        let moving = track(&play(&velvet(&[(m::ENSEMBLE, 0.7)]), 57, 4.5), hz, 0.5);
        let still = track(&play(&velvet(&[(m::ENSEMBLE, 0.0)]), 57, 4.5), hz, 0.5);
        assert!(swing(&moving) >= 3.0, "the {name} swings only {:.2} dB at Ensemble 0.7", swing(&moving));
        assert!(swing(&still) < 0.3, "the {name} swings {:.2} dB at Ensemble 0", swing(&still));
    }
}

#[test]
fn speed_scales_the_ensemble_rate() {
    for (speed, want) in [(1.0, 0.6), (2.0, 1.2)] {
        // at the fundamental: higher harmonics see the sweep wrap their phase several
        // times, so their swing runs at multiples of the rate (D55)
        let levels = track(&play(&velvet(&[(m::SPEED, speed)]), 57, 8.5), 220.0, 0.5);
        let rate = dominant_rate(&levels);
        assert!((rate / want - 1.0).abs() < 0.1, "Speed {speed}: the swing's rate is {rate:.2} Hz, want {want}");
    }
}

#[test]
fn the_ensemble_never_sounds_like_vibrato() {
    let s = velvet(&[(m::VIOLIN, 1.0), (m::VIOLA, 0.0), (m::CELLO, 0.0), (m::ENSEMBLE, 1.0)]);
    let x = play(&s, 57, 4.5);
    let mut worst: f32 = 0.0;
    for f in x[secs(0.5)..].as_chunks::<4800>().0 {
        worst = worst.max(cents(pitch(f, 220.0), 220.0).abs());
    }
    assert!(worst < 8.0, "the pitch wanders {worst:.1} cents");
}

#[test]
fn width_spreads_the_taps_and_zero_is_mono() {
    let corr = |w| {
        let (l, r) = stereo(&velvet(&[(m::WIDTH, w)]), &[on(0, 57, 0.8)], 2.5);
        correlation(&l[secs(0.5)..], &r[secs(0.5)..])
    };
    let (wide, mono) = (corr(1.0), corr(0.0));
    assert!(wide < 0.8, "Width 1: L/R correlate {wide:.3}");
    assert!(mono > 0.999, "Width 0: L/R correlate {mono:.4}");
}

#[test]
fn tone_darkens_the_upper_harmonics() {
    let tenth = |hz| {
        let x = play(&velvet(&[(m::TONE, hz), (m::ENSEMBLE, 0.0)]), 57, 1.0);
        partial(&x[secs(0.2)..], 2200.0)
    };
    let (dark, open) = (tenth(1000.0), tenth(16_000.0));
    assert!(db(open / dark) >= 20.0, "Tone 1 kHz is only {:.1} dB under 16 kHz at the 10th harmonic", db(open / dark));
}

#[test]
fn a_high_note_does_not_alias() {
    let s = velvet(&[(m::VIOLIN, 1.0), (m::VIOLA, 1.0), (m::CELLO, 1.0), (m::ENSEMBLE, 0.0), (m::TONE, 16_000.0)]);
    let x = play(&s, 96, 1.0);
    let x = &x[secs(0.2)..];
    // the lowest register (Cello, 16′) is the fundamental
    let f0 = 0.5 * synth_core::note_hz(96.0);
    let top = band_peak(x, 20.0, 20_000.0);
    let below = band_peak(x, 20.0, 0.5 * f0);
    assert!(db(below / top) < -60.0, "{:.1} dB of aliasing below f0/2", db(below / top));
}

#[test]
fn everything_at_full_stays_under_full_scale_and_finite() {
    let s = velvet(&[(m::VIOLIN, 1.0), (m::VIOLA, 1.0), (m::CELLO, 1.0), (m::BODY, 1.0), (m::ENSEMBLE, 1.0), (m::TONE, 16_000.0)]);
    for note in [24, 45, 60, 84, 108] {
        let (l, r) = stereo(&s, &[on(0, note, 1.0)], 1.5);
        let p = peak(&l).max(peak(&r));
        assert!(l.iter().chain(&r).all(|v| v.is_finite()), "note {note}: not finite");
        assert!(p < 1.0, "note {note} peaks at {:.2} dBFS", db(p));
    }
}

#[test]
fn a_note_sounds_at_a_sensible_level() {
    let x = play(&velvet(&[]), 57, 1.0);
    let p = db(peak(&x[secs(0.2)..]));
    assert!((-12.0..0.0).contains(&p), "the default sound peaks at {p:.1} dBFS");
}

#[test]
fn every_macro_at_either_end_stays_finite() {
    for i in 0..INFO.macros.len() {
        for end in [0.0, 1.0] {
            let mut s = velvet(&[]);
            s.parts[0].macros[i] = end;
            let (l, r) = stereo(&s, &[on(0, 30, 1.0), on(0, 100, 1.0)], 0.5);
            assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() < 2.0), "{} at {end}", INFO.macros[i].name);
        }
    }
}

#[test]
fn a_released_note_fades_to_silence_quickly_and_cheaply() {
    let s = velvet(&[]);
    let t = std::time::Instant::now();
    let x = play_events(&s, &[on(0, 57, 0.8), off(secs(0.5) as u32, 57)], 6.0);
    // amp release 0.3 s, plus 50 ms, plus the ensemble's 15 ms line
    assert!(db(peak(&x[secs(0.5 + 0.35 + 0.02)..])) < -80.0, "still sounding after the release");
    assert!(t.elapsed().as_secs_f32() < 3.0, "the silent tail rendered slowly (denormals?)");
}

fn play_events(s: &Settings, events: &[Event], seconds: f32) -> Vec<f32> {
    stereo(s, events, seconds).0
}

#[test]
fn the_same_phrase_renders_the_same_every_time() {
    let ev = [on(0, 57, 0.8), on(100, 64, 0.7), off(30_000, 57)];
    assert_eq!(play_events(&velvet(&[]), &ev, 1.0), play_events(&velvet(&[]), &ev, 1.0));
}
