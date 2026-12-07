//! Showcase table, group 3: Pd, Vector, Piano, Clav, Harpsi, Vibes, Wind, Bowed. Each factory preset of these engines
//! (as the preset menu groups them, by first part) with its role, the role's piece and
//! a transpose in semitones. Pieces 0..=2 are the shared ones in `showcase/mod.rs`;
//! 3 and up are this group's own, written in [`extra`]: two-hand piano pieces with the
//! pedal, funk clav, baroque harpsichord, jazz vibes, and solo lines for wind and bow.

use crate::showcase::Role::{self, *};
use crate::showcase::{Row, PIECE_END, W};

pub static ENTRIES: &[Row] = &[
    // Pd
    ("Kink Bass", Bass, 0, 0),
    ("Phase Brass", Strings, 4, 0),
    ("Reso Sweep", Pad, 0, 0),
    ("Alternate Keys", Keys, 1, 0),
    ("Ring Bell", Bells, 0, 0),
    ("Bent Lead", Lead, 0, 0),
    ("Reso Pluck", Pluck, 0, 0),
    ("Phase Strings", Strings, 0, 0),
    ("Phase Organ", Organ, 0, 0),
    ("Ring Drone", Drone, 0, 0),
    // Vector
    ("Compass Pad", Pad, 0, 0),
    ("Vowel Drift", Drone, 1, 0),
    ("Sweep Bass", Bass, 0, 0),
    ("Spinning Glass", Pad, 1, 0),
    ("Wander Keys", Keys, 0, 0),
    ("Compass Lead", Lead, 0, 0),
    ("Dust Storm", Texture, 0, 0),
    ("Diamond Bass", AcidBass, 1, 0),
    ("Tilt Organ", Organ, 1, 0),
    ("Compass Brass", Strings, 4, 0),
    // Piano
    ("Concert Grand", Keys, 3, 0),
    ("Bright Grand", Keys, 6, 0),
    ("Upright", Keys, 0, 0),
    ("Felt Piano", Keys, 7, 0),
    ("Honky Keys", Keys, 4, 0),
    ("Mist Piano", Keys, 8, 0),
    ("Tack Piano", Keys, 2, 0),
    ("Wire Bells", Bells, 0, -12),
    ("Rising Keys", Keys, 5, 0),
    ("Grand Bass", Bass, 3, 0),
    // Clav
    ("Funk Clav", Keys, 9, 0),
    ("Auto Wah Clav", Keys, 1, 0),
    ("Muted Snap", Pluck, 3, 0),
    ("Clav Bass", Bass, 4, 0),
    ("Thin Clav", Keys, 10, 0),
    ("Wah Lead", Lead, 3, 0),
    ("Fuzz Snap", Keys, 11, 0),
    ("Open Ring", Arp, 3, 0),
    ("Felt Tap", Pluck, 0, 0),
    ("Step Wah", Keys, 12, 0),
    // Harpsi
    ("Concert Harpsichord", Keys, 13, 0),
    ("Single Eight", Keys, 14, 0),
    ("Lute Stop", Arp, 4, 0),
    ("Buff Pizzicato", Pluck, 4, 0),
    ("Sixties Pop", Keys, 15, 0),
    ("Little Spinet", Keys, 16, 0),
    ("Wide Shimmer", Pad, 1, 0),
    ("Continuo Bass", Bass, 5, 0),
    ("Quill Scratch", Pluck, 0, 0),
    ("Soft Leather", Dynamics, 0, 0),
    // Vibes
    ("Ballad Vibes", Bells, 3, 0),
    ("Dry Vibes", Bells, 4, 0),
    ("Slow Motor", Bells, 5, 0),
    ("Glockenspiel", Bells, 0, 0),
    ("Celesta Box", Bells, 7, 0),
    ("Halo Bars", Pad, 1, 0),
    ("Hollow Bars", Bells, 1, 0),
    ("Fast Tremolo", Bells, 6, 0),
    ("Low Bars", Bass, 2, 24),
    ("Ice Drops", Bells, 2, 0),
    // Wind
    ("Concert Flute", Lead, 4, 0),
    ("Low Clarinet", Lead, 5, 0),
    ("Pan Pipes", Lead, 6, 0),
    ("Shakuhachi Air", Lead, 7, 0),
    ("Breath Pad", Pad, 0, 0),
    ("Jazz Flute", Lead, 8, 0),
    ("Clarinet Choir", Strings, 0, 0),
    ("Woody Bass", Bass, 0, 0),
    ("Chiff Pipes", Lead, 1, 0),
    ("Bottle Blow", Lead, 2, 0),
    // Bowed
    ("Solo Violin", Lead, 9, 0),
    ("Cello", Lead, 10, 0),
    ("Pizz Bass", Bass, 2, 12),
    ("Ponticello", Lead, 2, 0),
    ("Muted Violin", Lead, 5, 12),
    ("String Quartet", Strings, 3, 0),
    ("Tremolo Bows", Strings, 2, 0),
    ("Arco Bass", Bass, 1, 0),
    ("Flautando", Pad, 0, 0),
    ("Col Legno", Percussion, 2, 0),
    ("Grit Drone", Drone, 0, 0),
];

/// This group's own pieces: `variant` 3 and up of a role. Write ~13.5 s of music into `w`
/// (channel 1; [`W::bpm`] first) and return the tempo and the caption's style words
/// ("a slow waltz · 84 BPM"); `None` falls back to the shared piece `variant % 3`.
pub fn extra(w: &mut W, role: Role, variant: u8) -> Option<(f32, String)> {
    let (bpm, name) = match (role, variant) {
        (Keys, 3) => nocturne(w),
        (Keys, 4) => ragtime(w),
        (Keys, 5) => hymn(w),
        (Keys, 6) => pop_ballad(w),
        (Keys, 7) => lullaby(w),
        (Keys, 8) => ambient_piano(w),
        (Keys, 9) => funk_clav(w),
        (Keys, 10) => clav_vamp(w),
        (Keys, 11) => rock_riff(w),
        (Keys, 12) => held_funk(w),
        (Keys, 13) => invention(w),
        (Keys, 14) => sarabande(w),
        (Keys, 15) => baroque_pop(w),
        (Keys, 16) => minuet(w),
        (Bass, 3) => boogie(w),
        (Bass, 4) => funk_bass(w),
        (Bass, 5) => continuo(w),
        (Pluck, 3) => muted_funk(w),
        (Pluck, 4) => bourree(w),
        (Arp, 3) => rolling_arp(w),
        (Arp, 4) => lute_prelude(w),
        (Lead, 3) => wah_lead(w),
        (Lead, 4) => pastoral(w),
        (Lead, 5) => lament(w),
        (Lead, 6) => folk_tune(w),
        (Lead, 7) => breathing_phrase(w),
        (Lead, 8) => jazz_flute(w),
        (Lead, 9) => violin_solo(w),
        (Lead, 10) => cello_solo(w),
        (Strings, 3) => chorale(w),
        (Strings, 4) => brass(w),
        (Bells, 3) => vibes_ballad(w),
        (Bells, 4) => bebop(w),
        (Bells, 5) => four_mallets(w),
        (Bells, 6) => bossa(w),
        (Bells, 7) => music_box(w),
        _ => return None,
    };
    Some((bpm, format!("{name} · {bpm:.0} BPM")))
}

