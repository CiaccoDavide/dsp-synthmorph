//! The Vibe (struck metal bars) engine, heard from outside: exact tuning, the bars'
//! mode ratios, the centre strike's missing modes, Ring and the faster upper modes,
//! the tube's boost, the motor's rate, depth, per-note phase and spread (and its spin
//! down), the damper, mallet brightness with velocity, clean repeats and slot reuse.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::vibes::{Vibe, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

const VIBES: f32 = 0.0;
const GLOCK: f32 = 1.0;

/// Part 1 on Vibe with its defaults; the amp envelope holds and outlasts the damper.
fn vibe() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Vibes;
    p.macros = EngineKind::Vibes.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 3.0 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// A plain bar: no click, motor off.
fn plain() -> Settings {
    let mut s = vibe();
    set(&mut s, "click", 0.0);
    set(&mut s, "motor", 0.0);
    s
}

fn play(s: &Settings, note: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, velocity)], seconds)
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// How long the partial at `hz` takes to fall 60 dB, from its level in two windows of
/// `w` samples centred on `from` and `to`.
fn t60(x: &[f32], hz: f32, from: f32, to: f32, w: usize) -> f32 {
    let at = |t: f32| &x[secs(t) - w / 2..secs(t) + w / 2];
    let drop = db(partial(at(from), hz)) - db(partial(at(to), hz));
    60.0 * (to - from) / drop
}

/// The amplitude of `x` at exactly `hz`, through a Hann window.
fn amp_at(x: &[f32], hz: f32) -> f32 {
    let n = x.len() as f32;
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, &v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos();
        let (s, c) = (std::f32::consts::TAU * hz * i as f32 / SR).sin_cos();
        re += w * v * c;
        im += w * v * s;
    }
    4.0 * (re * re + im * im).sqrt() / n
}

/// The spectral centroid of `x`, in Hz.
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, &a) in s.iter().enumerate() {
        num += a * k as f32 * SR / n as f32;
        den += a;
    }
    num / den.max(1e-12)
}

/// Hop of the envelopes below, in seconds.
const HOP: f32 = 0.005;

/// The level at `hz` in dB every 5 ms, through 20 ms windows, from `from` seconds on.
fn envelope(x: &[f32], hz: f32, from: f32) -> Vec<f32> {
    let w = secs(0.02);
    (0..).map(|k| secs(from) + k * secs(HOP)).take_while(|&s| s + w <= x.len()).map(|s| db(amp_at(&x[s..s + w], hz))).collect()
}

/// What is left of `env` after a straight-line fit (the decay).
fn ripple(env: &[f32]) -> Vec<f32> {
    let n = env.len() as f32;
    let mx = (n - 1.0) / 2.0;
    let my = env.iter().sum::<f32>() / n;
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (i, &y) in env.iter().enumerate() {
        sxy += (i as f32 - mx) * (y - my);
        sxx += (i as f32 - mx).powi(2);
    }
    let slope = sxy / sxx;
    env.iter().enumerate().map(|(i, &y)| y - (my + slope * (i as f32 - mx))).collect()
}

/// The phase (radians) of `rate` Hz in a detrended envelope.
fn phase_of(r: &[f32], rate: f32) -> f32 {
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, &v) in r.iter().enumerate() {
        let (s, c) = (std::f32::consts::TAU * rate * i as f32 * HOP).sin_cos();
        re += v * c;
        im -= v * s;
    }
    im.atan2(re)
}

/// The tremolo's rate in a detrended envelope near `nominal` Hz, from how its phase
/// moves between the two halves.
fn rate_of(r: &[f32], nominal: f32) -> f32 {
    let half = r.len() / 2;
    let (a, b) = (phase_of(&r[..half], nominal), phase_of(&r[half..], nominal));
    // the second half's demodulation starts at its own sample 0, half later
    let expected = std::f32::consts::TAU * nominal * half as f32 * HOP;
    let mut d = b - a - expected;
    d -= std::f32::consts::TAU * (d / std::f32::consts::TAU).round();
    nominal + d / (std::f32::consts::TAU * half as f32 * HOP)
}

