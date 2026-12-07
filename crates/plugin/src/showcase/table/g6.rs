//! Showcase table, group 6: Rust, Huddle, Shard, Drip, Haze, Spiral, Helix, Bloom. Each factory preset of these engines
//! (as the preset menu groups them, by first part) with its role, the role's piece and
//! a transpose in semitones. Pieces 0..=2 are the shared ones in `showcase/mod.rs`;
//! 3 and up are this group's own, written in [`extra`].

use crate::showcase::Role::{self, *};
use crate::showcase::{Row, W, PIECE_END};

pub static ENTRIES: &[Row] = &[
    // Rust
    ("Old Cassette", Keys, 0, 0),
    ("Melting Lead", Lead, 0, 0),
    ("Dub Plate", Bass, 3, 0),
    ("Burial", Drone, 0, 0),
    ("Tape Bells", Bells, 3, 0),
    ("Warped Pad", Pad, 0, 0),
    ("Reel Pluck", Pluck, 0, 0),
    ("Worn Sub", SubBass, 0, 0),
    ("Power Cut", Percussion, 0, 0),
    ("Thrift Organ", Organ, 0, 0),
    // Huddle
    ("Gathering", Pad, 0, 0),
    ("Fireflies", Drone, 0, 0),
    ("Restless", Pad, 2, 0),
    ("Snap Lead", Lead, 0, 0),
    ("Huddle Bass", Bass, 1, 0),
    ("Slow Accord", Pad, 3, 0),
    ("Quick Lock", Pluck, 0, 0),
    ("Scatter", Pluck, 2, 0),
    ("Push Pull", Drone, 3, 0),
    ("Crowd Brass", Strings, 0, 0),
    // Shard
    ("Glass Shatter", Arp, 3, 0),
    ("Broken Lead", Lead, 0, 0),
    ("Chip Choir", Strings, 0, 0),
    ("Skip Bass", Bass, 0, 0),
    ("Data Rain", Texture, 0, 0),
    ("Glitch Drums", Percussion, 3, 0),
    ("Rewind Pad", Pad, 0, 0),
    ("Stutter Lead", Lead, 2, 0),
    ("Crunch Keys", Keys, 1, 0),
    ("Dead Pixel", Texture, 2, 0),
    // Drip
    ("Cave Drip", Texture, 0, 0),
    ("Brook", Pad, 0, 0),
    ("Plink Keys", Keys, 0, 0),
    ("Bubble Bass", Bass, 1, 0),
    ("Kettle", Pad, 3, 0),
    ("Water Drum", Percussion, 0, 0),
    ("Dew Keys", Keys, 1, 0),
    ("Faucet", Lead, 0, 0),
    ("Sonar Ping", Texture, 1, 0),
    ("Rain Garden", Pad, 2, 0),
    // Haze
    ("Breath Flute", Lead, 0, 0),
    ("Fog Pad", Pad, 0, 0),
    ("Spotlight", Drone, 0, 0),
    ("Tide", Pad, 3, 0),
    ("Steam Bass", Bass, 0, 0),
    ("Mist Organ", Organ, 1, 0),
    ("Whisper Choir", Strings, 0, 0),
    ("Air Pluck", Pluck, 0, 0),
    ("Static Bloom", Texture, 3, 0),
    ("Ghost Whistle", Lead, 2, 0),
    // Spiral
    ("Prime Bells", Bells, 3, 0),
    ("Golden Gong", Bells, 2, 0),
    ("Root Drone", Drone, 0, 0),
    ("Fibonacci Pad", Pad, 0, 0),
    ("Series Morph", Organ, 1, 0),
    ("Odd Bass", Bass, 0, 0),
    ("Bronze Keys", Bells, 1, 0),
    ("Glint Lead", Lead, 0, 0),
    ("Stepped Chimes", Texture, 0, 0),
    ("Prime Blocks", Percussion, 2, 0),
    // Helix
    ("Orbit Pad", Pad, 0, 0),
    ("Binaural Drone", Drone, 0, 0),
    ("Helix Lead", Lead, 0, 0),
    ("Pendulum", Pad, 1, 0),
    ("Spiral Stair", Arp, 4, 0),
    ("Turning Bass", Bass, 1, 0),
    ("Spin Pluck", Pluck, 0, 0),
    ("Sway Pad", Pad, 2, 0),
    ("Rotor Organ", Organ, 0, 0),
    ("Vortex", Lead, 2, -12),
    // Bloom
    ("Hold Note", Lead, 3, 0),
    ("Fifth Wail", Lead, 2, 0),
    ("Amp Wall", Pad, 0, 0),
    ("Clean Swell", Pad, 1, 0),
    ("Walk Up", Drone, 0, 12),
    ("Fuzz Bass", Bass, 0, 0),
    ("Clean Funk", Pluck, 3, 0),
    ("High Scream", Lead, 4, 0),
    ("Overtone Wash", Pad, 2, 0),
    ("Crunch Stabs", Pluck, 0, 0),
];

