//! The Analog engine, heard from outside: every waveform at its pitch, a saw that
//! doesn't alias, filters that cut where they say, resonance that stays finite,
//! filter envelope and key tracking you can measure, and macros that never click.

mod common;
use common::*;
use synth_core::engines::analog::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

/// Part 1 on Analog with its defaults; a flat amp envelope.
fn analog() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Analog;
    p.macros = EngineKind::Analog.default_macros();
    p.amp = Adsr { attack: 0.002, decay: 0.1, sustain: 1.0, release: 0.2 };
    s
}

/// Set a macro by id, in engine units.
fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// Oscillators only: one wave, osc 1, no sub or noise, the filter wide open.
fn plain(wave: f32) -> Settings {
    let mut s = analog();
    for (id, v) in [("wave1", wave), ("wave2", wave), ("mix", 0.0), ("detune", 0.0), ("sub", 0.0), ("noise", 0.0), ("pw", 0.5)] {
        set(&mut s, id, v);
    }
    open(&mut s);
    s
}

/// The filter out of the way: LP 12 at the top, no resonance, envelope or key tracking.
fn open(s: &mut Settings) {
    for (id, v) in [("filter", 0.0), ("cutoff", 20_000.0), ("reso", 0.0), ("env", 0.0), ("keytrack", 0.0)] {
        set(s, id, v);
    }
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

#[test]
fn every_waveform_sounds_at_its_pitch() {
    for (wave, name) in [(0.0, "saw"), (1.0, "square"), (2.0, "triangle")] {
        for note in [45u8, 69, 84] {
            let out = play(&plain(wave), note, 1.0);
            let c = cents(peak_hz(&out[4800..]), note_hz(note as f32));
            assert!(c.abs() < 1.0, "{name} on note {note}: {c:.2} cents off");
        }
    }
}

#[test]
fn osc_2_plays_at_its_detune() {
    let mut s = plain(0.0);
    set(&mut s, "mix", 1.0);
    set(&mut s, "detune", 7.0);
    let out = play(&s, 57, 1.0);
    let c = cents(peak_hz(&out[4800..]), note_hz(64.0));
    assert!(c.abs() < 1.0, "osc 2 a fifth up: {c:.2} cents off");
}

#[test]
fn the_sub_adds_an_octave_below() {
    let mut s = plain(0.0);
    let dry = play(&s, 57, 1.0);
    set(&mut s, "sub", 1.0);
    let wet = play(&s, 57, 1.0);
    let f = note_hz(57.0);
    assert!(db(partial(&dry[4800..], f / 2.0)) < -80.0, "no sub without Sub");
    let rel = db(partial(&wet[4800..], f / 2.0) / partial(&wet[4800..], f));
    assert!(rel > -6.0, "the sub sits within 6 dB of the fundamental, got {rel:.1}");
}

#[test]
fn pulse_width_shapes_the_square() {
    let f = note_hz(57.0);
    let mut s = plain(1.0);
    let half = play(&s, 57, 1.0);
    set(&mut s, "pw", 0.25);
    let quarter = play(&s, 57, 1.0);
    let h2 = |x: &[f32]| db(partial(&x[4800..], 2.0 * f) / partial(&x[4800..], f));
    assert!(h2(&half) < -40.0, "a 50% square has no 2nd harmonic, got {:.1} dB", h2(&half));
    assert!(h2(&quarter) > -10.0, "a 25% pulse has a strong 2nd harmonic, got {:.1} dB", h2(&quarter));
}

#[test]
fn noise_fills_the_top_of_the_spectrum() {
    let mut s = plain(2.0);
    let clean = play(&s, 45, 1.0);
    set(&mut s, "noise", 1.0);
    let noisy = play(&s, 45, 1.0);
    let band = |x: &[f32]| db(band_peak(&x[4800..], 8_000.0, 12_000.0));
    assert!(band(&noisy) > band(&clean) + 20.0, "noise lifts 8-12 kHz: {:.1} vs {:.1} dB", band(&noisy), band(&clean));
}

#[test]
fn a_saw_at_4_khz_keeps_its_aliases_60_db_down() {
    // note 107 is 3951 Hz: aliases fold between the harmonics, where they show
    let out = play(&plain(0.0), 107, 1.0);
    let x = &out[4800..];
    let f0 = note_hz(107.0);
    let fund = partial(x, f0);
    let alias = band_peak(x, 50.0, f0 - 100.0);
    let rel = db(alias / fund);
    assert!(rel < -60.0, "the strongest alias below f0 is {rel:.1} dB");
}

/// The level of the saw's harmonics at 1 kHz and 4 kHz (and 250 Hz), filtered vs open.
/// A4 is retuned so note 59 is exactly 250 Hz.
fn response(filter: f32) -> [f32; 3] {
    let tune = |s: &mut Settings| s.tuning.a4 = 250.0 * 2f32.powf(10.0 / 12.0);
    let mut reference = plain(0.0);
    tune(&mut reference);
    let mut s = reference;
    set(&mut s, "filter", filter);
    set(&mut s, "cutoff", 1000.0);
    let (a, b) = (play(&reference, 59, 1.0), play(&s, 59, 1.0));
    [250.0, 1000.0, 4000.0].map(|hz| db(partial(&b[9600..], hz) / partial(&a[9600..], hz)))
}

#[test]
fn the_filters_are_3_db_down_at_their_cutoff() {
    let [_, at, above] = response(0.0);
    assert!((at + 3.0).abs() <= 1.5, "LP 12 at its cutoff: {at:.2} dB");
    assert!(above <= -12.0, "LP 12 two octaves up: {above:.1} dB");
    let [_, at, above] = response(3.0);
    assert!((at + 3.0).abs() <= 1.5, "LP 24 at its cutoff: {at:.2} dB");
    assert!(above <= -24.0, "LP 24 two octaves up: {above:.1} dB");
    let [below, at, _] = response(2.0);
    assert!((at + 3.0).abs() <= 1.5, "HP at its cutoff: {at:.2} dB");
    assert!(below <= -12.0, "HP two octaves down: {below:.1} dB");
    let [below, at, above] = response(1.0);
    assert!(at > -1.0, "BP passes its cutoff: {at:.2} dB");
    assert!(below <= -6.0 && above <= -6.0, "BP cuts both sides: {below:.1}, {above:.1} dB");
}

#[test]
fn resonance_at_maximum_stays_finite() {
    for filter in 0..4 {
        for cutoff in [20.0, 300.0, 5_000.0, 20_000.0] {
            let mut s = analog();
            for (id, v) in [("filter", filter as f32), ("cutoff", cutoff), ("reso", 1.0), ("noise", 1.0), ("sub", 1.0), ("env", 8.0), ("fdecay", 0.05), ("fsustain", 0.0)] {
                set(&mut s, id, v);
            }
            let out = play(&s, 36, 10.0);
            assert!(out.iter().all(|x| x.is_finite()), "filter {filter} at {cutoff} Hz: not finite");
            let p = peak(&out);
            assert!(p < 8.0, "filter {filter} at {cutoff} Hz: peak {p}");
            assert!(rms(&out[secs(9.0)..]) > 1e-4, "filter {filter} at {cutoff} Hz: still sounding");
        }
    }
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = analog();
            s.parts[0].macros[i] = norm;
            let out = play(&s, 60, 0.5);
            assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}", spec.id);
            assert!(peak(&out) < 8.0, "{} at {norm}: peak {}", spec.id, peak(&out));
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    let out = play(&analog(), 48, 1.0);
    let p = db(peak(&out));
    assert!((-12.0..=0.0).contains(&p), "{p:.1} dBFS");
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &analog(), &[on(0, 48, 1.0), off(secs(0.5) as u32, 48)], 1.2);
    // release 0.2 s, plus 50 ms
    assert!(db(peak(&out[secs(0.75)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.75)..])));
}

