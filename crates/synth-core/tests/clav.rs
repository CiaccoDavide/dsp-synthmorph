//! The Snap (clavinet) engine, heard from outside: exact tuning, the pickups' notches
//! and Thin's lost low end, Sustain and Mute decay times, the tone switches and
//! velocity brightness, the key-up thump (and a clean mute without it), the wah's
//! sweep and its true bypass, clean slot reuse and a loop that never runs away.

mod common;
use common::*;
use synth_core::engines::clav::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

/// Part 1 on Snap with its defaults; the amp envelope holds and lets the engine end
/// each note, as the presets do.
fn snap() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Clav;
    p.macros = EngineKind::Clav.default_macros();
    p.amp = Adsr { attack: 0.0005, decay: 0.1, sustain: 1.0, release: 0.25 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// A clean string: no drive, so the pickups and filters are heard as they are.
fn clean() -> Settings {
    let mut s = snap();
    set(&mut s, "drive", 0.0);
    s
}

fn play(s: &Settings, note: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, velocity)], seconds)
}

/// A note held for `hold` seconds, then let go.
fn tap(s: &Settings, note: u8, hold: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0), off(secs(hold) as u32, note)], seconds)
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

/// The energy of `x` between `lo` and `hi` Hz (a direct DFT, so any length works).
fn band_energy(x: &[f32], lo: f32, hi: f32) -> f32 {
    let n = x.len();
    let res = SR / n as f32;
    let mut e = 0.0;
    let mut k = (lo / res).ceil() as usize;
    while k as f32 * res <= hi {
        let w = std::f32::consts::TAU * k as f32 / n as f32;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, &v) in x.iter().enumerate() {
            let (s, c) = (w * i as f32).sin_cos();
            re += v * c;
            im -= v * s;
        }
        e += re * re + im * im;
        k += 1;
    }
    e
}

#[test]
fn a_note_sounds_at_its_pitch() {
    for (note, want) in [(69u8, 440.0f32), (96, 2093.0)] {
        let out = play(&clean(), note, 1.0, 1.0);
        let f = note_hz(note as f32);
        assert!((f / want - 1.0).abs() < 1e-3);
        let got = peak_in(&out[secs(0.05)..secs(0.05) + 32_768], 0.9 * f, 1.1 * f);
        assert!(cents(got, f).abs() < 1.0, "note {note}: {got:.2} Hz, want {f:.2}");
    }
}

#[test]
fn each_pickup_notches_its_own_harmonic() {
    let f = note_hz(45.0);
    let level = |pickup: f32, n: f32| {
        let mut s = clean();
        set(&mut s, "pickup", pickup);
        set(&mut s, "sustain", 8.0);
        let out = play(&s, 45, 1.0, 1.0);
        db(partial(&out[secs(0.05)..secs(0.05) + 16_384], n * f))
    };
    let upper = level(0.0, 9.0) - 0.5 * (level(0.0, 8.0) + level(0.0, 10.0));
    assert!(upper < -20.0, "Upper: the 9th harmonic is {upper:.1} dB from its neighbours");
    let lower = level(1.0, 5.0) - 0.5 * (level(1.0, 4.0) + level(1.0, 6.0));
    assert!(lower < -20.0, "Lower: the 5th harmonic is {lower:.1} dB from its neighbours");
    let thin = level(3.0, 1.0) - level(2.0, 1.0);
    assert!(thin < -8.0, "Thin's fundamental is only {thin:.1} dB below Both's");
}

#[test]
fn a_held_note_rings_for_its_sustain() {
    let out = play(&clean(), 57, 1.0, 2.0);
    let got = t60(&out, note_hz(57.0), 0.3, 1.5, 4096);
    assert!((got / 2.5 - 1.0).abs() < 0.15, "rang for {got:.2} s, want 2.5");
}

#[test]
fn mute_shortens_the_note() {
    let ring = |mute: f32| {
        let mut s = clean();
        set(&mut s, "mute", mute);
        let out = play(&s, 57, 1.0, 1.0);
        let f = note_hz(57.0);
        if mute > 0.9 {
            t60(&out, f, 0.05, 0.15, 2048)
        } else {
            t60(&out, f, 0.1, 0.5, 4096)
        }
    };
    let (open, half, full) = (ring(0.0), ring(0.5), ring(1.0));
    assert!(full <= 0.2, "Mute 1 rings for {full:.3} s");
    assert!(full < half && half < open, "T60 {open:.3} s at Mute 0, {half:.3} at 0.5, {full:.3} at 1");
}

#[test]
fn the_tone_switches_go_from_dark_to_cutting() {
    let bright = |tone: f32| {
        let mut s = clean();
        set(&mut s, "tone", tone);
        let out = play(&s, 57, 1.0, 0.5);
        centroid(&out[secs(0.02)..secs(0.02) + 8192])
    };
    let (soft, bright) = (bright(0.0), bright(3.0));
    assert!(bright > 2.0 * soft, "centroid {soft:.0} Hz on Soft, {bright:.0} Hz on Bright");
}

#[test]
fn harder_notes_are_brighter() {
    let bright = |velocity: f32| centroid(&play(&clean(), 57, velocity, 0.5)[secs(0.02)..secs(0.02) + 8192]);
    let (soft, hard) = (bright(0.3), bright(1.0));
    assert!(hard > std::f32::consts::SQRT_2 * soft, "centroid {soft:.0} Hz at velocity 0.3, {hard:.0} Hz at 1");
}