/// Eight voices struck on the same sample at note 60, straight on the engine (one slot
/// each), with the motor at 5 Hz and full depth; each voice's output.
fn eight_voices(spread: f32) -> Vec<Vec<f32>> {
    let mut macros = [0.0f32; MACROS];
    let defaults = EngineKind::Vibes.default_macros();
    macros[..INFO.macros.len()].copy_from_slice(&defaults[..INFO.macros.len()]);
    let mut put = |id: &str, v: f32| {
        let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap();
        macros[i] = spec.unmap(v);
    };
    put("motor", 5.0);
    put("depth", 1.0);
    put("tube", 1.0);
    put("ring", 20.0);
    put("click", 0.0);
    put("mspread", spread);
    let ctx = VoiceCtx { note: 60.0, key: 60, velocity: 0.8, played_velocity: 0.8, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: SR, sustain: false, soft: false };
    let mut engine = Vibe::default();
    engine.reset(SR, BLOCK);
    for k in 0..8 {
        engine.start(k, &ctx);
    }
    (0..8)
        .map(|k| {
            let mut out = Vec::new();
            let (mut l, mut r) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
            for _ in 0..secs(4.0) / BLOCK {
                engine.render(k, &ctx, &mut l, &mut r);
                out.extend_from_slice(&l);
            }
            out
        })
        .collect()
}

#[test]
fn each_bar_sounds_at_its_pitch() {
    for (bar, note, want) in [(VIBES, 69u8, 440.0f32), (GLOCK, 81, 880.0)] {
        let mut s = plain();
        set(&mut s, "bar", bar);
        let out = play(&s, note, 1.0, 1.0);
        let got = peak_in(&out[secs(0.05)..secs(0.05) + 32_768], 0.9 * want, 1.1 * want);
        assert!(cents(got, want).abs() < 1.0, "bar {bar}, note {note}: {got:.2} Hz, want {want}");
    }
}

#[test]
fn each_bar_has_its_own_overtones() {
    let f = note_hz(57.0);
    let out = play(&plain(), 57, 1.0, 1.0);
    let w = &out[secs(0.02)..secs(0.02) + 16_384];
    for ratio in [4.0f32, 10.0] {
        let got = peak_in(w, 0.97 * ratio * f, 1.03 * ratio * f);
        assert!(cents(got, ratio * f).abs() < 5.0, "Vibes: the {ratio} x partial at {got:.1} Hz");
    }
    let mut s = plain();
    set(&mut s, "bar", GLOCK);
    let out = play(&s, 69, 1.0, 1.0);
    let w = &out[secs(0.02)..secs(0.02) + 16_384];
    let got = peak_in(w, 2.6 * 440.0, 2.9 * 440.0);
    assert!((got / (2.756 * 440.0) - 1.0).abs() < 0.005, "Glock: the second mode at {got:.1} Hz");
    let octave = db(partial(w, 880.0)) - db(partial(w, 440.0));
    assert!(octave < -30.0, "Glock: {octave:.1} dB at the octave");
}

#[test]
fn a_centre_strike_loses_the_second_mode() {
    let f = note_hz(57.0);
    let at = |position: f32| {
        let mut s = plain();
        set(&mut s, "position", position);
        let out = play(&s, 57, 1.0, 0.5);
        let w = &out[secs(0.02)..secs(0.02) + 8192];
        (db(partial(w, f)), db(partial(w, 4.0 * f)))
    };
    let ((edge_f, edge_2), (centre_f, centre_2)) = (at(0.0), at(1.0));
    assert!(centre_2 < edge_2 - 25.0, "mode 2: {edge_2:.1} dB at the edge, {centre_2:.1} dB at the centre");
    assert!((centre_f - edge_f).abs() < 3.0, "the fundamental moves {:.1} dB", centre_f - edge_f);
}

#[test]
fn a_held_note_rings_for_ring_and_its_overtones_die_first() {
    let mut s = plain();
    set(&mut s, "tube", 0.0);
    let out = play(&s, 60, 1.0, 3.5);
    let f = note_hz(60.0);
    let fund = t60(&out, f, 0.5, 3.0, 8192);
    assert!((fund / 6.0 - 1.0).abs() < 0.15, "the fundamental rang for {fund:.2} s, want 6");
    let second = t60(&out, 4.0 * f, 0.1, 0.6, 4096);
    assert!(second <= fund / 2.0, "mode 2 rang for {second:.2} s, the fundamental {fund:.2} s");
}

#[test]
fn the_tube_warms_the_fundamental_only() {
    let f = note_hz(57.0);
    let at = |tube: f32| {
        let mut s = plain();
        set(&mut s, "tube", tube);
        let out = play(&s, 57, 1.0, 0.5);
        let w = &out[secs(0.2) - 2048..secs(0.2) + 2048];
        [1.0f32, 4.0, 10.0].map(|k| db(partial(w, k * f)))
    };
    let (dry, wet) = (at(0.0), at(1.0));
    assert!(wet[0] > dry[0] + 6.0, "the fundamental: {:.1} dB without the tube, {:.1} dB with it", dry[0], wet[0]);
    for k in 1..3 {
        assert!((wet[k] - dry[k]).abs() < 1.0, "an upper mode moves {:.1} dB", wet[k] - dry[k]);
    }
}

