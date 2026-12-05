//! The Jawari (sitar) engine, heard from outside: the string plays in tune, the jawari
//! adds a buzz that blooms after the pluck without detuning the note, the taraf strings
//! sit on their raga's pitches and answer the notes in the raga, a bend or a legato
//! glide slides the ringing string cleanly and without a new pluck, Sustain and Mute
//! set the decay, the chikari ring at Sa's octaves, and nothing runs away.

mod common;
use common::*;
use synth_core::engines::sitar::{taraf_notes, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Event, Msg, PlayMode, Settings, Synth};

fn sitar() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Sitar;
    p.macros = EngineKind::Sitar.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 5.0 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// Just the main string: no jawari, taraf, chikari or body.
fn bare() -> Settings {
    let mut s = sitar();
    for (id, v) in [("jawari", 0.0), ("taraf", 0.0), ("chikari", 0.0), ("body", 0.0)] {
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

/// The RMS energy of the spectrum between `lo` and `hi` Hz.
fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    (s[bin(lo)..=bin(hi)].iter().map(|v| v * v).sum::<f32>()).sqrt()
}

/// The spectral centroid of `x` (Hz).
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, v) in s.iter().enumerate() {
        num += k as f32 * v * v;
        den += v * v;
    }
    num / den * SR / n as f32
}

/// The decay rate of `x` in dB/s, from its RMS in 20 ms frames between `a` and `b` s.
fn decay_rate(x: &[f32], a: f32, b: f32) -> f32 {
    let at = |t: f32| db(rms(&x[secs(t)..secs(t + 0.02)]));
    (at(a) - at(b)) / (b - a)
}

#[test]
fn a_note_sounds_at_its_pitch() {
    for note in [57u8, 69, 96] {
        let out = play(&bare(), note, 0.8, 1.0);
        let f = note_hz(note as f32);
        let got = peak_in(&out[secs(0.1)..secs(0.1) + 32_768], 0.9 * f, 1.1 * f);
        let c = cents(got, f);
        assert!(c.abs() < 1.0, "note {note}: {got:.2} Hz is {c:+.2} cents off");
    }
}

#[test]
fn the_jawari_buzzes_high_without_detuning() {
    let f = note_hz(57.0);
    let with = |j: f32| {
        let mut s = bare();
        set(&mut s, "jawari", j);
        play(&s, 57, 0.9, 1.0)
    };
    let (plain, buzz) = (with(0.0), with(1.0));
    let high = |x: &[f32]| db(band(&x[secs(0.1)..secs(0.1) + 8192], 8.0 * f, 16_000.0));
    let gain = high(&buzz) - high(&plain);
    assert!(gain >= 12.0, "the buzz adds {gain:.1} dB above 8 x f0");
    let got = peak_in(&buzz[secs(0.1)..secs(0.1) + 32_768], 0.9 * f, 1.1 * f);
    let c = cents(got, f);
    assert!(c.abs() < 5.0, "with the buzz the fundamental is {c:+.1} cents off");
}

#[test]
fn the_buzz_adds_no_rumble() {
    // the jawari pulls one way and the taraf rings at 0 Hz: no DC or rumble builds up
    let out = play(&sitar(), 61, 0.8, 1.0);
    let x = &out[secs(0.1)..secs(0.1) + 32_768];
    let f = note_hz(61.0);
    let rumble = db(band(x, 1.0, 40.0)) - db(band(x, 0.9 * f, 1.1 * f));
    assert!(rumble < -45.0, "below 40 Hz sits {rumble:.1} dB under the fundamental");
}

#[test]
fn the_buzz_blooms_after_the_pluck() {
    let bloom = |j: f32| {
        let mut s = bare();
        set(&mut s, "jawari", j);
        let out = play(&s, 57, 0.9, 0.5);
        (centroid(&out[..secs(0.02)]), centroid(&out[secs(0.1)..secs(0.3)]))
    };
    let (start, later) = bloom(1.0);
    assert!(later > start, "Jawari 1: centroid {start:.0} Hz at the pluck, {later:.0} Hz later");
    let (start, later) = bloom(0.0);
    assert!(later <= start, "Jawari 0: centroid {start:.0} Hz at the pluck, {later:.0} Hz later");
}

#[test]
fn the_taraf_strings_ring_at_their_raga_pitches() {
    for (sa, raga) in [(0usize, 0usize), (6, 0), (0, 9), (6, 9)] {
        for note in taraf_notes(sa, raga) {
            let mut s = bare();
            set(&mut s, "sa", sa as f32);
            set(&mut s, "raga", raga as f32);
            set(&mut s, "taraf", 1.0);
            set(&mut s, "tarafdecay", 15.0);
            set(&mut s, "mute", 0.05);
            let mut synth = Synth::new(SR, BLOCK);
            // a held note on the string's pitch, then muted: only the taraf rings on
            let out = render(&mut synth, &s, &[on(0, note, 0.9), off(secs(1.0) as u32, note)], 2.5);
            let f = note_hz(note as f32);
            let got = peak_in(&out[secs(1.3)..secs(1.3) + 32_768], 0.97 * f, 1.03 * f);
            let c = cents(got, f);
            assert!(c.abs() < 2.0, "Sa {sa} raga {raga}: the {note} string rings {c:+.2} cents off");
        }
    }
}

