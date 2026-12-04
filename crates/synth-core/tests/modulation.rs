//! Each part's modulation: two envelopes, two LFOs and an 8-slot matrix (source →
//! destination × amount). Every test plays notes and listens: vibrato rate and depth
//! from a pitch track, harmonic levels by FFT, levels and timing from the output.

mod common;
use common::*;
use synth_core::envelope::Adsr;
use synth_core::modulation::{self, Dest, Lfo, LfoMode, LfoShape, Route, Source, Sync, PITCH_RANGE};
use synth_core::{note_hz, Event, Msg, Settings, Synth};

/// Part 1 alone: a plain Sine, a flat envelope, level 0.5.
fn settings() -> Settings {
    let mut s = Settings::default();
    s.parts[0].amp = Adsr { attack: 0.002, decay: 0.1, sustain: 1.0, release: 0.05 };
    s.parts[0].level = 0.5;
    s
}

fn route(source: Source, dest: Dest, amount: f32) -> Route {
    Route { source, dest, amount }
}

/// The 2nd harmonic against the fundamental, in dB.
fn h2_db(x: &[f32], hz: f32) -> f32 {
    db(partial(x, 2.0 * hz) / partial(x, hz))
}

/// Pitch in semitones from note 69, every 5 ms, from 20 ms windows (zero crossings).
fn pitch_track(x: &[f32]) -> Vec<f32> {
    let (win, hop) = (secs(0.02), secs(0.005));
    (0..(x.len() - win) / hop).map(|k| 12.0 * (crossing_hz(&x[k * hop..k * hop + win]) / 440.0).log2()).collect()
}

/// The strongest rate in a pitch track sampled every 5 ms, by FFT of the track.
fn wobble_hz(track: &[f32]) -> f32 {
    let mean = track.iter().sum::<f32>() / track.len() as f32;
    let centred: Vec<f32> = track.iter().map(|p| p - mean).collect();
    // reuse the audio peak finder by pretending the track is audio at 200 Hz, scaled up
    peak_hz(&centred) * (200.0 / SR)
}

#[test]
fn an_lfo_at_5_hz_on_pitch_makes_a_5_hz_vibrato_of_one_semitone() {
    let mut s = settings();
    s.parts[0].lfo[0] = Lfo { shape: LfoShape::Sine, rate: 5.0, sync: Sync::Off, mode: LfoMode::Voice };
    s.parts[0].matrix[0] = route(Source::Lfo1, Dest::Pitch, 1.0 / PITCH_RANGE);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 69, 1.0)], 2.2);
    let track = pitch_track(&out[secs(0.1)..]);
    let (lo, hi) = track.iter().fold((f32::MAX, f32::MIN), |(a, b), &p| (a.min(p), b.max(p)));
    assert!((hi - 1.0).abs() < 0.12 && (lo + 1.0).abs() < 0.12, "±1 semitone: {lo:.3}..{hi:.3}");
    let rate = wobble_hz(&track);
    assert!((rate - 5.0).abs() < 0.25, "a 5 Hz wobble: {rate}");
}

#[test]
fn a_synced_lfo_follows_the_tempo() {
    let mut s = settings();
    s.tempo = 150.0;
    // a quarter note at 150 BPM is 2.5 Hz; the Rate knob is ignored while synced
    s.parts[0].lfo[0] = Lfo { shape: LfoShape::Triangle, rate: 9.0, sync: Sync::Quarter, mode: LfoMode::Voice };
    s.parts[0].matrix[0] = route(Source::Lfo1, Dest::Pitch, 1.0 / PITCH_RANGE);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 69, 1.0)], 4.2);
    let rate = wobble_hz(&pitch_track(&out[secs(0.1)..]));
    assert!((rate - 2.5).abs() < 0.2, "{rate}");
}

#[test]
fn velocity_on_tone_gives_two_spectra() {
    let mut s = settings();
    s.parts[0].matrix[0] = route(Source::Velocity, Dest::Macro(0), 1.0);
    let h2 = |vel: f32| {
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, 57, vel)], 0.4);
        h2_db(&out[secs(0.1)..], 220.0)
    };
    let (soft, hard) = (h2(0.15), h2(1.0));
    assert!(hard - soft > 12.0, "harder is brighter: {soft:.1} dB vs {hard:.1} dB");
    assert!(hard > -15.0, "{hard}");
}