// ---------------------------------------------------------------------------------
// Helpers

/// A melody as (beats, note), 0 a rest.
type Tune = &'static [(f32, u8)];

/// A sarabande bar: bass on 1 and 2, chords on 1 and 2, a note on the "and" of 2.
type SarabandeBar = (u8, u8, [u8; 3], [u8; 3], u8);

/// The last beat a note may end on at the writer's tempo.
fn last_beat(w: &W) -> f32 {
    PIECE_END / w.beat - 0.02
}

/// A note kept inside the piece: dropped if it starts too late, cut if it ends late.
fn put(w: &mut W, start: f32, len: f32, note: u8, vel: f32) {
    let end = last_beat(w);
    if start < end - 0.05 {
        w.note(start, len.min(end - start), note, vel);
    }
}

/// A chord, its notes `spread` beats apart from the bottom up (a strum or a roll).
fn roll(w: &mut W, start: f32, len: f32, notes: &[u8], vel: f32, spread: f32) {
    for (k, &n) in notes.iter().enumerate() {
        let d = spread * k as f32;
        put(w, start + d, len - d, n, vel - 0.02 * k as f32);
    }
}

/// A chord struck at once (a few ms apart, like [`W::chord`]).
fn hit(w: &mut W, start: f32, len: f32, notes: &[u8], vel: f32) {
    let spread = 0.006 / w.beat;
    roll(w, start, len, notes, vel, spread);
}

/// A melody of (beats, note) with 0 a rest; legato notes touch the next one, others
/// are played a little short. Velocities wander around `vel`. Returns the end beat.
fn line(w: &mut W, start: f32, notes: &[(f32, u8)], legato: bool, vel: f32) -> f32 {
    let mut t = start;
    for (k, &(len, n)) in notes.iter().enumerate() {
        if n != 0 {
            // a repeated note can't overlap itself: its note-off would cut the next one
            let next_rest = notes.get(k + 1).is_none_or(|x| x.1 == 0 || x.1 == n);
            let l = if legato && !next_rest { len + 0.03 } else { len * 0.85 };
            let v = vel + 0.05 * w.rand();
            put(w, t, l, n, v);
        }
        t += len;
    }
    t
}

/// Change the sustain pedal at `beat` (up, then down again just after).
fn pedal(w: &mut W, beat: f32) {
    if beat > 0.0 {
        w.sustain(beat + 0.03, 0.0);
    }
    w.sustain(beat + 0.12, 1.0);
}

/// Lift the pedal for good (no later than the piece's end).
fn pedal_up(w: &mut W, beat: f32) {
    let b = beat.min(last_beat(w));
    w.sustain(b, 0.0);
}

/// A swung position: off-beat eighths land two thirds of the way through the beat.
fn swing(t: f32) -> f32 {
    if (t.fract() - 0.5).abs() < 1e-3 {
        t.floor() + 0.64
    } else {
        t
    }
}

/// A slow wheel move from `from` to `to` over `len` beats, in small steps.
fn wheel_ramp(w: &mut W, start: f32, len: f32, from: f32, to: f32) {
    let steps = (len / 0.125).round().max(1.0) as usize;
    for k in 0..=steps {
        let x = k as f32 / steps as f32;
        let b = (start + len * x).min(last_beat(w));
        w.wheel(b, from + (to - from) * x);
    }
}

// ---------------------------------------------------------------------------------
// Pianos

/// Broken chords in the left hand, a melody in the right, the pedal changed each chord.
fn nocturne(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(72.0);
    // (left hand eighths, right-hand melody) per half bar, in E-flat
    let halves: [([u8; 4], Tune); 8] = [
        ([39, 46, 55, 46], &[(1.5, 79), (0.5, 77)]),
        ([36, 43, 51, 43], &[(1.0, 75), (1.0, 79)]),
        ([32, 39, 48, 39], &[(1.5, 84), (0.5, 82)]),
        ([34, 41, 50, 44], &[(0.5, 80), (0.5, 79), (1.0, 77)]),
        ([43, 50, 58, 50], &[(1.5, 79), (0.5, 82)]),
        ([32, 39, 48, 39], &[(1.0, 84), (0.5, 80), (0.5, 77)]),
        ([34, 41, 50, 44], &[(1.0, 75), (1.0, 74)]),
        ([39, 46, 55, 58], &[]),
    ];
    for (k, (lh, rh)) in halves.iter().enumerate() {
        let t = k as f32 * 2.0;
        pedal(w, t);
        for (j, &n) in lh.iter().enumerate() {
            let v = 0.42 + 0.06 * (j == 0) as u8 as f32 + 0.03 * w.rand();
            put(w, t + j as f32 * 0.5, 0.5, n, v);
        }
        line(w, t, rh, true, 0.66 + 0.04 * (k % 4 == 2) as u8 as f32);
    }
    // the last chord, held
    roll(w, 14.0, 1.9, &[67, 70, 75], 0.55, 0.06);
    pedal_up(w, 15.9);
    (bpm, "a nocturne, with the pedal")
}

/// Stride: bass notes on one and three, chords on two and four, a syncopated tune.
fn ragtime(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(100.0);
    // (bass on 1, bass on 3, chord) per bar
    let lh: [(u8, u8, [u8; 3]); 4] = [(36, 43, [52, 55, 60]), (33, 40, [55, 57, 61]), (38, 33, [53, 57, 62]), (31, 38, [53, 59, 62])];
    let rh: [&[(f32, f32, u8)]; 4] = [
        &[(0.0, 0.5, 76), (0.5, 1.0, 79), (1.5, 0.5, 76), (2.0, 0.5, 75), (2.5, 1.0, 76), (3.5, 0.5, 79)],
        &[(0.0, 0.5, 81), (0.5, 1.0, 79), (1.5, 0.5, 76), (2.0, 0.5, 73), (2.5, 1.0, 76), (3.5, 0.5, 81)],
        &[(0.0, 0.5, 77), (0.5, 1.0, 81), (1.5, 0.5, 77), (2.0, 0.5, 74), (2.5, 1.0, 77), (3.5, 0.5, 74)],
        &[(0.0, 0.5, 79), (0.5, 0.5, 77), (1.0, 0.5, 74), (1.5, 0.5, 71), (2.0, 0.5, 77), (2.5, 0.5, 74), (3.0, 0.5, 71), (3.5, 0.5, 67)],
    ];
    for k in 0..4 {
        let t = k as f32 * 4.0;
        let (b1, b3, c) = lh[k];
        put(w, t, 0.45, b1, 0.72);
        hit(w, t + 1.0, 0.4, &c, 0.5);
        put(w, t + 2.0, 0.45, b3, 0.68);
        hit(w, t + 3.0, 0.4, &c, 0.5);
        for &(s, l, n) in rh[k] {
            let v = 0.68 + 0.08 * (s.fract() != 0.0) as u8 as f32 + 0.04 * w.rand();
            put(w, t + s, l * 0.9, n, v);
        }
    }
    // the ending: a C chord, then a short one on three
    hit(w, 16.0, 0.9, &[36, 48], 0.75);
    hit(w, 16.0, 0.9, &[64, 67, 72, 76], 0.72);
    hit(w, 18.0, 0.6, &[36, 48], 0.8);
    hit(w, 18.0, 0.6, &[67, 72, 76, 84], 0.8);
    (bpm, "a ragtime stride")
}

