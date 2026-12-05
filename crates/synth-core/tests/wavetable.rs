//! The Scan (wavetable) engine: it sounds at its pitch; Classic runs from a pure sine to
//! an exact saw, Pulse starts square, and the six banks differ; it doesn't alias on
//! high notes (bent or not), its mip levels crossfade without a click or a level change,
//! low notes keep their top; Smooth scans without jumps and Step changes waves only at
//! a cycle's end; Osc 2 beats at its Detune, the filter cuts, the tables are built once
//! and shared, quickly; and it stays finite and under full scale at every extreme.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::wavetable::{build_banks, builds, m, Scan, BANKS, INFO};
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Event, Msg, Settings, Synth};

/// Part 1 on Scan with the filter wide open and flat, the amp envelope holding.
fn scan(pairs: &[(usize, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Wavetable;
    p.macros = EngineKind::Wavetable.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.2 };
    for (i, v) in [(m::CUTOFF, 20_000.0), (m::KEYTRACK, 0.0), (m::VELCUT, 0.0), (m::RESO, 0.0)].into_iter().chain(pairs.iter().copied()) {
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

/// The amplitude of the component at exactly `hz`: a Hann-windowed projection onto it.
/// Unlike the strongest FFT bin, it doesn't read a partial between two bins up to
/// 0.8 dB low.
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

/// Harmonic `h`'s level against the fundamental, in dB.
fn rel(x: &[f32], f0: f32, h: usize) -> f32 {
    db(amp_at(x, f0 * h as f32) / amp_at(x, f0))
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

/// The engine on its own, one voice, its macros set from `s`, played in 32-sample calls.
struct Direct {
    engine: Scan,
    ctx: VoiceCtx,
}

impl Direct {
    fn new(s: &Settings, note: f32) -> Self {
        let mut macros = [0.0; MACROS];
        macros.copy_from_slice(&s.parts[0].macros);
        let ctx = VoiceCtx { note, key: note as u8, velocity: 0.8, played_velocity: 0.8, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: SR, sustain: false, soft: false };
        let mut engine = Scan::default();
        engine.reset(SR, 32);
        engine.start(0, &ctx);
        Direct { engine, ctx }
    }

    fn set(&mut self, i: usize, v: f32) {
        self.ctx.macros[i] = INFO.macros[i].unmap(v);
    }

    /// One 32-sample call.
    fn call(&mut self, out: &mut Vec<f32>) {
        let (mut l, mut r) = ([0.0; 32], [0.0; 32]);
        self.engine.render(0, &self.ctx, &mut l, &mut r);
        out.extend_from_slice(&l);
    }
}

#[test]
fn a_note_sounds_at_its_pitch() {
    let x = note(&scan(&[]), 69, 1.2);
    let hz = peak_hz(&x[secs(0.2)..]);
    assert!(cents(hz, 440.0).abs() < 1.0, "note 69 measured {hz:.2} Hz");
}

#[test]
fn classic_runs_from_a_pure_sine_to_an_exact_saw() {
    let f0 = synth_core::note_hz(45.0);
    let sine = note(&scan(&[(m::POSITION, 0.0)]), 45, 1.2);
    for h in 2..=10 {
        assert!(rel(&sine[secs(0.2)..], f0, h) < -60.0, "Position 0: harmonic {h} at {:.1} dB", rel(&sine[secs(0.2)..], f0, h));
    }
    let saw = note(&scan(&[(m::POSITION, 1.0)]), 45, 1.2);
    for h in 2..=20 {
        let got = rel(&saw[secs(0.2)..], f0, h);
        let want = db(1.0 / h as f32);
        assert!((got - want).abs() < 0.5, "Position 1: harmonic {h} at {got:.2} dB, a saw's is {want:.2}");
    }
}

#[test]
fn pulse_starts_as_a_square() {
    let f0 = synth_core::note_hz(45.0);
    let x = note(&scan(&[(m::BANK, 1.0), (m::POSITION, 0.0)]), 45, 1.2);
    for h in [2, 4, 6, 8, 10] {
        assert!(rel(&x[secs(0.2)..], f0, h) < -40.0, "even harmonic {h} at {:.1} dB", rel(&x[secs(0.2)..], f0, h));
    }
}

#[test]
fn the_six_banks_sound_different() {
    let f0 = synth_core::note_hz(45.0);
    let shape = |b: usize| {
        let x = note(&scan(&[(m::BANK, b as f32), (m::POSITION, 0.5)]), 45, 1.0);
        // in dB (floored at -80): the spectra's shapes, not just their first harmonics
        (1..=40).map(|h| db(amp_at(&x[secs(0.2)..], f0 * h as f32)).max(-80.0)).collect::<Vec<f32>>()
    };
    let all: Vec<Vec<f32>> = (0..BANKS.len()).map(shape).collect();
    for a in 0..BANKS.len() {
        for b in a + 1..BANKS.len() {
            let c = correlation(&all[a], &all[b]);
            assert!(c < 0.95, "{} and {} correlate {c:.3}", BANKS[a], BANKS[b]);
        }
    }
}

#[test]
fn high_notes_do_not_alias_even_bent() {
    for n in [96u8, 108] {
        for bend in [0.0, 1.0] {
            let s = scan(&[(m::POSITION, 1.0)]);
            let x = play(&s, &[Event::new(0, Msg::PitchBend { channel: 0, value: bend }), on(0, n, 0.8)], 1.0);
            let x = &x[secs(0.2)..];
            let f0 = synth_core::note_hz(n as f32 + 2.0 * bend);
            let top = band_peak(x, 0.9 * f0, 1.1 * f0);
            let below = band_peak(x, 20.0, 0.95 * f0);
            assert!(db(below / top) < -60.0, "note {n}, bend {bend}: {:.1} dB below f0", db(below / top));
        }
    }
}

#[test]
fn a_glide_across_the_mip_levels_never_clicks_or_jumps_in_level() {
    // a saw gliding from note 36 to 108 in 32-sample steps: levels change between calls,
    // so a step there larger than inside the calls would be a click
    let s = scan(&[(m::POSITION, 1.0)]);
    let mut d = Direct::new(&s, 36.0);
    let mut out = Vec::new();
    let calls = 6000;
    let mut boundary: f32 = 0.0;
    let mut inside: f32 = 0.0;
    for c in 0..calls {
        d.ctx.note = 36.0 + 72.0 * c as f32 / calls as f32;
        let before = out.len();
        d.call(&mut out);
        if before > 0 {
            boundary = boundary.max((out[before] - out[before - 1]).abs());
        }
        for w in out[before..].windows(2) {
            inside = inside.max((w[1] - w[0]).abs());
        }
    }
    assert!(boundary <= inside * 1.05, "a step of {boundary:.4} between calls, {inside:.4} at most inside them");
    // the fundamental keeps its level on every key, whatever level is read
    let mut first = None;
    for k in 0..=72 * 4 {
        let n = 36.0 + k as f32 / 4.0;
        let mut d = Direct::new(&s, n);
        let mut x = Vec::new();
        for _ in 0..(8192 / 32) {
            d.call(&mut x);
        }
        let level = db(amp_at(&x, synth_core::note_hz(n)));
        let f = *first.get_or_insert(level);
        assert!((level - f).abs() < 0.2, "note {n}: the fundamental is {:.2} dB off", level - f);
    }
}

#[test]
fn low_notes_keep_their_top() {
    let f0 = synth_core::note_hz(36.0);
    let x = note(&scan(&[(m::POSITION, 1.0)]), 36, 1.5);
    let x = &x[secs(0.2)..];
    for h in (2..).take_while(|&h| h as f32 * f0 <= 7000.0).step_by(5) {
        let got = rel(x, f0, h);
        let want = db(1.0 / h as f32);
        assert!((got - want).abs() < 1.0, "harmonic {h} ({:.0} Hz) at {got:.2} dB, a saw's is {want:.2}", h as f32 * f0);
    }
}

/// The spectral centroid (Hz) of each 10 ms hop, over 2048-sample windows.
fn centroids(x: &[f32]) -> Vec<f32> {
    (0..)
        .map(|k| k * 480)
        .take_while(|&a| a + 2048 <= x.len())
        .map(|a| {
            let (s, n) = spectrum(&x[a..a + 2048]);
            let (mut num, mut den) = (0.0, 0.0);
            for (k, v) in s.iter().enumerate() {
                num += v * k as f32 * SR / n as f32;
                den += v;
            }
            num / den.max(1e-12)
        })
        .collect()
}

/// Position from 0 to 1 over 4 s, in 32-sample calls, on a pitch whose cycle is
/// exactly 128 samples (375 Hz).
fn scan_ramp(step_mode: bool) -> Vec<f32> {
    let s = scan(&[(m::FRAMES, if step_mode { 1.0 } else { 0.0 })]);
    let note = 69.0 + 12.0 * (375.0f32 / 440.0).log2();
    let mut d = Direct::new(&s, note);
    let calls = secs(4.0) / 32;
    let mut out = Vec::new();
    for c in 0..calls {
        d.set(m::POSITION, c as f32 / (calls - 1) as f32);
        d.call(&mut out);
    }
    out
}

#[test]
fn a_smooth_scan_never_jumps() {
    let c = centroids(&scan_ramp(false));
    let travel = c.iter().fold(f32::MIN, |a, &b| a.max(b)) - c.iter().fold(f32::MAX, |a, &b| a.min(b));
    let worst = c.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(worst <= 0.05 * travel, "the centroid jumps {worst:.0} Hz in 10 ms, {:.1} % of its travel", 100.0 * worst / travel);
}

#[test]
fn a_step_scan_changes_wave_only_at_a_cycle_end() {
    let x = scan_ramp(true);
    // count the cycles that differ from the one before: at most 31 changes, 32 waves
    let cycles: Vec<&[f32; 128]> = x.as_chunks::<128>().0.iter().collect();
    // A change of wave moves one cycle; the filter's ringing then spills into the next
    // (up to a fifth of the change on a square). So count runs of changing cycles, after
    // the first cycle, while the filter settles.
    let differs: Vec<bool> = cycles.windows(2).map(|w| w[0].iter().zip(w[1]).any(|(a, b)| (a - b).abs() > 2e-3)).collect();
    let changes = differs[1..].windows(2).filter(|w| w[1] && !w[0]).count();
    assert!(changes <= 31, "{changes} changes of wave");
    assert!(changes >= 20, "only {changes} changes of wave across the whole table");
    // no step larger than the sharpest wave makes on its own
    let mut sharpest: f32 = 0.0;
    for f in 0..32 {
        let s = scan(&[(m::FRAMES, 1.0), (m::POSITION, f as f32 / 31.0)]);
        let mut d = Direct::new(&s, 69.0 + 12.0 * (375.0f32 / 440.0).log2());
        let mut y = Vec::new();
        for _ in 0..16 {
            d.call(&mut y);
        }
        sharpest = sharpest.max(max_step(&y));
    }
    assert!(max_step(&x) <= sharpest * 1.05, "a step of {:.4}; the sharpest wave steps {sharpest:.4}", max_step(&x));
}

#[test]
fn osc_2_beats_at_its_detune() {
    let x = note(&scan(&[(m::MIX, 0.5), (m::DETUNE, 10.0)]), 69, 4.5);
    let env: Vec<f32> = x[secs(0.5)..].as_chunks::<240>().0.iter().map(|c| rms(c)).collect();
    let want = 440.0 * (2f32.powf(10.0 / 1200.0) - 1.0);
    // the envelope's strongest rate, 1–5 Hz
    let fs = SR / 240.0;
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let mut best = (0.0, 0.0);
    let mut f = 1.0;
    while f < 5.0 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in env.iter().enumerate() {
            let ph = std::f32::consts::TAU * f * i as f32 / fs;
            re += (v - mean) * ph.cos();
            im += (v - mean) * ph.sin();
        }
        if re * re + im * im > best.1 {
            best = (f, re * re + im * im);
        }
        f += 0.01;
    }
    assert!((best.0 / want - 1.0).abs() < 0.1, "beats at {:.2} Hz, want {want:.2}", best.0);
}

#[test]
fn the_filter_cuts_the_upper_harmonics() {
    // the 16th harmonic, nearly two octaves above: the ladder's four equal poles sit
    // above its cutoff, so it reaches 24 dB/octave only an octave past it (D56)
    let f0 = synth_core::note_hz(57.0);
    let sixteenth = |cut| {
        let x = note(&scan(&[(m::POSITION, 1.0), (m::CUTOFF, cut)]), 57, 1.0);
        amp_at(&x[secs(0.2)..], 16.0 * f0)
    };
    let (closed, open) = (sixteenth(1000.0), sixteenth(20_000.0));
    assert!(db(open / closed) >= 15.0, "Cutoff 1 kHz is only {:.1} dB under 20 kHz", db(open / closed));
}

#[test]
fn the_tables_are_built_once_and_shared_quickly() {
    let (mut a, mut b) = (Scan::default(), Scan::default());
    a.reset(SR, 256);
    b.reset(96_000.0, 64);
    a.reset(44_100.0, 512);
    assert_eq!(a.tables_ptr(), b.tables_ptr(), "two instances, two table sets");
    assert_eq!(builds(), 1, "the tables were built more than once");
    let t = std::time::Instant::now();
    let fresh = build_banks();
    let ms = t.elapsed().as_secs_f32() * 1000.0;
    assert_eq!(fresh.banks.len(), BANKS.len());
    if !cfg!(debug_assertions) {
        assert!(ms < 50.0, "building the tables took {ms:.1} ms");
    }
}

#[test]
fn every_extreme_stays_finite_and_under_full_scale() {
    let mut cases: Vec<Settings> = Vec::new();
    for i in 0..INFO.macros.len() {
        for end in [0.0, 1.0] {
            let mut s = scan(&[]);
            s.parts[0].macros[i] = end;
            cases.push(s);
        }
    }
    cases.push(scan(&[(m::RESO, 1.0), (m::CUTOFF, 20.0)]));
    cases.push(scan(&[(m::RESO, 1.0), (m::CUTOFF, 2000.0), (m::POSITION, 1.0), (m::SUB, 1.0)]));
    for s in &cases {
        for n in [24u8, 60, 108] {
            let x = note(s, n, 0.6);
            assert!(x.iter().all(|v| v.is_finite()), "not finite on note {n}");
            assert!(peak(&x) < 1.0, "note {n} peaks at {:.2} dBFS", db(peak(&x)));
        }
    }
}

#[test]
fn a_note_sounds_at_a_sensible_level() {
    let s = {
        let mut s = Settings::default();
        s.parts[0].engine = EngineKind::Wavetable;
        s.parts[0].macros = EngineKind::Wavetable.default_macros();
        s
    };
    let x = note(&s, 57, 1.0);
    let p = db(peak(&x[secs(0.2)..]));
    assert!((-12.0..0.0).contains(&p), "the default sound peaks at {p:.1} dBFS");
}

#[test]
fn a_released_note_fades_to_silence_quickly_and_cheaply() {
    let t = std::time::Instant::now();
    let x = play(&scan(&[(m::RESO, 0.9)]), &[on(0, 57, 0.8), off(secs(0.5) as u32, 57)], 6.0);
    assert!(db(peak(&x[secs(0.5 + 0.25)..])) < -80.0, "still sounding after the release");
    assert!(t.elapsed().as_secs_f32() < 3.0, "the silent tail rendered slowly (denormals?)");
}