#[test]
fn a_mod_envelope_on_tone_sweeps_the_harmonics() {
    let mut s = settings();
    s.parts[0].mod_env[0] = Adsr { attack: 0.001, decay: 0.4, sustain: 0.0, release: 0.1 };
    s.parts[0].matrix[0] = route(Source::Env1, Dest::Macro(0), 1.0);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0)], 1.0);
    let (early, late) = (h2_db(&out[secs(0.01)..secs(0.06)], 220.0), h2_db(&out[secs(0.7)..secs(1.0)], 220.0));
    assert!(early > -15.0, "bright at the start: {early:.1} dB");
    assert!(early - late > 30.0, "dark by the end: {early:.1} → {late:.1} dB");
}

#[test]
fn modulation_never_pushes_a_macro_outside_0_to_1() {
    // a Tone pushed past 1 sounds like Tone at 1, pushed below 0 like Tone at 0
    let tone = |base: f32, amount: f32| {
        let mut s = settings();
        s.parts[0].macros[0] = base;
        s.parts[0].matrix[0] = route(Source::Velocity, Dest::Macro(0), amount);
        s.parts[0].matrix[1] = route(Source::Velocity, Dest::Macro(0), amount);
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, 57, 1.0)], 0.4);
        h2_db(&out[secs(0.1)..], 220.0)
    };
    assert!((tone(0.9, 1.0) - tone(1.0, 0.0)).abs() < 0.2, "{} vs {}", tone(0.9, 1.0), tone(1.0, 0.0));
    assert!(tone(0.1, -1.0) < -60.0, "{}", tone(0.1, -1.0));
    // and the matrix itself, with every source at its extremes
    let mut matrix = [Route::default(); modulation::ROUTES];
    for (k, r) in matrix.iter_mut().enumerate() {
        *r = route(Source::ALL[1 + k % (Source::ALL.len() - 1)], Dest::Macro((k % 3) as u8), if k % 2 == 0 { 1.0 } else { -1.0 });
    }
    for x in [-1.0, 0.0, 1.0] {
        let mods = modulation::apply(&matrix, &[x; modulation::SOURCES]);
        for base in [0.0, 0.5, 1.0] {
            assert!(mods.macros(&[base; synth_core::MACROS]).iter().all(|m| (0.0..=1.0).contains(m)));
        }
    }
}

/// Render both channels.
fn render_lr(synth: &mut Synth, s: &Settings, events: &[Event], seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let total = (seconds * SR) as usize;
    let (mut ls, mut rs) = (Vec::new(), Vec::new());
    let (mut l, mut r) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
    let mut pos = 0;
    while pos < total {
        let n = BLOCK.min(total - pos);
        let evs: Vec<Event> = events.iter().filter(|e| (pos..pos + n).contains(&(e.time as usize))).map(|e| Event::new(e.time - pos as u32, e.msg)).collect();
        synth.process(&evs, &mut l[..n], &mut r[..n], s);
        ls.extend_from_slice(&l[..n]);
        rs.extend_from_slice(&r[..n]);
        pos += n;
    }
    (ls, rs)
}

#[test]
fn key_on_pan_spreads_notes_across_the_stereo_field() {
    let mut s = settings();
    s.parts[0].matrix[0] = route(Source::Key, Dest::Pan, 1.0);
    let mut synth = Synth::new(SR, BLOCK);
    // two octaves below C4 and two above: (key - 60) / 60 = ∓0.4
    let (l, r) = render_lr(&mut synth, &s, &[on(0, 36, 1.0), on(0, 84, 1.0)], 0.3);
    let (l, r) = (&l[secs(0.1)..], &r[secs(0.1)..]);
    let (low, high) = (note_hz(36.0), note_hz(84.0));
    assert!(db(partial(l, low) / partial(r, low)) > 4.0, "the low note leans left");
    assert!(db(partial(r, high) / partial(l, high)) > 4.0, "the high note leans right");
}

