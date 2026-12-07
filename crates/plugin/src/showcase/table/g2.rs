//! Showcase table, group 2: Chorale, Epiano, Drums, Hollow, Swarm, Orbit, Strings, Wavetable. Each factory preset of these engines
//! (as the preset menu groups them, by first part) with its role, the role's piece and
//! a transpose in semitones. Pieces 0..=2 are the shared ones in `showcase/mod.rs`;
//! 3 and up are this group's own, written in [`extra`]: two-hand electric piano, a groove
//! for every drum kit, and the pieces a few odd sounds need.

use crate::showcase::gm::*;
use crate::showcase::Role::{self, *};
use crate::showcase::{Row, W};

pub static ENTRIES: &[Row] = &[
    // Chorale
    ("Aah Choir", Strings, 0, 0),
    ("Ooh Pad", Pad, 2, 0),
    ("Talking Bass", Bass, 0, 12),
    ("Soprano Lead", Lead, 2, 0),
    ("Robot Speech", Lead, 1, 0),
    ("Monk Drone", Drone, 1, 0),
    ("Small Voices", Strings, 3, 0),
    ("Hum Pluck", Arp, 0, 0),
    ("Whisper Pad", Pad, 1, 0),
    ("Wah Voice", Lead, 3, 0),
    // Epiano
    ("Suitcase", Keys, 3, 0),
    ("Bell Keys", Keys, 0, 0),
    ("Barking Tines", Keys, 4, 0),
    ("Reed Piano", Keys, 5, 0),
    ("Soft Reed", Keys, 1, 0),
    ("Tine Bass", Bass, 0, 0),
    ("Music Box", Bells, 3, 0),
    ("Wah Reed", Keys, 6, 0),
    ("Dream Tines", Keys, 7, 0),
    ("Round Keys", Keys, 8, 0),
    // Drums
    ("Boom Kit", Drums, 3, 0),
    ("House Kit", Drums, 4, 0),
    ("Electro Kit", Drums, 5, 0),
    ("Sub Kick", SubBass, 3, 0),
    ("Dusty Kit", Drums, 6, 0),
    ("Dry Kit", Drums, 7, 0),
    ("Hall Kit", Drums, 8, 0),
    ("Clank Kit", Drums, 9, 0),
    ("Timbale Kit", Drums, 10, 0),
    // Hollow
    ("Wood Marimba", Bells, 1, -12),
    ("Glass Bowl", Bells, 2, 0),
    ("Bowed Metal", Drone, 1, 0),
    ("Steel Flute", Lead, 0, 0),
    ("Gong Hit", Percussion, 3, 0),
    ("Thumb Piano", Pluck, 3, 0),
    ("Singing Glass", Pad, 0, 0),
    ("Wood Pipe", Lead, 2, 0),
    ("Tower Bells", Bells, 4, -12),
    ("Log Drum", Percussion, 1, 0),
    // Swarm
    ("Murmuration", Pad, 0, 0),
    ("Hive Lead", Lead, 0, 0),
    ("Calm Choir", Strings, 0, 0),
    ("Starling Drone", Drone, 3, 0),
    ("Dispersal Pad", Pad, 3, 0),
    ("Flock Bass", Bass, 0, 0),
    ("Homing Pluck", Arp, 0, 0),
    ("Dawn Chorus", Texture, 3, 0),
    ("Flutter Strings", Strings, 2, 0),
    ("Locust Rise", Texture, 4, 0),
    // Orbit
    ("Strange Bass", Bass, 0, 0),
    ("Butterfly Lead", Lead, 2, 0),
    ("Circuit Drone", Drone, 3, 5),
    ("Period Doubling", Texture, 0, 0),
    ("Spark Pluck", Arp, 2, 0),
    ("Scroll Bass", AcidBass, 1, 0),
    ("Storm Pad", Pad, 2, 0),
    ("Static Hits", Percussion, 2, 0),
    ("Tame Keys", Dynamics, 0, 0),
    // Strings
    ("Velvet Ensemble", Strings, 0, 0),
    ("Slow Swell", Pad, 0, 0),
    ("Bright Section", Strings, 2, 0),
    ("Cello Bass", Bass, 1, 12),
    ("Solo Viola", Lead, 2, -5),
    ("Shimmer Strings", Pad, 1, 0),
    ("String Stabs", Pluck, 0, 0),
    ("Static Strings", Strings, 4, 0),
    ("Pizzicato", Pluck, 4, 0),
    ("Tidal Strings", Drone, 3, 12),
    // Wavetable
    ("Scan Pad", Pad, 0, 0),
    ("Vowel Bass", Bass, 0, 0),
    ("Digital Bells", Bells, 1, 0),
    ("Sync Lead", Lead, 0, 0),
    ("Fold Sweep", Pad, 1, 0),
    ("Fold Growl", Bass, 3, 0),
    ("Stepped Pulse", Arp, 0, 0),
    ("Vowel Mist", Pad, 3, 0),
    ("Table Organ", Organ, 0, 0),
    ("Sync Brass", Pluck, 5, 0),
];

