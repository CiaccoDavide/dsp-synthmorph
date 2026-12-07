//! Showcase table, group 1: Sine, Analog, Fm, Pluck, Prism, Glyph, Organ, Acid. Each factory preset of these engines
//! (as the preset menu groups them, by first part) with its role, the role's piece and
//! a transpose in semitones. Pieces 0..=2 are the shared ones in `showcase/mod.rs`;
//! 3 and up are this group's own, written in [`extra`].

use crate::showcase::Role::{self, *};
use crate::showcase::{chords, Row, W};

pub static ENTRIES: &[Row] = &[
    // Sine
    ("Init", Keys, 2, 0),
    ("Soft Organ", Organ, 1, 0),
    ("Sine Pluck", Pluck, 0, 0),
    ("Wide Layer", Pad, 0, 0),
    ("Glide Lead", Lead, 0, 0),
    ("Split Bass + Keys", Split, 0, 0),
    ("Wobble Bass", Bass, 3, 0),
    ("Chorus Keys", Keys, 0, 0),
    ("Sub Drop", SubBass, 3, 0),
    ("Sine Whistle", Lead, 2, 0),
    ("Tremolo Keys", Keys, 1, 0),
    ("Tin Lullaby", Bells, 3, 0),
    ("Robot Chatter", Texture, 3, 0),
    ("Velocity Keys", Dynamics, 0, 0),
    // Analog
    ("Analog Bass", Bass, 0, 0),
    ("Saw Lead", Lead, 0, 0),
    ("Warm Pad", Pad, 0, 0),
    ("Synth Brass", Strings, 2, 0),
    ("Square Pluck", Arp, 0, 0),
    ("Echo Pluck", Pluck, 2, 0),
    ("Space Pad", Pad, 2, 0),
    ("PWM Strings", Strings, 0, 0),
    ("Night Wind", Texture, 0, 0),
    ("Laser Zap", Percussion, 2, 0),
    ("Chord Stab", Pluck, 0, 0),
    ("Noise Snap", Percussion, 0, 0),
    ("Bass + Pad", Split, 0, 0),
    // Fm
    ("Glass EP", Keys, 1, 0),
    ("Tubular Bell", Bells, 2, 0),
    ("FM Slap Bass", Bass, 0, 0),
    ("Marimba", Bells, 1, 0),
    ("Crystal Pad", Pad, 1, 0),
    ("Metal Clang", Percussion, 1, 0),
    ("Opal Horns", Strings, 0, 0),
    ("Teak Block", Percussion, 2, 0),
    ("Feedback Lead", Lead, 0, 0),
    ("Opal Celesta", Bells, 0, 0),
    ("Dial Static", Texture, 0, 0),
    // Pluck
    ("Nylon", Arp, 3, 0),
    ("Steel Pick", Pluck, 3, 0),
    ("Harp", Arp, 1, 0),
    ("Koto", Pluck, 4, 0),
    ("Muted Bass", Bass, 0, 0),
    ("Kalimba", Bells, 1, 0),
    ("Twelve String", Arp, 0, 0),
    ("Pizz Strings", Pluck, 2, 0),
    ("Gut Bass", Bass, 2, 0),
    ("Bright Dulcimer", Pluck, 5, 0),
    ("Morning Dew", Bells, 2, 0),
    // Prism
    ("Hollow Reed", Lead, 2, 0),
    ("Glass Bells", Bells, 0, 0),
    ("Comb Sweep", Pad, 0, 0),
    ("Shimmer Pad", Pad, 1, 0),
    ("Spectral Pluck", Pluck, 0, 0),
    ("Even Pipes", Organ, 1, 0),
    ("Bronze Gong", Texture, 4, 0),
    ("Formant Wah", Lead, 0, 0),
    ("Buzzsaw Bass", Bass, 0, 0),
    ("Partial Drift", Drone, 0, 0),
    // Glyph
    ("Spell Synthmorph", Spell, 3, 0),
    ("Heartbeat", Spell, 6, 0),
    ("Star Arp", Arp, 4, 0),
    ("Pixel Rain", Texture, 6, 0),
    ("Love Letter", Spell, 4, 0),
    ("Moon Rise", Texture, 5, 0),
    ("Digit Keys", Spell, 5, 0),
    ("Spiral Loop", Texture, 7, 0),
    ("Drawn Bass", Bass, 0, 0),
    // Organ
    ("Full Organ", Organ, 0, 0),
    ("Jazz Perc", Organ, 3, 0),
    ("Rock Organ", Organ, 2, 0),
    ("Flute", Lead, 2, 0),
    ("Gospel Bass", Bass, 2, 0),
    ("Chapel Stops", Organ, 7, 0),
    ("Ballad Perc", Organ, 4, 0),
    ("Bubble Organ", Organ, 5, 0),
    ("Pipe Whistle", Lead, 0, 0),
    ("Growl Swell", Organ, 6, 0),
    // Acid
    ("Acid Line", AcidBass, 3, 0),
    ("Square Acid", AcidBass, 4, 0),
    ("Rubber Bass", Bass, 0, 0),
    ("Acid Scream", AcidBass, 5, 12),
    ("Filter Tide", Drone, 0, 0),
    ("Sub Square", Bass, 1, 0),
    ("Acid Rain", Pluck, 0, 0),
    ("Chirp Lead", Lead, 0, 0),
    ("Zap Kit", Percussion, 3, 0),
];

