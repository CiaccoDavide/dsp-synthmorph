//! Showcase table, group 7: Just, Cicada, Corona, Ivory, Walnut. Each factory preset of these engines
//! (as the preset menu groups them, by first part) with its role, the role's piece and
//! a transpose in semitones. Pieces 0..=2 are the shared ones in `showcase/mod.rs`;
//! 3 and up are this group's own, written in [`extra`].

use crate::showcase::Role::{self, *};
use crate::showcase::{Row, W};

pub static ENTRIES: &[Row] = &[
    // Just: chords held long enough to settle into pure ratios
    ("Pure Choir", Strings, 3, 0),   // a four-part hymn, common tones tied
    ("Still Organ", Organ, 1, 0),    // held chords: each goes still at once
    ("Slow Settle", Pad, 3, 0),      // the comma pump, held tones sliding
    ("Blue Seventh", Strings, 4, 0), // barbershop sevenths at 7/4
    ("Fifths Drone", Drone, 0, 0),   // the drone is in A, the preset's key
    ("Pure Strings", Strings, 5, 0), // swells with the mod wheel
    ("Clear Keys", Keys, 0, 0),
    ("Calm Brass", Strings, 6, 0), // a slow blues: 7-limit dominant sevenths
    ("Temper Sway", Pad, 4, 0),    // chords held through a whole sway
    ("Warm Ratios", Pad, 6, 0),    // in C, its fixed key, with a 7/4 seventh
    // Cicada
    ("Summer Field", Texture, 0, 24),
    ("Night Cricket", Texture, 3, 0), // crickets calling high up
    ("Tick Tock", Arp, 1, 0),
    ("Rattle Bass", Bass, 1, 12),     // long notes, so the buckles rattle
    ("Cicada Choir", Pad, 0, 12),
    ("Seed Pod", Percussion, 3, 0),   // tuned knocks in a pentatonic
    ("Hornet Lead", Lead, 0, 0),
    ("Meadow Night", Drone, 1, 24),
    ("Wing Organ", Organ, 0, 0),
    ("Chirp Pulse", Pad, 2, 0),
    // Corona: one key is a whole stack, so its pieces hold few notes
    ("Morning Field", Drone, 3, 0),
    ("Cluster Hum", Drone, 1, 0),
    ("Copper Sky", Drone, 2, 12),
    ("Shortwave", Texture, 4, 0),
    ("Low Siren", Texture, 5, 0), // few, long, low notes: each wail is 2.5 s
    ("Sun Lead", Lead, 2, 0),
    ("Grit Bass", Bass, 0, 0),
    ("Dusk Chord", Pad, 5, 0), // one key a minor-seventh chord
    ("Static Ticks", Percussion, 0, 12),
    ("Wire Lead", Lead, 0, 0),
    ("Flare Pluck", Arp, 0, 0), // mono: one note at a time
    // Ivory: two hands and the pedal, a different piece for each piano
    ("Concert Stage", Keys, 4, 0),
    ("Recital Hall", Keys, 0, 0),
    ("Studio Close", Keys, 5, 0),
    ("Parlour Grand", Keys, 2, 0),
    ("Home Upright", Keys, 6, 0),
    ("Felt Night", Keys, 3, 0),
    ("Saloon Upright", Keys, 7, 0),
    ("Thunder Grand", Keys, 8, 0),
    ("Far Hall", Keys, 9, 0),
    ("Even Grand", Keys, 10, 0),
    ("Club Parlour", Keys, 1, 0),
    // Walnut
    ("Walnut Bass", Bass, 0, 0),
    ("Thumb Funk", Bass, 2, 0),
    ("Singing Lead", Lead, 2, 0),
    ("Brass Section", Strings, 0, 0),
    ("Breathing Poly", Pad, 0, 0),
    ("Overdriven Organ", Organ, 2, 0),
    ("Round Sub", SubBass, 0, 0),
    ("Poly Pluck", Pluck, 0, 0),
    ("Ladder Ping", Pluck, 2, 0),
    ("Old Strings", Strings, 1, 0),
    ("Parallel Fifths", Lead, 1, 0),
];