#[test]
fn the_taraf_answers_notes_in_the_raga() {
    // Bilawal on C: G (67) is a taraf string, F# (66) isn't
    let response = |note: u8| {
        let with = |taraf: f32| {
            let mut s = bare();
            set(&mut s, "sa", 0.0);
            set(&mut s, "raga", 0.0);
            set(&mut s, "taraf", taraf);
            play(&s, note, 0.9, 2.0)
        };
        let (on_, off_) = (with(1.0), with(0.0));
        let diff: Vec<f32> = on_.iter().zip(&off_).map(|(a, b)| a - b).collect();
        db(rms(&diff[secs(1.0)..secs(2.0)]))
    };
    let (inside, outside) = (response(67), response(66));
    assert!(inside >= outside + 10.0, "the taraf answers G at {inside:.1} dB and F# at {outside:.1} dB");
}

#[test]
fn a_bend_slides_the_ringing_string_cleanly() {
    let bent = |bend: bool| {
        let mut s = bare();
        s.parts[0].bend_range = 5.0;
        let mut ev = vec![on(0, 57, 0.9)];
        if bend {
            // +2 semitones over 300 ms, from 0.5 s, in 10 ms steps
            for k in 1..=30 {
                let t = secs(0.5) + k * secs(0.01);
                ev.push(Event::new(t as u32, Msg::PitchBend { channel: 0, value: 0.4 * k as f32 / 30.0 }));
            }
        }
        let mut synth = Synth::new(SR, BLOCK);
        render(&mut synth, &s, &ev, 1.6)
    };
    let (plain, slid) = (bent(false), bent(true));
    let want = note_hz(59.0);
    let got = peak_in(&slid[secs(0.9)..secs(0.9) + 32_768], 0.95 * want, 1.05 * want);
    let c = cents(got, want);
    assert!(c.abs() < 3.0, "after the bend the pitch is {c:+.1} cents off");
    let level = db(rms(&slid[secs(0.85)..secs(0.95)]) / rms(&plain[secs(0.85)..secs(0.95)]));
    assert!(level.abs() < 2.0, "after the bend the level is {level:+.1} dB from an unbent note");
    let before = max_step(&slid[secs(0.3)..secs(0.5)]);
    let across = max_step(&slid[secs(0.5)..secs(0.85)]);
    assert!(across < 1.5 * before, "steps of {across:.4} during the bend, {before:.4} before");
}

#[test]
fn a_string_pulled_up_keeps_its_highs_longer() {
    // with some Damping the highs die fast; held two semitones up they die slower
    let highs_lost = |bend: bool| {
        let mut s = bare();
        set(&mut s, "damping", 0.4);
        s.parts[0].bend_range = 5.0;
        let mut ev = vec![on(0, 57, 0.9)];
        if bend {
            // a meend: +2 semitones over 300 ms from 0.2 s
            for k in 1..=30 {
                ev.push(Event::new((secs(0.2) + k * secs(0.01)) as u32, Msg::PitchBend { channel: 0, value: 0.4 * k as f32 / 30.0 }));
            }
        }
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &ev, 2.0);
        let f = note_hz(if bend { 59.0 } else { 57.0 });
        let high = |t: f32| db(band(&out[secs(t)..secs(t) + 4096], 4.0 * f, 16.0 * f));
        let fund = |t: f32| db(band(&out[secs(t)..secs(t) + 4096], 0.5 * f, 1.5 * f));
        // how much more the highs fall than the fundamental, from 0.6 to 1.8 s
        (high(0.6) - high(1.8)) - (fund(0.6) - fund(1.8))
    };
    let (straight, pulled) = (highs_lost(false), highs_lost(true));
    assert!(pulled < straight - 3.0, "the highs fall {straight:.1} dB against the fundamental unbent, {pulled:.1} dB pulled up");
}