#[test]
fn the_filter_envelope_opens_and_closes_the_tone() {
    let mut s = plain(0.0);
    for (id, v) in [("filter", 3.0), ("cutoff", 200.0), ("env", 5.0), ("fattack", 0.001), ("fdecay", 0.3), ("fsustain", 0.0)] {
        set(&mut s, id, v);
    }
    let out = play(&s, 45, 1.0);
    let bright = |x: &[f32]| db(partial(x, 16.0 * 110.0) / partial(x, 110.0));
    let early = bright(&out[secs(0.005)..secs(0.005) + 2048]);
    let late = bright(&out[secs(0.7)..secs(0.7) + 2048]);
    assert!(early > late + 20.0, "the 16th harmonic: {early:.1} dB early, {late:.1} dB late");
}

#[test]
fn key_tracking_moves_the_cutoff_with_the_note() {
    // the 8th harmonic relative to the fundamental, an octave apart
    let rel = |kt: f32, note: u8| {
        let mut s = plain(0.0);
        for (id, v) in [("filter", 3.0), ("cutoff", 800.0), ("keytrack", kt)] {
            set(&mut s, id, v);
        }
        let out = play(&s, note, 1.0);
        let f = note_hz(note as f32);
        db(partial(&out[4800..], 8.0 * f) / partial(&out[4800..], f))
    };
    let (lo, hi) = (rel(1.0, 48), rel(1.0, 60));
    assert!((lo - hi).abs() < 1.5, "full tracking keeps the tone: {lo:.1} vs {hi:.1} dB");
    // untracked, the 8th harmonic sits at 1.3x then 2.6x the cutoff: the ladder is
    // about 9.5 dB further down there in theory (it isn't on its full slope yet)
    let (lo, hi) = (rel(0.0, 48), rel(0.0, 60));
    assert!(hi < lo - 6.0, "no tracking darkens higher notes: {lo:.1} vs {hi:.1} dB");
}

#[test]
fn a_mix_change_never_clicks() {
    // triangles have no steps of their own; a square LFO slams the mix
    use synth_core::modulation::{Dest, LfoShape, Route, Source};
    let mut s = plain(2.0);
    set(&mut s, "detune", 12.0);
    s.parts[0].lfo[0].shape = LfoShape::Square;
    s.parts[0].lfo[0].rate = 7.0;
    s.parts[0].matrix[0] = Route { source: Source::Lfo1, dest: Dest::Macro(4), amount: 1.0 };
    let out = play(&s, 57, 1.0);
    let step = max_step(&out[secs(0.05)..]);
    assert!(step < 0.1, "largest step {step:.3}");
}