/// This group's own pieces: `variant` 3 and up of a role. Write ~13.5 s of music into `w`
/// (channel 1; [`W::bpm`] first) and return the tempo and the caption's style words
/// ("a slow waltz · 84 BPM"); `None` falls back to the shared piece `variant % 3`.
pub fn extra(w: &mut W, role: Role, variant: u8) -> Option<(f32, String)> {
    let bpm = match (role, variant) {
        (Strings, 3) => return Some(hymn(w)),
        (Strings, 4) => return Some(barbershop(w)),
        (Strings, 5) => return Some(wheel_swells(w)),
        (Strings, 6) => return Some(brass_blues(w)),
        (Pad, 3) => return Some(comma_pump(w)),
        (Pad, 4) => return Some(long_chords(w)),
        (Pad, 5) => return Some(one_key_chords(w)),
        (Pad, 6) => return Some(harmonic_seventh(w)),
        (Drone, 3) => return Some(entering_voices(w)),
        (Texture, 3) => return Some(crickets(w)),
        (Texture, 4) => return Some(beep_streams(w)),
        (Texture, 5) => return Some(slow_sirens(w)),
        (Percussion, 3) => return Some(knocks(w)),
        (Keys, 3) => nocturne(w),
        (Keys, 4) => prelude(w),
        (Keys, 5) => jazz_voicings(w),
        (Keys, 6) => pop_progression(w),
        (Keys, 7) => stride(w),
        (Keys, 8) => thunder(w),
        (Keys, 9) => far_arpeggios(w),
        (Keys, 10) => chorale(w),
        _ => return None,
    };
    let name = match variant {
        3 => "a nocturne, soft, half pedal",
        4 => "a prelude in broken chords",
        5 => "rootless jazz voicings",
        6 => "a pop progression, pulsing chords",
        7 => "a ragtime stride",
        8 => "low octaves, fortissimo",
        9 => "slow arpeggios under the pedal",
        _ => "a chorale, held chords with the pedal",
    };
    Some((bpm, format!("{name} · {bpm:.0} BPM")))
}

// ---------------------------------------------------------------------------------
// Helpers

/// Chords written as voices (the same number of notes each, bottom up): a voice holds
/// its note across chords until it changes, so common tones are tied, not struck again.
/// `prog` is (beats, chord); returns the beat where it ends.
fn voiced(w: &mut W, t0: f32, prog: &[(f32, &[u8])], vel: f32) -> f32 {
    let end = t0 + prog.iter().map(|c| c.0).sum::<f32>();
    for v in 0..prog[0].1.len() {
        let (mut t, mut start, mut cur) = (t0, t0, prog[0].1[v]);
        for &(len, c) in prog {
            if c[v] != cur {
                let vel = vel + 0.06 * w.rand();
                w.note(start, t - start - 0.06, cur, vel);
                (start, cur) = (t, c[v]);
            }
            t += len;
        }
        let vel = vel + 0.06 * w.rand();
        w.note(start, end - start - 0.06, cur, vel);
    }
    end
}

/// The mod wheel from `from` to `to` over `len` beats, in small steps.
fn wheel_ramp(w: &mut W, start: f32, len: f32, from: f32, to: f32) {
    let steps = (len / 0.125).round().max(1.0) as usize;
    for k in 0..=steps {
        let x = k as f32 / steps as f32;
        w.wheel(start + len * x, from + (to - from) * x);
    }
}

/// A legato pedal change just after the chord at `t` sounds, down to `depth`.
fn pedal(w: &mut W, t: f32, depth: f32) {
    w.sustain(t + 0.04, 0.0);
    w.sustain(t + 0.16, depth);
}

/// (start, length, note, velocity) notes in beats.
fn notes(w: &mut W, list: &[(f32, f32, u8, f32)]) {
    for &(t, l, n, v) in list {
        let v = v + 0.04 * w.rand();
        w.note(t, l, n, v);
    }
}

// ---------------------------------------------------------------------------------
// Just: chords that settle into pure ratios

/// A hymn in C, four voices; shared by Pure Choir (tied voices) and Even Grand (struck).
const HYMN: [[u8; 4]; 8] = [
    [48, 55, 60, 64], // C
    [53, 57, 60, 65], // F
    [45, 57, 60, 64], // Am
    [43, 55, 59, 62], // G
    [52, 55, 59, 64], // Em
    [50, 57, 60, 65], // Dm7
    [43, 53, 59, 62], // G7
    [48, 52, 60, 64], // C
];