#[test]
fn a_legato_glide_slides_without_a_new_pluck() {
    let mut s = sitar();
    s.parts[0].mode = PlayMode::Legato;
    s.parts[0].glide = 0.2;
    let mut synth = Synth::new(SR, BLOCK);
    let t = secs(0.8);
    let out = render(&mut synth, &s, &[on(0, 64, 0.9), on(t as u32, 66, 0.9), off(t as u32 + 64, 64)], 1.4);
    let high = |a: usize| db(band(&out[a..a + 2048], 4000.0, 16_000.0));
    let (before, after) = (high(t - 2048), high(t));
    assert!(after - before < 3.0, "the energy above 4 kHz rises {:.1} dB at the move", after - before);
    // and it arrives
    let want = note_hz(66.0);
    let got = peak_in(&out[t + secs(0.3)..t + secs(0.3) + 8192], 0.95 * want, 1.05 * want);
    assert!(cents(got, want).abs() < 10.0, "after the glide {got:.1} Hz");
}

#[test]
fn sustain_sets_the_decay_and_mute_cuts_it() {
    let mut s = bare();
    set(&mut s, "damping", 0.0);
    set(&mut s, "sustain", 2.0);
    let out = play(&s, 57, 0.9, 1.5);
    let t60 = 60.0 / decay_rate(&out, 0.2, 1.2);
    assert!((t60 / 2.0 - 1.0).abs() < 0.15, "Sustain 2 s rings for {t60:.2} s");

    set(&mut s, "mute", 0.3);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 57, 0.9), off(secs(0.5) as u32, 57)], 1.0);
    let t60 = 60.0 / decay_rate(&out, 0.52, 0.72);
    assert!((t60 / 0.3 - 1.0).abs() < 0.2, "Mute 0.3 s mutes in {t60:.2} s");
}

#[test]
fn the_chikari_ring_at_sa_an_octave_and_two_up() {
    let with = |c: f32| {
        let mut s = bare();
        set(&mut s, "sa", 0.0);
        set(&mut s, "chikari", c);
        play(&s, 40, 0.9, 0.5)
    };
    let (on_, off_) = (with(1.0), with(0.0));
    for want in [note_hz(72.0), note_hz(84.0)] {
        let x = &on_[..16_384];
        let got = peak_in(x, 0.99 * want, 1.01 * want);
        let c = cents(got, want);
        assert!(c.abs() < 2.0, "the chikari at {want:.1} Hz rings {c:+.2} cents off");
        let gap = db(band_peak(x, 0.99 * want, 1.01 * want) / band_peak(&off_[..16_384], 0.99 * want, 1.01 * want));
        assert!(gap > 20.0, "the chikari at {want:.1} Hz stands only {gap:.1} dB above Chikari 0");
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for note in [45u8, 62, 81] {
        let out = play(&sitar(), note, 1.0, 1.0);
        let p = db(peak(&out));
        assert!((-12.0..0.0).contains(&p), "note {note}: peak {p:.1} dBFS");
    }
}

#[test]
fn a_released_voice_ends_once_quiet() {
    let mut s = sitar();
    set(&mut s, "mute", 0.1);
    set(&mut s, "tarafdecay", 1.0);
    s.parts[0].amp.release = 30.0;
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 60, 0.9), off(secs(0.5) as u32, 60)], 8.0);
    assert_eq!(synth.active_voices(0), 0, "the voice still plays 7.5 s after key-up");
}

#[test]
fn the_extremes_stay_finite_and_below_0_dbfs() {
    let mut s = sitar();
    for (id, v) in [("jawari", 1.0), ("sustain", 20.0), ("damping", 0.0), ("taraf", 1.0), ("tarafdecay", 15.0), ("pluck", 1.0), ("chikari", 1.0), ("body", 1.0)] {
        set(&mut s, id, v);
    }
    let mut synth = Synth::new(SR, BLOCK);
    let ev = [on(0, 36, 1.0), off(secs(10.0) as u32, 36), on(secs(10.0) as u32, 61, 1.0), off(secs(20.0) as u32, 61), on(secs(20.0) as u32, 85, 1.0)];
    let out = render(&mut synth, &s, &ev, 30.0);
    assert!(out.iter().all(|x| x.is_finite()), "not finite");
    let p = db(peak(&out));
    assert!(p < 0.0, "peak {p:.1} dBFS");
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for i in 0..INFO.macros.len() {
        for v in [0.0, 1.0] {
            for note in [24u8, 108] {
                let mut s = sitar();
                s.parts[0].macros[i] = v;
                let out = play(&s, note, 1.0, 0.5);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {v}, note {note}", INFO.macros[i].id);
            }
        }
    }
}

#[test]
fn a_silent_tail_does_not_slow_down() {
    let mut s = sitar();
    set(&mut s, "taraf", 1.0);
    set(&mut s, "tarafdecay", 15.0);
    s.parts[0].amp.release = 10.0;
    let mut synth = Synth::new(SR, BLOCK);
    let start = std::time::Instant::now();
    render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.2) as u32, 60)], 10.0);
    let took = start.elapsed().as_secs_f32();
    assert!(took < 2.0, "10 s with a long tail took {took:.2} s");
}
