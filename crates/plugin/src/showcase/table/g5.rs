//! Showcase table, group 5: Undertow, Fern, Ratchet, Bounce, Life, Mesh, Sympathy, Squall. Each factory preset of these engines
//! (as the preset menu groups them, by first part) with its role, the role's piece and
//! a transpose in semitones. Pieces 0..=2 are the shared ones in `showcase/mod.rs`;
//! 3 and up are this group's own, written in [`extra`].

use crate::showcase::Role::{self, *};
use crate::showcase::{Row, W};

pub static ENTRIES: &[Row] = &[
    // Undertow: waves need time, so pads hold long and leads start at the crest
    ("Shoreline", Pad, 3, 0),
    ("Night Swell", Pad, 4, 0),
    ("Spray Lead", Lead, 0, 0),
    ("Breaker Bass", Bass, 0, 0),
    ("Tide Pool", Arp, 1, 0),
    ("Spindrift", Percussion, 0, 0),
    ("Sea Hum", Drone, 0, 0),
    ("Storm Surge", Texture, 1, 0),
    ("Riptide", Lead, 2, 0),
    ("Deep Current", Pad, 2, 0),
    // Fern
    ("Fiddlehead", Texture, 5, 0),
    ("Koch Organ", Organ, 0, 0),
    ("Endless Frond", Drone, 0, 0),
    ("Bramble Lead", Lead, 0, 0),
    ("Ratio Bells", Bells, 0, 0),
    ("Frond Bass", Bass, 0, 0),
    ("Stair Keys", Keys, 1, 0),
    ("Moss Pad", Pad, 1, 0),
    ("Spore Pluck", Arp, 0, 0),
    ("Thicket", Drone, 2, 0),
    // Ratchet: held notes make the rhythm, so most pieces hold
    ("Clockwork", Pad, 3, 0),
    ("Phase Drift", Texture, 3, 0),
    ("Rhythm to Tone", Lead, 2, 0),
    ("Gear Bass", Bass, 0, 0),
    ("Tick Arp", Arp, 3, 0),
    ("Ratchet Roll", Percussion, 4, 0),
    ("Telegraph", Lead, 0, 0),
    ("Hailstones", Pad, 1, 0),
    ("Escapement", Bells, 2, 0),
    ("Zipper Bass", Bass, 3, 0),
    // Bounce: every note plays its own bounces, so the pieces leave room
    ("Ping Pong", Texture, 4, 0),
    ("Marble Drop", Bells, 2, 0),
    ("Steel Rain", Pad, 2, 0),
    ("Tom Rebound", Percussion, 3, 0),
    ("Superball", Texture, 5, 12),
    ("Loose Change", Texture, 0, 0),
    ("Hand Patter", Percussion, 1, 0),
    ("Icicle Keys", Keys, 0, 12),
    ("Moon Bounce", Texture, 1, 0),
    ("Popcorn", Percussion, 2, 0),
    // Life: ladders climb far above the note, so most pieces sit low
    ("Sierpinski", Texture, 5, -12),
    ("Rule 30 Organ", Organ, 1, 0),
    ("Traffic", Texture, 1, 0),
    ("Glider Bass", Bass, 1, 0),
    ("Mutant Haze", Pad, 2, 0),
    ("Cell Bells", Bells, 2, -12),
    ("Rule 54 Lead", Lead, 0, 0),
    ("Cluster Cells", Pad, 4, 12),
    ("Blip Grid", Arp, 3, 0),
    ("Bit Storm", Percussion, 1, 0),
    // Mesh
    ("Tight Drum", Percussion, 3, 0),
    ("Talking Skin", Bass, 4, 0),
    ("Sheet Metal", Texture, 0, 0),
    ("Glass Plate", Drone, 0, 0),
    ("Mallet Mesh", Bells, 1, 0),
    ("Oil Drum", Bells, 0, -12),
    ("Skin Kit", Percussion, 0, 0),
    ("Brushed Steel", Drone, 2, 0),
    ("Block Tones", Percussion, 2, 0),
    ("Thump Bass", Bass, 0, 0),
    // Sympathy
    ("Open Strings", Pluck, 3, 0),
    ("Tanpura", Drone, 3, 0),
    ("Pedal Down", Keys, 0, 0),
    ("Rub", Texture, 3, 0),
    ("Steel Bass", Bass, 2, 12),
    ("Halo Strings", Pad, 5, 0),
    ("Iron Chimes", Bells, 0, 0),
    ("Snap Wire", Pluck, 0, 0),
    ("Rosin", Lead, 2, 0),
    ("Bridge Buzz", Lead, 4, 0),
    // Squall
    ("Monsoon", Pad, 0, 0),
    ("Howl", Lead, 3, 0),
    ("Tin Roof", Pluck, 0, 0),
    ("Far Front", Drone, 2, 0),
    ("Gale Bass", Bass, 1, 0),
    ("Hail Shower", Percussion, 2, 0),
    ("Drizzle", Keys, 0, 0),
    ("Twister", Drone, 1, 0),
    ("Thunderclap", Dynamics, 0, 0),
    ("Rising Storm", Pad, 5, 0),
];