fn hymn(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(72.0);
    let prog: Vec<(f32, &[u8])> = HYMN.iter().map(|c| (2.0, &c[..])).collect();
    voiced(w, 0.0, &prog, 0.62);
    (bpm, format!("a four-part hymn · {bpm:.0} BPM"))
}

fn comma_pump(w: &mut W) -> (f32, String) {
    // C – Am – Dm – G – C with the common tones held: each held note slides to its new
    // ratio, and the last C comes back exactly where the first was
    let bpm = w.bpm(68.0);
    let prog: [(f32, &[u8]); 5] = [(3.0, &[48, 55, 60, 64]), (3.0, &[45, 57, 60, 64]), (3.0, &[50, 57, 62, 65]), (3.0, &[43, 55, 62, 67]), (3.0, &[48, 55, 60, 64])];
    voiced(w, 0.0, &prog, 0.65);
    (bpm, format!("chords sliding into tune · {bpm:.0} BPM"))
}

fn barbershop(w: &mut W) -> (f32, String) {
    // round the circle of fifths in dominant sevenths, close voiced, then a tag
    let bpm = w.bpm(76.0);
    let prog: [(f32, &[u8]); 8] = [
        (2.0, &[48, 55, 60, 64]), // C
        (2.0, &[52, 56, 62, 64]), // E7
        (2.0, &[45, 55, 61, 64]), // A7
        (2.0, &[50, 54, 60, 62]), // D7
        (2.0, &[43, 53, 59, 62]), // G7
        (2.0, &[48, 52, 60, 64]), // C
        (2.0, &[43, 53, 59, 62]), // G7
        (3.0, &[48, 55, 60, 64]), // C
    ];
    voiced(w, 0.0, &prog, 0.62);
    (bpm, format!("barbershop sevenths · {bpm:.0} BPM"))
}

fn wheel_swells(w: &mut W) -> (f32, String) {
    // D minor chords, each swelling open with the wheel and closing again
    let bpm = w.bpm(72.0);
    let prog: [(f32, &[u8]); 4] = [(4.0, &[50, 57, 62, 65, 69]), (4.0, &[46, 58, 62, 65, 70]), (4.0, &[41, 57, 60, 65, 69]), (4.0, &[48, 55, 64, 67, 72])];
    voiced(w, 0.0, &prog, 0.6);
    for k in 0..4 {
        let t = k as f32 * 4.0;
        wheel_ramp(w, t, 2.0, 0.0, 0.85);
        wheel_ramp(w, t + 2.0, 1.9, 0.85, 0.1);
    }
    (bpm, format!("swelling chords on the mod wheel · {bpm:.0} BPM"))
}

