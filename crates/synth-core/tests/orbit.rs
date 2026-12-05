//! The Orbit (chaotic attractor) engine: locked to the note's pitch with Order, noisier
//! without it, Rössler's period doubling, bounded at every corner (and never needing its
//! escape reset), no DC, the same pitch at every sample rate, the reference cycles, and
//! the usual level, determinism and silent tail.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::orbit::{free_run, Orbit, System, INFO};
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Event, Settings, Synth};

const LORENZ: f32 = 0.0;
const ROSSLER: f32 = 1.0;
const SCROLL: f32 = 2.0;
const SYSTEMS: [f32; 3] = [LORENZ, ROSSLER, SCROLL];

fn orbit() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Orbit;
    p.macros = EngineKind::Orbit.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.2 };
    s
}

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn with(pairs: &[(&str, f32)]) -> Settings {
    let mut s = orbit();
    for &(id, v) in pairs {
        let i = index(id);
        s.parts[0].macros[i] = INFO.macros[i].unmap(v);
    }
    s
}

/// `events` through the rack at `sr`.
fn render_at(sr: f32, s: &Settings, events: &[Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(sr, BLOCK);
    let total = (seconds * sr) as usize;
    let mut out = Vec::with_capacity(total);
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut pos = 0;
    while pos < total {
        let n = BLOCK.min(total - pos);
        let block: Vec<Event> = events.iter().filter(|e| (e.time as usize) >= pos && (e.time as usize) < pos + n).map(|e| Event::new(e.time - pos as u32, e.msg)).collect();
        synth.process(&block, &mut l[..n], &mut r[..n], s);
        out.extend_from_slice(&l[..n]);
        pos += n;
    }
    out
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    render_at(SR, s, &[on(0, note, 0.8)], seconds)
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The strongest partial between `lo` and `hi` Hz at sample rate `sr`, refined.
fn peak_at(sr: f32, x: &[f32], lo: f32, hi: f32) -> f32 {
    let n = x.len().next_power_of_two() / 2;
    let x = &x[..n];
    let mut planner = realfft::RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(n);
    let mut input: Vec<f32> = x.iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())).collect();
    let mut spec = fft.make_output_vec();
    fft.process(&mut input, &mut spec).unwrap();
    let s: Vec<f32> = spec.iter().map(|c| c.norm()).collect();
    let bin = |hz: f32| (hz * n as f32 / sr) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * sr / n as f32
}

/// Spectral flatness (geometric over arithmetic mean of the power) from 50 Hz to 8 kHz:
/// near 0 for a periodic tone, higher for noise.
fn flatness(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let p: Vec<f64> = s[bin(50.0)..bin(8000.0)].iter().map(|v| (*v as f64) * (*v as f64)).collect();
    let top = p.iter().cloned().fold(0.0, f64::max);
    let floor = top * 1e-12;
    let geo = (p.iter().map(|v| (v + floor).ln()).sum::<f64>() / p.len() as f64).exp();
    let mean = p.iter().sum::<f64>() / p.len() as f64;
    (geo / mean) as f32
}

/// The engine on its own (to read its escape count): one voice for `seconds`.
fn escapes(s: &Settings, note: u8, seconds: f32) -> (u32, f32, bool) {
    let mut macros = [0.0; MACROS];
    macros.copy_from_slice(&s.parts[0].macros);
    let ctx = VoiceCtx { note: note as f32, key: note, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: SR, sustain: false, soft: false };
    let mut e = Orbit::default();
    e.reset(SR, 32);
    e.start(0, &ctx);
    let (mut l, mut r) = (vec![0.0; 32], vec![0.0; 32]);
    let (mut top, mut finite) = (0.0f32, true);
    for _ in 0..(seconds * SR / 32.0) as usize {
        e.render(0, &ctx, &mut l, &mut r);
        for v in &l {
            finite &= v.is_finite();
            top = top.max(v.abs());
        }
    }
    (e.escapes(), top, finite)
}

#[test]
fn ordered_and_calm_every_system_plays_the_note() {
    for sys in SYSTEMS {
        let out = play(&with(&[("system", sys), ("order", 1.0), ("chaos", 0.0)]), 57, 1.5);
        let hz = peak_at(SR, &out[secs(0.5)..], 200.0, 240.0);
        assert!(cents(hz, 220.0).abs() < 5.0, "system {sys}: {hz:.2} Hz");
    }
}

#[test]
fn without_order_the_chaos_is_noisier() {
    for sys in SYSTEMS {
        let flat = |order: f32| flatness(&play(&with(&[("system", sys), ("order", order), ("chaos", 0.8)]), 57, 2.0)[secs(0.5)..]);
        let (free, locked) = (flat(0.0), flat(1.0));
        assert!(free >= 2.0 * locked, "system {sys}: flatness {free:.2e} free, {locked:.2e} locked");
    }
}

#[test]
fn rossler_doubles_its_period_on_the_way_to_chaos() {
    let half = |chaos: f32| {
        let out = play(&with(&[("system", ROSSLER), ("order", 0.0), ("chaos", chaos)]), 57, 2.5);
        let x = &out[secs(1.0)..];
        let f = peak_at(SR, x, 180.0, 260.0);
        db(partial(&x[..32_768], 0.5 * f)) - db(partial(&x[..32_768], f))
    };
    let (calm, doubled) = (half(0.0), half(0.15));
    assert!(doubled - calm >= 20.0, "the sub-harmonic is {calm:.1} dB at Chaos 0, {doubled:.1} dB at 0.15");
}