/// This group's own pieces: `variant` 3 and up of a role. Write ~13.5 s of music into `w`
/// (channel 1; [`W::bpm`] first) and return the tempo and the caption's style words
/// ("a slow waltz · 84 BPM"); `None` falls back to the shared piece `variant % 3`.
///
/// Most of these engines make their own movement (waves, ticks, bounces, automata), so
/// many pieces hold notes long and leave room between them.
pub fn extra(w: &mut W, role: Role, variant: u8) -> Option<(f32, String)> {
    let s = match (role, variant) {
        (Pad, 3) => long_chords(w),
        (Pad, 4) => held_notes(w),
        (Pad, 5) => wheel_chords(w),
        (Drone, 3) => four_string_cycle(w),
        (Texture, 3) => held_intervals(w),
        (Texture, 4) => sparse_drops(w),
        (Texture, 5) => three_long_notes(w),
        (Percussion, 3) => hand_drums(w),
        (Percussion, 4) => rolls(w),
        (Bass, 3) => gliding_bass(w),
        (Bass, 4) => talking_bass(w),
        (Lead, 3) => wind_melody(w),
        (Lead, 4) => sliding_line(w),
        (Arp, 3) => held_chord_rhythm(w),
        (Pluck, 3) => rolled_chords(w),
        _ => return None,
    };
    Some(s)
}

/// Three open chords of four seconds each, for sounds that move slowly on their own.
fn long_chords(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    let prog: [&[u8]; 3] = [&[45, 52, 60, 64], &[41, 53, 57, 64], &[43, 50, 59, 62]];
    for (k, c) in prog.iter().enumerate() {
        let t = 4.0 * k as f32;
        let len = if k == 2 { 3.8 } else { 4.1 };
        w.chord(t, len, c, 0.6 + 0.06 * k as f32);
    }
    (bpm, "three long chords · 60 BPM".into())
}

/// One note at a time, each held three seconds, for presets that build a chord per note.
fn held_notes(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(80.0);
    for (k, &(n, v)) in [(48u8, 0.65f32), (44, 0.7), (46, 0.75), (48, 0.68)].iter().enumerate() {
        let len = if k == 3 { 3.6 } else { 4.15 };
        w.note(4.0 * k as f32, len, n, v);
    }
    (bpm, "one held note at a time · 80 BPM".into())
}

/// Chords with the mod wheel slowly up and back down.
fn wheel_chords(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    let prog: [&[u8]; 3] = [&[45, 52, 57, 60, 64], &[41, 48, 57, 60, 65], &[43, 50, 55, 59, 62]];
    for (k, c) in prog.iter().enumerate() {
        let t = 3.8 * k as f32;
        w.chord(t, if k == 2 { 3.6 } else { 3.9 }, c, 0.62);
    }
    // up over six seconds, then back down by the last chord's end
    for k in 0..=56 {
        let t = 0.8 + 0.2 * k as f32;
        let x = if t < 7.0 { (t - 0.8) / 6.2 } else { 1.0 - (t - 7.0) / 4.2 };
        w.wheel(t, x.clamp(0.0, 1.0));
    }
    (bpm, "chords, the mod wheel up and down · 60 BPM".into())
}

/// A drone of four strings played in turn: the fifth, the tonic twice, the low tonic.
fn four_string_cycle(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    let cycle = [(43u8, 0.6f32), (48, 0.7), (48, 0.62), (36, 0.8)];
    for rep in 0..3 {
        for (k, &(n, v)) in cycle.iter().enumerate() {
            let t = rep as f32 * 3.6 + k as f32 * 0.9;
            let len = (2.6f32).min(11.4 - t);
            let v = v + 0.05 * w.rand();
            w.note(t, len, n, v);
        }
    }
    (bpm, "a four-string drone cycle · 60 BPM".into())
}

/// Two-note intervals held three seconds each: a fifth, a third, a second, then a chord.
fn held_intervals(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    let steps: [(f32, f32, &[u8]); 4] = [(0.0, 3.0, &[45, 52]), (3.2, 3.0, &[48, 52]), (6.4, 2.8, &[52, 53]), (9.4, 2.6, &[45, 57, 64])];
    for &(t, len, notes) in &steps {
        w.chord(t, len, notes, 0.72);
    }
    (bpm, "held intervals · 60 BPM".into())
}