fn brass_blues(w: &mut W) -> (f32, String) {
    // a slow blues in F: sevenths that the 7-limit tunes to 7/4, a hit on one and a
    // push on the "and" of two
    let bpm = w.bpm(84.0);
    let bars: [(u8, [u8; 4]); 4] = [(41, [57, 60, 63, 65]), (46, [56, 58, 62, 65]), (41, [57, 60, 63, 65]), (48, [55, 58, 64, 67])];
    for (k, (root, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        w.note(t, 3.8, *root, 0.75);
        let v = 0.7 + 0.05 * w.rand();
        w.chord(t, 1.3, c, v);
        w.chord(t + 1.5, 2.3, c, v - 0.1);
    }
    w.note(16.0, 2.0, 41, 0.75);
    w.chord(16.0, 2.0, &[57, 60, 65, 69], 0.72);
    (bpm, format!("a slow blues in brass sevenths · {bpm:.0} BPM"))
}

fn long_chords(w: &mut W) -> (f32, String) {
    // three chords, each held through a whole sway of the tuning
    let bpm = w.bpm(60.0);
    let prog: [(f32, &[u8]); 3] = [(4.5, &[48, 55, 64, 67, 72]), (4.5, &[45, 53, 60, 65, 69]), (4.4, &[43, 55, 62, 67, 71])];
    voiced(w, 0.0, &prog, 0.62);
    (bpm, "long held chords · 60 BPM".into())
}

fn harmonic_seventh(w: &mut W) -> (f32, String) {
    // C, then C7 with its seventh at 7/4, F over C and C again: C and G held throughout
    let bpm = w.bpm(72.0);
    let prog: [(f32, &[u8]); 4] = [(4.0, &[48, 55, 64, 67]), (4.0, &[48, 55, 64, 70]), (4.0, &[48, 57, 65, 69]), (4.0, &[48, 55, 64, 72])];
    voiced(w, 0.0, &prog, 0.62);
    (bpm, format!("chords over a held C, a 7/4 seventh · {bpm:.0} BPM"))
}

// ---------------------------------------------------------------------------------
// Cicada

fn crickets(w: &mut W) -> (f32, String) {
    // two crickets high up answering each other, a third lower joining at the end
    let bpm = w.bpm(60.0);
    notes(
        w,
        &[
            (0.0, 2.0, 98, 0.75),
            (2.5, 1.5, 93, 0.65),
            (4.5, 2.5, 98, 0.8),
            (6.2, 2.0, 93, 0.7),
            (8.8, 1.2, 98, 0.65),
            (9.2, 3.6, 86, 0.6),
            (10.2, 2.8, 93, 0.7),
            (10.8, 2.2, 98, 0.75),
        ],
    );
    (bpm, "crickets answering each other".into())
}

fn knocks(w: &mut W) -> (f32, String) {
    // a two-bar log-drum rhythm in A minor pentatonic over a low knock
    let bpm = w.bpm(108.0);
    let bar: [(f32, u8, f32); 16] = [
        (0.0, 57, 1.0), (0.75, 64, 0.6), (1.5, 62, 0.75), (2.0, 60, 0.8), (2.5, 57, 0.6), (3.0, 64, 0.9), (3.5, 67, 0.6), (3.75, 64, 0.5),
        (4.0, 57, 1.0), (4.75, 64, 0.6), (5.5, 69, 0.8), (6.0, 67, 0.7), (6.5, 64, 0.6), (7.0, 62, 0.85), (7.25, 60, 0.5), (7.5, 57, 0.7),
    ];
    for k in 0..3 {
        let t0 = k as f32 * 8.0;
        for &(s, n, v) in &bar {
            // the last bar comes home: up to the high A, then down to the low one
            let home = [(5.5f32, 72u8), (6.0, 69), (6.5, 67), (7.0, 64), (7.25, 60), (7.5, 57)];
            let n = match home.iter().find(|h| h.0 == s) {
                Some(h) if k == 2 => h.1,
                _ => n,
            };
            let v = v + 0.05 * w.rand();
            w.note(t0 + s, 0.2, n, v);
        }
        for s in [0.0f32, 2.5, 4.0, 6.5] {
            w.note(t0 + s, 0.2, 45, 0.85);
        }
    }
    (bpm, format!("a hollow knock rhythm · {bpm:.0} BPM"))
}

// ---------------------------------------------------------------------------------
// Corona: each key is a stack of oscillators, so a few held notes fill it

fn entering_voices(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    notes(w, &[(0.0, 10.5, 38, 0.8), (2.5, 8.0, 45, 0.7), (5.0, 3.5, 53, 0.6), (8.5, 2.0, 52, 0.6)]);
    (bpm, "voices entering one by one".into())
}

fn beep_streams(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    notes(w, &[(0.0, 3.5, 72, 0.8), (3.0, 3.0, 64, 0.75), (6.0, 3.5, 79, 0.8), (9.0, 3.5, 67, 0.75)]);
    (bpm, "one stream of beeps, then another".into())
}

fn slow_sirens(w: &mut W) -> (f32, String) {
    // one low siren, a second joining a fifth up, then a third below
    let bpm = w.bpm(60.0);
    notes(w, &[(0.0, 6.5, 40, 0.8), (4.0, 6.0, 47, 0.7), (8.5, 3.8, 36, 0.8)]);
    (bpm, "slow sirens, low".into())
}

fn one_key_chords(w: &mut W) -> (f32, String) {
    // one key a minor-seventh chord: A, F and G, crossfading slowly
    let bpm = w.bpm(60.0);
    notes(w, &[(0.0, 4.4, 45, 0.75), (4.0, 4.2, 41, 0.75), (7.8, 3.4, 43, 0.75)]);
    (bpm, "one key, one chord: slow minor sevenths".into())
}

// ---------------------------------------------------------------------------------
// Ivory: two hands and the pedal

fn nocturne(w: &mut W) -> f32 {
    // broken chords in the left hand, a slow line above, the pedal half down
    let bpm = w.bpm(72.0);
    let lh: [[u8; 4]; 4] = [[41, 48, 52, 57], [40, 47, 50, 55], [38, 45, 48, 53], [36, 43, 47, 52]];
    for (k, c) in lh.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t, 0.6);
        let order: &[usize] = if k == 3 { &[0, 1, 2, 3] } else { &[0, 1, 2, 3, 2, 1, 2, 1] };
        for (j, &i) in order.iter().enumerate() {
            let v = 0.28 + 0.06 * (j == 0) as u8 as f32 + 0.03 * w.rand();
            w.note(t + j as f32 * 0.5, 0.45, c[i], v);
        }
    }
    notes(
        w,
        &[
            (0.0, 1.5, 76, 0.45), (1.5, 0.5, 74, 0.38), (2.0, 2.0, 72, 0.42),
            (4.0, 1.5, 74, 0.45), (5.5, 0.5, 72, 0.38), (6.0, 2.0, 71, 0.42),
            (8.0, 1.5, 72, 0.45), (9.5, 0.5, 69, 0.38), (10.0, 1.0, 65, 0.4), (11.0, 1.0, 69, 0.4),
            (12.0, 3.8, 67, 0.42), (12.5, 3.3, 76, 0.36),
        ],
    );
    w.sustain(15.9, 0.0);
    bpm
}

