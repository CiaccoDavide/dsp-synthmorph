//! Corona, by ear: the oscillators sit where Tune puts them, to a cent; a cluster beats
//! at the rate its detune predicts; Drift wanders slowly and within bounds, and not at
//! all at 0; FM fills the spectrum; Wave makes the shapes it names; the melodic pair has
//! its sub an octave down; the siren's clock gates, bends and randomises the tone at
//! its rate; the filter cuts at 12 dB an octave, peaks as a band-pass, keeps the bass
//! under resonance and sings on its own at the top; Drive adds harmonics at about the
//! same loudness; nothing aliases at the top of the keyboard; the macros a voice
//! doesn't use change nothing; and the call size, a second render and the macros'
//! extremes change nothing they shouldn't.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::corona::{Corona, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Corona.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// One voice of a fresh engine in calls of `call` samples: left and right.
fn run_calls(set: &[(&str, f32)], note: f32, seconds: f32, call: usize) -> (Vec<f32>, Vec<f32>) {
    let mut e = Corona::default();
    e.reset(SR, 256);
    let c = ctx(note, set);
    e.start(0, &c);
    let total = secs(seconds);
    let (mut l, mut r) = (Vec::with_capacity(total), Vec::with_capacity(total));
    let (mut x, mut y) = (vec![0.0f32; call], vec![0.0f32; call]);
    while l.len() < total {
        e.render(0, &c, &mut x, &mut y);
        l.extend_from_slice(&x);
        r.extend_from_slice(&y);
    }
    l.truncate(total);
    r.truncate(total);
    (l, r)
}

fn run(set: &[(&str, f32)], note: f32, seconds: f32) -> Vec<f32> {
    run_calls(set, note, seconds, 32).0
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The strongest component between `lo` and `hi` Hz, its frequency refined by a
/// parabola through the log amplitudes.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].max(1e-12).ln(), s[k].max(1e-12).ln(), s[k + 1].max(1e-12).ln());
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    (k as f32 + d) * SR / n as f32
}

/// The power between `lo` and `hi` Hz.
fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    s[bin(lo)..=bin(hi)].iter().map(|v| v * v).sum()
}

/// The RMS of each `frame`-sample frame.
fn frames(x: &[f32], frame: usize) -> Vec<f32> {
    x.chunks_exact(frame).map(rms).collect()
}

/// Oscillators 2–5 far above the note (two octaves), so the note's band holds
/// oscillator 1 alone.
const ALONE: [(&str, f32); 4] = [("tune2", 24.0), ("tune3", 24.0), ("tune4", 24.0), ("tune5", 24.0)];