/// A slow hymn in four parts: the chords swell in, the pedal held through each.
fn hymn(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(64.0);
    let chords: [[u8; 4]; 7] = [[41, 60, 65, 69], [38, 57, 65, 69], [46, 58, 62, 70], [48, 55, 64, 67], [46, 58, 65, 74], [48, 60, 64, 72], [41, 57, 65, 69]];
    for (k, c) in chords.iter().enumerate() {
        let t = k as f32 * 2.0;
        pedal(w, t);
        let len = if k == 6 { 1.6 } else { 1.95 };
        let v = [0.5, 0.55, 0.6, 0.62, 0.66, 0.6, 0.52][k];
        hit(w, t, len, c, v);
        put(w, t, len, c[0] - 12, v - 0.08);
    }
    pedal_up(w, 13.7);
    (bpm, "a slow hymn, with the pedal")
}

/// Pop piano: eighth-note chords in the right hand over octaves in the left.
fn pop_ballad(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(84.0);
    // (right-hand chord, left-hand octave root) per bar: G, D/F#, Em, C
    let bars: [([u8; 3], u8); 4] = [([62, 67, 71], 31), ([62, 66, 69], 30), ([64, 67, 71], 28), ([64, 67, 72], 36)];
    let accent = [0.8, 0.5, 0.6, 0.62, 0.74, 0.5, 0.66, 0.55];
    // a melody note on top of some eighths
    let tops: [[u8; 8]; 4] = [[74, 0, 0, 74, 76, 0, 74, 0], [74, 0, 0, 74, 73, 0, 69, 0], [71, 0, 0, 74, 76, 0, 79, 0], [79, 0, 0, 76, 74, 0, 72, 0]];
    for (k, &(c, root)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t);
        put(w, t, 2.0, root, 0.72);
        put(w, t, 2.0, root + 12, 0.66);
        put(w, t + 2.0, 1.4, root + 12, 0.6);
        put(w, t + 3.5, 0.45, root + 19, 0.5);
        for (j, &a) in accent.iter().enumerate() {
            let v = a + 0.03 * w.rand();
            hit(w, t + j as f32 * 0.5, 0.45, &c, v);
            if tops[k][j] != 0 {
                put(w, t + j as f32 * 0.5, 0.48, tops[k][j], v + 0.12);
            }
        }
    }
    pedal(w, 16.0);
    hit(w, 16.0, 2.4, &[31, 43], 0.75);
    roll(w, 16.0, 2.4, &[62, 67, 71, 79], 0.7, 0.04);
    pedal_up(w, 18.5);
    (bpm, "pop ballad chords")
}

/// A quiet waltz-time lullaby: a bass note and a soft dyad, a simple tune high up.
fn lullaby(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(84.0);
    // (root, dyad, melody) per bar of three beats: C, Am, F, G, F, C
    let bars: [(u8, [u8; 2], Tune); 6] = [
        (48, [55, 64], &[(2.0, 76), (1.0, 79)]),
        (45, [52, 60], &[(2.0, 76), (1.0, 72)]),
        (41, [48, 57], &[(2.0, 77), (1.0, 76)]),
        (43, [50, 59], &[(2.0, 74), (1.0, 71)]),
        (41, [48, 57], &[(1.0, 72), (1.0, 74), (1.0, 76)]),
        (48, [55, 64], &[(2.4, 72)]),
    ];
    for (k, &(root, dyad, mel)) in bars.iter().enumerate() {
        let t = k as f32 * 3.0;
        pedal(w, t);
        let last = k == 5;
        put(w, t, if last { 2.4 } else { 2.9 }, root, 0.45);
        hit(w, t + 1.0, if last { 1.4 } else { 1.9 }, &dyad, 0.34);
        line(w, t, mel, true, 0.48);
    }
    pedal_up(w, 17.4);
    (bpm, "a quiet lullaby")
}

/// Sparse notes far apart, the pedal down for a bar at a time: an ambient piano.
fn ambient_piano(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(60.0);
    // (beat, length, note, velocity): D, Gmaj7, Em9, then D again
    let notes: [(f32, f32, u8, f32); 17] = [
        (0.0, 3.5, 38, 0.48), (0.5, 3.0, 57, 0.34), (1.0, 2.5, 66, 0.36), (2.0, 1.5, 76, 0.46), (3.0, 0.9, 74, 0.38),
        (4.0, 3.5, 43, 0.46), (4.5, 3.0, 62, 0.34), (5.0, 2.5, 66, 0.36), (6.0, 1.5, 74, 0.44), (7.0, 0.9, 71, 0.38),
        (8.0, 3.5, 40, 0.46), (8.5, 3.0, 59, 0.34), (9.0, 2.5, 66, 0.36), (10.0, 1.5, 79, 0.44), (11.0, 0.9, 76, 0.38),
        (12.0, 1.2, 38, 0.42), (12.2, 1.0, 69, 0.36),
    ];
    for (k, &(t, l, n, v)) in notes.iter().enumerate() {
        if k % 5 == 0 && k < 15 {
            pedal(w, t);
        }
        put(w, t, l, n, v);
    }
    pedal_up(w, 12.9);
    (bpm, "sparse notes, with the pedal")
}

// ---------------------------------------------------------------------------------
// Clav

