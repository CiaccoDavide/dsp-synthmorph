//! The eight parts as a multitimbral rack: key and velocity ranges (splits and
//! layers), transpose, and mute and solo like a mixing desk. Each test plays notes
//! through the whole rack and listens: voices per part, pitch by FFT, level in dB.

mod common;
use common::*;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, Event, Settings, Synth};

/// Parts 1 and 2 on, omni, plain envelopes.
fn two_parts() -> Settings {
    let mut s = Settings::default();
    for p in &mut s.parts[..2] {
        p.on = true;
        p.amp = Adsr { attack: 0.002, decay: 0.1, sustain: 1.0, release: 0.05 };
        p.level = 0.5;
    }
    s
}

fn voices(synth: &Synth) -> [usize; 2] {
    [synth.active_voices(0), synth.active_voices(1)]
}

/// Level of `note`'s fundamental in `x`, in dB against a full voice (0.5).
fn note_db(x: &[f32], note: f32) -> f32 {
    db(partial(x, note_hz(note)) / 0.5)
}

#[test]
fn a_keyboard_split_plays_each_note_on_exactly_one_part() {
    let mut s = two_parts();
    s.parts[0].key_hi = 59; // below C4
    s.parts[1].key_lo = 60; // C4 and up
    for (note, want) in [(0u8, [1, 0]), (40, [1, 0]), (59, [1, 0]), (60, [0, 1]), (84, [0, 1]), (127, [0, 1])] {
        let mut synth = Synth::new(SR, BLOCK);
        render(&mut synth, &s, &[on(0, note, 0.8)], 0.05);
        assert_eq!(voices(&synth), want, "note {note}");
    }
    // a chord across the split
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 36, 0.8), on(0, 43, 0.8), on(0, 60, 0.8), on(0, 64, 0.8), on(0, 67, 0.8)], 0.05);
    assert_eq!(voices(&synth), [2, 3]);
}

#[test]
fn a_velocity_layer_switches_parts_at_the_boundary() {
    let mut s = two_parts();
    s.parts[0].vel_hi = 99;
    s.parts[1].vel_lo = 100;
    for (v7, want) in [(1u8, [1, 0]), (99, [1, 0]), (100, [0, 1]), (127, [0, 1])] {
        let mut synth = Synth::new(SR, BLOCK);
        render(&mut synth, &s, &[on(0, 60, v7 as f32 / 127.0)], 0.05);
        assert_eq!(voices(&synth), want, "velocity {v7}");
    }
}

#[test]
fn an_inverted_range_plays_nothing() {
    let mut s = two_parts();
    s.parts[0].key_lo = 70;
    s.parts[0].key_hi = 50;
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 60, 0.8), on(0, 40, 0.8), on(0, 80, 0.8)], 0.05);
    assert_eq!(voices(&synth), [0, 3]);
}

#[test]
fn a_note_off_still_releases_after_the_range_changes() {
    let mut s = two_parts();
    s.parts[1].on = false;
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 60, 0.8)], 0.05);
    s.parts[0].key_lo = 72; // the held key is now outside the range
    let out = render(&mut synth, &s, &[off(0, 60)], 0.3);
    assert_eq!(synth.active_voices(0), 0, "released");
    assert!(rms(&out[secs(0.2)..]) == 0.0);
}

#[test]
fn transpose_plus_12_sounds_one_octave_up() {
    let mut s = two_parts();
    s.parts[1].on = false;
    s.parts[0].transpose = 12;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0)], 0.5);
    let hz = peak_hz(&out[secs(0.1)..]);
    assert!((1200.0 * (hz / note_hz(69.0)).log2()).abs() < 1.0, "{hz} Hz");
    // and the key is still released by its own note-off
    let out = render(&mut synth, &s, &[off(0, 57)], 0.3);
    assert!(rms(&out[secs(0.2)..]) == 0.0);
}