fn with(base: &[(&'static str, f32)], extra: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> {
    let mut set: Vec<(&'static str, f32)> = base.to_vec();
    for &(id, v) in extra {
        set.retain(|(k, _)| *k != id);
        set.push((id, v));
    }
    set
}

#[test]
fn the_first_oscillator_plays_the_note() {
    let x = run(&with(&ALONE, &[("drift", 0.0)]), 69.0, 4.0);
    let hz = peak_in(&x[secs(0.2)..], 400.0, 480.0);
    assert!(cents(hz, 440.0).abs() < 1.0, "{hz:.3} Hz");
}

#[test]
fn tune_puts_an_oscillator_where_it_says() {
    let x = run(&with(&ALONE, &[("drift", 0.0), ("tune2", 7.0)]), 69.0, 4.0);
    let want = 440.0 * 2f32.powf(7.0 / 12.0);
    let hz = peak_in(&x[secs(0.2)..], 600.0, 720.0);
    assert!(cents(hz, want).abs() < 1.0, "{hz:.3} Hz, {want:.3} expected");
}

#[test]
fn a_cluster_a_tenth_of_a_semitone_wide_beats_at_its_difference() {
    let x = run(&with(&ALONE, &[("drift", 0.0), ("tune2", 0.1), ("cutoff", 600.0)]), 69.0, 8.0);
    let env = frames(&x[secs(0.5)..], 480);
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    // the envelope's strongest rate between 1 and 5 Hz (100 frames a second)
    let strength = |hz: f32| {
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, v) in env.iter().enumerate() {
            let p = std::f32::consts::TAU * hz * i as f32 / 100.0;
            re += (v - mean) * p.cos();
            im += (v - mean) * p.sin();
        }
        re.hypot(im)
    };
    let rate = (100..500).map(|i| i as f32 / 100.0).max_by(|a, b| strength(*a).total_cmp(&strength(*b))).unwrap();
    let want = 440.0 * (2f32.powf(0.1 / 12.0) - 1.0);
    assert!((rate / want - 1.0).abs() < 0.05, "{rate:.2} Hz, {want:.2} expected");
}

/// Oscillator 1's pitch in cents from 440 Hz: the spectral peak of half-second windows,
/// a quarter second apart.
fn pitch_track(drift: f32, seconds: f32) -> Vec<f32> {
    let x = run(&with(&ALONE, &[("drift", drift), ("wave", 0.0)]), 69.0, seconds);
    let (len, hop) = (secs(0.5), secs(0.25));
    (0..(x.len() - len) / hop).map(|i| cents(peak_in(&x[i * hop..i * hop + len], 400.0, 480.0), 440.0)).collect()
}

#[test]
fn drift_0_holds_the_pitch() {
    let p = pitch_track(0.0, 4.0);
    let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(hi - lo < 0.5, "spread {:.3} cents", hi - lo);
}

#[test]
fn drift_wanders_slowly_and_within_bounds() {
    let p = pitch_track(1.0, 16.0);
    let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(hi - lo > 5.0, "spread {:.2} cents", hi - lo);
    assert!(lo > -35.0 && hi < 35.0, "{lo:.1}..{hi:.1} cents");
    let fastest = p.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(fastest < 12.0, "{fastest:.1} cents in a quarter second");
}

/// Spectral flatness (geometric over arithmetic mean of the power) from 100 Hz to 8 kHz.
fn flatness(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let p: Vec<f32> = s[bin(100.0)..bin(8000.0)].iter().map(|v| v * v + 1e-20).collect();
    let geo = (p.iter().map(|v| v.ln()).sum::<f32>() / p.len() as f32).exp();
    geo / (p.iter().sum::<f32>() / p.len() as f32)
}

#[test]
fn fm_fills_the_spectrum() {
    let set = [("drift", 0.0), ("cutoff", 16_000.0)];
    let plain = flatness(&run(&set, 45.0, 2.0)[secs(0.5)..]);
    let fm = flatness(&run(&with(&set, &[("fm", 1.0)]), 45.0, 2.0)[secs(0.5)..]);
    assert!(fm > 2.0 * plain, "flatness {plain:.2e} -> {fm:.2e}");
}

/// Melodic with B two octaves up: A's partials 1–3 stand alone (the sub's are odd
/// multiples of 220 Hz, B's multiples of 1760 Hz).
fn melodic(extra: &[(&'static str, f32)]) -> Vec<f32> {
    let set = with(&[("voice", 2.0), ("tune2", 24.0), ("drift", 0.0), ("cutoff", 16_000.0), ("reso", 0.0)], extra);
    run(&set, 69.0, 2.0)[secs(0.2)..].to_vec()
}

fn rel(x: &[f32], n: f32) -> f32 {
    db(partial(x, 440.0 * n) / partial(x, 440.0))
}

#[test]
fn wave_makes_a_triangle_a_saw_a_square_and_a_narrow_pulse() {
    let tri = melodic(&[("wave", 0.0)]);
    assert!(rel(&tri, 2.0) < -40.0, "triangle 2nd {:.1} dB", rel(&tri, 2.0));
    assert!((rel(&tri, 3.0) + 19.1).abs() < 1.5, "triangle 3rd {:.1} dB", rel(&tri, 3.0));
    let saw = melodic(&[("wave", 1.0)]);
    assert!((rel(&saw, 2.0) + 6.02).abs() < 1.0, "saw 2nd {:.1} dB", rel(&saw, 2.0));
    assert!((rel(&saw, 3.0) + 9.54).abs() < 1.0, "saw 3rd {:.1} dB", rel(&saw, 3.0));
    let square = melodic(&[("wave", 2.0)]);
    assert!(rel(&square, 2.0) < -40.0, "square 2nd {:.1} dB", rel(&square, 2.0));
    assert!((rel(&square, 3.0) + 9.54).abs() < 1.0, "square 3rd {:.1} dB", rel(&square, 3.0));
    let pulse = melodic(&[("wave", 3.0)]);
    assert!(rel(&pulse, 10.0) < -30.0, "10% pulse 10th {:.1} dB", rel(&pulse, 10.0));
    assert!(rel(&pulse, 2.0) > -8.0, "10% pulse 2nd {:.1} dB", rel(&pulse, 2.0));
}

#[test]
fn the_melodic_pair_plays_the_note_with_a_sub_an_octave_down() {
    let x = melodic(&[]);
    let hz = peak_in(&x, 400.0, 480.0);
    assert!(cents(hz, 440.0).abs() < 1.0, "{hz:.3} Hz");
    // a square at -6 dB under a saw: 0.5 x 0.7 x 4/pi against 2/pi
    let sub = db(partial(&x, 220.0) / partial(&x, 440.0));
    assert!((sub + 3.1).abs() < 1.0, "sub {sub:.1} dB");
}

#[test]
fn melodic_fm_puts_sidebands_on_a() {
    // A at 440, B a fourth up: between 950 and 1080 Hz nothing sounds but the sideband
    // near A + B (A's mean pitch rises a little under exponential FM)
    let set = [("voice", 2.0), ("tune2", 5.0), ("drift", 0.0), ("cutoff", 16_000.0)];
    let plain = band(&run(&set, 69.0, 2.0)[secs(0.2)..], 950.0, 1080.0);
    let fm = band(&run(&with(&set, &[("fm", 0.3)]), 69.0, 2.0)[secs(0.2)..], 950.0, 1080.0);
    let gain = 10.0 * (fm / plain).log10();
    assert!(gain > 30.0, "{gain:.1} dB");
}

const SIREN: [(&str, f32); 4] = [("voice", 1.0), ("bend", 0.0), ("random", 0.0), ("chop", 0.0)];

/// The times (s) where the 1 ms envelope rises through half its top.
fn gates_open(x: &[f32]) -> Vec<f32> {
    let env = frames(x, 48);
    let top = env.iter().fold(0.0f32, |m, &v| m.max(v));
    (1..env.len()).filter(|&i| env[i - 1] < 0.5 * top && env[i] >= 0.5 * top).map(|i| i as f32 / 1000.0).collect()
}

#[test]
fn the_clock_gates_the_tone_at_its_rate() {
    for clock in [2.0f32, 20.0] {
        let x = run(&with(&SIREN, &[("chop", 1.0), ("clock", clock)]), 69.0, 4.0);
        let t = gates_open(&x);
        let period = (t[t.len() - 1] - t[0]) / (t.len() - 1) as f32;
        assert!((period * clock - 1.0).abs() < 0.02, "clock {clock}: {period:.4} s");
    }
}

#[test]
fn chop_silences_the_low_half() {
    let x = run(&with(&SIREN, &[("chop", 1.0), ("clock", 2.0)]), 69.0, 2.0);
    let (high, low) = (rms(&x[secs(1.05)..secs(1.2)]), rms(&x[secs(1.3)..secs(1.45)]));
    assert!(db(high / low) > 40.0, "{:.1} dB", db(high / low));
}

#[test]
fn bend_swings_the_tone_between_two_pitches() {
    let x = run(&with(&SIREN, &[("bend", 0.25), ("clock", 2.0)]), 69.0, 2.0);
    let (up, down) = (crossing_hz(&x[secs(1.05)..secs(1.2)]), crossing_hz(&x[secs(1.3)..secs(1.45)]));
    assert!((up / down / 2f32.sqrt() - 1.0).abs() < 0.01, "{up:.1} / {down:.1} Hz");
    assert!(cents((up * down).sqrt(), 440.0).abs() < 5.0, "centre {:.1} Hz", (up * down).sqrt());
}

#[test]
fn random_retunes_every_tick() {
    let x = run(&with(&SIREN, &[("random", 1.0), ("clock", 10.0)]), 69.0, 1.0);
    let hz: Vec<f32> = (1..9).map(|t| crossing_hz(&x[secs(t as f32 * 0.1 + 0.02)..secs(t as f32 * 0.1 + 0.08)])).collect();
    let mut distinct: Vec<f32> = Vec::new();
    for &h in &hz {
        if distinct.iter().all(|&d| (h / d - 1.0).abs() > 0.03) {
            distinct.push(h);
        }
    }
    assert!(distinct.len() >= 6, "{hz:?}");
}

/// A dense low drone, rendered through `set` and through the open filter, for the
/// filter's response as the ratio of the two.
fn response(set: &[(&'static str, f32)], lo: f32, hi: f32) -> f32 {
    let base = [("drift", 0.0), ("reso", 0.0)];
    let open = run(&with(&base, &[("cutoff", 16_000.0)]), 24.0, 3.0);
    let shut = run(&with(&base, set), 24.0, 3.0);
    10.0 * (band(&shut[secs(0.5)..], lo, hi) / band(&open[secs(0.5)..], lo, hi)).log10()
}

#[test]
fn the_low_pass_falls_12_db_an_octave() {
    let near = response(&[("cutoff", 1000.0)], 450.0, 550.0);
    let far = response(&[("cutoff", 1000.0)], 3600.0, 4400.0);
    assert!(near.abs() < 1.5, "500 Hz {near:.1} dB");
    assert!((-28.0..=-20.0).contains(&far), "4 kHz {far:.1} dB");
}

#[test]
fn peak_makes_a_band_pass() {
    let set = [("cutoff", 1000.0), ("peak", 1.0), ("reso", 0.2)];
    let centre = response(&set, 900.0, 1100.0);
    let below = response(&set, 225.0, 275.0);
    let above = response(&set, 3600.0, 4400.0);
    assert!(centre - below > 15.0 && centre - above > 15.0, "{below:.1} / {centre:.1} / {above:.1} dB");
}

#[test]
fn resonance_keeps_the_bass() {
    let f0 = note_hz(35.0);
    let set = with(&ALONE, &[("drift", 0.0), ("cutoff", 2000.0)]);
    let dry = partial(&run(&with(&set, &[("reso", 0.0)]), 35.0, 3.0)[secs(0.5)..], f0);
    let wet = partial(&run(&with(&set, &[("reso", 0.9)]), 35.0, 3.0)[secs(0.5)..], f0);
    assert!(db(wet / dry).abs() < 2.0, "{:.1} dB", db(wet / dry));
}

#[test]
fn full_resonance_sings_at_the_cutoff() {
    let x = run(&[("drift", 0.0), ("reso", 1.0), ("cutoff", 1000.0)], 36.0, 3.0);
    let hz = peak_in(&x[secs(1.0)..], 300.0, 3000.0);
    assert!((hz / 1000.0 - 1.0).abs() < 0.05, "{hz:.1} Hz");
    assert!(peak(&x) < 1.0);
}

#[test]
fn drive_adds_harmonics_at_about_the_same_loudness() {
    let set = [("drift", 0.0), ("wave", 0.0), ("cutoff", 200.0), ("reso", 0.0), ("tune2", 0.0), ("tune3", 0.0), ("tune4", 0.0), ("tune5", 0.0)];
    let clean = run(&set, 45.0, 2.0)[secs(0.5)..].to_vec();
    let driven = run(&with(&set, &[("drive", 1.0)]), 45.0, 2.0)[secs(0.5)..].to_vec();
    let third = |x: &[f32]| db(partial(x, 330.0) / partial(x, 110.0));
    assert!(third(&driven) - third(&clean) > 12.0, "3rd {:.1} -> {:.1} dB", third(&clean), third(&driven));
    let change = db(rms(&driven) / rms(&clean));
    assert!(change.abs() < 3.0, "{change:.1} dB");
}

#[test]
fn nothing_aliases_at_the_top_of_the_keyboard() {
    let set = [("drift", 0.0), ("cutoff", 16_000.0), ("tune2", 0.0), ("tune3", 0.0), ("tune4", 0.0), ("tune5", 0.0)];
    let x = run(&set, 108.0, 1.5)[secs(0.2)..].to_vec();
    let f0 = note_hz(108.0);
    let fundamental = partial(&x, f0);
    let alias = band_peak(&x, 50.0, f0 - 100.0);
    assert!(db(alias / fundamental) < -50.0, "{:.1} dB", db(alias / fundamental));
}

#[test]
fn the_macros_a_voice_does_not_use_change_nothing() {
    let drone_idle = [("clock", 30.0), ("bend", 1.0), ("chop", 1.0), ("random", 1.0)];
    assert_eq!(run(&[], 57.0, 0.5), run(&drone_idle, 57.0, 0.5));
    let siren = [("voice", 1.0), ("random", 0.5)];
    let siren_idle = with(&siren, &[("tune2", 3.0), ("tune3", -5.0), ("tune4", 1.0), ("tune5", 2.0), ("fm", 1.0), ("wave", 3.0), ("drift", 1.0)]);
    assert_eq!(run(&siren, 57.0, 0.5), run(&siren_idle, 57.0, 0.5));
    let mel = [("voice", 2.0)];
    let mel_idle = with(&mel, &[("tune3", -5.0), ("tune4", 1.0), ("tune5", 2.0), ("clock", 30.0), ("bend", 1.0), ("chop", 1.0), ("random", 1.0)]);
    assert_eq!(run(&mel, 57.0, 0.5), run(&mel_idle, 57.0, 0.5));
}

#[test]
fn the_call_size_changes_nothing() {
    for set in [vec![("drift", 1.0), ("fm", 0.5), ("reso", 0.8), ("drive", 0.5)], vec![("voice", 1.0), ("random", 1.0), ("chop", 0.5), ("bend", 0.7)], vec![("voice", 2.0), ("fm", 0.5), ("drift", 1.0)]] {
        let (a, _) = run_calls(&set, 57.0, 1.0, 32);
        for call in [1usize, 7] {
            let (b, _) = run_calls(&set, 57.0, 1.0, call);
            let worst = a.iter().zip(&b).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
            assert!(worst <= 1e-5, "{set:?}, {call}-sample calls: off by {worst:e}");
        }
    }
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Corona;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    for voice in [0.0, 1.0, 2.0] {
        let st = s(&[("voice", voice), ("drift", 0.8), ("random", 0.6), ("fm", 0.3)]);
        let ev = [on(0, 45, 1.0), on(1000, 52, 0.8), on(30_000, 57, 0.6), off(60_000, 45)];
        assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
    }
}

#[test]
fn a_note_starts_on_its_sample() {
    for voice in [0.0, 1.0, 2.0] {
        let x = play(&s(&[("voice", voice)]), &[on(1000, 57, 1.0)], 0.1);
        assert!(x[..1000].iter().all(|&v| v == 0.0));
        assert!(x[1000..1010].iter().any(|&v| v != 0.0), "voice {voice}");
    }
}

#[test]
fn a_released_note_falls_silent() {
    for voice in [0.0, 1.0, 2.0] {
        let x = play(&s(&[("voice", voice)]), &[on(0, 57, 1.0), off(secs(0.5) as u32, 57)], 1.2);
        let tail = &x[secs(0.5 + 0.3 + 0.05)..];
        assert!(db(peak(tail)) < -80.0, "voice {voice}: {:.1} dB", db(peak(tail)));
    }
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            for voice in [0.0, 1.0, 2.0] {
                let mut st = s(&[("voice", voice), ("reso", 0.9), ("fm", 1.0), ("random", 1.0)]);
                st.parts[0].macros[i] = v;
                for note in [24u8, 60, 108, 120] {
                    let x = play(&st, &[on(0, note, 1.0)], 3.0);
                    assert!(x.iter().all(|v| v.is_finite()), "{} at {v}, voice {voice}, note {note}", spec.id);
                    assert!(peak(&x) < 1.0, "{} at {v}, voice {voice}, note {note}: peak {:.2}", spec.id, peak(&x));
                }
            }
        }
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for voice in [0.0, 1.0, 2.0] {
        let level = db(peak(&play(&s(&[("voice", voice)]), &[on(0, 57, 1.0)], 3.0)));
        assert!((-12.0..=0.0).contains(&level), "voice {voice}: {level:.1} dBFS");
    }
}

#[test]
fn silence_after_a_note_costs_nothing() {
    let t = std::time::Instant::now();
    play(&s(&[]), &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}