/// This group's own pieces: `variant` 3 and up of a role. Write ~13.5 s of music into `w`
/// (channel 1; [`W::bpm`] first) and return the tempo and the caption's style words
/// ("a slow waltz · 84 BPM"); `None` falls back to the shared piece `variant % 3`.
pub fn extra(w: &mut W, role: Role, variant: u8) -> Option<(f32, String)> {
    let (bpm, style) = match (role, variant) {
        (Keys, 3) => neo_soul(w),
        (Keys, 4) => soft_then_hard(w),
        (Keys, 5) => soul_groove(w),
        (Keys, 6) => funk_stabs(w),
        (Keys, 7) => pedalled_arpeggios(w),
        (Keys, 8) => jazz_comping(w),
        (Bells, 3) => lullaby(w),
        (Bells, 4) => peal(w),
        (Drums, 3) => boom_bap(w),
        (Drums, 4) => house(w),
        (Drums, 5) => electro(w),
        (Drums, 6) => lofi(w),
        (Drums, 7) => breakbeat(w),
        (Drums, 8) => half_time_fills(w),
        (Drums, 9) => industrial(w),
        (Drums, 10) => latin(w),
        (SubBass, 3) => kick_808(w),
        (Percussion, 3) => gong(w),
        (Pluck, 3) => kalimba(w),
        (Pluck, 4) => pizzicato(w),
        (Pluck, 5) => brass_stabs(w),
        (Strings, 3) => hymn(w),
        (Strings, 4) => comping(w),
        (Lead, 3) => wah_riff(w),
        (Drone, 3) => short_drone(w),
        (Pad, 3) => let_go(w),
        (Texture, 3) => birdsong(w),
        (Texture, 4) => riser(w),
        (Bass, 3) => wobble(w),
        _ => return None,
    };
    Some((bpm, format!("{style} · {bpm:.0} BPM")))
}

// ---------------------------------------------------------------------------------
// Helpers

/// Notes as (beat, length, note, velocity), from beat `t`.
fn notes(w: &mut W, t: f32, ns: &[(f32, f32, u8, f32)]) {
    for &(s, l, n, v) in ns {
        w.note(t + s, l, n, v);
    }
}

/// Change the sustain pedal at beat `t`: up, then down again just after.
fn pedal(w: &mut W, t: f32) {
    w.sustain(t, 0.0);
    w.sustain(t + 0.1, 1.0);
}

/// A chord rolled from the bottom up, `gap` beats between its notes.
fn roll(w: &mut W, t: f32, len: f32, ns: &[u8], gap: f32, v: f32) {
    for (k, &n) in ns.iter().enumerate() {
        let s = gap * k as f32;
        w.note(t + s, len - s, n, v - 0.03 * k as f32);
    }
}

/// Drum hits from step strings, a sixteenth a character, from beat `t`: `X` loud, `x`
/// medium, `o` soft, `.` a ghost note, `-` rest (spaces and `|` are only for reading).
/// `swing` delays every second sixteenth, in beats.
fn steps(w: &mut W, t: f32, swing: f32, lanes: &[(u8, &str)]) {
    for &(key, s) in lanes {
        for (i, c) in s.chars().filter(|c| !matches!(c, ' ' | '|')).enumerate() {
            let v = match c {
                'X' => 1.0,
                'x' => 0.78,
                'o' => 0.55,
                '.' => 0.3,
                _ => continue,
            };
            let at = i as f32 * 0.25 + if i % 2 == 1 { swing } else { 0.0 };
            let v = v + 0.04 * w.rand();
            w.note(t + at, 0.1, key, v);
        }
    }
}

/// Bars of a groove one after another, four beats each; returns the beat after the last.
fn kit_bars(w: &mut W, swing: f32, bars: &[&[(u8, &str)]]) -> f32 {
    for (k, lanes) in bars.iter().enumerate() {
        steps(w, k as f32 * 4.0, swing, lanes);
    }
    bars.len() as f32 * 4.0
}

// ---------------------------------------------------------------------------------
// Electric piano: two hands

/// Neo-soul in D: a bass note and its fifth in the left hand, seventh chords and a
/// little fill in the right, the pedal changed every bar.
fn neo_soul(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(84.0);
    // (bass, right-hand voicing, the fill on beats 2.5, 3 and 3.5)
    let bars: [(u8, [u8; 4], [u8; 3]); 4] = [
        (43, [59, 62, 66, 69], [74, 76, 78]),
        (42, [57, 61, 64, 69], [76, 73, 69]),
        (40, [55, 59, 62, 66], [71, 74, 78]),
        (45, [55, 59, 61, 66], [76, 73, 71]),
    ];
    for (k, &(bass, rh, fill)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t);
        w.note(t, 1.9, bass, 0.72);
        w.note(t + 2.5, 1.3, bass + 7, 0.55);
        w.chord(t, 1.4, &rh, 0.62);
        w.chord(t + 1.5, 0.5, &rh[1..], 0.48);
        for (j, &m) in fill.iter().enumerate() {
            let v = 0.6 + 0.05 * j as f32 + 0.04 * w.rand();
            w.note(t + 2.5 + 0.5 * j as f32, 0.45, m, v);
        }
    }
    pedal(w, 16.0);
    w.note(16.0, 2.2, 31, 0.7);
    w.note(16.0, 2.2, 43, 0.6);
    roll(w, 16.0, 2.2, &[57, 59, 62, 66, 69], 0.06, 0.6);
    w.sustain(18.2, 0.0);
    (bpm, "neo-soul chords, two hands")
}