#[test]
fn the_motor_pulses_at_its_rate_and_depth() {
    let f = note_hz(60.0);
    let mut s = plain();
    set(&mut s, "motor", 5.0);
    set(&mut s, "depth", 1.0);
    set(&mut s, "mspread", 0.0);
    set(&mut s, "tube", 1.0);
    set(&mut s, "ring", 20.0);
    let r = ripple(&envelope(&play(&s, 60, 1.0, 3.0), f, 0.5));
    let swing = r.iter().fold(f32::MIN, |m, &v| m.max(v)) - r.iter().fold(f32::MAX, |m, &v| m.min(v));
    assert!(swing > 12.0, "the tremolo swings {swing:.1} dB");
    let rate = rate_of(&r, 5.0);
    assert!((rate - 5.0).abs() < 0.1, "the tremolo runs at {rate:.3} Hz");
    // and with the motor off the fundamental only decays
    let mut s = plain();
    set(&mut s, "ring", 20.0);
    let r = ripple(&envelope(&play(&s, 60, 1.0, 3.0), f, 0.5));
    let swing = r.iter().fold(0.0f32, |m, &v| m.max(v.abs()));
    assert!(swing < 0.5, "with the motor off the envelope ripples {swing:.2} dB");
}

#[test]
fn every_note_has_its_own_motor_phase_and_runs_repeat() {
    let f = note_hz(60.0);
    let phases = || eight_voices(0.0).iter().map(|out| phase_of(&ripple(&envelope(out, f, 0.5)), 5.0)).collect::<Vec<f32>>();
    let (a, b) = (phases(), phases());
    let widest = a
        .iter()
        .flat_map(|x| a.iter().map(move |y| {
            let d = (x - y).rem_euclid(std::f32::consts::TAU);
            d.min(std::f32::consts::TAU - d)
        }))
        .fold(0.0f32, f32::max);
    assert!(widest > 30f32.to_radians(), "the phases sit within {:.0} degrees: {a:?}", widest.to_degrees());
    for (x, y) in a.iter().zip(&b) {
        assert!((x - y).abs() < 1e-3, "two runs differ: {a:?} and {b:?}");
    }
}

#[test]
fn motor_spread_sets_how_far_the_rates_differ() {
    let f = note_hz(60.0);
    let span = |spread: f32| {
        let rates: Vec<f32> = eight_voices(spread).iter().map(|out| rate_of(&ripple(&envelope(out, f, 0.5)), 5.0)).collect();
        let (lo, hi) = rates.iter().fold((f32::MAX, f32::MIN), |(a, b), &r| (a.min(r), b.max(r)));
        (hi - lo) / 5.0
    };
    let (none, full) = (span(0.0), span(1.0));
    assert!(full >= 0.04, "Spread 1: the rates span {:.1} %", 100.0 * full);
    assert!(none <= 0.005, "Spread 0: the rates span {:.2} %", 100.0 * none);
}

#[test]
fn turning_the_motor_off_spins_it_down() {
    // the motor at 5 Hz, then turned to 0 at 1 s: the tremolo slows and fades, no jump
    let f = note_hz(60.0);
    let mut s = plain();
    set(&mut s, "motor", 5.0);
    set(&mut s, "depth", 1.0);
    set(&mut s, "tube", 1.0);
    set(&mut s, "ring", 20.0);
    let mut off = s;
    set(&mut off, "motor", 0.0);
    let mut synth = Synth::new(SR, BLOCK);
    let mut out = render(&mut synth, &s, &[on(0, 60, 1.0)], 1.0);
    out.extend(render(&mut synth, &off, &[], 3.0));
    let held = max_step(&out[secs(0.5)..secs(1.0)]);
    let after = max_step(&out[secs(1.0)..secs(1.5)]);
    assert!(after <= 1.05 * held, "max step {after:.4} after the switch, {held:.4} before");
    // still pulsing just after, steady 2.5 s later
    let swing = |from: f32| {
        let r = ripple(&envelope(&out[secs(from)..secs(from + 0.6)], f, 0.0));
        r.iter().fold(f32::MIN, |m, &v| m.max(v)) - r.iter().fold(f32::MAX, |m, &v| m.min(v))
    };
    let (soon, late) = (swing(1.0), swing(3.3));
    assert!(soon > 6.0, "the tremolo stopped at once ({soon:.1} dB right after)");
    assert!(late < 0.5, "the tremolo still swings {late:.1} dB after 2.3 s");
}