/// This group's own pieces: `variant` 3 and up of a role. Write ~13.5 s of music into `w`
/// (channel 1; [`W::bpm`] first) and return the tempo and the caption's style words
/// ("a slow waltz · 84 BPM"); `None` falls back to the shared piece `variant % 3`.
pub fn extra(w: &mut W, role: Role, variant: u8) -> Option<(f32, String)> {
    let out = match (role, variant) {
        (Bass, 3) => wobble(w),
        (SubBass, 3) => booms(w),
        (Bells, 3) => lullaby(w),
        (Texture, 3) => held_one_at_a_time(w),
        (Texture, 4) => gong(w),
        (Texture, 5) => moons(w),
        (Arp, 3) => fingerpicked(w),
        (Arp, 4) => shapes(w),
        (Texture, 6) => drops(w),
        (Texture, 7) => spirals(w),
        (Organ, 7) => hymn(w),
        (Pluck, 3) => strummed(w),
        (Pluck, 4) => pentatonic(w),
        (Pluck, 5) => jig(w),
        (Organ, 3) => jazz_comping(w),
        (Organ, 4) => organ_ballad(w),
        (Organ, 5) => bubble(w),
        (Organ, 6) => growl(w),
        (AcidBass, 3) => acid_house(w),
        (AcidBass, 4) => acid_slow(w),
        (AcidBass, 5) => acid_techno(w),
        (Percussion, 3) => electro(w),
        (Spell, 3) => spell_synthmorph(w),
        (Spell, 4) => spell_love(w),
        (Spell, 5) => digits(w),
        (Spell, 6) => hearts(w),
        _ => return None,
    };
    Some(out)
}

/// A line of `(beats, note)` from `t` beats, note 0 a rest; each note lasts its beats
/// times `gate` (over 1 for legato). Returns the beat after the last.
fn line(w: &mut W, t: f32, notes: &[(f32, u8)], gate: f32, vel: f32) -> f32 {
    let mut t = t;
    for &(len, n) in notes {
        if n != 0 {
            let v = vel + 0.06 * w.rand();
            w.note(t, len * gate, n, v);
        }
        t += len;
    }
    t
}

// --- Sine ---------------------------------------------------------------------------

/// Half-time dubstep: long notes so the sixteenth wobble shows, short drops between.
fn wobble(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(140.0);
    // D minor, two bars a phrase: (start, beats, note)
    let a: [(f32, f32, u8); 6] = [(0.0, 1.5, 38), (1.5, 0.5, 38), (2.0, 1.0, 50), (3.0, 1.0, 48), (4.0, 2.5, 41), (6.5, 1.25, 40)];
    let b: [(f32, f32, u8); 6] = [(0.0, 1.5, 38), (1.5, 0.5, 38), (2.0, 1.0, 45), (3.0, 1.0, 43), (4.0, 2.5, 34), (6.5, 1.25, 36)];
    for (k, ph) in [a, b, a].iter().enumerate() {
        for &(s, l, n) in ph {
            let v = if s.fract() == 0.0 { 0.9 } else { 0.7 };
            w.note(k as f32 * 8.0 + s, l, n, v);
        }
    }
    // the end: one long low D
    w.note(24.0, 5.0, 38, 0.95);
    (bpm, "a half-time wobble line · 140 BPM".into())
}