/// Sixteenth-note funk: low single notes and chord stabs over Em7 and A7.
fn funk_clav(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(100.0);
    // (sixteenth, semitones above the root or 99 for the chord, velocity)
    let pat: [(u8, i8, f32); 12] = [
        (0, 0, 0.9), (2, 99, 0.8), (3, 3, 0.45), (5, 99, 0.7), (6, 0, 0.5), (7, 5, 0.6),
        (8, 6, 0.7), (9, 7, 0.85), (10, 99, 0.85), (12, 0, 0.6), (14, 10, 0.75), (15, 7, 0.5),
    ];
    // (root, chord) per bar: Em7, Em7, A7, A7, Em7
    let bars: [(u8, [u8; 3]); 5] = [(52, [62, 67, 71]), (52, [62, 67, 71]), (45, [61, 64, 67]), (45, [61, 64, 67]), (52, [62, 67, 71])];
    for (k, &(root, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        for &(s, step, v) in &pat {
            let at = t + s as f32 * 0.25;
            let v = v + 0.05 * w.rand();
            if step == 99 {
                hit(w, at, 0.18, &c, v);
            } else {
                put(w, at, 0.2, (root as i8 + step) as u8, v);
            }
        }
    }
    hit(w, 20.0, 0.5, &[52, 62, 67, 71], 0.9);
    (bpm, "funk sixteenths")
}

/// A two-chord vamp, Dm7 to G9, with syncopated stabs and ghost notes.
fn clav_vamp(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(108.0);
    let chords: [([u8; 3], u8); 2] = [([65, 69, 72], 50), ([65, 69, 71], 43)];
    let hits: [(f32, f32, f32); 6] = [(0.0, 0.25, 0.85), (0.75, 0.25, 0.65), (1.5, 0.45, 0.8), (2.5, 0.25, 0.7), (3.0, 0.2, 0.35), (3.25, 0.45, 0.78)];
    for k in 0..5 {
        let (c, bass) = chords[k % 2];
        let t = k as f32 * 4.0;
        put(w, t, 0.4, bass, 0.8);
        put(w, t + 2.0, 0.3, bass + 12, 0.55);
        for &(s, l, v) in &hits {
            let v = v + 0.05 * w.rand();
            hit(w, t + s, l, &c, v);
        }
    }
    hit(w, 20.0, 0.6, &[50, 65, 69, 72], 0.9);
    (bpm, "a two-chord funk vamp")
}

/// A gritty riff up the A minor scale, answered by power stabs.
fn rock_riff(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(120.0);
    let riff: [(f32, u8, f32); 8] = [(0.0, 57, 0.9), (0.5, 57, 0.5), (1.0, 60, 0.8), (1.5, 57, 0.6), (2.0, 62, 0.85), (2.5, 63, 0.6), (3.0, 64, 0.9), (3.5, 67, 0.7)];
    let stabs: [(f32, f32, [u8; 3], f32); 5] = [
        (0.0, 0.4, [57, 64, 69], 0.9), (0.75, 0.2, [57, 64, 69], 0.7), (1.5, 0.4, [55, 62, 67], 0.85), (2.5, 0.4, [60, 67, 72], 0.8), (3.0, 0.9, [62, 69, 74], 0.9),
    ];
    for k in 0..3 {
        let t = k as f32 * 8.0;
        for &(s, n, v) in &riff {
            let r = w.rand();
            put(w, t + s, 0.4, n, v + 0.04 * r);
        }
        for &(s, l, c, v) in &stabs {
            hit(w, t + 4.0 + s, l, &c, v);
        }
    }
    hit(w, 24.0, 0.8, &[45, 57, 64, 69], 0.95);
    (bpm, "a rock riff")
}

/// Ninth chords held a beat or two, so the stepping wah can be heard on them.
fn held_funk(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(96.0);
    let chords: [([u8; 4], u8); 2] = [([63, 67, 70, 74], 48), ([63, 67, 69, 72], 41)];
    for k in 0..5 {
        let (c, bass) = chords[k % 2];
        let t = k as f32 * 4.0;
        put(w, t, 0.5, bass, 0.75);
        if k == 4 {
            hit(w, t, 2.2, &c, 0.8);
            break;
        }
        hit(w, t, 1.4, &c, 0.8);
        hit(w, t + 1.75, 0.5, &c, 0.6);
        hit(w, t + 2.5, 1.3, &c, 0.75);
    }
    (bpm, "held ninth chords")
}

// ---------------------------------------------------------------------------------
// Harpsichord

/// Two voices in imitation, in D minor, ending on a major chord.
fn invention(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(84.0);
    // (beats, note) for each hand, one bar at a time
    let right: [&[(f32, u8)]; 4] = [
        &[(0.25, 74), (0.25, 73), (0.25, 74), (0.25, 76), (0.25, 77), (0.25, 76), (0.25, 77), (0.25, 79), (0.5, 81), (0.5, 77), (0.5, 74), (0.5, 81)],
        &[(0.25, 79), (0.25, 78), (0.25, 79), (0.25, 81), (0.25, 82), (0.25, 81), (0.25, 82), (0.25, 84), (0.5, 86), (0.5, 82), (0.5, 79), (0.5, 86)],
        &[(0.25, 82), (0.25, 81), (0.25, 79), (0.25, 77), (0.25, 76), (0.25, 77), (0.25, 79), (0.25, 76), (0.5, 73), (0.5, 69), (0.5, 76), (0.5, 73)],
        &[(0.25, 74), (0.25, 76), (0.25, 77), (0.25, 74), (0.25, 79), (0.25, 77), (0.25, 76), (0.25, 74), (0.25, 73), (0.25, 74), (0.25, 76), (0.25, 73), (1.0, 69)],
    ];
    let left: [&[(f32, u8)]; 4] = [
        &[(1.0, 50), (1.0, 45), (0.25, 62), (0.25, 61), (0.25, 62), (0.25, 64), (0.25, 65), (0.25, 64), (0.25, 65), (0.25, 67)],
        &[(1.0, 55), (1.0, 50), (0.25, 67), (0.25, 66), (0.25, 67), (0.25, 69), (0.25, 70), (0.25, 69), (0.25, 70), (0.25, 72)],
        &[(0.5, 57), (0.5, 61), (0.5, 64), (0.5, 57), (0.25, 58), (0.25, 57), (0.25, 55), (0.25, 53), (0.25, 52), (0.25, 53), (0.25, 55), (0.25, 52)],
        &[(0.5, 50), (0.5, 53), (0.5, 55), (0.5, 58), (0.5, 57), (0.5, 52), (0.5, 45), (0.5, 57)],
    ];
    for k in 0..4 {
        let t = k as f32 * 4.0;
        line(w, t, right[k], false, 0.72);
        line(w, t, left[k], false, 0.64);
    }
    roll(w, 16.0, 2.4, &[38, 50, 66, 69, 74], 0.78, 0.05);
    (bpm, "a two-part invention")
}

/// A slow dance in three with the weight on beat two, the chords spread like a player's.
fn sarabande(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(66.0);
    // (bass on 1, bass on 2, chord on 1, chord on 2, a note on the "and" of 2), A minor
    let bars: [SarabandeBar; 3] = [
        (45, 52, [64, 69, 72], [64, 69, 76], 74),
        (41, 50, [65, 69, 72], [62, 65, 71], 69),
        (38, 40, [65, 69, 74], [64, 68, 71], 74),
    ];
    for (k, &(b1, b2, c1, c2, pass)) in bars.iter().enumerate() {
        let t = k as f32 * 3.0;
        put(w, t, 0.95, b1, 0.68);
        put(w, t + 1.0, 1.9, b2, 0.62);
        roll(w, t, 0.95, &c1, 0.66, 0.04);
        roll(w, t + 1.0, 1.45, &c2, 0.74, 0.06);
        put(w, t + 2.5, 0.45, pass, 0.6);
    }
    // a second time round, the last bar to the close
    let t = 9.0;
    put(w, t, 0.95, 45, 0.66);
    roll(w, t, 0.95, &[64, 69, 72], 0.62, 0.04);
    put(w, t + 1.0, 1.9, 40, 0.62);
    roll(w, t + 1.0, 1.45, &[62, 68, 71], 0.7, 0.06);
    put(w, t + 2.5, 0.45, 74, 0.6);
    roll(w, 12.0, 2.2, &[33, 45, 64, 69, 72], 0.74, 0.07);
    (bpm, "a sarabande")
}

/// Pop-record harpsichord: broken chords in eighths over a falling bass.
fn baroque_pop(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(112.0);
    // (chord low to high, bass) per half bar: C G/B Am Am/G F C/E Dm G C G
    let halves: [([u8; 3], u8); 10] = [
        ([64, 67, 72], 48), ([62, 67, 71], 47), ([64, 69, 72], 45), ([64, 69, 72], 43), ([65, 69, 72], 41),
        ([64, 67, 72], 40), ([65, 69, 74], 38), ([62, 67, 71], 43), ([64, 67, 72], 48), ([62, 67, 71], 43),
    ];
    for (k, &(c, bass)) in halves.iter().enumerate() {
        let t = k as f32 * 2.0;
        put(w, t, 0.95, bass, 0.7);
        put(w, t + 1.0, 0.95, bass + 12, 0.55);
        hit(w, t, 0.45, &c, 0.72);
        put(w, t + 0.5, 0.45, c[2], 0.55);
        put(w, t + 1.0, 0.45, c[1], 0.6);
        put(w, t + 1.5, 0.45, c[2], 0.55);
    }
    roll(w, 20.0, 2.0, &[36, 48, 60, 64, 67, 72], 0.78, 0.04);
    (bpm, "baroque pop")
}

/// A minuet in G: a tune in the right hand, quarter notes in the left.
fn minuet(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(132.0);
    let tune: [&[(f32, u8)]; 8] = [
        &[(1.0, 71), (1.0, 74), (0.5, 79), (0.5, 78)],
        &[(1.0, 76), (0.5, 72), (0.5, 74), (1.0, 76)],
        &[(1.0, 78), (0.5, 74), (0.5, 72), (1.0, 69)],
        &[(2.0, 71), (1.0, 67)],
        &[(1.0, 71), (0.5, 76), (0.5, 79), (1.0, 79)],
        &[(1.0, 76), (0.5, 72), (0.5, 76), (1.0, 81)],
        &[(1.0, 78), (0.5, 76), (0.5, 74), (0.5, 72), (0.5, 69)],
        &[(2.5, 67)],
    ];
    let bass: [[u8; 3]; 8] = [[43, 47, 50], [48, 52, 48], [50, 54, 48], [43, 50, 43], [40, 47, 52], [45, 48, 52], [50, 54, 48], [43, 0, 0]];
    for k in 0..8 {
        let t = k as f32 * 3.0;
        line(w, t, tune[k], false, 0.7 + 0.04 * (k % 2 == 0) as u8 as f32);
        for (j, &b) in bass[k].iter().enumerate() {
            if b != 0 {
                let l = if k == 7 { 2.4 } else { 0.85 };
                put(w, t + j as f32, l, b, if j == 0 { 0.66 } else { 0.52 });
            }
        }
    }
    (bpm, "a minuet")
}

// ---------------------------------------------------------------------------------
// Bass lines

/// A boogie-woogie left hand: up the chord and back in shuffled eighths.
fn boogie(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(132.0);
    let shape = [0u8, 4, 7, 9, 10, 9, 7, 4];
    let roots = [36u8, 36, 41, 41, 36, 43];
    for (k, &r) in roots.iter().enumerate() {
        let t = k as f32 * 4.0;
        for (j, &s) in shape.iter().enumerate() {
            let at = swing(t + j as f32 * 0.5);
            let v = if j % 2 == 0 { 0.82 } else { 0.62 } + 0.04 * w.rand();
            put(w, at, 0.42, r + s, v);
        }
    }
    hit(w, 24.0, 1.4, &[24, 36], 0.9);
    (bpm, "a boogie-woogie left hand")
}

/// A clipped funk line: root, octave, passing notes and ghost notes.
fn funk_bass(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(100.0);
    let bar: [(f32, f32, i8, f32); 9] = [
        (0.0, 0.4, 0, 0.95), (0.75, 0.15, 0, 0.5), (1.0, 0.2, 12, 0.8), (1.5, 0.4, 3, 0.75), (2.0, 0.2, 5, 0.8),
        (2.5, 0.2, 6, 0.6), (2.75, 0.4, 7, 0.85), (3.5, 0.2, 10, 0.7), (3.75, 0.2, 12, 0.6),
    ];
    let roots = [40u8, 40, 45, 40, 40];
    for (k, &root) in roots.iter().enumerate() {
        let t = k as f32 * 4.0;
        let last = k + 1 == roots.len();
        for &(s, l, step, v) in &bar {
            if last && s > 2.0 {
                break;
            }
            let r = w.rand();
            put(w, t + s, l, (root as i8 + step) as u8, v + 0.04 * r);
        }
    }
    put(w, 19.0, 0.8, 40, 0.9);
    (bpm, "a funk bass line")
}

/// A baroque continuo: a walking bass in eighths with quiet chords above.
fn continuo(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(88.0);
    let bass: [[u8; 8]; 3] = [[50, 57, 53, 57, 48, 57, 52, 57], [46, 53, 50, 53, 45, 52, 49, 52], [43, 50, 46, 50, 45, 57, 45, 33]];
    let chords: [[[u8; 3]; 2]; 3] = [[[62, 65, 69], [64, 67, 72]], [[62, 65, 70], [61, 64, 69]], [[62, 67, 70], [61, 64, 69]]];
    for k in 0..3 {
        let t = k as f32 * 4.0;
        for (j, &n) in bass[k].iter().enumerate() {
            let v = if j % 2 == 0 { 0.8 } else { 0.6 } + 0.04 * w.rand();
            put(w, t + j as f32 * 0.5, 0.45, n, v);
        }
        hit(w, t, 1.8, &chords[k][0], 0.45);
        hit(w, t + 2.0, 1.8, &chords[k][1], 0.45);
    }
    // once more down the scale, then the close on D major
    let run: [u8; 8] = [50, 48, 46, 45, 43, 45, 46, 45];
    for (j, &n) in run.iter().enumerate() {
        let r = w.rand();
        put(w, 12.0 + j as f32 * 0.5, 0.45, n, 0.75 + 0.04 * r);
    }
    hit(w, 12.0, 1.8, &[62, 65, 69], 0.45);
    hit(w, 14.0, 1.8, &[61, 64, 69], 0.45);
    hit(w, 16.0, 2.4, &[38, 50], 0.82);
    hit(w, 16.0, 2.4, &[62, 66, 69], 0.55);
    (bpm, "a continuo bass line")
}

// ---------------------------------------------------------------------------------
// Plucks and arpeggios

/// Muted sixteenths in D minor, with ghost notes: a funk rhythm part.
fn muted_funk(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(104.0);
    let a: [(u8, u8, f32); 13] = [
        (0, 62, 0.9), (1, 62, 0.35), (2, 65, 0.7), (3, 62, 0.35), (4, 67, 0.8), (6, 65, 0.6), (7, 62, 0.4),
        (8, 69, 0.85), (9, 69, 0.35), (10, 67, 0.6), (11, 65, 0.5), (12, 62, 0.8), (14, 60, 0.65),
    ];
    let b: [(u8, u8, f32); 4] = [(12, 72, 0.85), (13, 69, 0.5), (14, 67, 0.65), (15, 65, 0.45)];
    for k in 0..5 {
        let t = k as f32 * 4.0;
        let shift = if k == 2 { 5 } else { 0 };
        for &(s, n, v) in &a {
            if k % 2 == 1 && s >= 12 {
                continue;
            }
            let r = w.rand();
            put(w, t + s as f32 * 0.25, 0.2, n + shift, v + 0.04 * r);
        }
        if k % 2 == 1 {
            for &(s, n, v) in &b {
                put(w, t + s as f32 * 0.25, 0.2, n, v);
            }
        }
    }
    hit(w, 20.0, 0.3, &[62, 69], 0.9);
    (bpm, "muted funk sixteenths")
}

/// A bourrée in E minor, every note short and dry, the bass in quarters.
fn bourree(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(120.0);
    let tune: [&[(f32, u8)]; 6] = [
        &[(1.0, 76), (0.5, 78), (0.5, 79), (1.0, 78), (1.0, 76)],
        &[(1.0, 75), (0.5, 76), (0.5, 78), (1.0, 71), (1.0, 0)],
        &[(1.0, 79), (0.5, 78), (0.5, 76), (1.0, 83), (1.0, 79)],
        &[(1.0, 81), (0.5, 79), (0.5, 78), (1.0, 76), (1.0, 72)],
        &[(1.0, 71), (0.5, 72), (0.5, 75), (1.0, 78), (1.0, 75)],
        &[(2.0, 76)],
    ];
    let bass: [[u8; 4]; 6] = [[52, 47, 52, 47], [47, 42, 47, 51], [52, 47, 55, 52], [45, 52, 48, 45], [47, 42, 51, 47], [40, 0, 0, 0]];
    for k in 0..6 {
        let t = k as f32 * 4.0;
        // staccato: each note under half its value
        let mut at = t;
        for &(l, n) in tune[k] {
            if n != 0 {
                let len = if k == 5 { 1.6 } else { (l * 0.45).max(0.2) };
                let r = w.rand();
                put(w, at, len, n, 0.72 + 0.06 * (at.fract() == 0.0) as u8 as f32 + 0.04 * r);
            }
            at += l;
        }
        for (j, &b) in bass[k].iter().enumerate() {
            if b != 0 {
                put(w, t + j as f32, if k == 5 { 1.6 } else { 0.4 }, b, if j % 2 == 0 { 0.7 } else { 0.55 });
            }
        }
    }
    (bpm, "a staccato bourrée")
}

/// Broken chords rolling up and back down two octaves, under the pedal.
fn rolling_arp(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(84.0);
    let bars: [[u8; 8]; 4] = [[45, 52, 57, 60, 64, 69, 64, 60], [41, 48, 53, 57, 60, 65, 60, 57], [48, 55, 60, 64, 67, 72, 67, 64], [43, 50, 55, 59, 62, 67, 62, 59]];
    for (k, b) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t);
        for (j, &n) in b.iter().enumerate() {
            let v = 0.5 + 0.12 * (j == 0) as u8 as f32 + 0.06 * (j == 5) as u8 as f32 + 0.03 * w.rand();
            put(w, t + j as f32 * 0.5, 0.48, n, v);
        }
    }
    pedal(w, 16.0);
    roll(w, 16.0, 1.6, &[45, 57, 64, 69, 72], 0.6, 0.12);
    pedal_up(w, 17.8);
    (bpm, "rolling arpeggios, with the pedal")
}

