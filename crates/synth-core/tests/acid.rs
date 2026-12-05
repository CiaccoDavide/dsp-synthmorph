//! The Squelch (acid bassline) engine, heard from outside: the saw at its pitch, the
//! uneven square's 2nd harmonic, the filter's 18 dB slope, resonance that squeals
//! without drowning the note, accents louder and brighter, the accent sweep rising
//! over consecutive accents and falling back (through a silence too), slides that
//! don't retrigger the filter, and drive that stays under 0 dBFS.

mod common;
use common::*;
use synth_core::engines::acid::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, GlideMode, PlayMode, Settings, Synth, VelCurve};

/// Part 1 on Squelch with its defaults, Flat velocity (the engine does the accent).
fn acid() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Acid;
    p.macros = EngineKind::Acid.default_macros();
    p.vel_curve = VelCurve::Flat;
    p.amp = Adsr { attack: 0.002, decay: 0.1, sustain: 1.0, release: 0.02 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// The filter fixed where `cutoff` says: no envelope, keytrack, drive or resonance.
fn still(cutoff: f32) -> Settings {
    let mut s = acid();
    set(&mut s, "cutoff", cutoff);
    for id in ["envmod", "keytrack", "drive", "reso"] {
        set(&mut s, id, 0.0);
    }
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

fn vel(v: u8) -> f32 {
    v as f32 / 127.0
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The spectral centroid of `x`, in Hz, above 100 Hz (short windows at a note start
/// carry a slow DC transient that would otherwise drag it down).
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    let from = (100.0 * n as f32 / SR) as usize;
    for (k, &a) in s.iter().enumerate().skip(from) {
        num += a * k as f32 * SR / n as f32;
        den += a;
    }
    num / den.max(1e-12)
}

#[test]
fn the_saw_sounds_at_its_pitch() {
    let out = play(&still(8000.0), 45, 1.0);
    let c = cents(peak_hz(&out[secs(0.2)..]), 110.0);
    assert!(c.abs() < 1.0, "{c:.2} cents from 110 Hz");
}

#[test]
fn the_square_is_uneven_so_its_2nd_harmonic_is_strong() {
    let mut s = still(8000.0);
    set(&mut s, "wave", 1.0);
    let out = play(&s, 45, 1.0);
    let w = &out[secs(0.2)..secs(0.2) + 32_768];
    let (h1, h2) = (db(partial(w, 110.0)), db(partial(w, 220.0)));
    assert!(h2 > h1 - 30.0, "the 2nd harmonic is {:.1} dB under the 1st", h1 - h2);
    // and it is not the saw, whose 2nd harmonic is 6 dB under the 1st
    assert!(h1 - h2 > 9.0, "the 2nd harmonic is only {:.1} dB under the 1st: still a saw", h1 - h2);
}

#[test]
fn the_filter_falls_about_18_db_in_the_octave_above_the_cutoff() {
    // A1 (55 Hz) through a cutoff of 550 Hz: harmonic 20 (1100 Hz) against harmonic 2,
    // each against a saw's 1/k
    let out = play(&still(550.0), 33, 1.0);
    let w = &out[secs(0.3)..secs(0.3) + 32_768];
    let response = |k: f32| db(partial(w, 55.0 * k) * k);
    let fall = response(20.0) - response(2.0);
    assert!((-21.0..=-15.0).contains(&fall), "{fall:.1} dB an octave above the cutoff");
}

#[test]
fn full_resonance_squeals_but_keeps_the_note() {
    // the ring at the cutoff is the loudest thing, but the note's fundamental stays
    // within 20 dB of it (the feedback high-pass keeps the bass)
    let mut s = still(1000.0);
    set(&mut s, "reso", 1.0);
    let out = play(&s, 33, 1.0);
    let w = &out[secs(0.3)..secs(0.3) + 32_768];
    let ring = db(band_peak(w, 800.0, 2500.0));
    let quiet = db(band_peak(&play(&still(1000.0), 33, 1.0)[secs(0.3)..secs(0.3) + 32_768], 800.0, 2500.0));
    assert!(ring > quiet + 10.0, "the resonance lifts the cutoff only {:.1} dB", ring - quiet);
    let fundamental = db(partial(w, 55.0));
    assert!(fundamental > ring - 20.0, "the fundamental is {:.1} dB under the ring", ring - fundamental);
    assert!(peak(&out) < 1.0, "peak {}", peak(&out));
}

#[test]
fn an_accented_note_is_louder_by_accent_times_6_db_and_brighter() {
    // velocities 99 and 100 with the threshold at 100: only the second is accented
    let note = |v: u8| {
        let mut s = still(100.0);
        set(&mut s, "accent", 0.6);
        let mut synth = Synth::new(SR, BLOCK);
        render(&mut synth, &s, &[on(0, 33, vel(v))], 1.0)
    };
    let (plain, accented) = (note(99), note(100));
    // the level from the fundamental, once the accent's filter decay and sweep are gone
    let level = |x: &[f32]| db(partial(&x[secs(0.6)..secs(0.6) + 16_384], 55.0));
    let gain = level(&accented) - level(&plain);
    assert!((gain - 3.6).abs() < 1.0, "the accent adds {gain:.2} dB, want 3.6");
    let (c0, c1) = (centroid(&plain[secs(0.01)..secs(0.01) + 2048]), centroid(&accented[secs(0.01)..secs(0.01) + 2048]));
    assert!(c1 > 1.3 * c0, "centroid {c1:.0} Hz accented, {c0:.0} Hz plain");
}

#[test]
fn the_accent_sweep_rises_over_accents_and_falls_back_after_a_pause() {
    let mut s = still(150.0);
    set(&mut s, "accent", 1.0);
    // one voice, so every note starts from the same slot
    s.parts[0].voices = 1;
    let step = 0.115; // sixteenths at 130 BPM
    let mut events = Vec::new();
    for k in 0..4 {
        let t = secs(k as f32 * step) as u32;
        events.push(on(t, 45, 1.0));
        events.push(off(t + secs(0.09) as u32, 45));
    }
    // two seconds of silence, then one more accent
    let again = 4.0 * step + 2.0;
    events.push(on(secs(again) as u32, 45, 1.0));
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, again + 0.2);
    let peak_centroid = |t: f32| centroid(&out[secs(t) + 96..secs(t) + 96 + 2048]);
    let rising: Vec<f32> = (0..4).map(|k| peak_centroid(k as f32 * step)).collect();
    assert!(rising.windows(2).all(|w| w[1] > w[0] * 1.03), "accent centroids {rising:?} Hz");
    let after = peak_centroid(again);
    assert!((after / rising[0] - 1.0).abs() < 0.05, "after the pause {after:.0} Hz, the first accent {:.0} Hz", rising[0]);
}

#[test]
fn a_slide_glides_the_pitch_without_retriggering_the_filter() {
    let centroids = |mode: PlayMode| {
        let mut s = still(200.0);
        set(&mut s, "envmod", 1.0);
        set(&mut s, "decay", 0.3);
        let p = &mut s.parts[0];
        p.mode = mode;
        p.glide = 0.06;
        p.glide_mode = GlideMode::Legato;
        // A1, then A2 overlapping it
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, 33, vel(80)), on(secs(0.5) as u32, 45, vel(80)), off(secs(0.55) as u32, 33)], 0.8);
        (centroid(&out[secs(0.45)..secs(0.45) + 2048]), centroid(&out[secs(0.51)..secs(0.51) + 2048]), out)
    };
    let (before, after, out) = centroids(PlayMode::Legato);
    assert!(after < 1.5 * before, "Legato: the centroid jumps from {before:.0} to {after:.0} Hz");
    // the pitch is on its way: between A1 and A2 a glide time in, at A2 after it
    let mid = crossing_hz(&out[secs(0.515)..secs(0.545)]);
    assert!(mid > 60.0 && mid < 105.0, "mid-slide at {mid:.1} Hz");
    let end = cents(peak_hz(&out[secs(0.6)..]), note_hz(45.0));
    assert!(end.abs() < 5.0, "the slide lands {end:.1} cents off");
    // Mono (not legato) retriggers: the filter opens again
    let (before, after, _) = centroids(PlayMode::Mono);
    assert!(after > 2.0 * before, "Mono: the centroid only goes from {before:.0} to {after:.0} Hz");
}

