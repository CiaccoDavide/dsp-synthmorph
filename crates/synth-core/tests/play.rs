//! How a part plays like a keyboard instrument: mono and legato modes, glide, the mod
//! wheel and pressure (heard through matrix routes to Tone), per-note expressions (CLAP and MPE), concert pitch and the
//! velocity curve. Every test listens to the output: pitch by FFT, levels in dB.

mod common;
use common::*;
use synth_core::envelope::Adsr;
use synth_core::modulation::{Dest, Route, Source};
use synth_core::{note_hz, Ctl, Event, Expr, GlideMode, Msg, PlayMode, Settings, Synth, VelCurve};

/// Part 1 with a flat envelope; the wheel, pressure and brightness are routed to the
/// Sine's Tone, so the controller tests hear them as the 2nd harmonic.
fn settings(mode: PlayMode) -> Settings {
    let mut s = Settings::default();
    s.parts[0].amp = Adsr { attack: 0.002, decay: 0.1, sustain: 1.0, release: 0.1 };
    s.parts[0].level = 0.5;
    s.parts[0].mode = mode;
    for (k, source) in [Source::Wheel, Source::Pressure, Source::Brightness].into_iter().enumerate() {
        s.parts[0].matrix[k] = Route { source, dest: Dest::Macro(0), amount: 1.0 };
    }
    s
}

fn cents(hz: f32, note: f32) -> f32 {
    1200.0 * (hz / note_hz(note)).log2()
}

/// Envelope readings: the peak of each 4 ms window in `x[from..to]`.
fn envelope(x: &[f32], from: usize, to: usize) -> Vec<f32> {
    x[from..to].chunks(192).map(peak).collect()
}

fn ctl(t: usize, channel: u8, ctl: Ctl, value: f32) -> Event {
    Event::new(t as u32, Msg::Control { channel, ctl, value })
}

fn bend(t: usize, channel: u8, value: f32) -> Event {
    Event::new(t as u32, Msg::PitchBend { channel, value })
}

fn expr(t: usize, channel: u8, note: u8, id: Option<i32>, expr: Expr, value: f32) -> Event {
    Event::new(t as u32, Msg::NoteExpr { channel, note, id, expr, value })
}

/// The level of a partial against another, in dB.
fn rel_db(x: &[f32], hz: f32, reference: f32) -> f32 {
    db(partial(x, hz) / partial(x, reference))
}

// ---- mono and legato ----

#[test]
fn mono_plays_one_voice_and_returns_to_the_held_note_without_a_new_attack() {
    let s = settings(PlayMode::Mono);
    let mut synth = Synth::new(SR, BLOCK);
    let first = render(&mut synth, &s, &[on(0, 60, 1.0), on(secs(0.3) as u32, 64, 1.0)], 0.5);
    assert_eq!(synth.active_voices(0), 1, "one voice while two keys are down");
    assert!(cents(peak_hz(&first[secs(0.35)..]), 64.0).abs() < 2.0, "the newest key sounds");
    let before = peak(&first[secs(0.45)..]);
    // release E: C is still held, so the voice goes back to it
    let out = render(&mut synth, &s, &[off(secs(0.1) as u32, 64)], 0.4);
    assert!(cents(peak_hz(&out[secs(0.15)..]), 60.0).abs() < 2.0, "back to C: {} Hz", peak_hz(&out[secs(0.15)..]));
    for (i, p) in envelope(&out, secs(0.05), secs(0.35)).into_iter().enumerate() {
        assert!(db(p / before).abs() < 0.5, "window {i}: {} dB, no new attack", db(p / before));
    }
    assert!(max_step(&out) < 0.03, "and no click: {}", max_step(&out));
}

#[test]
fn mono_retriggers_the_envelope_on_a_new_note() {
    let mut s = settings(PlayMode::Mono);
    s.parts[0].amp.attack = 0.05;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), on(secs(0.3) as u32, 64, 1.0)], 0.5);
    let held = peak(&out[secs(0.25)..secs(0.3)]);
    let just_after = peak(&out[secs(0.304)..secs(0.308)]);
    assert!(db(just_after / held) < -10.0, "the new note attacks from silence: {} dB", db(just_after / held));
    assert!(max_step(&out) < 0.03, "without a click: {}", max_step(&out));
}

#[test]
fn legato_keeps_the_envelope_level_across_overlapping_notes() {
    let mut s = settings(PlayMode::Legato);
    s.parts[0].amp = Adsr { attack: 0.05, decay: 0.1, sustain: 0.6, release: 0.1 };
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on(0, 60, 1.0), on(secs(0.3) as u32, 64, 1.0), off(secs(0.35) as u32, 60)];
    let out = render(&mut synth, &s, &events, 0.6);
    assert_eq!(synth.active_voices(0), 1);
    let before = peak(&out[secs(0.25)..secs(0.3)]);
    for (i, p) in envelope(&out, secs(0.3), secs(0.6)).into_iter().enumerate() {
        assert!(db(p / before).abs() < 0.3, "window {i}: {} dB, no dip", db(p / before));
    }
    assert!(cents(peak_hz(&out[secs(0.4)..]), 64.0).abs() < 2.0, "the new note sounds");
    assert!(max_step(&out) < 0.03, "{}", max_step(&out));
}