fn prelude(w: &mut W) -> f32 {
    // a broken-chord prelude: two bass notes held, three above in sixteenths, each
    // half bar twice, growing louder to the dominant and back
    let bpm = w.bpm(76.0);
    let bars: [[u8; 5]; 4] = [[48, 52, 55, 60, 64], [45, 52, 57, 60, 64], [41, 50, 57, 60, 65], [43, 50, 55, 59, 65]];
    let loud = [0.45f32, 0.55, 0.68, 0.6];
    for (k, c) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t, 1.0);
        for half in 0..2 {
            let h = t + half as f32 * 2.0;
            let v = loud[k] + 0.04 * w.rand();
            w.note(h, 1.95, c[0], v);
            w.note(h + 0.25, 1.7, c[1], v - 0.05);
            for (j, i) in [2usize, 3, 4, 2, 3, 4].into_iter().enumerate() {
                let v = v - 0.08 + 0.05 * (j % 3 == 0) as u8 as f32 + 0.03 * w.rand();
                w.note(h + 0.5 + j as f32 * 0.25, 0.24, c[i], v);
            }
        }
    }
    pedal(w, 16.0, 1.0);
    w.chord(16.0, 1.0, &[36, 48, 55, 64, 72], 0.62);
    w.sustain(16.95, 0.0);
    bpm
}

fn jazz_voicings(w: &mut W) -> f32 {
    // a minor ii–V–I and back: roots in the left hand, rootless voicings and a
    // melody in the right
    let bpm = w.bpm(88.0);
    let bars: [(u8, [u8; 4]); 4] = [(36, [51, 55, 58, 62]), (41, [51, 55, 57, 62]), (46, [50, 53, 57, 60]), (43, [47, 51, 53, 56])];
    for (k, (root, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t, 0.7);
        w.note(t, 1.9, *root, 0.62);
        w.note(t + 2.0, 1.4, root + 7, 0.5);
        let v = 0.5 + 0.04 * w.rand();
        w.chord(t, 1.4, c, v);
        w.chord(t + 2.5, 1.2, c, v - 0.06);
    }
    pedal(w, 16.0, 1.0);
    w.note(16.0, 2.8, 36, 0.6);
    w.chord(16.0, 2.8, &[51, 55, 58, 62], 0.5);
    notes(
        w,
        &[
            (0.0, 1.5, 74, 0.66), (1.5, 0.5, 75, 0.58), (2.0, 1.0, 74, 0.62), (3.0, 1.0, 70, 0.58),
            (4.0, 1.5, 72, 0.66), (5.5, 0.5, 69, 0.56), (6.0, 2.0, 74, 0.64),
            (8.0, 1.0, 72, 0.64), (9.0, 0.5, 69, 0.55), (9.5, 0.5, 70, 0.56), (10.0, 2.0, 74, 0.66),
            (12.0, 1.0, 71, 0.62), (13.0, 1.0, 68, 0.58), (14.0, 2.0, 75, 0.66),
            (16.0, 2.8, 74, 0.6),
        ],
    );
    w.sustain(18.85, 0.0);
    bpm
}