/// When the note falls 60 dB below its level just before the key-up at 1 s.
fn silenced_after(out: &[f32]) -> f32 {
    let frame = secs(0.01);
    let before = peak(&out[secs(0.95)..secs(1.0)]);
    let k = (0..).map(|k| secs(1.0) + k * frame).find(|&s| s + frame > out.len() || peak(&out[s..s + frame]) < before * 1e-3).unwrap();
    (k - secs(1.0)) as f32 / SR
}

#[test]
fn the_damper_stops_the_bar_in_the_damper_time() {
    for damper in [0.15, 0.6] {
        let mut s = plain();
        set(&mut s, "damper", damper);
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(1.0) as u32, 60)], 2.0);
        let got = silenced_after(&out);
        assert!((got / damper - 1.0).abs() < 0.2, "Damper {damper}: silent after {got:.3} s");
    }
}

#[test]
fn vel_mallet_sets_whether_harder_hits_are_brighter() {
    let bright = |velmallet: f32, velocity: f32| {
        let mut s = plain();
        set(&mut s, "velmallet", velmallet);
        set(&mut s, "tube", 0.0);
        centroid(&play(&s, 57, velocity, 0.3)[secs(0.01)..secs(0.01) + 8192])
    };
    let (soft, hard) = (bright(1.0, 0.3), bright(1.0, 1.0));
    assert!(hard > 1.3 * soft, "Vel mallet 1: centroid {soft:.0} Hz soft, {hard:.0} Hz hard");
    let (soft, hard) = (bright(0.0, 0.3), bright(0.0, 1.0));
    assert!((hard / soft - 1.0).abs() < 0.03, "Vel mallet 0: centroid {soft:.0} Hz soft, {hard:.0} Hz hard");
}

#[test]
fn fast_repeats_on_one_note_never_click() {
    let mut s = vibe();
    set(&mut s, "motor", 5.0);
    let mut synth = Synth::new(SR, BLOCK);
    let single = render(&mut synth, &s, &[on(0, 60, 1.0)], 0.1);
    let strike = max_step(&single);
    let events: Vec<_> = (0..16).flat_map(|k| [on(secs(0.06 * k as f32) as u32, 60, 1.0), off(secs(0.06 * k as f32 + 0.04) as u32, 60)]).collect();
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 1.5);
    let worst = max_step(&out);
    assert!(worst <= 1.5 * strike, "max step {worst:.4} over the repeats, {strike:.4} in one strike");
}

#[test]
fn a_reused_slot_starts_clean() {
    let mut s = plain();
    s.parts[0].amp.release = 0.02;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 45, 1.0), off(secs(0.5) as u32, 45), on(secs(0.8) as u32, 64, 1.0)], 1.2);
    let w = &out[secs(0.81)..secs(0.81) + 16_384];
    let old = db(partial(w, note_hz(45.0)));
    let new = db(partial(w, note_hz(64.0)));
    assert!(old < new - 50.0, "the old note is only {:.1} dB below the new one", new - old);
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = vibe();
            s.parts[0].macros[i] = norm;
            for note in [24u8, 60, 108] {
                let mut synth = Synth::new(SR, BLOCK);
                let out = render(&mut synth, &s, &[on(0, note, 1.0), off(secs(0.3) as u32, note)], 0.6);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, note {note}", spec.id);
                assert!(peak(&out) < 1.0, "{} at {norm}, note {note}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for bar in [VIBES, GLOCK] {
        for note in [48u8, 72, 96] {
            let mut s = vibe();
            set(&mut s, "bar", bar);
            let p = db(peak(&play(&s, note, 1.0, 0.5)));
            assert!((-12.0..=0.0).contains(&p), "bar {bar}, note {note}: {p:.1} dBFS");
        }
    }
}

#[test]
fn the_longest_ring_stays_in_range() {
    let mut s = vibe();
    set(&mut s, "ring", 20.0);
    set(&mut s, "tube", 1.0);
    set(&mut s, "motor", 10.0);
    set(&mut s, "depth", 1.0);
    let out = play(&s, 36, 1.0, 30.0);
    assert!(out.iter().all(|x| x.is_finite()));
    assert!(db(peak(&out)) < 0.0, "peak {:.1} dBFS", db(peak(&out)));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut s = vibe();
    s.parts[0].amp.release = 0.3;
    let t = std::time::Instant::now();
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 48, 1.0), off(secs(0.2) as u32, 48)], 5.0);
    assert!(out[secs(1.5)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}