/// Single low booms on a half-time beat, each falling an octave into its note.
fn booms(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(140.0);
    // (start, note, velocity) over two bars, in A minor
    let pat: [(f32, u8, f32); 5] = [(0.0, 33, 1.0), (2.5, 33, 0.75), (4.0, 29, 0.95), (6.0, 31, 0.8), (6.75, 28, 0.7)];
    for k in 0..3 {
        for &(s, n, v) in &pat {
            w.note(k as f32 * 8.0 + s, 1.2, n, v);
        }
    }
    w.note(24.0, 2.0, 33, 1.0);
    (bpm, "booms on a half-time beat · 140 BPM".into())
}

/// A music-box tune in three, with a soft low note on each bar's first beat.
fn lullaby(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(112.0);
    let tune: [(f32, u8); 18] = [
        (1.0, 76), (1.0, 79), (1.0, 76), (2.0, 74), (1.0, 72), (1.0, 74), (1.0, 76), (1.0, 79), (3.0, 76),
        (1.0, 72), (1.0, 74), (1.0, 76), (2.0, 77), (1.0, 76), (1.0, 74), (1.0, 72), (1.0, 71), (3.0, 72),
    ];
    let end = line(w, 0.0, &tune, 0.9, 0.7);
    let bass = [60u8, 55, 57, 55, 53, 55, 55, 48];
    for (k, &b) in bass.iter().enumerate() {
        if k as f32 * 3.0 < end {
            w.note(k as f32 * 3.0, 1.5, b, 0.5);
        }
    }
    (bpm, "a music-box lullaby in three · 112 BPM".into())
}

/// Held notes one at a time, with space between, so each one's own motion shows.
fn held_one_at_a_time(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    for (t, l, n, v) in [(0.0, 2.0, 60u8, 0.8f32), (2.5, 1.5, 67, 0.7), (4.5, 3.0, 55, 0.85), (8.0, 1.5, 64, 0.7), (10.0, 2.5, 58, 0.8)] {
        w.note(t, l, n, v);
    }
    (bpm, "held notes, one at a time".into())
}

// --- Prism --------------------------------------------------------------------------

/// A gong: a few low strikes, each left to ring into the next.
fn gong(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    for (t, n, v) in [(0.0, 36u8, 0.95f32), (3.0, 31, 0.6), (5.5, 38, 0.8), (7.0, 36, 0.9)] {
        w.note(t, 1.0, n, v);
    }
    (bpm, "low strikes, left to ring".into())
}

// --- Glyph --------------------------------------------------------------------------

/// Moons drawn slowly, one rising above the other, overlapping.
fn moons(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    // a moon takes 2.25 s: two each
    for (k, n) in [45u8, 52, 57, 64].into_iter().enumerate() {
        w.note(k as f32 * 2.25, 4.5, n, 0.75);
    }
    (bpm, "moons, rising one by one".into())
}

/// SYNTHMORPH twice (a rising line, then an arch), then SYNTH. Legato inside a word, a
/// gap to start it again; a letter takes one beat.
fn spell_synthmorph(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(135.0);
    let words: [&[u8]; 3] = [&[48, 50, 52, 53, 55, 57, 59, 60, 62, 64], &[52, 55, 57, 59, 62, 64, 62, 59, 57, 55], &[64, 62, 60, 59, 57]];
    let mut t = 0.0;
    for word in words {
        for (k, &n) in word.iter().enumerate() {
            let last = k + 1 == word.len();
            w.note(t, if last { 0.95 } else { 1.05 }, n, 0.8);
            t += 1.0;
        }
        t += 1.5;
    }
    (bpm, "SYNTHMORPH, a letter a note · 135 BPM".into())
}