fn pop_progression(w: &mut W) -> f32 {
    // C – G/B – Am – F: octaves in the left hand, eighth-note chords and a tune above
    let bpm = w.bpm(84.0);
    let bars: [(u8, [u8; 3]); 4] = [(36, [60, 64, 67]), (35, [59, 62, 67]), (33, [60, 64, 69]), (29, [60, 65, 69])];
    for (k, (root, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t, 1.0);
        w.chord(t, 1.9, &[*root, root + 12], 0.62);
        w.note(t + 2.0, 0.9, root + 19, 0.5);
        w.note(t + 3.0, 0.9, root + 12, 0.5);
        for j in 0..8 {
            let v = if j == 0 || j == 3 { 0.5 } else { 0.38 } + 0.03 * w.rand();
            w.chord(t + j as f32 * 0.5, 0.45, c, v);
        }
    }
    notes(
        w,
        &[
            (0.0, 1.0, 76, 0.66), (1.0, 0.5, 76, 0.6), (1.5, 0.5, 74, 0.6), (2.0, 1.5, 72, 0.64), (3.5, 0.5, 74, 0.58),
            (4.0, 1.0, 74, 0.66), (5.0, 0.5, 74, 0.6), (5.5, 0.5, 72, 0.6), (6.0, 1.5, 71, 0.64), (7.5, 0.5, 67, 0.56),
            (8.0, 1.0, 72, 0.66), (9.0, 0.5, 72, 0.6), (9.5, 0.5, 74, 0.62), (10.0, 1.5, 76, 0.68), (11.5, 0.5, 79, 0.64),
            (12.0, 1.0, 77, 0.68), (13.0, 0.5, 76, 0.62), (13.5, 0.5, 74, 0.6), (14.0, 1.0, 72, 0.62), (15.0, 1.0, 74, 0.6),
            (16.0, 2.0, 72, 0.62),
        ],
    );
    pedal(w, 16.0, 1.0);
    w.chord(16.0, 2.0, &[36, 48], 0.6);
    w.chord(16.0, 2.0, &[60, 64, 67], 0.48);
    w.sustain(17.95, 0.0);
    bpm
}