/// A lute-style prelude: a bass note, then the chord picked string by string.
fn lute_prelude(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(88.0);
    // (bass, three upper strings) per bar: Dm, C, Bb, A
    let bars: [(u8, [u8; 3]); 4] = [(50, [57, 62, 65]), (48, [55, 60, 64]), (46, [53, 58, 62]), (45, [52, 57, 61])];
    let order = [0usize, 1, 2, 1, 0, 1, 2];
    for (k, &(bass, up)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        put(w, t, 3.9, bass, 0.75);
        for (j, &o) in order.iter().enumerate() {
            let at = t + 0.5 * (j + 1) as f32;
            let r = w.rand();
            put(w, at, 1.0, up[o], 0.58 + 0.08 * (o == 2) as u8 as f32 + 0.04 * r);
        }
    }
    roll(w, 16.0, 2.2, &[38, 50, 57, 62, 65], 0.72, 0.1);
    (bpm, "a lute prelude")
}

// ---------------------------------------------------------------------------------
// Solo lines

/// Blues phrases with rests between, one note at a time, a scoop into the long notes.
fn wah_lead(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(96.0);
    let phrases: [&[(f32, u8)]; 4] = [
        &[(0.5, 64), (0.5, 67), (1.0, 69), (0.5, 67), (0.5, 64), (1.0, 0)],
        &[(0.25, 69), (0.25, 70), (0.5, 71), (1.0, 74), (0.5, 71), (0.5, 69), (1.0, 67), (1.0, 0)],
        &[(0.5, 76), (0.5, 76), (0.5, 74), (0.5, 71), (1.0, 74), (0.5, 71), (0.5, 69), (1.5, 64), (0.5, 0)],
        &[(0.5, 67), (0.5, 69), (0.5, 67), (0.5, 64), (0.5, 62), (0.5, 64), (2.0, 64)],
    ];
    let mut t = 0.0;
    for p in phrases {
        t = line(w, t, p, false, 0.8);
    }
    // scoops up into the long notes
    for at in [5.0, 13.0, 18.0] {
        w.bend(at, 0.3, -0.4, 0.0);
    }
    (bpm, "a talking blues line")
}

