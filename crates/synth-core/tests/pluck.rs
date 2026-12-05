//! The Strand (plucked string) engine, heard from outside: exact tuning up to the top
//! notes, a fundamental that rings for Sustain and mutes in Mute, highs that die first
//! with Damping, the pluck position's notches, Stiffness pulling overtones sharp, the
//! second string, the body, velocity brightness, clean slot reuse and a loop that
//! never runs away.

mod common;
use common::*;
use synth_core::engines::pluck::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

/// Part 1 on Strand with its defaults; the amp envelope holds, the string decays.
fn strand() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Pluck;
    p.macros = EngineKind::Pluck.default_macros();
    p.amp = Adsr { attack: 0.0005, decay: 0.1, sustain: 1.0, release: 0.2 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// A plain string: no extra damping, no body.
fn plain() -> Settings {
    let mut s = strand();
    set(&mut s, "damping", 0.0);
    set(&mut s, "body", 0.0);
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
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

/// The frequencies of the spectral peaks above `floor_db` (re the strongest), low to high.
fn peaks(x: &[f32], floor_db: f32) -> Vec<f32> {
    let (s, n) = spectrum(x);
    let top = s.iter().fold(0.0f32, |m, &v| m.max(v));
    let floor = top * 10f32.powf(floor_db / 20.0);
    (2..s.len() - 2)
        .filter(|&k| s[k] > floor && s[k] > s[k - 1] && s[k] >= s[k + 1] && s[k] > s[k - 2] && s[k] >= s[k + 2])
        .map(|k| {
            let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
            (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
        })
        .collect()
}

/// How long the partial at `hz` takes to fall 60 dB, from its level in two windows.
fn t60(x: &[f32], hz: f32, from: f32, to: f32) -> f32 {
    let w = |t: f32| &x[secs(t) - 2048..secs(t) + 2048];
    let drop = db(partial(w(from), hz)) - db(partial(w(to), hz));
    60.0 * (to - from) / drop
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

#[test]
fn a_note_sounds_at_its_pitch_up_to_the_top_of_the_keyboard() {
    for note in [45u8, 69, 96, 108] {
        let out = play(&strand(), note, 0.5);
        let f = note_hz(note as f32);
        let got = peak_in(&out[secs(0.02)..secs(0.02) + 16_384], 0.8 * f, 1.2 * f);
        let c = cents(got, f);
        assert!(c.abs() < 1.0, "note {note}: {c:.2} cents off");
    }
}

#[test]
fn a_held_note_rings_for_its_sustain() {
    for sustain in [1.0, 4.0] {
        let mut s = plain();
        set(&mut s, "sustain", sustain);
        let out = play(&s, 57, 0.2 + 0.6 * sustain);
        let got = t60(&out, note_hz(57.0), 0.1, 0.1 + 0.5 * sustain);
        assert!((got / sustain - 1.0).abs() < 0.15, "Sustain {sustain} s: T60 {got:.2} s");
    }
}

#[test]
fn damping_kills_the_highs_before_the_fundamental() {
    let mut s = plain();
    set(&mut s, "damping", 0.8);
    set(&mut s, "hardness", 1.0);
    let out = play(&s, 57, 1.0);
    let f = note_hz(57.0);
    let fund = t60(&out, f, 0.1, 0.4);
    let fifth = t60(&out, 5.0 * f, 0.1, 0.4);
    assert!(fund > 3.0 * fifth, "T60 {fund:.2} s at f0, {fifth:.2} s at the 5th harmonic");
}

#[test]
fn plucking_at_a_quarter_notches_every_fourth_harmonic() {
    let mut s = plain();
    set(&mut s, "position", 0.25);
    set(&mut s, "hardness", 1.0);
    let out = play(&s, 45, 1.0);
    let w = &out[secs(0.05)..secs(0.05) + 16_384];
    let f = note_hz(45.0);
    let h = |k: f32| db(partial(w, k * f));
    for k in [4.0, 8.0] {
        let around = 0.5 * (h(k - 1.0) + h(k + 1.0));
        assert!(h(k) < around - 20.0, "harmonic {k}: {:.1} dB, its neighbours {around:.1} dB", h(k));
    }
}

#[test]
fn stiffness_pulls_the_tenth_partial_sharp() {
    let tenth = |stiff: f32| {
        let mut s = plain();
        set(&mut s, "stiffness", stiff);
        set(&mut s, "hardness", 1.0);
        set(&mut s, "position", 0.05);
        set(&mut s, "pick", 0.0);
        let out = play(&s, 45, 1.0);
        let p = peaks(&out[secs(0.05)..secs(0.05) + 32_768], -60.0);
        cents(p[9], 10.0 * note_hz(45.0))
    };
    let (soft, stiff) = (tenth(0.0), tenth(1.0));
    assert!(soft.abs() < 5.0, "Stiffness 0: the 10th partial is {soft:.1} cents off");
    assert!(stiff > 30.0, "Stiffness 1: the 10th partial is only {stiff:.1} cents sharp");
}

#[test]
fn key_up_mutes_the_string_in_the_mute_time() {
    let mut s = plain();
    set(&mut s, "release", 0.3);
    s.parts[0].amp.release = 20.0;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), off(secs(0.5) as u32, 57)], 1.0);
    let got = t60(&out, note_hz(57.0), 0.55, 0.7);
    assert!((got / 0.3 - 1.0).abs() < 0.2, "muted in {got:.3} s, want 0.3");
}

#[test]
fn a_reused_slot_starts_clean() {
    let mut s = plain();
    s.parts[0].amp.release = 0.02;
    let mut synth = Synth::new(SR, BLOCK);
    // note 45 rings, is released and freed; note 64 then takes the same (first free) slot
    let out = render(&mut synth, &s, &[on(0, 45, 1.0), off(secs(0.5) as u32, 45), on(secs(0.8) as u32, 64, 1.0)], 1.2);
    let w = &out[secs(0.81)..secs(0.81) + 16_384];
    let old = db(partial(w, note_hz(45.0)));
    let new = db(partial(w, note_hz(64.0)));
    assert!(old < new - 50.0, "the old note is {:.1} dB below the new one", new - old);
}

#[test]
fn the_longest_sustain_never_runs_away() {
    for stiff in [0.0, 1.0] {
        let mut s = plain();
        set(&mut s, "sustain", 20.0);
        set(&mut s, "stiffness", stiff);
        let out = play(&s, 28, 30.0);
        assert!(out.iter().all(|x| x.is_finite()), "Stiffness {stiff}");
        let p = peak(&out);
        assert!(db(p) < 0.0, "Stiffness {stiff}: peak {:.1} dBFS", db(p));
        // and it still decays: the last second is quieter than the first
        assert!(rms(&out[secs(29.0)..]) < 0.5 * rms(&out[..secs(1.0)]), "Stiffness {stiff}");
    }
}

#[test]
fn detune_adds_a_second_string_a_few_cents_up() {
    let level_at = |detune: f32, hz: f32| {
        let mut s = plain();
        set(&mut s, "sustain", 20.0);
        set(&mut s, "detune", detune);
        let out = play(&s, 69, 3.0);
        db(partial(&out[secs(0.1)..secs(0.1) + 131_072], hz))
    };
    let up = 440.0 * (10.0f32 / 1200.0).exp2();
    let (single, double) = (level_at(0.0, up) - level_at(0.0, 440.0), level_at(10.0, up) - level_at(10.0, 440.0));
    assert!(double.abs() < 6.0, "with Detune 10 the second string is {double:.1} dB from the first");
    assert!(single < -20.0, "with Detune 0 there is {single:.1} dB at the second string's pitch");
}

#[test]
fn the_body_lifts_the_harmonics_near_its_resonances() {
    // note 45: its 2nd harmonic sits on the 220 Hz peak, the 12th far above the body
    let lift = |body: f32| {
        let mut s = plain();
        set(&mut s, "body", body);
        let out = play(&s, 45, 1.0);
        let w = &out[secs(0.05)..secs(0.05) + 16_384];
        let f = note_hz(45.0);
        db(partial(w, 2.0 * f)) - db(partial(w, 12.0 * f))
    };
    let (none, full) = (lift(0.0), lift(1.0));
    assert!(full > none + 6.0, "2nd re 12th harmonic: {none:.1} dB without the body, {full:.1} dB with it");
}

#[test]
fn harder_notes_are_brighter() {
    let bright = |velocity: f32| {
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &strand(), &[on(0, 57, velocity)], 0.3);
        centroid(&out[..8192])
    };
    let (soft, hard) = (bright(0.2), bright(1.0));
    assert!(hard > 1.3 * soft, "centroid {soft:.0} Hz soft, {hard:.0} Hz hard");
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = strand();
            s.parts[0].macros[i] = norm;
            for note in [24u8, 60, 108] {
                let out = play(&s, note, 0.5);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, note {note}", spec.id);
                assert!(peak(&out) < 2.0, "{} at {norm}, note {note}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for note in [40u8, 60, 84] {
        let p = db(peak(&play(&strand(), note, 1.0)));
        assert!((-12.0..=0.0).contains(&p), "note {note}: {p:.1} dBFS");
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &strand(), &[on(0, 48, 1.0), off(secs(0.5) as u32, 48)], 1.2);
    assert!(db(peak(&out[secs(0.75)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.75)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &strand(), &[on(0, 48, 1.0), off(secs(0.2) as u32, 48)], 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}

#[test]
fn the_string_follows_a_pitch_bend_without_a_click() {
    let mut s = plain();
    set(&mut s, "sustain", 20.0);
    let bend = |t: usize, value: f32| synth_core::Event::new(t as u32, synth_core::Msg::PitchBend { channel: 0, value });
    // a full bend up (2 semitones) swept over 100 ms
    let mut events = vec![on(0, 57, 1.0)];
    for k in 1..=20 {
        events.push(bend(secs(0.3) + k * secs(0.005), k as f32 / 20.0));
    }
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 1.5);
    let want = note_hz(59.0);
    let got = peak_in(&out[secs(0.6)..secs(0.6) + 32_768], 0.8 * want, 1.2 * want);
    assert!(cents(got, want).abs() < 2.0, "bent to {got:.2} Hz, want {want:.2}");
    // the sweep adds no steps beyond those of the held tone
    let sweep = max_step(&out[secs(0.29)..secs(0.45)]);
    let held = max_step(&out[secs(0.2)..secs(0.29)]);
    assert!(sweep < 1.5 * held, "max step {sweep:.4} in the bend, {held:.4} before it");
}

#[test]
fn a_note_starts_on_its_sample_without_a_step() {
    for pick in [0.0, 1.0] {
        let mut s = plain();
        set(&mut s, "pick", pick);
        s.parts[0].amp.attack = 0.0;
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(1000, 57, 1.0)], 0.3);
        assert!(out[..1000].iter().all(|&x| x == 0.0), "Pick {pick}: sound before the note");
        assert!(peak(&out[1000..1100]) > 0.01, "Pick {pick}: nothing in the first 100 samples");
        // the start adds no step beyond the ones inside the pick burst itself
        let (onset, burst) = (max_step(&out[999..1004]), max_step(&out[1004..1200]));
        assert!(onset <= burst, "Pick {pick}: step {onset:.3} at the start, {burst:.3} inside the first period");
    }
}