#[test]
fn releasing_the_last_key_in_mono_releases_the_voice() {
    let s = settings(PlayMode::Mono);
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on(0, 60, 1.0), on(4800, 64, 1.0), off(9600, 60), off(14_400, 64)];
    let out = render(&mut synth, &s, &events, 0.6);
    assert!(out[secs(0.5)..].iter().all(|&x| x == 0.0), "silent after the release");
    assert_eq!(synth.active_voices(0), 0);
}

// ---- glide ----

#[test]
fn mono_glide_is_halfway_at_half_the_glide_time() {
    let mut s = settings(PlayMode::Mono);
    s.parts[0].glide = 1.0;
    let mut synth = Synth::new(SR, BLOCK);
    let start = secs(0.3);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), on(start as u32, 69, 1.0)], 1.6);
    assert!(cents(peak_hz(&out[secs(0.1)..start]), 57.0).abs() < 2.0, "starts on A3");
    let mid = start + secs(0.5);
    let hz = crossing_hz(&out[mid - 480..mid + 480]);
    assert!(cents(hz, 63.0).abs() < 10.0, "halfway (note 63) at half the time: {hz} Hz");
    let quarter = start + secs(0.25);
    let hz = crossing_hz(&out[quarter - 480..quarter + 480]);
    assert!(cents(hz, 60.0).abs() < 10.0, "a quarter of the way at a quarter of the time: {hz} Hz");
    assert!(cents(peak_hz(&out[start + secs(1.05)..]), 69.0).abs() < 1.0, "lands on A4");
}

#[test]
fn poly_glides_each_new_note_from_the_last_note_played() {
    let mut s = settings(PlayMode::Poly);
    s.parts[0].glide = 0.5;
    let mut synth = Synth::new(SR, BLOCK);
    let start = secs(0.4);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), off(secs(0.2) as u32, 57), on(start as u32, 69, 1.0)], 1.2);
    let mid = start + secs(0.25);
    let hz = crossing_hz(&out[mid - 480..mid + 480]);
    assert!(cents(hz, 63.0).abs() < 10.0, "halfway: {hz} Hz");
    assert!(cents(peak_hz(&out[start + secs(0.55)..]), 69.0).abs() < 1.0, "lands");
}

#[test]
fn legato_only_glide_skips_detached_notes() {
    let mut s = settings(PlayMode::Legato);
    s.parts[0].glide = 1.0;
    s.parts[0].glide_mode = GlideMode::Legato;
    let mut synth = Synth::new(SR, BLOCK);
    let start = secs(0.4);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), off(secs(0.2) as u32, 57), on(start as u32, 69, 1.0)], 0.6);
    let hz = peak_hz(&out[start + secs(0.02)..start + secs(0.02) + 4096]);
    assert!(cents(hz, 69.0).abs() < 2.0, "a detached note starts on its pitch: {hz} Hz");

    // overlapping notes still glide
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), on(start as u32, 69, 1.0)], 1.0);
    let mid = start + secs(0.5);
    let hz = crossing_hz(&out[mid - 480..mid + 480]);
    assert!(cents(hz, 63.0).abs() < 10.0, "a held note glides: {hz} Hz");
}

#[test]
fn glide_off_jumps_straight_to_the_new_note() {
    let s = settings(PlayMode::Legato);
    let mut synth = Synth::new(SR, BLOCK);
    let start = secs(0.3);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), on(start as u32, 69, 1.0)], 0.5);
    assert!(cents(peak_hz(&out[start + 480..start + 480 + 4096]), 69.0).abs() < 2.0);
}

// ---- controllers ----

#[test]
fn the_mod_wheel_reaches_the_engine() {
    // routed to the Sine's Tone, the wheel brings in its harmonics
    let s = settings(PlayMode::Poly);
    let mut synth = Synth::new(SR, BLOCK);
    let dry = render(&mut synth, &s, &[on(0, 57, 1.0)], 0.4);
    assert!(rel_db(&dry[secs(0.1)..], 440.0, 220.0) < -60.0, "no wheel, no 2nd harmonic");
    let mut synth = Synth::new(SR, BLOCK);
    let wet = render(&mut synth, &s, &[ctl(0, 0, Ctl::ModWheel, 1.0), on(0, 57, 1.0)], 0.4);
    let h2 = rel_db(&wet[secs(0.1)..], 440.0, 220.0);
    assert!(h2 > -15.0, "full wheel brings the 2nd harmonic in: {h2} dB");
}

