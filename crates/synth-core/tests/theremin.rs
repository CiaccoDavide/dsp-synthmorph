//! The Ether (theremin and ondes) engine, heard from outside: it plays in tune, the
//! theremin tone carries its weak 2nd and 3rd harmonics and Warmth thickens them, the
//! body formant stays put across notes, the hand lands a legato leap exactly or with an
//! overshoot, each note scoops up into pitch, the vibrato waits before it grows, the
//! gong rings at its own fixed modes, the palm's strings ring on after the note moves,
//! Direct is an exact bypass, a ringing speaker frees its voice once quiet, and nothing
//! runs away at any setting.

mod common;
use common::*;
use synth_core::engines::theremin::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, PlayMode, Settings, Synth};

fn ether() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Theremin;
    p.macros = EngineKind::Theremin.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// A plain, steady tone: no hand, scoop, vibrato, air, body or warmth.
fn plain(wave: f32) -> Settings {
    let mut s = ether();
    set(&mut s, "wave", wave);
    for (id, v) in [("hand", 0.0), ("scoop", 0.0), ("vibrato", 0.0), ("air", 0.0), ("formantamt", 0.0), ("warmth", 0.0)] {
        set(&mut s, id, v);
    }
    s
}

fn play(s: &Settings, note: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, velocity)], seconds)
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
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

/// The pitch of a clean tone in cents from `want`, over `x`.
fn pitch_cents(x: &[f32], want: f32) -> f32 {
    cents(crossing_hz(x), want)
}

/// The pitch in cents from `want` every 5 ms, over 10 ms windows, from `from` for `secs_`.
fn track(x: &[f32], from: usize, seconds: f32, want: f32) -> Vec<(f32, f32)> {
    let (hop, win) = (secs(0.005), secs(0.01));
    (0..)
        .map(|k| from + k * hop)
        .take_while(|&i| i + win <= from + secs(seconds))
        .map(|i| ((i - from) as f32 / SR, pitch_cents(&x[i..i + win], want)))
        .collect()
}

/// A legato leap from `a` to `b` at 0.8 s through the part (no glide), so `start` is not
/// called for `b`: returns the output and the sample of the leap.
fn leap(s: &mut Settings, a: u8, b: u8) -> (Vec<f32>, usize) {
    s.parts[0].mode = PlayMode::Legato;
    s.parts[0].glide = 0.0;
    let mut synth = Synth::new(SR, BLOCK);
    let t = secs(0.8);
    let out = render(&mut synth, s, &[on(0, a, 0.8), on(t as u32, b, 0.8), off(t as u32 + 64, a)], 1.6);
    (out, t)
}

#[test]
fn a_note_sounds_at_its_pitch() {
    for note in [45u8, 69, 93] {
        let s = plain(1.0);
        let out = play(&s, note, 0.8, 1.0);
        let f = note_hz(note as f32);
        let got = peak_in(&out[secs(0.2)..secs(0.2) + 32_768], 0.9 * f, 1.1 * f);
        let c = cents(got, f);
        assert!(c.abs() < 1.0, "note {note}: {got:.2} Hz is {c:+.2} cents off");
    }
}

#[test]
fn the_theremin_tone_has_a_weak_2nd_and_3rd_harmonic_and_warmth_thickens_it() {
    let harmonics = |warmth: f32| {
        let mut s = plain(0.0);
        set(&mut s, "warmth", warmth);
        let out = play(&s, 57, 0.8, 1.0);
        let x = &out[secs(0.2)..secs(0.2) + 32_768];
        let f = note_hz(57.0);
        let h1 = partial(x, f);
        (db(partial(x, 2.0 * f) / h1), db(partial(x, 3.0 * f) / h1))
    };
    let (h2, h3) = harmonics(0.0);
    assert!((-40.0..-20.0).contains(&h2), "2nd harmonic {h2:.1} dB");
    assert!((-40.0..-20.0).contains(&h3), "3rd harmonic {h3:.1} dB");
    let (warm2, _) = harmonics(1.0);
    assert!(warm2 > h2 + 10.0, "Warmth 1 puts the 2nd at {warm2:.1} dB, against {h2:.1} dB");
}

#[test]
fn the_body_formant_stays_put_across_notes() {
    for note in [48u8, 72] {
        let mut s = plain(3.0);
        set(&mut s, "formant", 1500.0);
        set(&mut s, "formantamt", 1.0);
        let out = play(&s, note, 0.8, 1.0);
        let got = formant_near(&out[secs(0.2)..secs(0.2) + 16_384], 1500.0);
        assert!((got / 1500.0 - 1.0).abs() < 0.1, "note {note}: the formant peaks at {got:.0} Hz");
    }
}

#[test]
fn at_hand_0_a_legato_leap_lands_exactly() {
    let mut s = plain(1.0);
    let (out, t) = leap(&mut s, 57, 69);
    let c = pitch_cents(&out[t + secs(0.01)..t + secs(0.02)], note_hz(69.0));
    assert!(c.abs() < 5.0, "10 ms after the leap the pitch is {c:+.1} cents off");
}