fn stride(w: &mut W) -> f32 {
    // oom-pah in the left hand (bass on one and three, a chord on two and four) under
    // a syncopated tune doubled in octaves where it lands long
    let bpm = w.bpm(112.0);
    let bars: [(u8, u8, &[u8]); 6] = [
        (36, 43, &[52, 55, 60]),     // C
        (36, 43, &[52, 58, 60]),     // C7
        (41, 36, &[53, 57, 60]),     // F
        (42, 42, &[51, 54, 57, 60]), // F#dim7
        (43, 36, &[52, 55, 60]),     // C/G
        (43, 38, &[53, 55, 59]),     // G7
    ];
    for (k, &(b1, b2, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        let v = 0.72 + 0.04 * w.rand();
        w.chord(t, 0.45, &[b1 - 12, b1], v);
        w.chord(t + 1.0, 0.4, c, v - 0.15);
        w.chord(t + 2.0, 0.45, &[b2 - 12, b2], v - 0.05);
        w.chord(t + 3.0, 0.4, c, v - 0.15);
    }
    let tune: [(f32, f32, u8); 36] = [
        (0.5, 0.5, 76), (1.0, 0.5, 79), (1.5, 1.0, 76), (2.5, 0.5, 72), (3.0, 0.5, 74), (3.5, 0.5, 76),
        (4.0, 0.5, 79), (4.5, 1.0, 82), (5.5, 0.5, 79), (6.0, 0.5, 76), (6.5, 1.0, 72), (7.5, 0.5, 70),
        (8.0, 1.0, 69), (9.0, 0.5, 72), (9.5, 1.0, 77), (10.5, 0.5, 76), (11.0, 0.5, 74), (11.5, 0.5, 72),
        (12.0, 0.5, 75), (12.5, 1.0, 72), (13.5, 0.5, 69), (14.0, 0.5, 66), (14.5, 1.0, 69), (15.5, 0.5, 72),
        (16.0, 1.0, 76), (17.0, 0.5, 72), (17.5, 1.0, 79), (18.5, 0.5, 76), (19.0, 0.5, 72), (19.5, 0.5, 76),
        (20.0, 0.5, 74), (20.5, 0.5, 77), (21.0, 0.5, 83), (21.5, 1.0, 81), (22.5, 0.5, 79), (23.0, 0.5, 77),
    ];
    for &(t, l, n) in &tune {
        let v = 0.74 + 0.06 * w.rand();
        w.note(t, l * 0.9, n, v);
        if l >= 1.0 {
            w.note(t, l * 0.9, n - 12, v - 0.12);
        }
    }
    w.note(23.5, 0.45, 74, 0.7);
    w.chord(24.0, 0.95, &[24, 36], 0.8);
    w.chord(24.0, 0.95, &[60, 64, 72, 76], 0.78);
    bpm
}

fn thunder(w: &mut W) -> f32 {
    // D minor in the bass: struck low octaves with chords answering, and runs down
    // into the next octave
    let bpm = w.bpm(66.0);
    let bars: [([u8; 2], [u8; 4]); 3] = [([26, 38], [50, 57, 62, 65]), ([22, 34], [50, 58, 62, 65]), ([21, 33], [49, 57, 61, 64])];
    for (k, (oct, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t, 1.0);
        w.chord(t, 3.0, oct, 0.97);
        w.chord(t + 1.0, 2.0, c, 0.72);
        w.chord(t + 2.0, 1.0, oct, 0.82);
    }
    // runs down between the bars
    let runs: [(f32, [u8; 4]); 3] = [(3.0, [36, 34, 33, 31]), (7.0, [33, 31, 29, 28]), (11.0, [31, 29, 28, 26])];
    for (t, run) in runs {
        for (j, n) in run.into_iter().enumerate() {
            w.note(t + j as f32 * 0.25, 0.24, n, 0.78 + 0.05 * j as f32);
        }
    }
    pedal(w, 12.0, 1.0);
    w.chord(12.0, 2.4, &[26, 38], 1.0);
    w.chord(12.0, 2.4, &[50, 53, 57, 62], 0.85);
    w.sustain(14.35, 0.0);
    bpm
}

fn far_arpeggios(w: &mut W) -> f32 {
    // each chord rolled up over two octaves in eighths and left to bloom under the pedal
    let bpm = w.bpm(75.0);
    let bars: [([u8; 6], u8); 4] = [
        ([37, 44, 51, 53, 56, 60], 72), // Dbmaj9
        ([34, 41, 49, 53, 56, 61], 70), // Bbm7
        ([30, 37, 46, 49, 53, 58], 68), // Gbmaj7
        ([32, 39, 46, 51, 56, 60], 70), // Ab
    ];
    for (k, (arp, top)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t, 1.0);
        for (j, &n) in arp.iter().enumerate() {
            let v = 0.38 + 0.03 * j as f32 + 0.03 * w.rand();
            w.note(t + j as f32 * 0.5, 0.45, n, v);
        }
        w.note(t + 3.0, 0.9, *top, 0.5);
    }
    w.sustain(15.9, 0.0);
    bpm
}

fn chorale(w: &mut W) -> f32 {
    // the hymn struck as chords, each held under the pedal
    let bpm = w.bpm(72.0);
    for (k, c) in HYMN.iter().enumerate() {
        let t = k as f32 * 2.0;
        pedal(w, t, 1.0);
        let v = 0.55 + 0.05 * w.rand();
        w.chord(t, 1.9, &[c[0] - 12, c[0]], v);
        w.chord(t, 1.9, &c[1..], v - 0.05);
    }
    w.sustain(15.9, 0.0);
    bpm
}