/// A pastoral flute solo in G, legato, with one breath in the middle.
fn pastoral(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(90.0);
    let tune: [(f32, u8); 25] = [
        (1.0, 74), (0.5, 76), (0.5, 79), (2.0, 81),
        (0.5, 83), (0.5, 81), (0.5, 79), (0.5, 76), (1.5, 74), (0.5, 0),
        (1.0, 72), (0.5, 76), (0.5, 79), (1.0, 84), (0.5, 83), (0.5, 81),
        (1.5, 79), (0.25, 81), (0.25, 79), (1.0, 78), (1.0, 74),
        (0.5, 76), (0.5, 78), (2.6, 79), (0.4, 0),
    ];
    line(w, 0.0, &tune, true, 0.72);
    (bpm, "a pastoral solo, legato")
}

/// A slow lament in D minor, legato, low in the instrument.
fn lament(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(66.0);
    let tune: [(f32, u8); 15] = [
        (1.5, 69), (0.5, 70), (1.0, 69), (1.0, 65),
        (1.0, 67), (0.5, 69), (0.5, 67), (1.5, 65), (0.5, 64),
        (1.5, 70), (0.5, 69), (1.0, 67), (0.5, 64), (0.5, 61),
        (2.3, 62),
    ];
    line(w, 0.0, &tune, true, 0.7);
    (bpm, "a slow lament, legato")
}