#[test]
fn at_hand_1_a_legato_leap_overshoots_then_settles() {
    let mut s = plain(1.0);
    set(&mut s, "hand", 1.0);
    let (out, t) = leap(&mut s, 57, 69);
    let path = track(&out, t, 0.4, note_hz(69.0));
    let (when, most) = path.iter().copied().fold((0.0, f32::MIN), |m, p| if p.1 > m.1 { p } else { m });
    assert!((20.0..60.0).contains(&most), "the leap overshoots by {most:+.1} cents (at {:.0} ms)", when * 1000.0);
    let c = pitch_cents(&out[t + secs(0.4)..t + secs(0.42)], note_hz(69.0));
    assert!(c.abs() < 5.0, "400 ms after the leap the pitch is {c:+.1} cents off");
    // and it starts low: the hand lags
    assert!(path[0].1 < -600.0, "5 ms after the leap the pitch is {:+.0} cents", path[0].1);
}

#[test]
fn a_legato_leap_moves_without_a_click() {
    let mut s = ether();
    set(&mut s, "hand", 1.0);
    let (out, t) = leap(&mut s, 57, 69);
    let before = max_step(&out[secs(0.6)..t]);
    let across = max_step(&out[t - 256..t + secs(0.05)]);
    // the leap doubles the frequency, so the steps may double
    assert!(across < 2.5 * before, "steps of {across:.3} across the leap, {before:.3} before");
}

#[test]
fn each_note_scoops_up_into_pitch() {
    let mut s = plain(1.0);
    set(&mut s, "scoop", 100.0);
    set(&mut s, "hand", 0.3);
    let out = play(&s, 81, 0.8, 0.5);
    let f = note_hz(81.0);
    let early = pitch_cents(&out[secs(0.0025)..secs(0.0075)], f);
    assert!((-100.0..-70.0).contains(&early), "at 5 ms the pitch is {early:+.1} cents");
    let late = pitch_cents(&out[secs(0.3)..secs(0.32)], f);
    assert!(late.abs() < 3.0, "at 300 ms the pitch is {late:+.1} cents");
}

#[test]
fn the_vibrato_waits_then_grows() {
    let mut s = plain(1.0);
    set(&mut s, "vibdelay", 0.5);
    set(&mut s, "vibrato", 50.0);
    let out = play(&s, 69, 0.8, 2.1);
    let path = track(&out, 0, 2.0, note_hz(69.0));
    let early = path.iter().filter(|p| p.0 < 0.3).map(|p| p.1.abs()).fold(0.0, f32::max);
    assert!(early < 5.0, "the first 300 ms swing {early:.1} cents");
    let late = path.iter().filter(|p| p.0 >= 1.0).map(|p| p.1.abs()).fold(0.0, f32::max);
    assert!(late >= 35.0, "from 1 to 2 s the vibrato reaches only {late:.1} cents");
}

/// The gong's mode frequencies (the engine's table).
const GONG: [f32; 8] = [310.0, 474.3, 672.7, 840.1, 1019.9, 1289.6, 1562.4, 1900.3];

#[test]
fn the_gong_rings_at_its_own_modes_whatever_the_note() {
    for note in [60u8, 67] {
        let mut s = ether();
        set(&mut s, "wave", 2.0);
        set(&mut s, "diffuser", 2.0);
        set(&mut s, "diffmix", 1.0);
        s.parts[0].amp.release = 4.0;
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, note, 0.8), off(secs(1.0) as u32, note)], 2.2);
        // the tail, after the dry tone has faded: only the gong
        let tail = &out[secs(1.3)..secs(1.3) + 32_768];
        let (spec, n) = spectrum(tail);
        let bin = |hz: f32| (hz * n as f32 / SR) as usize;
        let mut floor: Vec<f32> = spec[bin(150.0)..bin(2500.0)].to_vec();
        floor.sort_by(f32::total_cmp);
        let median = floor[floor.len() / 2];
        for hz in GONG {
            let got = peak_in(tail, 0.98 * hz, 1.02 * hz);
            let level = db(band_peak(tail, 0.98 * hz, 1.02 * hz) / median);
            assert!(level > 20.0, "note {note}: the {hz:.0} Hz mode is only {level:.1} dB over the floor");
            assert!((got / hz - 1.0).abs() < 0.02, "note {note}: the {hz:.0} Hz mode rings at {got:.1} Hz");
        }
    }
}

#[test]
fn the_palm_strings_ring_on_after_the_note_moves() {
    let c4 = |speaker: f32| {
        let mut s = plain(1.0);
        set(&mut s, "diffuser", speaker);
        set(&mut s, "diffmix", 1.0);
        let (out, t) = leap(&mut s, 60, 62);
        partial(&out[t + secs(0.1)..t + secs(0.1) + 8192], note_hz(60.0))
    };
    let (palm, direct) = (c4(3.0), c4(0.0));
    let gap = db(palm / direct);
    assert!(gap >= 20.0, "100 ms after the move, C4 rings {gap:.1} dB above Direct");
}