/// LOVE four times, each a small phrase of its own.
fn spell_love(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(110.0);
    let words: [[u8; 4]; 4] = [[53, 57, 60, 65], [55, 58, 62, 67], [57, 60, 64, 65], [60, 58, 57, 53]];
    let mut t = 0.0;
    for (j, word) in words.iter().enumerate() {
        for (k, &n) in word.iter().enumerate() {
            let len = if k == 3 { if j == 3 { 1.6 } else { 0.95 } } else { 1.05 };
            w.note(t, len, n, 0.72 + 0.05 * k as f32);
            t += 1.0;
        }
        t += 1.5;
    }
    (bpm, "LOVE, a letter a note · 110 BPM".into())
}

/// Each key its digit (C is 0): a countdown from 9, then pi.
fn digits(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(150.0);
    let mut t = 0.0;
    for d in (0..10u8).rev() {
        w.note(t, 0.95, 60 + d, 0.8);
        t += 1.0;
    }
    t += 2.0;
    // 3.14159265358, a step up the keyboard for the decimals
    for (k, d) in [3u8, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8].into_iter().enumerate() {
        let n = if k == 0 { 60 + d } else { 72 + d };
        w.note(t, 0.95, n, 0.8);
        t += if k == 0 { 1.5 } else { 1.0 };
    }
    (bpm, "a countdown, then pi · 150 BPM".into())
}

/// Hearts in a slow tune: a heart takes a beat, so every note draws whole hearts.
fn hearts(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(80.0);
    let tune: [(f32, u8); 9] = [(2.0, 60), (1.0, 64), (1.0, 67), (2.0, 65), (2.0, 64), (1.0, 62), (1.0, 60), (2.0, 62), (4.0, 60)];
    let mut t = 0.0;
    for &(l, n) in &tune {
        w.note(t, l - 0.05, n, 0.8);
        t += l;
    }
    (bpm, "hearts in a slow tune · 80 BPM".into())
}

/// Key mode over the shapes: an eighth-note arpeggio, so each shape stands apart.
fn shapes(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(100.0);
    let prog: [[u8; 4]; 4] = [[57, 60, 64, 69], [53, 57, 60, 65], [55, 60, 64, 67], [55, 59, 62, 67]];
    let order = [0usize, 1, 2, 3, 4, 3, 2, 1];
    for bar in 0..5 {
        let c = prog[bar % 4];
        for (s, &o) in order.iter().enumerate() {
            let n = if o == 4 { c[0] + 12 } else { c[o] };
            let v = if s % 4 == 0 { 0.85 } else { 0.68 };
            w.note(bar as f32 * 4.0 + s as f32 * 0.5, 0.4, n, v);
        }
    }
    w.note(20.0, 1.0, 69, 0.8);
    (bpm, "an eighth-note arpeggio, a shape a key · 100 BPM".into())
}

/// Drops: short notes scattered high, each run falling.
fn drops(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(90.0);
    let scale = [60u8, 62, 64, 67, 69, 72, 74, 76, 79, 81, 84];
    let mut t = 0.0;
    for run in 0..6 {
        let top = 6 + (run * 3) % 5;
        let len = 3 + run % 3;
        for k in 0..len {
            let n = scale[top - k];
            let v = 0.6 + 0.15 * w.rand();
            w.note(t, 0.6, n, v);
            t += 0.5 + 0.25 * (k % 2) as f32;
        }
        t += 0.5;
    }
    (bpm, "drops, falling in runs · 90 BPM".into())
}

/// Spirals: one note at a time, low, each held for two turns, into the echo.
fn spirals(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(100.0);
    // a turn takes 0.6 s, one beat here
    for (k, n) in [45u8, 48, 52, 50, 45, 43, 45].into_iter().enumerate() {
        let v = 0.75 + 0.05 * w.rand();
        w.note(k as f32 * 2.5, 1.95, n, v);
    }
    (bpm, "spirals in a slow line · 100 BPM".into())
}

// --- Pluck --------------------------------------------------------------------------