#[test]
fn ranges_test_the_key_pressed_not_the_transposed_note() {
    let mut s = two_parts();
    s.parts[0].key_hi = 59;
    s.parts[0].transpose = -12;
    s.parts[1].key_lo = 60;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 59, 1.0)], 0.4);
    assert_eq!(voices(&synth), [1, 0], "B3 stays on the bass part");
    assert!(note_db(&out[secs(0.1)..], 47.0) > -8.0, "and sounds an octave down");
}

#[test]
fn soloing_part_2_silences_part_1() {
    let mut s = two_parts();
    s.parts[0].key_hi = 59;
    s.parts[1].key_lo = 60;
    s.parts[1].solo = true;
    let mut synth = Synth::new(SR, BLOCK);
    let x = render(&mut synth, &s, &[on(0, 48, 1.0), on(0, 72, 1.0)], 0.4);
    let x = &x[secs(0.1)..];
    assert!(note_db(x, 72.0) > -8.0, "the soloed part plays: {}", note_db(x, 72.0));
    assert!(note_db(x, 48.0) < -80.0, "the other is silent: {}", note_db(x, 48.0));
    // solos add up, like a desk
    s.parts[0].solo = true;
    let x = render(&mut synth, &s, &[], 0.3);
    assert!(note_db(&x[secs(0.05)..], 48.0) > -8.0, "two solos: both heard");
}

#[test]
fn mute_silences_a_part_even_while_it_is_soloed() {
    let mut s = two_parts();
    s.parts[0].key_hi = 59;
    s.parts[1].key_lo = 60;
    s.parts[1].solo = true;
    s.parts[1].mute = true;
    let mut synth = Synth::new(SR, BLOCK);
    let x = render(&mut synth, &s, &[on(0, 48, 1.0), on(0, 72, 1.0)], 0.3);
    assert!(rms(&x[secs(0.05)..]) < 1e-6, "muted and soloed: nothing is heard");
    // a plain mute leaves the other part alone
    s.parts[1].solo = false;
    let x = render(&mut synth, &s, &[], 0.3);
    let x = &x[secs(0.05)..];
    assert!(note_db(x, 48.0) > -8.0 && note_db(x, 72.0) < -80.0);
}

#[test]
fn unmuting_a_held_note_brings_it_back_without_a_click() {
    let mut s = two_parts();
    s.parts[1].on = false;
    s.parts[0].mute = true;
    let mut synth = Synth::new(SR, BLOCK);
    let held = render(&mut synth, &s, &[on(0, 69, 1.0)], 0.2);
    assert!(rms(&held) < 1e-6, "silent while muted");
    assert_eq!(synth.active_voices(0), 1, "but the voice keeps playing");
    s.parts[0].mute = false;
    let back = render(&mut synth, &s, &[], 0.2);
    assert!(db(rms(&back[secs(0.05)..]) / (0.5 * std::f32::consts::FRAC_1_SQRT_2)) > -1.0, "back at full level");
    // a 440 Hz voice at 0.5 moves ~0.029 per sample; a hard switch would jump by up to 0.5
    assert!(max_step(&back) < 0.035, "{}", max_step(&back));
    s.parts[0].mute = true;
    let gone = render(&mut synth, &s, &[], 0.1);
    assert!(max_step(&gone) < 0.035, "muting fades too: {}", max_step(&gone));
}

#[test]
fn notes_only_reach_parts_that_are_on() {
    let mut s = two_parts();
    s.parts[1].on = false;
    let events: Vec<Event> = (0..4).map(|k| on(k * 10, 60 + k as u8, 0.8)).collect();
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &events, 0.05);
    assert_eq!(voices(&synth), [4, 0]);
}