#[test]
fn a_voice_lfo_restarts_with_each_note_and_a_global_one_runs_free() {
    // a 2 Hz square on Level, amount -1: silent for the first half of each cycle
    let lfo_gate = |mode: LfoMode| {
        let mut s = settings();
        s.parts[0].lfo[0] = Lfo { shape: LfoShape::Square, rate: 2.0, sync: Sync::Off, mode };
        s.parts[0].matrix[0] = route(Source::Lfo1, Dest::Level, -1.0);
        let mut synth = Synth::new(SR, BLOCK);
        // a second note starts 0.1 s after the first
        let out = render(&mut synth, &s, &[on(0, 57, 1.0), on(secs(0.1) as u32, 76, 1.0)], 0.5);
        // between 0.27 and 0.33 s: note 1 is in its second half-cycle (heard), note 2 in its first
        let x = &out[secs(0.27)..secs(0.33)];
        (db(partial(x, note_hz(57.0)) / 0.5), db(partial(x, note_hz(76.0)) / 0.5))
    };
    let (first, second) = lfo_gate(LfoMode::Voice);
    assert!(first > -10.0 && second < -40.0, "each voice on its own cycle: {first:.1} {second:.1}");
    let (first, second) = lfo_gate(LfoMode::Global);
    assert!(first > -10.0 && second > -10.0, "one shared cycle: {first:.1} {second:.1}");
}

#[test]
fn velocity_can_lengthen_the_attack() {
    let mut s = settings();
    s.parts[0].amp.attack = 0.01;
    // amount 1 at velocity 1: four octaves of time, 0.16 s
    s.parts[0].matrix[0] = route(Source::Velocity, Dest::Attack, 1.0);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 69, 1.0)], 0.3);
    let at = |t: f32| peak(&out[secs(t)..secs(t) + secs(0.004)]) / 0.5;
    assert!((at(0.078) - 0.5).abs() < 0.08, "halfway at 80 ms: {}", at(0.078));
    assert!(at(0.2) > 0.95, "{}", at(0.2));
}

#[test]
fn level_modulation_never_clicks() {
    let mut s = settings();
    s.parts[0].lfo[0] = Lfo { shape: LfoShape::Square, rate: 7.0, sync: Sync::Off, mode: LfoMode::Voice };
    s.parts[0].matrix[0] = route(Source::Lfo1, Dest::Level, -1.0);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 69, 1.0)], 0.6);
    // the square steps once per half-cycle; ramped over one control period it stays small
    assert!(max_step(&out) < 0.1, "{}", max_step(&out));
}

#[test]
fn random_gives_each_note_its_own_value() {
    let mut s = settings();
    s.parts[0].matrix[0] = route(Source::Random, Dest::Pitch, 1.0 / PITCH_RANGE);
    let mut synth = Synth::new(SR, BLOCK);
    let mut pitches = Vec::new();
    for _ in 0..4 {
        let out = render(&mut synth, &s, &[Event::new(0, Msg::note_on(0, 69, 1.0)), Event::new(secs(0.25) as u32, Msg::NoteOff { channel: 0, note: 69 })], 0.3);
        pitches.push(12.0 * (crossing_hz(&out[secs(0.05)..secs(0.2)]) / 440.0).log2());
    }
    assert!(pitches.iter().all(|p| p.abs() <= 1.01), "within ±1 semitone: {pitches:?}");
    let spread = pitches.iter().cloned().fold(f32::MIN, f32::max) - pitches.iter().cloned().fold(f32::MAX, f32::min);
    assert!(spread > 0.1, "and not all the same: {pitches:?}");
}

#[test]
fn lfo_shapes_swing_between_minus_1_and_1() {
    for shape in LfoShape::ALL {
        let xs: Vec<f32> = (0..1000).map(|i| modulation::wave(shape, i as f32 / 1000.0, 0.3)).collect();
        let (lo, hi) = xs.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        if shape == LfoShape::SampleHold {
            assert!(xs.iter().all(|&x| x == 0.3), "S&H holds its value");
        } else {
            assert!((lo + 1.0).abs() < 0.01 && (hi - 1.0).abs() < 0.01, "{shape:?}: {lo}..{hi}");
            assert!(modulation::wave(shape, 0.0, 0.0) >= -1.0);
        }
    }
    assert!(modulation::wave(LfoShape::Sine, 0.25, 0.0) > 0.99, "sine peaks a quarter in");
    assert!(modulation::wave(LfoShape::Square, 0.1, 0.0) == 1.0 && modulation::wave(LfoShape::Square, 0.6, 0.0) == -1.0);
}