/// This group's own pieces: `variant` 3 and up of a role. Write ~13.5 s of music into `w`
/// (channel 1; [`W::bpm`] first) and return the tempo and the caption's style words
/// ("a slow waltz · 84 BPM"); `None` falls back to the shared piece `variant % 3`.
pub fn extra(w: &mut W, role: Role, variant: u8) -> Option<(f32, String)> {
    match (role, variant) {
        // three long chords, for sounds that take seconds to settle or turn
        (Pad, 3) => {
            let bpm = w.bpm(60.0);
            // Am9, Fmaj7, Cmaj7/E: the top two notes stay, the rest step down
            let prog: [([u8; 4], u8, f32); 3] = [([55, 60, 64, 71], 45, 0.62), ([53, 57, 64, 69], 41, 0.56), ([52, 55, 59, 64], 40, 0.5)];
            for (k, &(c, bass, vel)) in prog.iter().enumerate() {
                let t = k as f32 * 4.2;
                let len = if k == 2 { 3.9 } else { 4.35 };
                w.chord(t, len, &c, vel);
                w.note(t, len, bass, vel - 0.05);
            }
            Some((bpm, "three long chords · 60 BPM".into()))
        }
        // one held note at a time: the sound itself breaks each one into a rhythm
        (Arp, 3) => {
            let bpm = w.bpm(96.0);
            let line = [57u8, 60, 64, 62, 60, 65, 64, 59, 57, 64];
            for (k, &m) in line.iter().enumerate() {
                let vel = 0.72 + 0.08 * w.rand();
                w.note(k as f32 * 2.0, 1.85, m, vel);
            }
            Some((bpm, "held notes, broken into shards · 96 BPM".into()))
        }
        // slow notes climbing two octaves, each held so its strands can turn
        (Arp, 4) => {
            let bpm = w.bpm(72.0);
            let line = [45u8, 52, 57, 60, 64];
            for (k, &m) in line.iter().enumerate() {
                let len = if k + 1 == line.len() { 2.6 } else { 3.0 };
                w.note(k as f32 * 3.0, len, m, 0.7 - 0.03 * k as f32);
            }
            Some((bpm, "held notes, climbing · 72 BPM".into()))
        }
        // a dub line: long roots, space, and a pickup into the next bar
        (Bass, 3) => {
            let bpm = w.bpm(72.0);
            // (beat, length, semitones above the bar's root)
            let bar: [(f32, f32, i8); 5] = [(0.0, 1.3, 0), (1.5, 0.4, 0), (2.0, 0.9, 7), (3.0, 0.4, 3), (3.5, 0.4, 5)];
            let roots = [33u8, 33, 38, 31];
            for (b, &root) in roots.iter().enumerate() {
                let t = b as f32 * 4.0;
                for (j, &(s, l, step)) in bar.iter().enumerate() {
                    let last = b + 1 == roots.len() && j + 1 == bar.len();
                    // the last bar ends on the root instead of a pickup
                    let (l, step) = if last { (0.35, 0) } else { (l, step) };
                    let vel = if s == 0.0 { 0.9 } else { 0.68 + 0.06 * w.rand() };
                    w.note(t + s, l, (root as i8 + step) as u8, vel);
                }
            }
            Some((bpm, "a dub line · 72 BPM".into()))
        }
        // a broken, stuttering beat on pitched hits: low keys thump, high keys tick
        (Percussion, 3) => {
            let bpm = w.bpm(132.0);
            // (sixteenth, note, velocity)
            let a: [(u8, u8, f32); 9] = [(0, 36, 1.0), (3, 60, 0.5), (4, 48, 0.85), (6, 72, 0.45), (7, 36, 0.7), (10, 36, 0.9), (11, 67, 0.4), (12, 48, 0.9), (14, 72, 0.5)];
            let b: [(u8, u8, f32); 9] = [(0, 36, 1.0), (2, 72, 0.45), (5, 36, 0.75), (6, 60, 0.5), (8, 48, 0.85), (9, 67, 0.4), (11, 36, 0.8), (13, 55, 0.6), (15, 72, 0.5)];
            let n = (PIECE_END / w.at(4.0)).floor() as usize;
            for k in 0..n {
                let t = k as f32 * 4.0;
                let pat = if k % 2 == 0 { &a } else { &b };
                for &(s, m, vel) in pat {
                    let v = vel + 0.08 * w.rand();
                    w.note(t + s as f32 * 0.25, 0.12, m, v);
                }
                // every other bar ends in a ratchet: thirty-second notes falling
                if k % 2 == 1 {
                    for (j, m) in [79u8, 77, 74, 72].into_iter().enumerate() {
                        w.note(t + 3.5 + j as f32 * 0.125, 0.06, m, 0.55 - 0.05 * j as f32);
                    }
                }
            }
            Some((bpm, "a broken beat · 132 BPM".into()))
        }
        // held chords, the mod wheel pushed up and brought back on each
        (Texture, 3) => {
            let bpm = w.bpm(60.0);
            let chords: [([u8; 4], f32); 2] = [([45, 57, 60, 64], 0.0), ([41, 57, 60, 65], 6.0)];
            for &(c, t) in &chords {
                w.chord(t, 5.6, &c, 0.65);
                // up over 2.5 s, held a moment, down over 2 s
                let steps = 40;
                for k in 0..=steps {
                    let x = k as f32 / steps as f32;
                    let s = t + 0.4 + 4.6 * x;
                    let v = if x < 0.55 { x / 0.55 } else if x < 0.65 { 1.0 } else { 1.0 - (x - 0.65) / 0.35 };
                    w.wheel(s, v);
                }
            }
            w.wheel(12.0, 0.0);
            Some((bpm, "held chords, the wheel up and back".into()))
        }
        // long notes left to ring until the feedback blooms out of them
        (Lead, 3) => {
            let bpm = w.bpm(66.0);
            let line: [(f32, u8); 5] = [(3.0, 64), (1.0, 67), (4.0, 69), (2.0, 67), (4.0, 64)];
            let mut t = 0.0;
            for &(len, m) in &line {
                let vel = 0.78 + 0.06 * w.rand();
                w.note(t, len - 0.12, m, vel);
                t += len;
            }
            Some((bpm, "long notes that bloom · 66 BPM".into()))
        }
        // held notes bent up a whole step and back, with a shake at the end
        (Lead, 4) => {
            let bpm = w.bpm(76.0);
            w.note(0.0, 3.8, 69, 0.85);
            w.bend(1.5, 0.5, 0.0, 1.0);
            w.bend(3.2, 0.4, 1.0, 0.0);
            w.note(4.0, 1.85, 72, 0.75);
            w.note(6.0, 3.8, 74, 0.9);
            w.bend(7.0, 0.4, 0.0, 1.0);
            // a wide vibrato on the bent note
            for k in 0..4 {
                let s = 7.6 + 0.4 * k as f32;
                w.bend(s, 0.2, 1.0, 0.8);
                w.bend(s + 0.2, 0.2, 0.8, 1.0);
            }
            w.bend(9.3, 0.4, 1.0, 0.0);
            w.note(10.0, 1.85, 72, 0.72);
            w.note(12.0, 4.0, 69, 0.85);
            for k in 0..5 {
                let s = 13.2 + 0.5 * k as f32;
                w.bend(s, 0.25, 0.0, 0.2);
                w.bend(s + 0.25, 0.25, 0.2, 0.0);
            }
            Some((bpm, "held notes, bent · 76 BPM".into()))
        }
        // funk rhythm guitar: muted sixteenth scratches with accented chords
        (Pluck, 3) => {
            let bpm = w.bpm(104.0);
            // Em7 and A9, two bars each
            let prog = [[55u8, 59, 62, 67], [55, 59, 62, 67], [55, 57, 61, 64], [55, 57, 61, 64], [55, 59, 62, 67]];
            let accents = [0u8, 3, 6, 10, 12, 14];
            let ghosts = [1u8, 2, 5, 8, 9, 11, 13];
            for (k, c) in prog.iter().enumerate() {
                let t = k as f32 * 4.0;
                for s in 0..16u8 {
                    let len = if accents.contains(&s) { 0.18 } else if ghosts.contains(&s) { 0.08 } else { continue };
                    let vel = if accents.contains(&s) { 0.82 + 0.06 * w.rand() } else { 0.35 + 0.05 * w.rand() };
                    // the last bar stops on its last accent
                    if k + 1 == prog.len() && s > 6 {
                        break;
                    }
                    w.chord(t + s as f32 * 0.25, len, c, vel);
                }
            }
            Some((bpm, "funk scratches · 104 BPM".into()))
        }
        // one long note at a time, for sounds that change as a note is held (and mono parts)
        (Drone, 3) => {
            let bpm = w.bpm(60.0);
            for &(t, len, m, vel) in &[(0.0f32, 4.3f32, 45u8, 0.75f32), (4.4, 3.9, 48, 0.68), (8.4, 4.2, 45, 0.72)] {
                w.note(t, len, m, vel);
            }
            Some((bpm, "one long note at a time".into()))
        }
        // a music-box tune high up, over a slow lower note each bar
        (Bells, 3) => {
            let bpm = w.bpm(84.0);
            let tune: [(f32, f32, u8); 15] = [
                (0.0, 1.0, 76), (1.0, 1.0, 79), (2.0, 1.0, 84), (3.0, 1.0, 83), (4.0, 2.0, 79), (6.0, 1.0, 77), (7.0, 1.0, 76),
                (8.0, 1.0, 74), (9.0, 1.0, 76), (10.0, 2.0, 79), (12.0, 1.0, 81), (13.0, 1.0, 79), (14.0, 0.5, 76), (14.5, 0.5, 74), (15.0, 1.5, 72),
            ];
            for &(t, len, m) in &tune {
                let vel = if t.fract() == 0.0 && (t as u32).is_multiple_of(2) { 0.78 } else { 0.62 } + 0.05 * w.rand();
                w.note(t, len * 0.95, m, vel);
            }
            for (k, m) in [60u8, 57, 55, 60].into_iter().enumerate() {
                w.note(k as f32 * 4.0, 3.0, m, 0.5);
            }
            Some((bpm, "a music-box tune · 84 BPM".into()))
        }
        _ => None,
    }
}