/// Render block by block and keep each part's own output (for the coloured spectrogram).
fn render_parts(synth: &mut Synth, s: &Settings, events: &[Event], seconds: f32) -> (Vec<f32>, [Vec<f32>; 2]) {
    let total = (seconds * SR) as usize;
    let (mut mix, mut parts) = (Vec::new(), [Vec::new(), Vec::new()]);
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut pos = 0;
    while pos < total {
        let n = BLOCK.min(total - pos);
        let evs: Vec<Event> = events.iter().filter(|e| (pos..pos + n).contains(&(e.time as usize))).map(|e| Event::new(e.time - pos as u32, e.msg)).collect();
        synth.process(&evs, &mut l[..n], &mut r[..n], s);
        assert_eq!(synth.part_output(0).len(), n);
        mix.extend(l[..n].iter().zip(&r[..n]).map(|(a, b)| 0.5 * (a + b)));
        for (k, p) in parts.iter_mut().enumerate() {
            p.extend_from_slice(synth.part_output(k));
        }
        pos += n;
    }
    (mix, parts)
}

#[test]
fn each_part_output_holds_only_its_own_notes() {
    let mut s = two_parts();
    s.parts[0].key_hi = 59;
    s.parts[1].key_lo = 60;
    s.parts[0].pan = -0.5;
    let mut synth = Synth::new(SR, BLOCK);
    let (mix, [bass, keys]) = render_parts(&mut synth, &s, &[on(0, 33, 1.0), on(100, 72, 1.0)], 0.4);
    let (b, k) = (&bass[secs(0.1)..], &keys[secs(0.1)..]);
    assert!(db(partial(b, note_hz(33.0)) / partial(k, note_hz(33.0)).max(1e-9)) > 60.0, "the bass is in part 1 only");
    assert!(db(partial(k, note_hz(72.0)) / partial(b, note_hz(72.0)).max(1e-9)) > 60.0, "the keys are in part 2 only");
    // the parts add up to what is heard (mono)
    let err = mix.iter().zip(bass.iter().zip(&keys)).map(|(m, (a, b))| (m - a - b).abs()).fold(0.0, f32::max);
    assert!(err < 1e-5, "{err}");
}

#[test]
fn a_silent_part_outputs_zeros() {
    let mut synth = Synth::new(SR, BLOCK);
    let s = two_parts();
    let (_, [_, keys]) = render_parts(&mut synth, &s, &[on(0, 60, 1.0)], 0.05);
    assert!(keys.iter().any(|&x| x != 0.0), "both parts are omni and play");
    let mut s = two_parts();
    s.parts[1].on = false;
    let mut synth = Synth::new(SR, BLOCK);
    let (_, [_, keys]) = render_parts(&mut synth, &s, &[on(0, 60, 1.0)], 0.05);
    assert!(keys.iter().all(|&x| x == 0.0));
}

fn down(synth: &Synth, part: usize) -> Vec<u8> {
    let m = synth.keys_down(part);
    (0..128u8).filter(|&n| m[n as usize / 64] >> (n % 64) & 1 == 1).collect()
}

#[test]
fn keys_down_follow_each_part_and_its_range() {
    let mut s = two_parts();
    s.parts[0].key_hi = 59;
    s.parts[1].key_lo = 60;
    s.parts[0].transpose = -12;
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, 40, 0.8), on(0, 64, 0.8), on(0, 67, 0.8), on(0, 127, 0.8), on(0, 0, 0.8)], 0.02);
    assert_eq!(down(&synth, 0), [0, 40], "the key pressed, not the transposed note");
    assert_eq!(down(&synth, 1), [64, 67, 127]);
    render(&mut synth, &s, &[off(0, 64), off(0, 0)], 0.02);
    assert_eq!(down(&synth, 0), [40]);
    assert_eq!(down(&synth, 1), [67, 127]);
    // the pedal keeps the voice, not the key
    render(&mut synth, &s, &[Event::new(0, synth_core::Msg::Sustain { channel: 0, on: true }), off(0, 67)], 0.02);
    assert_eq!(down(&synth, 1), [127]);
    assert!(synth.active_voices(1) >= 2);
}