/// Two bars played softly, round and clean, then the same chords hit hard, so they bark.
fn soft_then_hard(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(96.0);
    let em9 = [55u8, 59, 62, 66];
    let a13 = [55u8, 59, 61, 66];
    for (k, &(root, c)) in [(40u8, em9), (45, a13)].iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t);
        w.note(t, 3.8, root, 0.42);
        w.note(t, 3.8, root + 7, 0.36);
        w.chord(t, 2.0, &c, 0.36);
        w.chord(t + 2.5, 1.3, &c, 0.32);
        w.note(t + 2.0, 0.45, 71, 0.4);
        w.note(t + 3.5, 0.45, [74, 73][k], 0.38);
    }
    w.sustain(8.0, 0.0);
    for (k, &(root, c)) in [(40u8, em9), (45, a13)].iter().enumerate() {
        let t = 8.0 + k as f32 * 4.0;
        for (s, l) in [(0.0f32, 0.3f32), (0.75, 0.2), (1.5, 0.4), (2.5, 0.3), (3.0, 0.2), (3.5, 0.4)] {
            let v = 0.78 + 0.06 * w.rand();
            w.chord(t + s, l, &c, v);
        }
        for (s, l) in [(0.0f32, 0.6f32), (1.5, 0.4), (2.75, 0.5)] {
            w.note(t + s, l, root - 12, 0.8);
        }
    }
    w.note(16.0, 2.0, 28, 0.8);
    w.chord(16.0, 2.0, &[55, 59, 62, 66], 0.82);
    (bpm, "soft chords, then hard ones")
}

/// A soul groove in F: a walking boogie bass in the left hand, chord shots on the
/// backbeat in the right.
fn soul_groove(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(104.0);
    // (bass root, right-hand voicing): F7, Bb7, F7, C7, F7
    let bars: [(u8, [u8; 3]); 5] = [(41, [57, 63, 65]), (34, [56, 62, 65]), (41, [57, 63, 65]), (36, [58, 64, 67]), (41, [57, 63, 65])];
    for (k, &(root, rh)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        for (j, step) in [0u8, 4, 7, 9, 10, 9, 7, 4].into_iter().enumerate() {
            let v = if j % 2 == 0 { 0.72 } else { 0.58 } + 0.04 * w.rand();
            w.note(t + j as f32 * 0.5, 0.42, root + step, v);
        }
        for (s, l, v) in [(1.0f32, 0.4f32, 0.72f32), (2.5, 0.25, 0.55), (3.0, 0.4, 0.7), (3.75, 0.2, 0.5)] {
            w.chord(t + s, l, &rh, v);
        }
    }
    w.note(20.0, 2.0, 29, 0.8);
    w.note(20.0, 2.0, 41, 0.72);
    roll(w, 20.0, 2.0, &[57, 60, 65, 69], 0.05, 0.72);
    (bpm, "a soul groove, two hands")
}