/// A folk tune on A minor's pentatonic notes, every note blown anew.
fn folk_tune(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(100.0);
    let bars: [&[(f32, u8)]; 5] = [
        &[(0.75, 76), (0.25, 74), (0.5, 72), (0.5, 69), (1.0, 72), (1.0, 76)],
        &[(0.75, 79), (0.25, 76), (0.5, 74), (0.5, 72), (1.0, 74), (1.0, 0)],
        &[(0.75, 76), (0.25, 79), (0.5, 81), (0.5, 79), (1.0, 76), (0.5, 74), (0.5, 72)],
        &[(0.75, 79), (0.25, 81), (0.5, 84), (0.5, 81), (1.0, 79), (0.5, 76), (0.5, 74)],
        &[(1.0, 69), (0.5, 72), (0.5, 74), (2.0, 69)],
    ];
    let mut t = 0.0;
    for b in bars {
        t = line(w, t, b, false, 0.75);
    }
    (bpm, "a folk tune")
}

/// Long breathy notes with silences between, scooped up into and falling off.
fn breathing_phrase(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(66.0);
    // written an octave up: the preset plays an octave down
    let tune: [(f32, u8); 9] = [(3.0, 74), (1.0, 0), (1.5, 77), (0.5, 79), (3.0, 81), (1.0, 0), (1.0, 79), (0.5, 77), (2.5, 74)];
    w.bend(0.0, 0.5, -0.4, 0.0);
    w.bend(6.0, 0.6, -0.3, 0.0);
    line(w, 0.0, &tune, true, 0.7);
    // a fall off the last note, then the bend back
    w.bend(13.2, 0.6, 0.0, -0.35);
    w.bend(14.0, 0.01, 0.0, 0.0);
    (bpm, "a slow, breathing phrase")
}

/// A swung jazz line on the F blues, blown hard.
fn jazz_flute(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(132.0);
    let phrases: [&[(f32, u8)]; 7] = [
        &[(0.5, 72), (0.5, 75), (0.5, 77), (0.5, 80), (1.0, 77), (0.5, 75), (0.5, 72)],
        &[(1.5, 77), (0.5, 0)],
        &[(0.5, 84), (0.5, 82), (0.5, 80), (0.5, 82), (0.5, 84), (0.5, 87), (1.0, 84)],
        &[(0.5, 82), (0.5, 80), (0.5, 77), (0.5, 75), (1.0, 77), (1.0, 0)],
        &[(0.5, 72), (0.5, 74), (0.5, 75), (0.5, 76), (0.5, 77), (0.5, 80), (0.5, 79), (0.5, 77)],
        &[(0.5, 80), (0.5, 82), (1.0, 84), (0.5, 82), (0.5, 80), (1.0, 77)],
        &[(0.5, 75), (0.5, 72), (2.5, 77)],
    ];
    let mut t = 0.0;
    for p in phrases {
        for &(l, n) in p.iter() {
            if n != 0 {
                let at = swing(t);
                let end = swing(t + l);
                let v = 0.72 + 0.1 * (at.fract() > 0.1) as u8 as f32 + 0.05 * w.rand();
                put(w, at, (end - at) * 0.9, n, v);
            }
            t += l;
        }
    }
    (bpm, "a swung jazz line")
}

/// A singing violin line in A minor, with a quick run up to the top.
fn violin_solo(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(72.0);
    let tune: [(f32, u8); 19] = [
        (1.0, 76), (0.5, 81), (0.5, 83), (2.0, 84),
        (0.5, 83), (0.5, 81), (0.5, 79), (0.5, 77), (2.0, 76),
        (0.25, 77), (0.25, 79), (0.25, 81), (0.25, 83), (1.0, 84), (1.0, 83), (1.0, 81),
        (1.5, 80), (0.5, 83), (1.9, 81),
    ];
    line(w, 0.0, &tune, true, 0.72);
    (bpm, "a singing solo, legato")
}

/// A cello line in D minor whose bow swells with the wheel.
fn cello_solo(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(66.0);
    let tune: [(f32, u8); 11] = [(2.0, 50), (1.0, 57), (1.0, 58), (1.5, 57), (0.5, 55), (2.0, 53), (1.0, 55), (1.0, 57), (1.0, 62), (1.0, 61), (2.2, 62)];
    w.wheel(0.0, 0.0);
    // a swell on each phrase
    wheel_ramp(w, 0.0, 2.0, 0.0, 0.6);
    wheel_ramp(w, 2.0, 2.0, 0.6, 0.2);
    wheel_ramp(w, 4.0, 2.0, 0.2, 0.7);
    wheel_ramp(w, 6.0, 2.0, 0.7, 0.3);
    wheel_ramp(w, 8.0, 3.0, 0.3, 0.8);
    wheel_ramp(w, 11.0, 2.2, 0.8, 0.0);
    line(w, 0.0, &tune, true, 0.7);
    (bpm, "a cello line with swells")
}

// ---------------------------------------------------------------------------------
// Ensembles

/// A four-part chorale in D, each voice moving on its own, legato.
fn chorale(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(72.0);
    let voices: [&[(f32, u8)]; 4] = [
        &[(2.0, 74), (2.0, 76), (1.0, 74), (1.0, 73), (2.0, 71), (1.0, 71), (1.0, 74), (2.0, 73), (2.4, 74)],
        &[(2.0, 66), (2.0, 64), (2.0, 66), (2.0, 67), (2.0, 67), (1.0, 67), (1.0, 64), (2.4, 66)],
        &[(2.0, 57), (2.0, 57), (1.0, 59), (1.0, 57), (2.0, 59), (2.0, 59), (2.0, 57), (2.4, 57)],
        &[(2.0, 50), (2.0, 49), (2.0, 47), (1.0, 43), (1.0, 42), (2.0, 40), (2.0, 45), (2.4, 38)],
    ];
    for (k, v) in voices.iter().enumerate() {
        line(w, 0.0, v, true, [0.66, 0.58, 0.56, 0.62][k]);
    }
    (bpm, "a four-part chorale")
}

/// A brass section: short stabs, then held chords that swell, in B-flat.
fn brass(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(104.0);
    const BB: [u8; 4] = [53, 58, 62, 65];
    const EB: [u8; 4] = [55, 58, 63, 67];
    const F: [u8; 4] = [53, 57, 60, 65];
    const GM: [u8; 4] = [55, 58, 62, 67];
    // (beat, length, chord, bass, velocity)
    let hits: [(f32, f32, [u8; 4], u8, f32); 13] = [
        (0.0, 0.4, BB, 46, 0.9), (0.75, 0.4, BB, 46, 0.7), (1.5, 2.3, EB, 39, 0.6),
        (4.0, 0.4, F, 41, 0.9), (4.75, 0.4, F, 41, 0.7), (5.5, 2.3, GM, 43, 0.62),
        (8.0, 1.9, EB, 39, 0.75), (10.0, 1.9, F, 41, 0.85),
        (12.0, 0.4, GM, 43, 0.85), (12.5, 0.4, GM, 43, 0.6), (13.0, 0.4, F, 41, 0.8), (13.5, 0.4, EB, 39, 0.75), (14.0, 1.9, F, 41, 0.9),
    ];
    for &(t, l, c, bass, v) in &hits {
        hit(w, t, l, &c, v);
        put(w, t, l, bass, v - 0.05);
    }
    hit(w, 16.0, 2.6, &[58, 62, 65, 70], 0.95);
    put(w, 16.0, 2.6, 46, 0.9);
    (bpm, "brass stabs and swells")
}

