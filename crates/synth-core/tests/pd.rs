//! The Kink (phase distortion) engine: it sounds at its pitch, DCW 0 is a sine and the
//! bend brightens steadily, the resonant waves sweep their peak up without clicking at
//! the cycle start, there's no DC, the alternate wave adds f0/2, Ring makes sum and
//! difference tones, line 2 beats at its Detune and plays its interval, the DCW
//! envelope closes the tone, key and velocity scale the bend, high notes don't alias,
//! and every macro's ends stay finite and under full scale.

mod common;
use common::*;
use synth_core::engines::pd::{m, INFO, WAVES};
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Event, Settings, Synth};

/// Part 1 on Kink, the amp envelope holding; the DCW envelope held open at 1 and the key
/// and velocity terms off, unless `pairs` say otherwise.
fn kink(pairs: &[(usize, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Pd;
    p.macros = EngineKind::Pd.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.2 };
    let base = [(m::DATTACK, 0.001), (m::DSUSTAIN, 1.0), (m::DCWKEY, 0.0), (m::VELDCW, 0.0)];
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

fn rel(x: &[f32], f0: f32, h: f32) -> f32 {
    db(amp_at(x, f0 * h) / amp_at(x, f0))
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

fn wave(name: &str) -> f32 {
    WAVES.iter().position(|w| *w == name).unwrap() as f32
}

#[test]
fn a_note_sounds_at_its_pitch() {
    let x = note(&kink(&[(m::WAVE1, wave("Saw")), (m::DCW1, 0.6)]), 69, 1.2);
    let hz = peak_hz(&x[secs(0.2)..]);
    assert!(cents(hz, 440.0).abs() < 1.0, "note 69 measured {hz:.2} Hz");
}

#[test]
fn dcw_0_is_a_sine() {
    let f0 = synth_core::note_hz(57.0);
    for w in ["Saw", "Square", "Pulse"] {
        let x = note(&kink(&[(m::WAVE1, wave(w)), (m::DCW1, 0.0)]), 57, 1.0);
        for h in 2..=10 {
            let r = rel(&x[secs(0.2)..], f0, h as f32);
            assert!(r < -60.0, "{w} at DCW 0: harmonic {h} at {r:.1} dB");
        }
    }
}

#[test]
fn dcw_bends_the_saw_steadily_brighter() {
    let f0 = synth_core::note_hz(57.0);
    let ratios: Vec<f32> = (0..5)
        .map(|k| {
            let x = note(&kink(&[(m::WAVE1, wave("Saw")), (m::DCW1, k as f32 / 4.0)]), 57, 1.0);
            rel(&x[secs(0.2)..], f0, 2.0)
        })
        .collect();
    for w in ratios.windows(2) {
        assert!(w[1] > w[0], "the 2nd harmonic didn't rise: {ratios:?}");
    }
    assert!(ratios[4] - ratios[0] >= 30.0, "the 2nd harmonic rose only {:.1} dB: {ratios:?}", ratios[4] - ratios[0]);
}

#[test]
fn the_resonant_wave_sweeps_its_peak_up() {
    let f0 = synth_core::note_hz(45.0);
    let strongest = |dcw: f32| {
        let x = note(&kink(&[(m::WAVE1, wave("Reso 1")), (m::DCW1, dcw)]), 45, 1.0);
        (1..=24).max_by(|&a, &b| amp_at(&x[secs(0.2)..], f0 * a as f32).total_cmp(&amp_at(&x[secs(0.2)..], f0 * b as f32))).unwrap()
    };
    let (low, high) = (strongest(0.1), strongest(1.0));
    assert!(low <= 2, "at DCW 0.1 the strongest harmonic is the {low}th");
    assert!(high >= 10, "at DCW 1 the strongest harmonic is only the {high}th");
}

#[test]
fn the_resonant_waves_never_click_at_a_cycle_start() {
    // Reso 1 and 3 drop their window by its full height (1) once a cycle, as a saw drops:
    // that edge is the wave. A polyBLEP spreads it over two samples, so no step across
    // a cycle start may exceed half the jump plus the wave's own steepest move (unsmoothed,
    // it would be the whole jump). Reso 2's window closes to 0, so it has no edge at all.
    let f0 = synth_core::note_hz(45.0);
    let period = SR / f0;
    for (w, jump) in [("Reso 1", 1.0), ("Reso 2", 0.0), ("Reso 3", 1.0)] {
        let x = note(&kink(&[(m::WAVE1, wave(w)), (m::DCW1, 1.0)]), 45, 0.6);
        let x = &x[secs(0.2)..];
        let start = secs(0.2) as f32;
        let mut at_wrap: f32 = 0.0;
        let mut inside: f32 = 0.0;
        for i in 1..x.len() {
            let pos = (start + i as f32) / period;
            let near_wrap = (pos - pos.round()).abs() * period < 2.0;
            let step = (x[i] - x[i - 1]).abs();
            if near_wrap { at_wrap = at_wrap.max(step) } else { inside = inside.max(step) }
        }
        let allowed = 0.5 * jump + 1.2 * inside;
        assert!(at_wrap <= allowed, "{w}: a step of {at_wrap:.3} at the cycle start, {inside:.3} at most inside");
    }
}

#[test]
fn no_wave_carries_dc() {
    for w in WAVES {
        let x = note(&kink(&[(m::WAVE1, wave(w)), (m::DCW1, 1.0)]), 45, 3.0);
        let x = &x[secs(1.0)..];
        let low = band_peak(x, 0.5, 10.0);
        let all = peak(x);
        assert!(db(low / all) < -60.0, "{w}: {:.1} dB below 10 Hz", db(low / all));
    }
}

#[test]
fn the_alternate_wave_adds_a_sub_octave() {
    let with = note(&kink(&[(m::WAVE1, wave("Saw")), (m::WAVE1B, 3.0), (m::DCW1, 0.8)]), 69, 1.2); // b = Pulse
    let without = note(&kink(&[(m::WAVE1, wave("Saw")), (m::WAVE1B, 0.0), (m::DCW1, 0.8)]), 69, 1.2);
    let (w, wo) = (&with[secs(0.2)..], &without[secs(0.2)..]);
    let top = |x: &[f32]| peak(x);
    assert!(db(amp_at(w, 220.0) / top(w)) > -30.0, "with Pulse alternating, 220 Hz is at {:.1} dB", db(amp_at(w, 220.0) / top(w)));
    assert!(db(amp_at(wo, 220.0) / top(wo)) < -80.0, "with None, 220 Hz is at {:.1} dB", db(amp_at(wo, 220.0) / top(wo)));
}

#[test]
fn ring_makes_sum_and_difference_tones() {
    // cosines at f0 and 2 f0 multiplied: f0 and 3 f0, nothing at 2 f0
    let s = kink(&[(m::WAVE1, wave("Saw")), (m::WAVE2, wave("Saw")), (m::DCW1, 0.0), (m::DCW2, 0.0), (m::INTERVAL, 3.0), (m::RING, 1.0)]);
    let f0 = synth_core::note_hz(57.0);
    let x = note(&s, 57, 1.2);
    let x = &x[secs(0.2)..];
    let (a1, a2, a3) = (amp_at(x, f0), amp_at(x, 2.0 * f0), amp_at(x, 3.0 * f0));
    assert!(db(a1 / a3).abs() < 1.0, "f0 and 3 f0 differ by {:.2} dB", db(a1 / a3));
    assert!(db(a2 / a1) < -40.0, "2 f0 is at {:.1} dB", db(a2 / a1));
}

#[test]
fn line_2_plays_its_interval() {
    let f0 = synth_core::note_hz(57.0);
    for (i, ratio) in [(0.0, 0.5), (2.0, 1.5), (3.0, 2.0), (4.0, 3.0)] {
        let s = kink(&[(m::WAVE2, wave("Saw")), (m::DCW2, 0.0), (m::MIX, 1.0), (m::INTERVAL, i)]);
        let x = note(&s, 57, 1.2);
        let hz = peak_hz(&x[secs(0.2)..]);
        assert!(cents(hz, f0 * ratio).abs() < 2.0, "interval {i}: {hz:.1} Hz, want {:.1}", f0 * ratio);
    }
}

#[test]
fn line_2_beats_at_its_detune() {
    let s = kink(&[(m::WAVE2, wave("Saw")), (m::DCW1, 0.0), (m::DCW2, 0.0), (m::MIX, 0.5), (m::DETUNE, 10.0)]);
    let x = note(&s, 69, 4.5);
    let env: Vec<f32> = x[secs(0.5)..].as_chunks::<240>().0.iter().map(|c| rms(c)).collect();
    let want = 440.0 * (2f32.powf(10.0 / 1200.0) - 1.0);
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
fn the_dcw_envelope_closes_the_tone() {
    let s = kink(&[(m::WAVE1, wave("Saw")), (m::DCW1, 1.0), (m::DDECAY, 0.3), (m::DSUSTAIN, 0.0)]);
    let x = note(&s, 45, 2.0);
    let early = centroid(&x[secs(0.02)..secs(0.02) + 1024]);
    let late = centroid(&x[secs(1.5)..secs(1.5) + 1024]);
    assert!((early / late).log2() >= 1.0, "the centroid fell only from {early:.0} to {late:.0} Hz");
}

#[test]
fn key_and_velocity_scale_the_bend() {
    let s = kink(&[(m::WAVE1, wave("Saw")), (m::DCW1, 0.8), (m::DCWKEY, 1.0)]);
    let ratio = |n: u8| {
        let x = note(&s, n, 1.0);
        rel(&x[secs(0.2)..], synth_core::note_hz(n as f32), 5.0)
    };
    // key tracking narrows the bend on high notes, so their upper harmonics fall away
    let (low, high) = (ratio(48), ratio(96));
    assert!(low - high >= 10.0, "DCW key 1: note 96's 5th harmonic is only {:.1} dB under note 48's", low - high);
    let v = kink(&[(m::WAVE1, wave("Saw")), (m::DCW1, 0.8), (m::VELDCW, 1.0)]);
    let at = |vel: f32| {
        let x = play(&v, &[on(0, 45, vel)], 1.0);
        centroid(&x[secs(0.2)..])
    };
    let (soft, hard) = (at(0.3), at(1.0));
    assert!((hard / soft).log2() >= 0.5, "Vel DCW 1: the centroid moves only from {soft:.0} to {hard:.0} Hz");
}

#[test]
fn high_notes_do_not_alias() {
    for w in ["Saw", "Reso 1"] {
        let x = note(&kink(&[(m::WAVE1, wave(w)), (m::DCW1, 1.0)]), 84, 1.0);
        let x = &x[secs(0.2)..];
        let f0 = synth_core::note_hz(84.0);
        let top = band_peak(x, 20.0, 20_000.0);
        let below = band_peak(x, 20.0, 0.95 * f0);
        assert!(db(below / top) < -50.0, "{w}: {:.1} dB below f0", db(below / top));
    }
}

#[test]
fn every_macro_at_either_end_stays_finite_and_under_full_scale() {
    for i in 0..INFO.macros.len() {
        for end in [0.0, 1.0] {
            let mut s = kink(&[]);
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
    s.parts[0].engine = EngineKind::Pd;
    s.parts[0].macros = EngineKind::Pd.default_macros();
    let x = note(&s, 57, 1.0);
    let p = db(peak(&x[secs(0.1)..]));
    assert!((-12.0..0.0).contains(&p), "the default sound peaks at {p:.1} dBFS");
}

#[test]
fn a_released_note_fades_to_silence_quickly_and_cheaply() {
    let t = std::time::Instant::now();
    let x = play(&kink(&[]), &[on(0, 57, 0.8), off(secs(0.5) as u32, 57)], 6.0);
    assert!(db(peak(&x[secs(0.5 + 0.25)..])) < -80.0, "still sounding after the release");
    assert!(t.elapsed().as_secs_f32() < 3.0, "the silent tail rendered slowly (denormals?)");
}


#[test]
fn a_moving_bend_makes_no_thump() {
    // the resonant waves' cycle mean changes with the bend; a bend that falls fast must
    // not leave a low thump under the note (nothing below half the fundamental)
    for w in ["Reso 1", "Reso 2", "Reso 3"] {
        let s = kink(&[(m::WAVE1, wave(w)), (m::DCW1, 1.0), (m::DDECAY, 0.05), (m::DSUSTAIN, 0.0)]);
        let x = note(&s, 45, 0.6);
        let low = band_peak(&x, 2.0, 50.0);
        let all = peak(&x);
        assert!(db(low / all) < -40.0, "{w}: {:.1} dB below 50 Hz while the bend falls", db(low / all));
    }
}