/// Funk in E: a sixteenth-note bass in the left hand, short ninth-chord stabs in the right.
fn funk_stabs(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(100.0);
    let e9 = [56u8, 62, 66, 71];
    let a13 = [55u8, 61, 66, 71];
    let bars = [(40u8, e9), (40, e9), (45, a13), (40, e9), (40, e9)];
    for (k, &(r, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        let stabs = [(0.0f32, 0.95f32), (0.75, 0.5), (1.5, 0.8), (2.25, 0.5), (2.5, 0.8), (3.25, 0.5), (3.5, 0.95)];
        for (s, v) in stabs {
            if k == 4 && s > 2.0 {
                break;
            }
            w.chord(t + s, 0.18, &c, v);
        }
        if k < 4 {
            notes(w, t, &[(0.0, 0.4, r, 0.95), (0.75, 0.2, r, 0.6), (1.75, 0.2, r + 12, 0.7), (2.0, 0.3, r + 3, 0.75), (2.5, 0.3, r + 7, 0.8), (3.5, 0.2, r + 10, 0.7), (3.75, 0.2, r + 12, 0.6)]);
        } else {
            // the last bar: a run up, then one hit
            notes(w, t, &[(0.0, 0.4, r, 0.95), (1.0, 0.2, r + 3, 0.7), (1.25, 0.2, r + 5, 0.7), (1.5, 0.2, r + 7, 0.8), (1.75, 0.2, r + 10, 0.85)]);
            w.note(t + 2.0, 1.0, r, 1.0);
            w.note(t + 2.0, 1.0, r - 12, 0.9);
            w.chord(t + 2.0, 1.0, &c, 1.0);
        }
    }
    (bpm, "funky stabs over a bass line")
}

/// Slow, pedalled arpeggios that climb from the left hand into the right, a chord a bar.
fn pedalled_arpeggios(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(66.0);
    // (root, right-hand notes): Fmaj7, Em7, Dm9
    let bars: [(u8, [u8; 5]); 3] = [(41, [57, 60, 64, 67, 72]), (40, [55, 59, 62, 67, 71]), (38, [53, 57, 60, 64, 69])];
    for (k, &(root, rh)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        pedal(w, t);
        w.note(t, 1.0, root, 0.58);
        w.note(t + 0.5, 0.8, root + 7, 0.48);
        w.note(t + 1.0, 0.5, root + 12, 0.48);
        for (j, &n) in rh.iter().enumerate() {
            let v = 0.5 + 0.04 * j as f32 + 0.04 * w.rand();
            w.note(t + 1.5 + 0.5 * j as f32, 0.48, n, v);
        }
    }
    pedal(w, 12.0);
    roll(w, 12.0, 1.6, &[36, 43, 52, 55, 59, 62, 67], 0.12, 0.58);
    w.sustain(13.6, 0.0);
    (bpm, "slow arpeggios with the pedal")
}

/// Jazz: a bass note and rootless chords comped in the left hand, a swung melody in the
/// right, over ii–V–I–vi.
fn jazz_comping(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(120.0);
    let (dm9, g13, cmaj9, am9) = ([53u8, 57, 60, 64], [53u8, 57, 59, 64], [52u8, 55, 59, 62], [55u8, 59, 60, 64]);
    let bars = [(38u8, dm9), (43, g13), (36, cmaj9), (45, am9), (38, dm9), (43, g13)];
    for (k, &(bass, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        w.note(t, 1.8, bass, 0.62);
        w.note(t + 2.0, 1.8, bass + 7, 0.5);
        let comp: &[(f32, f32)] = if k % 2 == 0 { &[(0.0, 1.2), (1.66, 0.5)] } else { &[(0.66, 0.6), (2.0, 1.0), (3.66, 0.3)] };
        for &(s, l) in comp {
            let v = 0.48 + 0.05 * w.rand();
            w.chord(t + s, l, &c, v);
        }
    }
    let melody: [(f32, f32, u8); 33] = [
        (0.0, 1.5, 77), (1.66, 0.34, 76), (2.0, 0.66, 74), (2.66, 0.34, 72), (3.0, 1.0, 69),
        (4.66, 0.34, 71), (5.0, 0.66, 74), (5.66, 0.34, 77), (6.0, 0.66, 76), (6.66, 0.34, 74), (7.0, 1.0, 71),
        (8.66, 0.34, 71), (9.0, 1.0, 72), (10.0, 0.66, 76), (10.66, 0.34, 79), (11.0, 1.0, 83),
        (12.0, 2.0, 81), (14.66, 0.34, 79), (15.0, 1.0, 76),
        (16.0, 0.66, 74), (16.66, 0.34, 77), (17.0, 0.66, 81), (17.66, 0.34, 79), (18.0, 1.0, 77), (19.0, 0.66, 76), (19.66, 0.34, 74),
        (20.0, 1.0, 71), (21.0, 1.0, 74), (22.0, 1.66, 77), (23.66, 0.34, 74),
        (24.0, 1.5, 76), (24.0, 1.5, 36), (24.0, 1.5, 47),
    ];
    for &(s, l, n) in &melody {
        let v = 0.7 + 0.06 * w.rand();
        w.note(s, l * 0.95, n, v);
    }
    w.chord(24.0, 1.5, &cmaj9, 0.5);
    (bpm, "jazz comping under a melody")
}

// ---------------------------------------------------------------------------------
// Bells

/// A lullaby in 3/4: a broken chord a bar under a slow tune (the music box plays it two
/// octaves up).
fn lullaby(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(96.0);
    // (left-hand broken chord, tune as (beat, length, note))
    type Bar = ([u8; 3], &'static [(f32, f32, u8)]);
    let bars: [Bar; 6] = [
        ([48, 55, 60], &[(0.0, 2.0, 64), (2.0, 1.0, 67)]),
        ([43, 50, 55], &[(0.0, 1.0, 65), (1.0, 1.0, 64), (2.0, 1.0, 62)]),
        ([45, 52, 57], &[(0.0, 2.0, 64), (2.0, 1.0, 69)]),
        ([41, 48, 53], &[(0.0, 1.0, 67), (1.0, 1.0, 65), (2.0, 1.0, 64)]),
        ([48, 55, 60], &[(0.0, 1.0, 64), (1.0, 1.0, 67), (2.0, 1.0, 72)]),
        ([43, 50, 53], &[(0.0, 1.0, 74), (1.0, 1.0, 71), (2.0, 1.0, 67)]),
    ];
    for (k, (lh, tune)) in bars.iter().enumerate() {
        let t = k as f32 * 3.0;
        for (j, &n) in lh.iter().enumerate() {
            w.note(t + j as f32, 0.9, n, if j == 0 { 0.5 } else { 0.4 });
        }
        for &(s, l, n) in tune.iter() {
            let v = 0.66 + 0.05 * w.rand();
            w.note(t + s, l * 0.92, n, v);
        }
    }
    w.note(18.0, 1.6, 48, 0.5);
    w.note(18.0, 1.6, 55, 0.42);
    w.note(18.0, 1.6, 72, 0.62);
    (bpm, "a lullaby in three")
}

/// Six bells rung in rounds, then a change (Queens), then rounds again.
fn peal(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(133.0);
    let bells = [69u8, 67, 65, 64, 62, 60];
    let rows: [[usize; 6]; 3] = [[0, 1, 2, 3, 4, 5], [0, 2, 4, 1, 3, 5], [0, 1, 2, 3, 4, 5]];
    let mut t = 0.0;
    for row in &rows {
        for (k, &b) in row.iter().enumerate() {
            let v = if k == 5 { 0.85 } else { 0.72 } + 0.05 * w.rand();
            w.note(t, 0.9, bells[b], v);
            t += 1.0;
        }
        // the gap before the next row
        t += 1.0;
    }
    (bpm, "a peal of six bells")
}

// ---------------------------------------------------------------------------------
// Drum kits (General MIDI keys)

/// Boom-bap: a long kick, the snare on two and four, swung hats.
fn boom_bap(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(88.0);
    let a: &[(u8, &str)] = &[
        (KICK, "X--- ---x X-x- ----"),
        (SNARE, "---- X--- ---- X--."),
        (CLOSED, "x-o- x-o- x-o- x-o-"),
    ];
    let b: &[(u8, &str)] = &[
        (KICK, "X--- --x- --x- ---o"),
        (SNARE, "---- X--- ---. X---"),
        (CLOSED, "x-o- x-o- x-o- x---"),
        (OPEN, "---- ---- ---- --o-"),
    ];
    let fill: &[(u8, &str)] = &[
        (KICK, "X--- --x- --x- ----"),
        (SNARE, "---- X--- --.- X.xx"),
        (CLOSED, "x-o- x-o- x-o- ----"),
        (RIM, "---- ---- o--- ----"),
    ];
    w.note(0.0, 0.1, CRASH, 0.55);
    let end = kit_bars(w, 0.07, &[a, b, a, fill]);
    w.note(end, 0.1, KICK, 1.0);
    w.note(end, 0.1, CRASH, 0.7);
    (bpm, "a boom-bap beat")
}

/// House: four on the floor, a clap on two and four, open hats on the off-beat.
fn house(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(124.0);
    let a: &[(u8, &str)] = &[
        (KICK, "X--- X--- X--- X---"),
        (CLAP, "---- X--- ---- X---"),
        (CLOSED, "o-.. o-.. o-.. o-.o"),
        (OPEN, "--x- --x- --x- --x-"),
    ];
    let b: &[(u8, &str)] = &[
        (KICK, "X--- X--- X--- X---"),
        (CLAP, "---- X--- ---- X--o"),
        (CLOSED, "o-.. o-.. o-.. o-.."),
        (OPEN, "--x- --x- --x- --x-"),
        (RIM, "---o ---- -o-- ----"),
    ];
    let build: &[(u8, &str)] = &[
        (KICK, "X--- X--- X--- X---"),
        (CLAP, "---- X--- o-o- XxXX"),
        (CLOSED, "o-.. o-.. o-.. ----"),
        (OPEN, "--x- --x- --x- ----"),
    ];
    w.note(0.0, 0.1, CRASH, 0.6);
    let end = kit_bars(w, 0.0, &[a, b, a, b, a, build]);
    w.note(end, 0.1, KICK, 1.0);
    w.note(end, 0.1, CRASH, 0.75);
    (bpm, "a house groove")
}

/// Electro: a syncopated kick, a tight snare on two and four, sixteenth hats, cowbell
/// and a tom fill.
fn electro(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(120.0);
    let a: &[(u8, &str)] = &[
        (KICK, "X--- ---x --X- ----"),
        (SNARE, "---- X--- ---- X---"),
        (CLOSED, "xoxo xoxo xoxo xoxo"),
        (COWBELL, "---- ---- o--- ----"),
    ];
    let b: &[(u8, &str)] = &[
        (KICK, "X--- ---- --X- -x--"),
        (SNARE, "---- X--- ---- X---"),
        (CLOSED, "xoxo xoxo xoxo xo--"),
        (OPEN, "---- ---- ---- --o-"),
        (COWBELL, "---- --o- ---- o---"),
    ];
    let fill: &[(u8, &str)] = &[
        (KICK, "X--- ---x --X- ----"),
        (SNARE, "---- X--- ---- ----"),
        (CLOSED, "xoxo xoxo ---- ----"),
        (TOM_HI, "---- ---- X-x- ----"),
        (TOM_MID, "---- ---- ---- X-x-"),
        (TOM_LO, "---- ---- ---- ---X"),
    ];
    let end = kit_bars(w, 0.0, &[a, b, a, b, a, fill]);
    w.note(end, 0.1, KICK, 1.0);
    w.note(end, 0.1, CRASH, 0.7);
    (bpm, "an electro beat")
}

/// Lo-fi hip-hop: a lazy, heavily swung beat with ghost notes on the snare.
fn lofi(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(80.0);
    let a: &[(u8, &str)] = &[
        (KICK, "X--- ---o --X- ----"),
        (SNARE, "---- X--. ---- X-.-"),
        (CLOSED, "x-o- x-o- x-o- x-o-"),
    ];
    let b: &[(u8, &str)] = &[
        (KICK, "X--- --x- -x-- ----"),
        (SNARE, "--.- X--- ---. X---"),
        (CLOSED, "x-o- x-o- x-o- x---"),
        (OPEN, "---- ---- ---- --o-"),
    ];
    let end = kit_bars(w, 0.1, &[a, b, a, b]);
    w.note(end, 0.1, KICK, 0.9);
    w.note(end, 0.1, OPEN, 0.5);
    (bpm, "a lo-fi beat")
}

/// A fast breakbeat: the kick and snare chopped up, with soft ghost notes between.
fn breakbeat(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(172.0);
    let hats = "x-o- x-o- x-o- x-o-";
    let a: &[(u8, &str)] = &[(KICK, "X-X- ---- --XX ----"), (SNARE, "---- X--o -o-- X--o"), (CLOSED, hats)];
    let b: &[(u8, &str)] = &[(KICK, "X-X- ---- --XX ----"), (SNARE, "---- X--o -o-- --X-"), (CLOSED, hats)];
    let c: &[(u8, &str)] = &[(KICK, "--XX ---- --X- ----"), (SNARE, "-o-- X--o -o-- --X-"), (CLOSED, hats)];
    let fill: &[(u8, &str)] = &[(KICK, "X-X- ---- ---- ----"), (SNARE, "---- X--o .o.o XxXX"), (CLOSED, "x-o- x-o- ---- ----")];
    w.note(0.0, 0.1, CRASH, 0.7);
    w.note(16.0, 0.1, CRASH, 0.6);
    let end = kit_bars(w, 0.0, &[a, b, a, c, a, b, a, fill]);
    w.note(end, 0.1, KICK, 1.0);
    w.note(end, 0.1, CRASH, 0.75);
    (bpm, "a breakbeat")
}

/// A slow half-time beat in a big room, with long tom fills.
fn half_time_fills(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(76.0);
    let a: &[(u8, &str)] = &[(KICK, "X--- ---- --x- ----"), (SNARE, "---- ---- X--- ----"), (CLOSED, "x-o- x-o- x-o- x-o-")];
    let fill1: &[(u8, &str)] = &[
        (KICK, "X--- ---- --x- ----"),
        (SNARE, "---- ---- X--- ----"),
        (CLOSED, "x-o- x-o- ---- ----"),
        (TOM_HI, "---- ---- --ox ----"),
        (TOM_MID, "---- ---- ---- ox--"),
        (TOM_LO, "---- ---- ---- --xX"),
    ];
    let fill2: &[(u8, &str)] = &[
        (KICK, "X--- ---- ---- ----"),
        (SNARE, "---- ---- .oxX ----"),
        (CLOSED, "x-o- x-o- ---- ----"),
        (TOM_HI, "---- ---- ---- xx--"),
        (TOM_MID, "---- ---- ---- --x-"),
        (TOM_LO, "---- ---- ---- ---X"),
    ];
    w.note(0.0, 0.1, CRASH, 0.8);
    w.note(8.0, 0.1, CRASH, 0.75);
    let end = kit_bars(w, 0.0, &[a, fill1, a, fill2]);
    w.note(end, 0.1, KICK, 1.0);
    w.note(end, 0.1, TOM_LO, 0.9);
    (bpm, "a half-time beat with tom fills")
}

/// Industrial: a distorted kick, a noisy snare and low, clanging hats.
fn industrial(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(132.0);
    let a: &[(u8, &str)] = &[
        (KICK, "X--- X--x X--- X-x-"),
        (SNARE, "---- X--- ---- X---"),
        (CLOSED, "--x- --x- --x- --xo"),
        (RIM, "-o-- ---o -o-- ----"),
    ];
    let b: &[(u8, &str)] = &[
        (KICK, "X--- X--- X-x- X---"),
        (SNARE, "---- X--- ---- X-o-"),
        (CLOSED, "--x- --x- --x- ----"),
        (OPEN, "---- ---- ---- --x-"),
        (COWBELL, "---- ---o ---- ---o"),
    ];
    let fill: &[(u8, &str)] = &[(KICK, "X--- X--- X--- XxXx"), (SNARE, "---- X--- x-x- X-X-"), (CLOSED, "--x- --x- ---- ----")];
    let end = kit_bars(w, 0.0, &[a, b, a, fill, a, b]);
    w.note(end, 0.1, KICK, 1.0);
    w.note(end, 0.1, SNARE, 0.9);
    (bpm, "an industrial beat")
}

/// A Latin pattern on high, short drums: a clave on the rim, a cowbell, tom slaps and
/// open tones, and a roll on the ringing snare to end.
fn latin(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(110.0);
    let bell = "X-x- x-x- X-x- x-xx";
    let a: &[(u8, &str)] = &[
        (RIM, "X--- --X- ---- X---"),
        (COWBELL, bell),
        (TOM_HI, "---o x--- ---o --x-"),
        (TOM_MID, "---- ---- ---- X-X-"),
        (KICK, "---- --o- ---- ----"),
    ];
    let b: &[(u8, &str)] = &[
        (RIM, "---- X--- X--- ----"),
        (COWBELL, bell),
        (TOM_HI, "---o x--- ---o --x-"),
        (TOM_MID, "---- ---- ---- X-X-"),
        (TOM_LO, "---- ---- ---- ---o"),
        (KICK, "---- ---- --o- ----"),
    ];
    let fill: &[(u8, &str)] = &[
        (RIM, "---- X--- X--- ----"),
        (COWBELL, "X-x- x-x- ---- ----"),
        (SNARE, "---- ---- oxXx XxX-"),
        (TOM_MID, "---- ---- ---- ---X"),
    ];
    let end = kit_bars(w, 0.0, &[a, b, a, b, fill]);
    w.note(end, 0.1, TOM_LO, 1.0);
    w.note(end, 0.1, SNARE, 0.9);
    w.note(end, 0.1, CRASH, 0.6);
    (bpm, "a Latin pattern on hand drums")
}

/// The long kick alone, its pitch set by the wheel before each hit and sliding between
/// some: an 808 line in E minor.
fn kick_808(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(140.0);
    // (beat, semitones from the tuned pitch, where it slides to); bend range is 12
    let line: [(f32, i8, i8); 12] = [
        (0.0, 0, 0), (1.5, 0, 0), (2.75, 3, 0), (4.0, 5, 5), (5.5, 5, 5), (6.5, 7, 3),
        (8.0, 0, 0), (9.5, 0, 0), (10.75, -2, -2), (12.0, -4, -4), (13.5, -4, -2), (14.5, -2, 0),
    ];
    let hits = line.iter().copied().chain(line.iter().take(6).map(|&(b, s, to)| (b + 16.0, s, to))).chain([(24.0, 0, 0)]);
    for (b, s, to) in hits {
        let v = s as f32 / 12.0;
        w.bend(b, 0.0, v, v);
        let vel = if b.fract() == 0.0 { 0.95 } else { 0.8 };
        w.note(b, 0.2, 36, vel);
        if to != s {
            w.bend(b + 0.25, 0.5, v, to as f32 / 12.0);
        }
    }
    (bpm, "an 808 line on the pitch wheel")
}

// ---------------------------------------------------------------------------------
// Hollow, Swarm, Strings, Wavetable, Chorale

/// Gong strokes: a big one, smaller answers, a soft roll that swells into a second big
/// stroke, then one quiet last touch.
fn gong(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(60.0);
    notes(w, 0.0, &[
        (0.0, 1.0, 38, 1.0), (2.5, 1.0, 45, 0.45), (4.0, 1.0, 50, 0.6), (5.5, 1.0, 45, 0.5),
        (6.25, 0.2, 38, 0.3), (6.5, 0.2, 38, 0.4), (6.75, 0.2, 38, 0.55),
        (7.5, 1.0, 38, 1.0), (9.0, 1.0, 50, 0.35),
    ]);
    (bpm, "gong strokes and a roll")
}

/// A thumb-piano pattern: low and high tongues in turn, eighth notes over C, Am, F, G.
fn kalimba(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(108.0);
    let bars: [((u8, u8), [u8; 4]); 5] = [
        ((60, 55), [76, 79, 76, 72]),
        ((57, 52), [76, 72, 69, 72]),
        ((53, 60), [77, 72, 69, 72]),
        ((55, 50), [74, 71, 67, 74]),
        ((60, 55), [79, 76, 74, 72]),
    ];
    for (k, &((a, b), high)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        for j in 0..8 {
            let (n, v) = if j % 2 == 0 { (if (j / 2) % 2 == 0 { a } else { b }, 0.55) } else { (high[j / 2], 0.72) };
            let v = v + 0.06 * w.rand();
            w.note(t + j as f32 * 0.5, 0.45, n, v);
        }
    }
    roll(w, 20.0, 2.0, &[48, 55, 60, 64, 67, 72], 0.12, 0.7);
    (bpm, "a thumb-piano pattern")
}

/// A pizzicato tune in A minor: a plucked bass on the beat and a staccato melody in eighths.
fn pizzicato(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(116.0);
    // (bass on beats 1 and 3, bass on 2 and 4, eight melody notes)
    let bars: [(u8, u8, [u8; 8]); 5] = [
        (45, 40, [69, 72, 76, 72, 81, 76, 72, 76]),
        (40, 47, [71, 68, 64, 68, 76, 71, 68, 71]),
        (45, 40, [72, 69, 64, 69, 76, 72, 69, 72]),
        (38, 40, [74, 77, 74, 69, 71, 68, 64, 68]),
        (45, 40, [69, 72, 76, 81, 84, 81, 76, 72]),
    ];
    for (k, &(b1, b2, mel)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        for j in 0..4 {
            w.note(t + j as f32, 0.4, if j % 2 == 0 { b1 } else { b2 }, if j == 0 { 0.85 } else { 0.65 });
        }
        for (j, &m) in mel.iter().enumerate() {
            let v = if j % 2 == 0 { 0.75 } else { 0.58 } + 0.05 * w.rand();
            w.note(t + j as f32 * 0.5, 0.25, m, v);
        }
    }
    notes(w, 20.0, &[(0.0, 0.4, 33, 0.9), (0.0, 0.4, 45, 0.85), (0.0, 0.4, 69, 0.85), (0.0, 0.4, 76, 0.8)]);
    (bpm, "a pizzicato tune")
}

/// A brass-section riff: short and long stabs, soft ones and hard ones, in D minor.
fn brass_stabs(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(112.0);
    let dm = [57u8, 62, 65, 69];
    let bb = [58u8, 62, 65, 70];
    let c = [60u8, 64, 67, 72];
    let a7 = [57u8, 61, 64, 67];
    let hits = [(0.0f32, 0.3f32, 0.95f32), (0.75, 0.25, 0.45), (1.5, 0.8, 0.85), (2.5, 0.3, 0.4), (3.0, 0.3, 0.55), (3.5, 0.4, 1.0)];
    for (k, ch) in [dm, bb, c, a7, dm].iter().enumerate() {
        let t = k as f32 * 4.0;
        for &(s, l, v) in &hits {
            let v = if k == 4 { 0.95 } else { v };
            w.chord(t + s, l, ch, v);
        }
    }
    w.chord(20.0, 1.5, &[50, 57, 62, 65, 69], 1.0);
    (bpm, "brass stabs, soft and hard")
}

/// A four-part hymn in G, a chord every two beats, so each one opens from a hum.
fn hymn(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(72.0);
    // soprano, alto, tenor, bass
    let satb: [[u8; 4]; 8] = [
        [71, 67, 62, 55], [71, 67, 64, 52], [72, 67, 64, 48], [69, 66, 62, 50],
        [67, 64, 59, 52], [67, 64, 60, 48], [69, 66, 60, 50], [67, 62, 59, 43],
    ];
    for (k, c) in satb.iter().enumerate() {
        let len = if k == 7 { 1.8 } else { 1.96 };
        for (j, &n) in c.iter().enumerate() {
            w.note(k as f32 * 2.0, len, n, if j == 0 { 0.68 } else { 0.58 });
        }
    }
    (bpm, "a four-part hymn")
}

/// Rhythmic comping: seventh chords on a pushed rhythm over a bass note.
fn comping(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(108.0);
    let bars: [(u8, [u8; 4]); 5] = [
        (45, [57, 60, 64, 67]),
        (38, [57, 60, 62, 66]),
        (43, [55, 59, 62, 66]),
        (36, [55, 59, 60, 64]),
        (45, [57, 60, 64, 67]),
    ];
    for (k, &(bass, c)) in bars.iter().enumerate() {
        let t = k as f32 * 4.0;
        w.note(t, 1.4, bass, 0.7);
        w.note(t + 2.5, 1.0, bass, 0.6);
        for (s, l, v) in [(0.0f32, 1.2f32, 0.7f32), (1.5, 0.4, 0.55), (2.5, 1.0, 0.66), (3.5, 0.4, 0.5)] {
            w.chord(t + s, l, &c, v);
        }
    }
    w.note(20.0, 2.0, 45, 0.7);
    w.chord(20.0, 2.0, &[55, 60, 64, 71], 0.65);
    (bpm, "comping chords")
}

/// A riff in E minor pentatonic for a mono voice, bending up into its long notes.
fn wah_riff(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(96.0);
    // (beat, length, note, bend up into it)
    let a: &[(f32, f32, u8, bool)] = &[(0.0, 0.45, 52, false), (0.5, 0.2, 55, false), (0.75, 0.65, 57, false), (1.5, 1.0, 59, true), (2.5, 0.45, 57, false), (3.0, 0.45, 55, false), (3.5, 0.45, 52, false)];
    let b: &[(f32, f32, u8, bool)] = &[(0.0, 0.7, 62, false), (1.0, 1.4, 64, true), (2.5, 0.45, 62, false), (3.0, 0.9, 59, false)];
    let b2: &[(f32, f32, u8, bool)] = &[(0.0, 0.45, 62, false), (0.5, 0.45, 64, false), (1.0, 0.45, 67, false), (1.5, 1.4, 69, true), (3.0, 0.9, 67, false)];
    let end: &[(f32, f32, u8, bool)] = &[(0.0, 3.0, 64, true)];
    for (k, bar) in [a, b, a, b2, end].iter().enumerate() {
        let t = k as f32 * 4.0;
        for &(s, l, n, scoop) in bar.iter() {
            let v = 0.78 + 0.06 * w.rand();
            w.note(t + s, l, n, v);
            if scoop {
                w.bend(t + s, 0.3, -1.0, 0.0);
            }
        }
    }
    (bpm, "a riff, bending into long notes")
}

/// A held root and fifth with a slow line above, short enough for a long release.
fn short_drone(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(60.0);
    notes(w, 0.0, &[(0.0, 9.5, 33, 0.7), (0.5, 9.0, 40, 0.6), (1.0, 2.8, 57, 0.5), (3.5, 2.8, 60, 0.5), (6.0, 3.5, 64, 0.5)]);
    (bpm, "a held fifth with a slow line")
}

/// Dark chords held, then let go, with a gap after each so the release is heard.
fn let_go(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(64.0);
    for (k, &(bass, c)) in [(40u8, [55u8, 59, 64, 67]), (36, [55, 60, 64, 67]), (45, [57, 60, 64, 69])].iter().enumerate() {
        let t = k as f32 * 4.0;
        w.chord(t, 2.5, &c, 0.65);
        w.note(t, 2.5, bass, 0.55);
    }
    (bpm, "chords held, then let go")
}

/// Birdsong: short bursts of high notes with gaps between.
fn birdsong(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(120.0);
    let scale = [84u8, 86, 88, 91, 93, 96];
    for (k, &start) in [0.0f32, 3.0, 7.0, 10.0, 14.0, 17.0, 20.5].iter().enumerate() {
        let count = 3 + k % 4;
        let mut i = (k * 2) % scale.len();
        for j in 0..count {
            let v = 0.6 + 0.15 * w.rand();
            w.note(start + j as f32 * 0.25, 0.15, scale[i], v);
            let step = if w.rand() > 0.0 { 1 } else { scale.len() - 1 };
            i = (i + step) % scale.len();
        }
    }
    (bpm, "birdsong, short high notes")
}

/// A riser: two long held chords, the second higher, each growing more frantic.
fn riser(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(60.0);
    w.chord(0.0, 5.5, &[45, 52, 57], 0.7);
    w.chord(6.5, 5.5, &[50, 57, 62], 0.8);
    (bpm, "two long rises")
}

/// A half-time bass with long notes, so the tempo-synced wobble shows.
fn wobble(w: &mut W) -> (f32, &'static str) {
    let bpm = w.bpm(140.0);
    let line: [(f32, f32, u8); 6] = [(0.0, 2.5, 33), (3.0, 0.75, 33), (4.0, 3.5, 36), (8.0, 2.5, 29), (11.0, 0.75, 31), (12.0, 3.5, 28)];
    for pass in 0..2 {
        for (k, &(s, l, n)) in line.iter().enumerate() {
            let l = if pass == 1 && k == 5 { 3.0 } else { l };
            w.note(pass as f32 * 16.0 + s, l, n, if l > 1.0 { 0.9 } else { 0.75 });
        }
    }
    (bpm, "a half-time wobble line")
}