/// A classical study: bass and three treble strings in eighths, A minor.
fn fingerpicked(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(96.0);
    // (bass, fifth below or above, treble i m a)
    let bars: [(u8, u8, [u8; 3]); 4] = [(45, 52, [57, 60, 64]), (50, 45, [57, 62, 65]), (40, 47, [56, 59, 62]), (45, 52, [57, 60, 64])];
    let order = [0usize, 1, 2, 1, 0, 1, 2, 1];
    for (k, &(bass, fifth, tre)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        w.note(t, 2.0, bass, 0.75);
        w.note(t + 2.0, 2.0, fifth, 0.65);
        for (j, &o) in order.iter().enumerate() {
            // i m a m, with the top string a little stronger
            let n = if j == 2 || j == 6 { tre[2] } else { tre[o] };
            let v = if n == tre[2] { 0.7 } else { 0.55 } + 0.05 * w.rand();
            w.note(t + 0.5 * (j as f32 + 1.0) - 0.5, 0.9, n, v);
        }
    }
    // a rolled A minor to end
    for (k, n) in [45u8, 52, 57, 60, 64, 69].into_iter().enumerate() {
        w.note(16.0 + 0.06 * k as f32, 3.0 - 0.06 * k as f32, n, 0.7);
    }
    (bpm, "fingerpicked chords · 96 BPM".into())
}

/// Strummed chords, down and up: G, D, E minor, C.
fn strummed(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(100.0);
    let shapes: [&[u8]; 4] = [&[43, 47, 50, 55, 59, 67], &[50, 57, 62, 66], &[40, 47, 52, 55, 59, 64], &[48, 52, 55, 60, 64]];
    // (beat, down?, velocity)
    let pat: [(f32, bool, f32); 6] = [(0.0, true, 0.85), (1.0, true, 0.7), (1.5, false, 0.5), (2.5, false, 0.55), (3.0, true, 0.75), (3.5, false, 0.5)];
    for bar in 0..5 {
        let c = shapes[bar % 4];
        let t = bar as f32 * 4.0;
        for (j, &(s, down, v)) in pat.iter().enumerate() {
            let next = pat.get(j + 1).map_or(4.0, |x| x.0);
            let len = next - s - 0.05;
            if down {
                for (k, &n) in c.iter().enumerate() {
                    w.note_s(w.at(t + s) + 0.012 * k as f32, w.at(len), n, v - 0.02 * k as f32);
                }
            } else {
                // an up-strum catches the top strings only
                for (k, &n) in c.iter().rev().take(4).enumerate() {
                    w.note_s(w.at(t + s) + 0.01 * k as f32, w.at(len), n, v);
                }
            }
        }
    }
    for (k, &n) in shapes[0].iter().enumerate() {
        w.note_s(w.at(20.0) + 0.02 * k as f32, w.at(1.5), n, 0.8);
    }
    (bpm, "strummed chords · 100 BPM".into())
}

/// A pentatonic tune (A, B, C, E, F) over a few low notes.
fn pentatonic(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(80.0);
    let tune: [(f32, u8); 23] = [
        (1.0, 69), (0.5, 71), (0.5, 72), (1.0, 76), (0.5, 77), (0.5, 76), (1.0, 72), (1.0, 71),
        (0.5, 69), (0.5, 71), (1.0, 72), (0.5, 71), (0.5, 69), (1.0, 64),
        (1.0, 65), (1.0, 69), (0.5, 71), (0.5, 72), (1.0, 76), (0.5, 77), (0.5, 76), (1.0, 72), (1.4, 69),
    ];
    line(w, 0.0, &tune, 1.0, 0.75);
    for (t, n) in [(0.0, 45u8), (4.0, 52), (8.0, 45), (12.0, 40), (16.0, 45)] {
        w.note(t, 1.4, n, 0.6);
    }
    (bpm, "a pentatonic tune · 80 BPM".into())
}