#[test]
fn key_up_thumps() {
    let after = |thump: f32| {
        let mut s = clean();
        set(&mut s, "thump", thump);
        let out = tap(&s, 57, 1.0, 1.4);
        let w = &out[secs(1.0)..secs(1.03)];
        band_energy(w, 50.0, 400.0)
    };
    let (none, full) = (after(0.0), after(1.0));
    let lift = 10.0 * (full / none).log10();
    assert!(lift > 12.0, "Thump 1 adds only {lift:.1} dB in 50-400 Hz after key-up");
}

#[test]
fn without_thump_key_up_mutes_cleanly() {
    let mut s = clean();
    set(&mut s, "thump", 0.0);
    let out = tap(&s, 57, 1.0, 1.4);
    let (held, up) = (max_step(&out[secs(0.95)..secs(1.0)]), max_step(&out[secs(1.0)..secs(1.03)]));
    assert!(up <= held, "max step {up:.4} after key-up, {held:.4} before it");
}

#[test]
fn a_released_note_is_gone_within_the_damp_time() {
    for thump in [0.0, 1.0] {
        let mut s = clean();
        set(&mut s, "thump", thump);
        let out = tap(&s, 57, 1.0, 1.4);
        let top = peak(&out[..secs(0.1)]);
        let tail = db(peak(&out[secs(1.12)..]) / top);
        assert!(tail < -60.0, "Thump {thump}: {tail:.1} dB 0.12 s after key-up");
    }
}

#[test]
fn the_wah_sweeps_from_heel_to_toe() {
    for (wah, want) in [(0.0, 350.0f32), (1.0, 2450.0)] {
        let mut s = clean();
        set(&mut s, "wahamt", 1.0);
        set(&mut s, "wah", wah);
        set(&mut s, "sustain", 8.0);
        let out = play(&s, 40, 1.0, 1.0);
        let got = peak_in(&out[secs(0.05)..secs(0.05) + 32_768], 60.0, 8000.0);
        assert!((got / want - 1.0).abs() < 0.15, "Wah {wah}: peak at {got:.0} Hz, want {want:.0}");
    }
}

#[test]
fn at_wah_amt_0_the_wah_is_out_of_the_path() {
    let with = |wah: f32| {
        let mut s = snap();
        set(&mut s, "wahamt", 0.0);
        set(&mut s, "wah", wah);
        play(&s, 40, 1.0, 0.5)
    };
    let (heel, toe) = (with(0.0), with(1.0));
    let diff = heel.iter().zip(&toe).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(db(diff) < -100.0, "Wah moves a bypassed wah's output by {:.1} dB", db(diff));
}

#[test]
fn a_reused_slot_starts_clean() {
    let mut s = clean();
    s.parts[0].amp.release = 0.02;
    set(&mut s, "sustain", 8.0);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 45, 1.0), off(secs(0.5) as u32, 45), on(secs(0.8) as u32, 64, 1.0)], 1.2);
    let w = &out[secs(0.81)..secs(0.81) + 16_384];
    let old = db(partial(w, note_hz(45.0)));
    let new = db(partial(w, note_hz(64.0)));
    assert!(old < new - 50.0, "the old note is only {:.1} dB below the new one", new - old);
}

#[test]
fn the_longest_ring_never_runs_away() {
    let mut s = snap();
    set(&mut s, "sustain", 8.0);
    set(&mut s, "mute", 0.0);
    set(&mut s, "drive", 1.0);
    set(&mut s, "wahamt", 1.0);
    for note in [28u8, 69] {
        let out = play(&s, note, 1.0, 30.0);
        assert!(out.iter().all(|x| x.is_finite()), "note {note}");
        assert!(db(peak(&out)) < 0.0, "note {note}: peak {:.1} dBFS", db(peak(&out)));
        assert!(rms(&out[secs(29.0)..]) < 0.5 * rms(&out[..secs(1.0)]), "note {note} still decays");
    }
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = snap();
            s.parts[0].macros[i] = norm;
            for note in [24u8, 60, 108] {
                let out = tap(&s, note, 0.3, 0.6);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, note {note}", spec.id);
                assert!(peak(&out) < 1.0, "{} at {norm}, note {note}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for tone in [0.0, 1.0, 2.0, 3.0] {
        for note in [40u8, 60, 84] {
            let mut s = snap();
            set(&mut s, "tone", tone);
            let p = db(peak(&play(&s, note, 1.0, 0.5)));
            assert!((-12.0..=0.0).contains(&p), "Tone {tone}, note {note}: {p:.1} dBFS");
        }
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let out = tap(&snap(), 48, 0.5, 1.2);
    assert!(db(peak(&out[secs(0.85)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.85)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let t = std::time::Instant::now();
    let out = tap(&snap(), 48, 0.2, 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}

#[test]
fn a_note_starts_on_its_sample() {
    let mut s = clean();
    s.parts[0].amp.attack = 0.0;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(1000, 57, 1.0)], 0.3);
    assert!(out[..1000].iter().all(|&x| x == 0.0), "sound before the note");
    assert!(peak(&out[1000..1100]) > 0.01, "nothing in the first 100 samples");
    let (onset, strike) = (max_step(&out[999..1004]), max_step(&out[1004..1400]));
    assert!(onset <= strike, "step {onset:.3} at the start, {strike:.3} inside the first period");
}


#[test]
fn the_top_notes_bent_up_play_without_a_fault() {
    // a loop only a few samples long: the strike must still fit in it
    let mut s = snap();
    s.parts[0].bend_range = 24.0;
    for note in [120u8, 127] {
        let mut synth = Synth::new(96_000.0, BLOCK);
        let bend = synth_core::Event::new(0, synth_core::Msg::PitchBend { channel: 0, value: 1.0 });
        let out = render(&mut synth, &s, &[bend, on(1, note, 1.0)], 0.2);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() < 1.0), "note {note}");
    }
}