/// A slow pentatonic line, one note every two beats, soft and hard, so each can play out.
fn sparse_drops(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(80.0);
    let line: [(f32, u8, f32); 9] = [(0.0, 69, 0.6), (2.0, 72, 0.8), (4.0, 76, 1.0), (5.0, 74, 0.45), (6.0, 72, 0.7), (8.0, 69, 0.9), (10.0, 67, 0.55), (11.0, 69, 0.5), (12.0, 64, 0.85)];
    for &(t, n, v) in &line {
        w.note(t, 1.8, n, v);
    }
    (bpm, "a sparse melody, soft and hard · 80 BPM".into())
}

/// Three notes held almost four seconds each, rising, for sounds that grow as they hold.
fn three_long_notes(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(60.0);
    for (k, &n) in [57u8, 60, 64].iter().enumerate() {
        let t = 3.9 * k as f32;
        w.note(t, if k == 2 { 3.4 } else { 3.6 }, n, 0.75);
    }
    (bpm, "three long notes".into())
}

/// A two-bar hand-drum pattern on three pitches, notes held so they can ring or rebound.
fn hand_drums(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(92.0);
    let (lo, mid, hi) = (43u8, 50u8, 55u8);
    let pat: [(f32, u8, f32, f32); 14] = [
        (0.0, lo, 0.9, 1.0), (1.0, mid, 0.4, 0.7), (1.5, mid, 0.4, 0.55), (2.0, hi, 0.9, 0.85), (3.0, lo, 0.4, 0.8), (3.5, mid, 0.4, 0.65),
        (4.0, lo, 0.9, 1.0), (5.0, hi, 0.4, 0.75), (5.5, hi, 0.2, 0.45), (5.75, mid, 0.2, 0.6), (6.0, lo, 0.9, 0.9), (7.0, mid, 0.2, 0.7), (7.25, hi, 0.2, 0.55), (7.5, hi + 2, 0.4, 0.8),
    ];
    for rep in 0..2 {
        for &(s, n, l, v) in &pat {
            let v = v + 0.05 * w.rand();
            w.note(rep as f32 * 8.0 + s, l, n, v);
        }
    }
    w.note(16.0, 1.0, lo, 1.0);
    (bpm, "a hand-drum pattern · 92 BPM".into())
}

/// Low notes held a beat or two, each a roll; higher notes roll faster.
fn rolls(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(90.0);
    let pat: [(f32, f32, u8, f32); 8] = [(0.0, 1.8, 36, 0.9), (2.0, 0.9, 41, 0.7), (3.0, 0.9, 43, 0.8), (4.0, 1.4, 36, 1.0), (5.5, 0.45, 48, 0.6), (6.0, 0.9, 31, 0.85), (7.0, 0.45, 43, 0.6), (7.5, 0.45, 45, 0.7)];
    for rep in 0..2 {
        for &(s, l, n, v) in &pat {
            w.note(rep as f32 * 8.0 + s, l, n, v);
        }
    }
    w.note(16.0, 2.8, 36, 1.0);
    (bpm, "drum rolls · 90 BPM".into())
}

/// A mono bass line whose long notes touch, so it glides between them.
fn gliding_bass(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(96.0);
    let line: [(f32, f32, u8); 17] = [
        (0.0, 1.5, 33), (1.5, 0.5, 45), (2.0, 1.0, 43), (3.0, 1.0, 40),
        (4.0, 1.5, 29), (5.5, 0.5, 41), (6.0, 1.0, 40), (7.0, 1.0, 38),
        (8.0, 1.5, 36), (9.5, 0.5, 48), (10.0, 1.0, 47), (11.0, 1.0, 43),
        (12.0, 1.5, 31), (13.5, 0.5, 43), (14.0, 1.0, 38), (15.0, 1.0, 35),
        (16.0, 3.5, 33),
    ];
    for &(t, l, n) in &line {
        // the short notes are detached, the rest slide into the next
        let len = if l < 1.0 { l * 0.7 } else { l + 0.04 };
        let v = 0.78 + 0.08 * w.rand() + if t % 4.0 == 0.0 { 0.1 } else { 0.0 };
        w.note(t, len.min(19.5 - t), n, v);
    }
    (bpm, "a gliding line · 96 BPM".into())
}

