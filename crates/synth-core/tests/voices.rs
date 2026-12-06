//! The voice layer every engine shares: notes sound at their pitch, start at their
//! exact sample and release to silence; stealing never clicks; polyphony is capped;
//! the sustain pedal holds notes; parameter changes glide.

mod common;
use common::*;
use synth_core::envelope::Adsr;
use synth_core::smoother::Smoother;
use synth_core::{note_hz, Event, Msg, Settings, Synth, MAX_VOICES};

fn sine_settings() -> Settings {
    let mut s = Settings::default();
    s.parts[0].amp = Adsr { attack: 0.002, decay: 0.1, sustain: 1.0, release: 0.2 };
    s.parts[0].level = 0.5;
    s
}

#[test]
fn a_note_sounds_at_its_pitch() {
    let s = sine_settings();
    for note in [45u8, 60, 69, 84] {
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, note, 1.0)], 1.0);
        let hz = peak_hz(&out[4800..]);
        let cents = 1200.0 * (hz / note_hz(note as f32)).log2();
        assert!(cents.abs() < 1.0, "note {note}: {hz} Hz is {cents} cents off");
    }
}

#[test]
fn a_note_starts_at_its_exact_sample() {
    let s = sine_settings();
    let mut synth = Synth::new(SR, BLOCK);
    // inside the third block, not on a block edge
    let at = 2 * BLOCK as u32 + 100;
    let out = render(&mut synth, &s, &[on(at, 69, 1.0)], 0.05);
    assert!(out[..at as usize].iter().all(|&x| x == 0.0), "silent before the note");
    assert!(out[at as usize + 1].abs() > 0.0, "sounding right after it");
}

#[test]
fn a_released_note_falls_to_silence_within_its_release() {
    let s = sine_settings();
    let mut synth = Synth::new(SR, BLOCK);
    let release_at = (0.5 * SR) as u32;
    let out = render(&mut synth, &s, &[on(0, 69, 1.0), off(release_at, 69)], 1.5);
    let held = rms(&out[(0.3 * SR) as usize..(0.45 * SR) as usize]);
    // the release reaches -60 dB in 0.2 s
    let after = rms(&out[(0.72 * SR) as usize..(0.75 * SR) as usize]);
    assert!(db(after / held) < -55.0, "{} dB after the release time", db(after / held));
    assert!(out[(1.2 * SR) as usize..].iter().all(|&x| x == 0.0), "the voice is freed");
    assert_eq!(synth.active_voices(0), 0);
}

#[test]
fn polyphony_never_exceeds_the_limit() {
    let mut s = sine_settings();
    s.parts[0].voices = 4;
    let mut synth = Synth::new(SR, BLOCK);
    let events: Vec<Event> = (0..12).map(|k| on(k * 500, 48 + k as u8, 0.8)).collect();
    render(&mut synth, &s, &events, 0.3);
    assert_eq!(synth.active_voices(0), 4);
    // the hard ceiling holds too
    s.parts[0].voices = 1000;
    let events: Vec<Event> = (0..100).map(|k| on(k * 10, 20 + k as u8, 0.8)).collect();
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &events, 0.1);
    assert_eq!(synth.active_voices(0), MAX_VOICES);
}

#[test]
fn stealing_a_voice_never_clicks() {
    let mut s = sine_settings();
    s.parts[0].voices = 1;
    s.parts[0].amp.attack = 0.003;
    let mut synth = Synth::new(SR, BLOCK);
    // a new note every 50 ms on a single voice: each steals the last at full level
    let events: Vec<Event> = (0..10).map(|k| on(k * 2400 + 1000, 60 + (k % 5) as u8 * 3, 1.0)).collect();
    let out = render(&mut synth, &s, &events, 0.6);
    // a full-scale sine at these pitches moves at most ~0.03 per sample at level 0.5;
    // a hard cut would jump by up to 0.5
    assert!(max_step(&out) < 0.06, "step {}", max_step(&out));
}

#[test]
fn the_sustain_pedal_holds_released_notes() {
    let s = sine_settings();
    let mut synth = Synth::new(SR, BLOCK);
    let pedal = |t: u32, on: bool| Event::new(t, Msg::sustain(0, on));
    let events = [pedal(0, true), on(10, 69, 1.0), off(4800, 69), pedal(24_000, false)];
    let out = render(&mut synth, &s, &events, 1.0);
    let held = rms(&out[(0.3 * SR) as usize..(0.45 * SR) as usize]);
    assert!(db(held) > -12.0, "still ringing under the pedal: {} dB", db(held));
    assert!(rms(&out[(0.8 * SR) as usize..]) < 1e-3, "released when the pedal lifts");
}

#[test]
fn a_pedal_that_is_not_the_engines_own_is_down_from_half_depth() {
    // D95: only an engine that owns the pedal hears its depth; for the rest it is a switch
    let s = sine_settings();
    let held = |depth: f32| {
        let mut synth = Synth::new(SR, BLOCK);
        let events = [Event::new(0, Msg::Sustain { channel: 0, depth }), on(10, 69, 1.0), off(4800, 69)];
        let out = render(&mut synth, &s, &events, 0.5);
        rms(&out[(0.3 * SR) as usize..(0.45 * SR) as usize])
    };
    assert!(db(held(0.6)) > -12.0, "0.6 holds: {:.1} dB", db(held(0.6)));
    assert!(held(0.4) < 1e-3, "0.4 doesn't");
    assert_eq!(held(0.6), held(1.0), "and any depth past half is the same");
}

#[test]
fn parts_only_hear_their_channel() {
    let mut s = sine_settings();
    s.parts[0].channel = 2; // MIDI channel 2 = index 1
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 69, 1.0)], 0.1);
    assert!(rms(&out) == 0.0, "channel 1 is ignored");
    let ch2 = Event::new(0, Msg::note_on(1, 69, 1.0));
    let out = render(&mut synth, &s, &[ch2], 0.1);
    assert!(rms(&out) > 0.01, "channel 2 plays");
}

#[test]
fn panic_silences_everything_quickly() {
    let s = sine_settings();
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on(0, 60, 1.0), on(0, 64, 1.0), on(0, 67, 1.0), Event::new(9600, Msg::AllNotesOff)];
    let out = render(&mut synth, &s, &events, 0.4);
    assert!(out[9600 + 480..].iter().all(|&x| x == 0.0), "silent 10 ms after the panic");
    assert!(max_step(&out[9500..]) < 0.1, "and the fade does not click");
}

#[test]
fn a_smoothed_change_has_no_steps() {
    let mut sm = Smoother::new(0.0, 0.01, SR);
    sm.set_target(1.0);
    let ramp: Vec<f32> = (0..1000).map(|_| sm.tick()).collect();
    assert!(max_step(&ramp) < 1.0 / 400.0, "{}", max_step(&ramp));
    assert_eq!(*ramp.last().unwrap(), 1.0);
}