#[test]
fn direct_is_an_exact_bypass_at_any_mix() {
    let with = |mix: f32| {
        let mut s = ether();
        set(&mut s, "diffmix", mix);
        let mut synth = Synth::new(SR, BLOCK);
        render(&mut synth, &s, &[on(0, 64, 0.8), on(secs(0.3) as u32, 67, 0.6), off(secs(0.6) as u32, 64), off(secs(0.8) as u32, 67)], 1.5)
    };
    assert!(with(1.0) == with(0.0), "Direct at mix 1 differs from mix 0");
}

#[test]
fn a_ringing_speaker_frees_its_voice_once_quiet() {
    let mut s = ether();
    set(&mut s, "wave", 2.0);
    set(&mut s, "diffuser", 2.0);
    set(&mut s, "diffmix", 0.6);
    s.parts[0].amp.release = 30.0;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 60, 0.8), off(secs(1.5) as u32, 60)], 12.0);
    assert_eq!(synth.active_voices(0), 0, "the voice still plays 10.5 s after key-up");
    // and it rang after key-up, past the dry fade
    let ring = db(rms(&out[secs(1.7)..secs(1.9)]));
    assert!(ring > -45.0, "the gong's ring after key-up is {ring:.1} dB");
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for wave in 0..5 {
        let s = ether();
        let mut s = s;
        set(&mut s, "wave", wave as f32);
        let out = play(&s, 69, 1.0, 1.5);
        let p = db(peak(&out));
        assert!((-12.0..0.0).contains(&p), "wave {wave}: peak {p:.1} dBFS");
    }
}

#[test]
fn the_waves_sound_about_as_loud() {
    let levels: Vec<f32> = (0..5)
        .map(|wave| {
            let mut s = ether();
            set(&mut s, "wave", wave as f32);
            db(rms(&play(&s, 60, 0.8, 1.0)[secs(0.3)..]))
        })
        .collect();
    let (lo, hi) = (levels.iter().copied().fold(f32::MAX, f32::min), levels.iter().copied().fold(f32::MIN, f32::max));
    assert!(hi - lo < 6.0, "levels {levels:.1?}");
}

#[test]
fn the_release_falls_silent() {
    let s = ether();
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 69, 1.0), off(secs(0.5) as u32, 69)], 1.5);
    let tail = db(peak(&out[secs(0.5 + 0.3 + 0.05)..]));
    assert!(tail < -80.0, "{tail:.1} dB after the release");
}

#[test]
fn every_tone_and_speaker_stays_finite_and_below_0_dbfs() {
    for wave in 0..5 {
        for speaker in 0..4 {
            let mut s = ether();
            set(&mut s, "wave", wave as f32);
            set(&mut s, "diffuser", speaker as f32);
            set(&mut s, "diffmix", 1.0);
            set(&mut s, "warmth", 1.0);
            set(&mut s, "octave", 1.0);
            let mut synth = Synth::new(SR, BLOCK);
            // one voice at a time, across the range
            let ev = [on(0, 36, 1.0), off(secs(3.0) as u32, 36), on(secs(3.0) as u32, 60, 1.0), off(secs(6.0) as u32, 60), on(secs(6.0) as u32, 84, 1.0), off(secs(9.0) as u32, 84)];
            let out = render(&mut synth, &s, &ev, 10.0);
            assert!(out.iter().all(|x| x.is_finite()), "wave {wave} speaker {speaker}: not finite");
            let p = db(peak(&out));
            assert!(p < 0.0, "wave {wave} speaker {speaker}: peak {p:.1} dBFS");
        }
    }
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for i in 0..INFO.macros.len() {
        for v in [0.0, 1.0] {
            let mut s = ether();
            s.parts[0].macros[i] = v;
            let out = play(&s, 96, 1.0, 0.5);
            assert!(out.iter().all(|x| x.is_finite()), "{} at {v}", INFO.macros[i].id);
            let out = play(&s, 24, 1.0, 0.5);
            assert!(out.iter().all(|x| x.is_finite()), "{} at {v}, low", INFO.macros[i].id);
        }
    }
}

#[test]
fn a_silent_tail_does_not_slow_down() {
    let mut s = ether();
    set(&mut s, "diffuser", 3.0);
    set(&mut s, "diffmix", 1.0);
    s.parts[0].amp.release = 10.0;
    let mut synth = Synth::new(SR, BLOCK);
    let start = std::time::Instant::now();
    render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.2) as u32, 60)], 10.0);
    let took = start.elapsed().as_secs_f32();
    assert!(took < 2.0, "10 s with a long tail took {took:.2} s");
}