/// A jig in six-eight, D major, with low strings on the main beats. A beat here is an
/// eighth note.
fn jig(w: &mut W) -> (f32, String) {
    w.bpm(300.0);
    let a: [u8; 18] = [74, 78, 81, 81, 78, 81, 83, 81, 78, 76, 78, 76, 74, 78, 81, 86, 85, 83];
    let mut t = 0.0;
    for half in 0..2 {
        for &n in &a {
            let v = if (t as usize).is_multiple_of(3) { 0.8 } else { 0.6 } + 0.05 * w.rand();
            w.note(t, 0.9, n, v);
            t += 1.0;
        }
        if half == 0 {
            // A F# E, D held, then a pickup back in
            for (l, n) in [(1.0, 81u8), (1.0, 78), (1.0, 76), (2.0, 74), (1.0, 69)] {
                w.note(t, l * 0.9, n, 0.7);
                t += l;
            }
        } else {
            for (l, n) in [(1.0, 81u8), (1.0, 78), (1.0, 76), (3.0, 74)] {
                w.note(t, l * 0.9, n, 0.75);
                t += l;
            }
        }
    }
    // the low strings: the main beats of each bar
    let bass = [50u8, 50, 55, 57, 50, 57, 50, 50];
    for (k, &b) in bass.iter().enumerate() {
        w.note(k as f32 * 6.0, 2.7, b, 0.5);
        w.note(k as f32 * 6.0 + 3.0, 2.7, b + 7, 0.45);
    }
    w.chord(48.0, 4.0, &[62, 66, 69, 74], 0.7);
    (100.0, "a jig in six-eight · 100 BPM".into())
}

// --- Organ --------------------------------------------------------------------------

/// Swung jazz comping on ii–V–I–vi: short chords, so the percussion strikes each one.
fn jazz_comping(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(132.0);
    let prog = [chords::DM9, chords::G13, chords::CMAJ9, chords::AM9];
    // (beat, length) in swing: on one, the swung "and" of two, beat four
    let hits: [[(f32, f32); 3]; 2] = [[(0.0, 0.6), (1.67, 0.3), (3.0, 0.5)], [(0.67, 0.3), (2.0, 0.6), (3.67, 0.3)]];
    let roots = [38u8, 43, 36, 45];
    for k in 0..6 {
        let c = prog[k % 4];
        let t = k as f32 * 4.0;
        for &(s, l) in &hits[k % 2] {
            let v = 0.7 + 0.08 * w.rand();
            w.chord(t + s, l, &c, v);
        }
        // the root, walking down to the next one
        w.note(t, 1.8, roots[k % 4], 0.7);
    }
    w.chord(24.0, 3.0, &chords::CMAJ9, 0.75);
    w.note(24.0, 3.0, 36, 0.7);
    (bpm, "swung comping · 132 BPM".into())
}

/// A ballad: a chord a bar, struck again before the change, and a slow tune above.
fn organ_ballad(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(76.0);
    let prog = [chords::C, chords::AM, chords::F, chords::G];
    let roots = [48u8, 45, 41, 43];
    let tune: [[(f32, u8); 4]; 4] = [[(1.5, 76), (0.5, 74), (1.0, 72), (1.0, 74)], [(2.0, 76), (1.0, 72), (1.0, 69), (0.0, 0)], [(1.5, 72), (0.5, 74), (1.0, 77), (1.0, 76)], [(3.0, 74), (1.0, 71), (0.0, 0), (0.0, 0)]];
    for (k, c) in prog.iter().enumerate() {
        let t = k as f32 * 4.0;
        let last = k == 3;
        w.chord(t, if last { 3.5 } else { 2.4 }, &c[..3], 0.65);
        if !last {
            w.chord(t + 2.5, 1.4, &c[..3], 0.55);
        }
        w.note(t, if last { 3.5 } else { 3.9 }, roots[k], 0.6);
        line(w, t, &tune[k], 0.92, 0.72);
    }
    (bpm, "ballad chords and a tune · 76 BPM".into())
}