/// A slow bass with the mod wheel rising and falling in each bar, so it talks.
fn talking_bass(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(84.0);
    let roots = [40u8, 36, 38, 35];
    for (b, &r) in roots.iter().enumerate() {
        let t = 4.0 * b as f32;
        w.note(t, 1.6, r, 0.9);
        w.note(t + 2.0, 0.7, r, 0.7);
        w.note(t + 3.0, 0.45, r + 7, 0.75);
        w.note(t + 3.5, 0.45, r + 10, 0.7);
        // the wheel opens up and closes again over the bar
        for k in 0..16 {
            let x = k as f32 / 16.0;
            w.wheel(t + 4.0 * x, (std::f32::consts::PI * x).sin() * 0.9);
        }
    }
    w.note(16.0, 2.0, 40, 0.9);
    w.wheel(18.2, 0.0);
    (bpm, "a talking line, the mod wheel moving · 84 BPM".into())
}

/// A slow legato melody while the mod wheel stirs the gusts up and calms them.
fn wind_melody(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(72.0);
    let line: [(f32, u8); 8] = [(2.0, 64), (1.0, 67), (1.0, 69), (3.0, 71), (1.0, 69), (2.0, 67), (2.0, 64), (3.0, 62)];
    let mut t = 0.0;
    for (k, &(len, n)) in line.iter().enumerate() {
        let l = if k + 1 == line.len() { len } else { len + 0.03 };
        let v = 0.72 + 0.06 * w.rand();
        w.note(t, l, n, v);
        t += len;
    }
    for k in 0..=40 {
        let b = 4.0 + 0.25 * k as f32;
        let x = if b < 9.0 { (b - 4.0) / 5.0 } else { 1.0 - (b - 9.0) / 5.0 };
        w.wheel(b, x.clamp(0.0, 1.0) * 0.9);
    }
    (bpm, "a slow wind melody, the mod wheel stirring it · 72 BPM".into())
}

/// A modal line over a low tonic, sliding up into some notes (pitch bend, range 5).
fn sliding_line(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(76.0);
    // (beat, beats, note, bend up to, in units of 5 semitones: 0.4 is a whole tone)
    let line: [(f32, f32, u8, f32); 12] = [
        (0.0, 2.0, 48, 0.0), (2.0, 0.5, 55, 0.0), (2.5, 1.5, 60, 0.0), (4.0, 1.0, 61, 0.0), (5.0, 2.0, 63, 0.4), (7.0, 1.0, 64, 0.0),
        (8.0, 1.0, 61, 0.0), (9.0, 1.5, 60, 0.0), (10.5, 0.5, 58, 0.0), (11.0, 1.0, 56, 0.0), (12.0, 1.0, 53, 0.4), (13.0, 2.0, 60, 0.0),
    ];
    for &(t, len, n, up) in &line {
        let v = 0.75 + 0.1 * w.rand();
        w.note(t, len, n, v);
        if up > 0.0 {
            w.bend(t + 0.4, 0.35, 0.0, up);
            w.bend(t + len - 0.05, 0.0, 0.0, 0.0);
        }
    }
    (bpm, "a modal line with slides · 76 BPM".into())
}

/// Chords whose notes enter one a beat and hold: the engine makes the rhythm.
fn held_chord_rhythm(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(120.0);
    let prog: [[u8; 4]; 3] = [[45, 52, 57, 60], [41, 48, 53, 57], [43, 50, 55, 59]];
    for (k, c) in prog.iter().enumerate() {
        let t = 8.0 * k as f32;
        for (j, &n) in c.iter().enumerate() {
            let s = t + j as f32;
            w.note(s, t + 7.9 - s, n, 0.7 + 0.05 * j as f32);
        }
    }
    (bpm, "held chords, the engine keeps time · 120 BPM".into())
}

/// Harp-like chords rolled up from the bass, with a melody note on the third beat.
fn rolled_chords(w: &mut W) -> (f32, String) {
    let bpm = w.bpm(84.0);
    let prog: [([u8; 6], u8); 5] = [
        ([36, 43, 48, 52, 55, 60], 64),
        ([33, 40, 45, 48, 52, 57], 60),
        ([29, 36, 41, 45, 48, 53], 57),
        ([31, 38, 43, 47, 50, 55], 62),
        ([36, 43, 48, 52, 55, 60], 67),
    ];
    for (b, (c, top)) in prog.iter().enumerate() {
        let t = 3.0 * b as f32;
        let end = if b == 4 { t + 4.5 } else { t + 3.05 };
        for (j, &n) in c.iter().enumerate() {
            let s = t + 0.15 * j as f32;
            w.note(s, end - s, n, 0.55 + 0.05 * j as f32);
        }
        w.note(t + 2.0, end - t - 2.0, *top + 12, 0.75);
    }
    (bpm, "rolled chords · 84 BPM".into())
}