#[test]
fn full_drive_and_resonance_stay_under_0_dbfs() {
    let mut s = acid();
    for (id, v) in [("drive", 1.0), ("reso", 1.0), ("accent", 1.0), ("envmod", 1.0)] {
        set(&mut s, id, v);
    }
    for wave in [0.0, 1.0] {
        set(&mut s, "wave", wave);
        for note in [24u8, 45, 72] {
            let p = peak(&play(&s, note, 0.6));
            assert!(p < 1.0, "wave {wave}, note {note}: peak {p:.3}");
        }
    }
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = acid();
            s.parts[0].macros[i] = norm;
            for note in [24u8, 60, 108] {
                let out = play(&s, note, 0.4);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, note {note}", spec.id);
                assert!(peak(&out) < 1.0, "{} at {norm}, note {note}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for (wave, velocity) in [(0.0, 80u8), (1.0, 80), (0.0, 120)] {
        let mut s = acid();
        set(&mut s, "wave", wave);
        let mut synth = Synth::new(SR, BLOCK);
        let p = db(peak(&render(&mut synth, &s, &[on(0, 36, vel(velocity))], 0.8)));
        assert!((-12.0..=0.0).contains(&p), "wave {wave}, velocity {velocity}: {p:.1} dBFS");
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &acid(), &[on(0, 36, 1.0), off(secs(0.4) as u32, 36)], 1.0);
    assert!(db(peak(&out[secs(0.5)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.5)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &acid(), &[on(0, 36, 1.0), off(secs(0.2) as u32, 36)], 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}