/// A reggae bubble: short chords on the off-beats and the sixteenths after them.
fn bubble(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(76.0);
    let prog: [[u8; 3]; 4] = [[57, 60, 64], [57, 62, 65], [57, 60, 64], [55, 59, 64]];
    for (k, c) in prog.iter().enumerate() {
        let t = k as f32 * 4.0;
        for b in 0..4 {
            let s = t + b as f32;
            w.chord(s + 0.5, 0.18, c, 0.75);
            w.chord(s + 0.75, 0.15, c, 0.55);
        }
    }
    (bpm, "a reggae bubble · 76 BPM".into())
}

/// Held chords while the mod wheel turns the drive up from warm to a growl, and back.
fn growl(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(76.0);
    let prog = [chords::AM, chords::F, chords::C, chords::G];
    let roots = [45u8, 41, 48, 43];
    w.wheel(0.0, 0.0);
    for (k, c) in prog.iter().enumerate() {
        let t = k as f32 * 4.0;
        w.chord(t, if k == 3 { 3.6 } else { 3.95 }, c, 0.75);
        w.note(t, if k == 3 { 3.6 } else { 3.95 }, roots[k], 0.7);
    }
    // up over the first three bars, down in the last
    for s in 0..=48 {
        let x = s as f32 / 48.0;
        w.wheel(x * 12.0, x);
    }
    for s in 1..=12 {
        w.wheel(12.0 + s as f32 * 0.3, 1.0 - s as f32 / 12.0);
    }
    (bpm, "held chords, the wheel brings in the growl · 76 BPM".into())
}

/// A hymn in four parts: a chord a beat, the cadence held.
fn hymn(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(76.0);
    // (beats, soprano, alto, tenor, bass), G major
    let rows: [(f32, [u8; 4]); 11] = [
        (1.0, [67, 62, 59, 43]), (1.0, [67, 64, 60, 48]), (1.0, [69, 66, 62, 50]), (1.0, [71, 67, 62, 43]),
        (1.0, [71, 67, 64, 52]), (1.0, [72, 67, 64, 48]), (2.0, [69, 66, 62, 50]),
        (1.0, [67, 62, 59, 55]), (1.0, [69, 64, 60, 57]), (1.0, [66, 60, 62, 50]), (3.0, [67, 62, 59, 43]),
    ];
    let mut t = 0.0;
    for &(l, ch) in &rows {
        let v = 0.65 + 0.05 * w.rand();
        w.chord(t, l - 0.06, &[ch[3], ch[2], ch[1], ch[0]], v);
        t += l;
    }
    (bpm, "a hymn in four parts · 76 BPM".into())
}

// --- Acid ---------------------------------------------------------------------------

/// An acid step's flags: accented, and slid into the next note.
const A: u8 = 1;
const S: u8 = 2;

/// Bar patterns of `(step, semitones above root, flags)`, played in `order` from beat 0,
/// each bar moved by `shift`; a bar is 16 sixteenths. Slid notes last until just after
/// the next one starts, so a legato part glides into it.
fn acid(w: &mut W, root: u8, bars: &[&[(u8, i8, u8)]], order: &[usize], shift: &[i8]) -> f32 {
    let steps: Vec<(f32, u8, u8)> = order
        .iter()
        .enumerate()
        .flat_map(|(b, &i)| bars[i].iter().map(move |&(s, n, f)| (b as f32 * 4.0 + s as f32 * 0.25, (root as i8 + n + shift[b % shift.len()]) as u8, f)))
        .collect();
    for (k, &(t, n, f)) in steps.iter().enumerate() {
        let next = steps.get(k + 1).map_or(t + 0.25, |x| x.0);
        let len = if f & S != 0 { next - t + 0.06 } else { 0.14 };
        let v = if f & A != 0 { 0.95 } else { 0.6 + 0.08 * w.rand() };
        w.note(t, len, n, v);
    }
    order.len() as f32 * 4.0
}