#[test]
fn every_system_stays_bounded_at_every_corner_and_never_escapes() {
    for sys in SYSTEMS {
        for corner in 0..16 {
            let bit = |b: usize| if corner & (1 << b) != 0 { 1.0 } else { 0.0 };
            let mut s = with(&[("system", sys)]);
            for (b, id) in ["chaos", "order", "rate", "drive"].into_iter().enumerate() {
                s.parts[0].macros[index(id)] = bit(b);
            }
            for note in [24, 60, 108] {
                let (n, top, finite) = escapes(&s, note, 10.0);
                let at = format!("system {sys}, corner {corner:04b}, key {note}");
                assert!(finite, "{at}: not finite");
                assert_eq!(n, 0, "{at}: the state escaped {n} times");
                assert!(top < 1.0, "{at}: peak {top:.3}");
            }
        }
    }
}

#[test]
fn every_macro_at_either_end_stays_finite_and_under_full_scale() {
    for i in 0..INFO.macros.len() {
        for end in [0.0, 1.0] {
            for sys in SYSTEMS {
                let mut s = with(&[("system", sys)]);
                s.parts[0].macros[i] = end;
                let (n, top, finite) = escapes(&s, 45, 3.0);
                let at = format!("{} at {end}, system {sys}", INFO.macros[i].id);
                assert!(finite && n == 0, "{at}: escaped {n} times");
                assert!(top < 1.0, "{at}: peak {top:.3}");
            }
        }
    }
}

#[test]
fn lorenz_z_has_no_dc() {
    // locked, so what is left is the offset (z swings round ρ - 1), not slow chaos
    let out = play(&with(&[("system", LORENZ), ("output", 2.0), ("order", 1.0)]), 45, 3.0);
    let x = &out[secs(1.0)..];
    let mean = x.iter().sum::<f32>() / x.len() as f32;
    assert!(db(mean.abs()) < -60.0, "the mean is {:.1} dBFS", db(mean.abs()));
}

#[test]
fn the_locked_pitch_is_the_same_at_every_sample_rate() {
    for sys in SYSTEMS {
        for sr in [44_100.0, 48_000.0, 96_000.0] {
            let out = render_at(sr, &with(&[("system", sys), ("order", 1.0), ("chaos", 0.0)]), &[on(0, 57, 0.8)], 1.5);
            let hz = peak_at(sr, &out[(0.5 * sr) as usize..], 200.0, 240.0);
            assert!(cents(hz, 220.0).abs() < 5.0, "system {sys} at {sr} Hz: {hz:.2} Hz");
        }
    }
}

#[test]
fn speed_changes_the_timbre_not_the_locked_pitch() {
    let base = play(&with(&[("system", ROSSLER), ("order", 1.0), ("chaos", 0.0)]), 57, 1.5);
    for speed in [0.7, 1.4] {
        let out = play(&with(&[("system", ROSSLER), ("order", 1.0), ("chaos", 0.0), ("rate", speed)]), 57, 1.5);
        let hz = peak_at(SR, &out[secs(0.5)..], 200.0, 240.0);
        assert!(cents(hz, 220.0).abs() < 5.0, "Speed {speed}: {hz:.2} Hz");
        // and the 2nd harmonic's level moves
        let level = |x: &[f32]| db(partial(&x[secs(0.5)..secs(0.5) + 16_384], 440.0)) - db(partial(&x[secs(0.5)..secs(0.5) + 16_384], 220.0));
        assert!((level(&out) - level(&base)).abs() > 1.0, "Speed {speed} doesn't change the timbre");
    }
}

#[test]
fn the_reference_cycles_match_the_free_systems() {
    // the period of x from its upward crossings of its mean
    let period = |x: &[f32], steps: usize| {
        let mean = x.iter().sum::<f32>() / x.len() as f32;
        let ups: Vec<usize> = (1..x.len()).filter(|&i| x[i - 1] < mean && x[i] >= mean).collect();
        (ups[ups.len() - 1] - ups[0]) as f32 / (ups.len() - 1) as f32 / steps as f32
    };
    let steps = 512;
    // Rössler: one cycle of x at Chaos 0; the double scroll: half (one turn round its scroll)
    let r = period(&free_run(System::Rossler, 0.0, 100, steps), steps);
    assert!((r - 1.0).abs() < 0.01, "Rössler's x cycles in {r:.4} of its reference");
    let c = period(&free_run(System::Scroll, 0.0, 100, steps), steps);
    assert!((c - 0.5).abs() < 0.01, "the double scroll turns in {c:.4} of its reference");
}

#[test]
fn a_note_sounds_at_a_sensible_level() {
    let mut bad = false;
    for sys in SYSTEMS {
        for output in 0..5 {
            let out = play(&with(&[("system", sys), ("output", output as f32)]), 45, 1.5);
            let p = db(peak(&out[secs(0.3)..]));
            bad |= !(-12.0..0.0).contains(&p);
            println!("system {sys}, output {output}: peak {p:.1} dBFS");
        }
    }
    assert!(!bad);
}

#[test]
fn the_same_phrase_renders_the_same_every_time() {
    let events = [on(0, 45, 0.8), on(4800, 52, 0.6), off(30_000, 45), off(40_000, 52)];
    for sys in SYSTEMS {
        let s = with(&[("system", sys), ("order", 0.2), ("chaos", 0.9)]);
        assert_eq!(render_at(SR, &s, &events, 1.2), render_at(SR, &s, &events, 1.2), "system {sys}");
    }
}

#[test]
fn a_released_note_fades_to_silence() {
    for sys in SYSTEMS {
        let out = render_at(SR, &with(&[("system", sys)]), &[on(0, 45, 0.8), off(secs(0.5) as u32, 45)], 2.5);
        let tail = &out[secs(2.0)..];
        assert!(db(rms(tail)) < -90.0, "system {sys}: the tail is {:.1} dB", db(rms(tail)));
        assert!(tail.iter().all(|v| *v == 0.0 || v.abs() > 1e-30), "denormals");
    }
}