#[test]
fn a_mod_wheel_jump_is_smoothed() {
    let s = settings(PlayMode::Poly);
    let mut synth = Synth::new(SR, BLOCK);
    let at = secs(0.2) + 37;
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), ctl(at, 0, Ctl::ModWheel, 1.0)], 0.4);
    // a 220 Hz voice at 0.5 moves ~0.015 per sample, ~0.02 with full harmonics;
    // an instant change of shape would jump by up to ~0.1
    assert!(max_step(&out[secs(0.1)..]) < 0.03, "{}", max_step(&out[secs(0.1)..]));
    assert!(rel_db(&out[secs(0.25)..], 440.0, 220.0) > -15.0, "and it arrives");
}

#[test]
fn channel_pressure_and_brightness_reach_the_engine() {
    let s = settings(PlayMode::Poly);
    for c in [Ctl::Pressure, Ctl::Brightness] {
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, 57, 1.0), ctl(100, 0, c, 1.0)], 0.4);
        assert!(rel_db(&out[secs(0.1)..], 440.0, 220.0) > -15.0, "{c:?}");
    }
}

#[test]
fn poly_aftertouch_on_one_note_leaves_the_other_alone() {
    let s = settings(PlayMode::Poly);
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on(0, 48, 1.0), on(0, 71, 1.0), expr(secs(0.05), 0, 48, None, Expr::Pressure, 1.0)];
    let out = render(&mut synth, &s, &events, 0.5);
    let x = &out[secs(0.15)..];
    let (c3, b4) = (note_hz(48.0), note_hz(71.0));
    assert!(rel_db(x, 2.0 * c3, c3) > -15.0, "the pressed note brightens: {}", rel_db(x, 2.0 * c3, c3));
    assert!(rel_db(x, 2.0 * b4, b4) < -60.0, "the other does not: {}", rel_db(x, 2.0 * b4, b4));
}

#[test]
fn a_note_expression_finds_its_note_by_host_id() {
    let s = settings(PlayMode::Poly);
    let mut synth = Synth::new(SR, BLOCK);
    let id_on = |t, note, id| Event::new(t, Msg::NoteOn { channel: 0, note, velocity: 1.0, id: Some(id) });
    // the id wins over the (wrong) channel and key
    let events = [id_on(0, 48, 7), id_on(0, 71, 9), expr(secs(0.05), 5, 0, Some(9), Expr::Tuning, 12.0)];
    let out = render(&mut synth, &s, &events, 0.5);
    let x = &out[secs(0.15)..];
    assert!(db(partial(x, note_hz(83.0)) / partial(x, note_hz(48.0))) > -1.0, "note 9 went up an octave");
    assert!(db(partial(x, note_hz(71.0)) / partial(x, note_hz(48.0))) < -40.0, "and left its old pitch");
}

#[test]
fn pitch_bend_follows_its_own_channel() {
    let s = settings(PlayMode::Poly); // omni, bend range 2
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on_ch(0, 0, 48, 1.0), on_ch(0, 1, 71, 1.0), bend(100, 1, 1.0)];
    let out = render(&mut synth, &s, &events, 0.5);
    let x = &out[secs(0.15)..];
    let at = |n: f32| db(partial(x, note_hz(n)) / 0.5);
    assert!(at(73.0) > -8.0 && at(71.0) < -40.0, "channel 2's note bends: {} {}", at(73.0), at(71.0));
    assert!(at(48.0) > -8.0 && at(50.0) < -40.0, "channel 1's note does not: {} {}", at(48.0), at(50.0));
}

// ---- MPE ----

fn mpe() -> Settings {
    let mut s = settings(PlayMode::Poly);
    s.parts[0].mpe = true;
    s.parts[0].mpe_bend = 12.0;
    s.parts[0].bend_range = 2.0;
    s
}

#[test]
fn an_mpe_member_bend_moves_only_its_note() {
    let s = mpe();
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on_ch(0, 1, 48, 1.0), on_ch(0, 2, 71, 1.0), bend(100, 1, 1.0)];
    let out = render(&mut synth, &s, &events, 0.5);
    let x = &out[secs(0.15)..];
    let at = |n: f32| db(partial(x, note_hz(n)) / 0.5);
    assert!(at(60.0) > -8.0 && at(48.0) < -40.0, "the member bend uses the MPE range: {} {}", at(60.0), at(48.0));
    assert!(at(71.0) > -8.0, "the other note stays: {}", at(71.0));
}