/// The classic: A minor, octave jumps, slides and squealing accents.
fn acid_house(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(126.0);
    let a: &[(u8, i8, u8)] = &[(0, 0, A), (2, 12, 0), (3, 0, S), (4, 0, 0), (6, 12, A), (7, 10, S), (8, 12, 0), (10, 0, A), (11, 3, 0), (12, 0, S), (13, 15, A), (14, 12, S), (15, 10, 0)];
    let b: &[(u8, i8, u8)] = &[(0, 5, A), (1, 5, 0), (3, 17, S), (4, 15, 0), (6, 5, A), (8, 3, S), (9, 5, 0), (10, 17, A), (12, 0, 0), (13, 12, S), (14, 10, 0), (15, 7, A)];
    let end: &[(u8, i8, u8)] = &[(0, 0, A), (2, 12, 0), (3, 0, S), (4, 0, 0), (6, 12, A), (7, 15, S), (8, 12, 0), (10, 0, A)];
    acid(w, 33, &[a, b, end], &[0, 0, 1, 0, 0, 1, 2], &[0]);
    (bpm, "a classic acid line · 126 BPM".into())
}

/// Slower and darker, in E Phrygian: more space, longer slides.
fn acid_slow(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(116.0);
    let a: &[(u8, i8, u8)] = &[(0, 0, A), (2, 0, 0), (3, 12, S), (4, 13, 0), (6, 0, A), (8, 1, S), (9, 0, 0), (11, 12, A), (12, 10, S), (13, 7, 0), (14, 3, 0)];
    let b: &[(u8, i8, u8)] = &[(0, 1, A), (2, 1, 0), (3, 13, S), (4, 12, 0), (6, 0, A), (7, 3, S), (8, 5, 0), (10, 7, A), (11, 8, S), (12, 7, 0), (14, 1, A), (15, 0, S)];
    let end: &[(u8, i8, u8)] = &[(0, 0, A), (2, 0, 0), (3, 12, S), (4, 13, 0), (6, 0, A | S), (10, 0, 0)];
    acid(w, 40, &[a, b, end], &[0, 1, 0, 1, 0, 2], &[0]);
    (bpm, "a slow, dark line · 116 BPM".into())
}

/// Acid techno: every sixteenth, accents every third step so they roll across the bar.
fn acid_techno(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(142.0);
    let notes: [i8; 16] = [0, 0, 12, 0, 10, 0, 12, 15, 0, 0, 12, 0, 7, 0, 10, 12];
    let shift = [0i8, 0, 0, 0, 5, 3, 0];
    let mut pat: Vec<(f32, u8, bool, bool)> = Vec::new();
    for (b, &sh) in shift.iter().enumerate() {
        for (s, &n) in notes.iter().enumerate() {
            let g = b * 16 + s;
            let slide = s % 4 == 3 && g % 3 != 2;
            pat.push((g as f32 * 0.25, (33 + n + sh) as u8, g % 3 == 0, slide));
        }
    }
    pat.push((shift.len() as f32 * 4.0, 33, true, false));
    for (k, &(t, n, acc, slide)) in pat.iter().enumerate() {
        let len = if k + 1 == pat.len() { 1.0 } else if slide { 0.31 } else { 0.14 };
        w.note(t, len, n, if acc { 0.95 } else { 0.62 });
    }
    (bpm, "acid techno · 142 BPM".into())
}

/// An electro beat on zaps: low ones for the kick, high soft ticks, accented snares.
fn electro(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(128.0);
    for b in 0..6 {
        let t = b as f32 * 4.0;
        for (s, v) in [(0.0, 0.95), (1.75, 0.7), (2.5, 0.9)] {
            w.note(t + s, 0.15, 36, v);
        }
        w.note(t + 1.0, 0.15, 57, 0.95);
        w.note(t + 3.0, 0.15, 57, 0.95);
        for k in 0..8 {
            let v = if k % 2 == 1 { 0.7 } else { 0.5 };
            w.note(t + k as f32 * 0.5, 0.1, 84, v);
        }
        if b % 2 == 1 {
            w.note(t + 3.75, 0.1, 79, 0.6);
        }
    }
    // a fill of falling zaps, then one last kick
    for (k, n) in [72u8, 67, 62, 57, 52, 48, 45, 40].into_iter().enumerate() {
        w.note(24.0 + k as f32 * 0.25, 0.15, n, if k % 2 == 0 { 0.95 } else { 0.7 });
    }
    w.note(26.0, 0.3, 36, 1.0);
    (bpm, "an electro beat · 128 BPM".into())
}