// ---------------------------------------------------------------------------------
// Vibes

/// A jazz ballad: rootless voicings under a slow melody, ii–V–I in F.
fn vibes_ballad(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(72.0);
    // (voicing, melody) per half bar: Gm9 C13 Fmaj9 D7b9 Gm9 C13 Fmaj9
    let halves: [([u8; 4], Tune); 7] = [
        ([58, 62, 65, 69], &[(1.0, 74), (0.5, 77), (0.5, 76)]),
        ([58, 62, 64, 69], &[(1.5, 81), (0.5, 79)]),
        ([57, 60, 64, 67], &[(1.0, 76), (1.0, 72)]),
        ([60, 63, 66, 69], &[(1.5, 75), (0.5, 74)]),
        ([58, 62, 65, 69], &[(1.0, 77), (0.5, 74), (0.5, 70)]),
        ([58, 62, 64, 69], &[(1.0, 69), (1.0, 76)]),
        ([57, 60, 64, 67], &[(2.4, 76)]),
    ];
    for (k, (c, mel)) in halves.iter().enumerate() {
        let t = k as f32 * 2.0;
        roll(w, t, 1.9, c, 0.3, 0.02);
        line(w, t, mel, false, 0.8);
    }
    (bpm, "a jazz ballad")
}

/// A bebop line in swung eighths over ii–V–I in B-flat, with comping hits.
fn bebop(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(144.0);
    const CM7: [u8; 3] = [58, 63, 67];
    const F7: [u8; 3] = [57, 63, 67];
    const BBMAJ7: [u8; 3] = [57, 62, 65];
    const G7: [u8; 3] = [59, 65, 68];
    let bars: [([u8; 8], [[u8; 3]; 2]); 7] = [
        ([72, 75, 79, 82, 81, 79, 77, 75], [CM7, F7]),
        ([74, 77, 81, 79, 77, 74, 70, 72], [BBMAJ7, BBMAJ7]),
        ([75, 74, 72, 70, 69, 70, 72, 75], [CM7, F7]),
        ([74, 77, 81, 79, 80, 77, 74, 71], [BBMAJ7, G7]),
        ([72, 75, 79, 77, 76, 75, 72, 69], [CM7, F7]),
        ([74, 77, 81, 84, 83, 80, 77, 74], [BBMAJ7, G7]),
        ([75, 79, 77, 75, 74, 72, 69, 65], [CM7, F7]),
    ];
    for (k, (notes, comp)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        for (j, &n) in notes.iter().enumerate() {
            let at = swing(t + j as f32 * 0.5);
            let v = 0.62 + 0.14 * (j % 2 == 1) as u8 as f32 + 0.05 * w.rand();
            put(w, at, 0.3, n, v);
        }
        // comping: on the "and" of two, and on four
        hit(w, swing(t + 1.5), 0.4, &comp[0], 0.3);
        hit(w, t + 3.0, 0.4, &comp[1], 0.28);
    }
    put(w, 28.0, 1.2, 70, 0.8);
    hit(w, 28.0, 1.2, &[58, 62, 65, 69], 0.55);
    (bpm, "a bebop line")
}

/// Four-mallet chords left to ring, so each note's pulse can be heard.
fn four_mallets(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(60.0);
    let chords: [&[u8]; 5] = [&[54, 57, 61, 64], &[59, 62, 66, 69], &[55, 59, 62, 66], &[55, 59, 61, 66], &[54, 57, 61, 64, 69]];
    for (k, c) in chords.iter().enumerate() {
        let t = k as f32 * 2.5;
        let v = [0.55, 0.62, 0.58, 0.64, 0.6][k];
        roll(w, t, 2.4, c, v, 0.03);
    }
    (bpm, "slow four-mallet chords")
}

/// Bossa nova: chords in the bossa rhythm, a slow melody on top.
fn bossa(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(132.0);
    use crate::showcase::chords::{AM9, CMAJ9, DM9, G13};
    let prog = [DM9, G13, CMAJ9, AM9, DM9, G13, CMAJ9];
    let mel: [&[(f32, u8)]; 7] = [
        &[(3.0, 76), (1.0, 74)],
        &[(2.0, 77), (2.0, 76)],
        &[(3.0, 74), (1.0, 71)],
        &[(4.0, 72)],
        &[(1.5, 77), (0.5, 76), (2.0, 74)],
        &[(2.0, 76), (2.0, 77)],
        &[(3.0, 79)],
    ];
    for (k, c) in prog.iter().enumerate() {
        let t = k as f32 * 4.0;
        let hits: &[f32] = if k == 6 { &[0.0] } else if k % 2 == 0 { &[0.0, 1.5, 3.0] } else { &[1.0, 2.5] };
        for &s in hits {
            let l = if k == 6 { 3.0 } else { 0.9 };
            let r = w.rand();
            hit(w, t + s, l, c, 0.32 + 0.04 * r);
        }
        line(w, t, mel[k], true, 0.8);
    }
    (bpm, "a bossa nova")
}

/// A music-box waltz: a bass note, a soft dyad and a tune.
fn music_box(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(112.0);
    // (bass, dyad, tune) per bar, F major
    let bars: [(u8, [u8; 2], Tune); 8] = [
        (41, [57, 60], &[(1.0, 69), (1.0, 72), (1.0, 77)]),
        (48, [58, 64], &[(2.0, 76), (1.0, 72)]),
        (50, [57, 62], &[(1.0, 74), (0.5, 72), (0.5, 74), (1.0, 77)]),
        (48, [55, 64], &[(3.0, 72)]),
        (46, [58, 62], &[(1.0, 74), (1.0, 70), (1.0, 74)]),
        (48, [57, 60], &[(1.0, 72), (1.0, 69), (1.0, 72)]),
        (48, [58, 64], &[(1.0, 70), (1.0, 67), (1.0, 64)]),
        (41, [57, 60], &[(1.8, 65)]),
    ];
    for (k, &(bass, dyad, tune)) in bars.iter().enumerate() {
        let t = k as f32 * 3.0;
        let last = k == 7;
        put(w, t, if last { 1.8 } else { 0.9 }, bass, 0.55);
        if last {
            hit(w, t, 1.8, &dyad, 0.45);
        } else {
            hit(w, t + 1.0, 0.8, &dyad, 0.42);
            hit(w, t + 2.0, 0.8, &dyad, 0.38);
        }
        line(w, t, tune, false, 0.7);
    }
    (bpm, "a music-box waltz")
}