#[test]
fn the_mpe_master_channel_moves_every_note() {
    let s = mpe();
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on_ch(0, 1, 48, 1.0), on_ch(0, 2, 71, 1.0), bend(100, 0, 1.0), ctl(100, 0, Ctl::ModWheel, 1.0)];
    let out = render(&mut synth, &s, &events, 0.5);
    let x = &out[secs(0.15)..];
    let at = |n: f32| db(partial(x, note_hz(n)) / 0.5);
    assert!(at(50.0) > -8.0 && at(73.0) > -8.0, "both bend by the part's range: {} {}", at(50.0), at(73.0));
    assert!(rel_db(x, 2.0 * note_hz(73.0), note_hz(73.0)) > -15.0, "the master wheel reaches members");
}

#[test]
fn mpe_ignores_the_part_channel() {
    let mut s = mpe();
    s.parts[0].channel = 1; // MIDI channel 1 only, without MPE
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on_ch(0, 5, 69, 1.0)], 0.2);
    assert!(rms(&out) > 0.01, "a member channel plays");
}

// ---- tuning and velocity ----

#[test]
fn a4_at_432_makes_note_69_measure_432_hz() {
    let mut s = settings(PlayMode::Poly);
    s.tuning.a4 = 432.0;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 69, 1.0)], 0.6);
    let hz = peak_hz(&out[secs(0.1)..]);
    assert!((1200.0 * (hz / 432.0).log2()).abs() < 1.0, "{hz} Hz");
}

#[test]
fn the_scale_table_moves_its_key() {
    let mut s = settings(PlayMode::Poly);
    s.tuning.scale[69] = -0.5; // a quarter tone flat
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 69, 1.0)], 0.6);
    assert!(cents(peak_hz(&out[secs(0.1)..]), 68.5).abs() < 1.0);
}

#[test]
fn the_velocity_curve_shapes_the_level() {
    let level = |curve: VelCurve, velocity: f32| {
        let mut s = settings(PlayMode::Poly);
        s.parts[0].vel_curve = curve;
        let mut synth = Synth::new(SR, BLOCK);
        rms(&render(&mut synth, &s, &[on(0, 69, velocity)], 0.3)[secs(0.1)..])
    };
    for (curve, want) in [(VelCurve::Soft, -3.01), (VelCurve::Linear, -6.02), (VelCurve::Hard, -12.04), (VelCurve::Flat, 0.0)] {
        let got = db(level(curve, 0.5) / level(curve, 1.0));
        assert!((got - want).abs() < 0.2, "{curve:?}: half velocity is {got} dB");
    }
}

#[test]
fn the_flat_curve_plays_every_note_at_full_velocity_for_the_matrix_too() {
    // Velocity routed to Pitch: under Flat a soft note bends as far as a hard one
    let pitch = |curve: VelCurve, velocity: f32| {
        let mut s = settings(PlayMode::Poly);
        s.parts[0].vel_curve = curve;
        s.parts[0].matrix[0] = Route { source: Source::Velocity, dest: Dest::Pitch, amount: 0.25 };
        let mut synth = Synth::new(SR, BLOCK);
        peak_hz(&render(&mut synth, &s, &[on(0, 57, velocity)], 0.5)[secs(0.1)..])
    };
    let (soft, hard) = (pitch(VelCurve::Flat, 0.1), pitch(VelCurve::Flat, 1.0));
    let apart = |a: f32, b: f32| (1200.0 * (a / b).log2()).abs();
    assert!(apart(soft, hard) < 1.0, "Flat: {soft:.1} Hz soft, {hard:.1} Hz hard");
    let linear = pitch(VelCurve::Linear, 0.1);
    assert!(apart(linear, hard) > 50.0, "Linear: {linear:.1} Hz soft, {hard:.1} Hz hard");
}

#[test]
fn non_finite_controller_values_are_ignored() {
    let s = settings(PlayMode::Poly);
    let mut synth = Synth::new(SR, BLOCK);
    let mut events = vec![on(0, 69, 1.0)];
    for (k, bad) in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY].into_iter().enumerate() {
        let t = 100 + k * 10;
        events.push(bend(t, 0, bad));
        events.push(ctl(t, 0, Ctl::ModWheel, bad));
        events.push(ctl(t, 0, Ctl::Pressure, bad));
        events.push(expr(t, 0, 69, None, Expr::Tuning, bad));
        events.push(expr(t, 0, 69, None, Expr::Brightness, bad));
        events.push(on(t as u32, 40 + k as u8, bad));
    }
    let out = render(&mut synth, &s, &events, 0.4);
    assert!(out.iter().all(|x| x.is_finite()), "the output stays finite");
    assert!(cents(peak_hz(&out[secs(0.1)..]), 69.0).abs() < 1.0, "and on pitch");
    assert!(rel_db(&out[secs(0.1)..], 880.0, 440.0) < -60.0, "with no stray Tone");
}
