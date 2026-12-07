//! Showcase songs 1–10: about 30 s each, every part on its own channel (part 1 on
//! channel 1). Each song writes one [`W`] per part and merges them. These are the
//! electronic half: house, drum and bass, lo-fi, synthwave, ambient, funk, chiptune,
//! techno, trance and dub, each from a different set of engines.

use super::chords::*;
use super::gm::*;
use super::{groove, Song, W};
use crate::demo::Timed;

pub fn songs() -> Vec<Song> {
    vec![deep_house(), acid_dnb(), lofi(), synthwave(), ambient(), funk(), chiptune(), techno(), trance(), dub()]
}

/// `N` writers at `bpm`, part k on channel k.
fn parts<const N: usize>(bpm: f32) -> [W; N] {
    std::array::from_fn(|k| {
        let mut w = W::new(k as u8);
        w.bpm(bpm);
        w
    })
}

/// All the parts' messages, merged and sorted.
fn mix<const N: usize>(ws: [W; N]) -> Vec<Timed> {
    let mut it = ws.into_iter();
    let mut out = it.next().expect("a part");
    for w in it {
        out.take(w);
    }
    out.done()
}

/// A drum hit at `t` beats.
fn hit(w: &mut W, t: f32, key: u8, v: f32) {
    w.note(t, 0.1, key, v);
}

/// Deep house at 122 BPM: a kit, a round bass, electric-piano chords and a pad.
fn deep_house() -> Song {
    let bpm = 122.0;
    let [mut kit, mut bass, mut keys, mut pad] = parts(bpm);
    let prog = [AM9, DM9, FMAJ7, EM7];
    let roots = [33u8, 38, 29, 28];
    let bars = 14; // 14 bars at 122 BPM ≈ 27.5 s
    for b in 0..bars {
        let t = b as f32 * 4.0;
        if b >= 1 {
            groove(&mut kit, t, 0, b + 1 == bars, b);
        } else {
            for k in 0..4 {
                kit.note(t + k as f32, 0.1, 36, 1.0);
            }
        }
        let (c, root) = (prog[(b / 2) % 4], roots[(b / 2) % 4]);
        if b >= 2 {
            for (s, l, step) in [(0.0f32, 0.4f32, 0u8), (0.75, 0.2, 12), (1.5, 0.4, 0), (2.5, 0.4, 7), (3.25, 0.2, 12), (3.5, 0.4, 0)] {
                bass.note(t + s, l, root + step, if s.fract() == 0.0 { 0.9 } else { 0.7 });
            }
        }
        if b >= 4 {
            for (s, l) in [(0.5f32, 0.4f32), (1.75, 0.3), (2.5, 0.9)] {
                keys.chord(t + s, l, &c, 0.6);
            }
        }
        if b % 2 == 0 {
            pad.chord(t, 7.8, &c, 0.5);
        }
    }
    Song {
        name: "Late Night House",
        style: "deep house · 122 BPM",
        tempo: bpm,
        parts: vec![("House Kit", 0.0), ("Walnut Bass", 5.0), ("Suitcase", -9.0), ("Warm Pad", -3.0)],
        events: mix([kit, bass, keys, pad]),
    }
}

/// Acid drum and bass at 174 BPM: a pad and an acid line alone, then a two-step kit
/// and a sub, a break with the acid line bare, and a last run to a crash.
fn acid_dnb() -> Song {
    let bpm = 174.0;
    let [mut kit, mut acid, mut sub, mut pad] = parts(bpm);
    // two bars a chord: A minor, A minor, D minor, E minor
    let prog = [AM, AM, DM, EM];
    let shift = [0i8, 0, 5, -5];
    let subs = [33u8, 33, 26, 28];
    // (sixteenth, semitones above the root, accent, slide)
    let pat: [(u8, i8, bool, bool); 12] = [
        (0, 0, true, false), (2, 12, false, false), (3, 0, false, true), (4, 3, false, false), (6, 0, true, false), (7, 12, false, false),
        (8, 10, false, true), (9, 12, true, false), (11, 0, false, false), (12, 7, true, true), (13, 5, false, false), (14, 3, false, true),
    ];
    let bars = 20; // 20 bars at 174 BPM ≈ 27.6 s
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let k = (b / 2) % 4;
        if b % 2 == 0 {
            let len = if b + 2 >= bars { 7.6 } else { 8.1 };
            pad.chord(t, len, &prog[k], if (12..14).contains(&b) { 0.7 } else { 0.55 });
        }
        // the acid line: sparse for two bars, then all of it, an octave jump in the last run
        if (2..19).contains(&b) {
            for (j, &(s, step, accent, slide)) in pat.iter().enumerate() {
                if b < 4 && j % 2 == 1 {
                    continue;
                }
                let up = if b >= 14 && b % 2 == 1 && s >= 8 { 12 } else { 0 };
                let note = (45 + shift[k] + step + up) as u8;
                let len = if slide { 0.3 } else { 0.13 };
                let v = if accent { 0.95 } else { 0.55 + 0.08 * acid.rand() };
                acid.note(t + s as f32 * 0.25, len, note, v);
            }
        }
        if b == 19 {
            acid.note(t, 2.0, 45, 0.9);
        }
        let in_groove = (4..12).contains(&b) || (14..19).contains(&b);
        if in_groove {
            let first = if b < 12 { 4 } else { 14 };
            groove(&mut kit, t, 1, b == 11 || b == 18, b - first);
            let root = subs[k];
            sub.note(t, 2.4, root, 0.9);
            sub.note(t + 2.75, 1.1, root, 0.75);
        }
        if b == 13 {
            // a snare roll into the drop
            for s in 0..16 {
                hit(&mut kit, t + s as f32 * 0.25, SNARE, 0.3 + 0.045 * s as f32);
            }
        }
        if b == 19 {
            hit(&mut kit, t, KICK, 1.0);
            hit(&mut kit, t, CRASH, 0.9);
            sub.note(t, 3.5, 33, 0.9);
        }
    }
    Song {
        name: "Acid Rush",
        style: "acid drum and bass · 174 BPM",
        tempo: bpm,
        parts: vec![("Dry Kit", -2.0), ("Acid Line", -4.0), ("Wobble Bass", -3.0), ("Glass Cloud", 2.0)],
        events: mix([kit, acid, sub, pad]),
    }
}

/// Lo-fi hip-hop at 80 BPM: lazy ninth chords, a swung kit, a round bass and a dripping
/// melody, over a foggy pad.
fn lofi() -> Song {
    let bpm = 80.0;
    let [mut kit, mut keys, mut bass, mut lead, mut pad] = parts(bpm);
    let prog = [DM9, G13, CMAJ9, AM9];
    let roots = [38u8, 31, 36, 33];
    let swing = 0.1;
    let melody: [&[(f32, f32, u8)]; 6] = [
        &[(0.0, 0.5, 74), (0.5, 1.0, 76), (1.5, 1.4, 72), (3.0, 1.0, 69)],
        &[(0.5, 0.5, 71), (1.0, 0.75, 74), (1.75, 0.75, 76), (2.5, 1.5, 77)],
        &[(0.0, 1.0, 79), (1.0, 0.5, 76), (1.5, 0.5, 74), (2.0, 2.0, 72)],
        &[(0.5, 0.5, 71), (1.0, 0.5, 72), (1.5, 1.5, 76), (3.0, 1.0, 74)],
        &[(0.0, 1.0, 72), (1.0, 1.0, 69), (2.5, 1.5, 74)],
        &[(0.5, 3.0, 76)],
    ];
    let bars = 9; // 9 bars at 80 BPM = 27 s
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let last = b + 1 == bars;
        let (c, root) = if last { (CMAJ9, 36) } else { (prog[b % 4], roots[b % 4]) };
        pad.chord(t, if last { 3.6 } else { 4.05 }, &c, 0.5);
        if last {
            keys.chord(t, 3.6, &c, 0.6);
        } else {
            for (s, l) in [(0.0f32, 1.5f32), (1.5 + swing, 0.35), (2.5 + swing, 1.2)] {
                let v = 0.5 + 0.08 * keys.rand();
                keys.chord(t + s, l, &c, v);
            }
        }
        if (1..8).contains(&b) {
            groove(&mut kit, t, 2, b == 7, b - 1);
            bass.note(t, 1.4, root, 0.85);
            bass.note(t + 2.5 + swing, 0.4, root + 7, 0.65);
            let next = roots[(b + 1) % 4];
            bass.note(t + 3.5 + swing, 0.4, next + 1, 0.6);
        }
        if last {
            hit(&mut kit, t, KICK, 0.9);
            bass.note(t, 3.5, root, 0.85);
        }
        if b >= 3 {
            for &(s, l, n) in melody[b - 3] {
                let s = if s.fract() == 0.5 { s + swing } else { s };
                let v = 0.62 + 0.1 * lead.rand();
                lead.note(t + s, l, n, v);
            }
        }
    }
    Song {
        name: "Rainy Window",
        style: "lo-fi hip-hop · 80 BPM",
        tempo: bpm,
        parts: vec![("Dusty Kit", 0.0), ("Round Keys", -8.0), ("Steel Bass", 1.0), ("Plink Keys", -6.0), ("Fog Pad", -5.0)],
        events: mix([kit, keys, bass, lead, pad]),
    }
}

/// Synthwave at 108 BPM: a pad and a plucked arpeggio, then a gated kit and driving
/// octave bass, then a sync lead, and a last chord.
fn synthwave() -> Song {
    let bpm = 108.0;
    let [mut kit, mut bass, mut pad, mut lead, mut arp] = parts(bpm);
    let prog = [AM, F, C, G];
    let roots = [33u8, 29, 36, 31];
    let tune: [&[(f32, f32, u8)]; 8] = [
        &[(0.0, 1.5, 76), (1.5, 0.5, 74), (2.0, 1.0, 72), (3.0, 1.0, 74)],
        &[(0.0, 2.0, 76), (2.0, 1.0, 77), (3.0, 1.0, 76)],
        &[(0.0, 1.5, 79), (1.5, 0.5, 76), (2.0, 2.0, 72)],
        &[(0.0, 3.0, 74), (3.0, 1.0, 71)],
        &[(0.0, 1.5, 81), (1.5, 0.5, 79), (2.0, 1.0, 76), (3.0, 1.0, 79)],
        &[(0.0, 1.0, 77), (1.0, 1.0, 76), (2.0, 2.0, 72)],
        &[(0.0, 1.0, 79), (1.0, 2.0, 84), (3.0, 1.0, 83)],
        &[(0.0, 1.0, 79), (1.0, 1.0, 74), (2.0, 2.0, 71)],
    ];
    let order = [0usize, 1, 2, 3, 4, 3, 2, 1];
    let bars = 12;
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let (c, root) = (prog[b % 4], roots[b % 4]);
        pad.chord(t, 3.95, &c, 0.55);
        let tones = [c[0], c[1], c[2], c[3], c[1] + 12];
        for s in 0..16 {
            let n = tones[order[s % 8]] + 12;
            let v = if s % 4 == 0 { 0.75 } else { 0.5 };
            arp.note(t + s as f32 * 0.25, 0.2, n, v);
        }
        if b >= 2 {
            for s in 0..8 {
                let step = if s % 4 == 3 { 12 } else { 0 };
                bass.note(t + s as f32 * 0.5, 0.42, root + step, if s % 2 == 0 { 0.9 } else { 0.7 });
            }
            hit(&mut kit, t, KICK, 1.0);
            hit(&mut kit, t + 2.0, KICK, 1.0);
            if b % 2 == 1 {
                hit(&mut kit, t + 2.5, KICK, 0.7);
            }
            hit(&mut kit, t + 1.0, SNARE, 1.0);
            hit(&mut kit, t + 3.0, SNARE, 1.0);
            for s in 0..8 {
                hit(&mut kit, t + s as f32 * 0.5, CLOSED, if s % 2 == 0 { 0.6 } else { 0.4 });
            }
            if b == 2 || b == 8 {
                hit(&mut kit, t, CRASH, 0.8);
            }
            if b == 7 || b == 11 {
                for (s, tom) in [(3.0f32, TOM_HI), (3.25, TOM_MID), (3.5, TOM_LO), (3.75, TOM_LO)] {
                    hit(&mut kit, t + s, tom, 0.8);
                }
            }
        }
        if (4..12).contains(&b) {
            for &(s, l, n) in tune[b - 4] {
                let v = 0.75 + 0.06 * lead.rand();
                lead.note(t + s, l * 0.95, n, v);
            }
        }
    }
    // the last chord
    let t = bars as f32 * 4.0;
    pad.chord(t, 2.0, &AM, 0.6);
    bass.note(t, 2.0, 33, 0.9);
    lead.note(t, 2.0, 81, 0.8);
    arp.note(t, 0.5, 81, 0.7);
    hit(&mut kit, t, KICK, 1.0);
    hit(&mut kit, t, CRASH, 0.9);
    Song {
        name: "Neon Highway",
        style: "synthwave · 108 BPM",
        tempo: bpm,
        parts: vec![("Electro Kit", 0.0), ("Sweep Bass", 0.0), ("Space Pad", -5.0), ("Hard Sync Lead", 0.0), ("Spectral Pluck", 0.0)],
        events: mix([kit, bass, pad, lead, arp]),
    }
}

/// Ambient drift at 60 BPM: a low drone, slow chords that overlap, a flock of voices
/// high up, a few bells and a gliding line, with no drums.
fn ambient() -> Song {
    let bpm = 60.0;
    let [mut drone, mut pad, mut flock, mut bells, mut line] = parts(bpm);
    drone.note(0.0, 23.0, 33, 0.7);
    drone.note(1.0, 22.0, 40, 0.55);
    for (k, c) in [AM9, FMAJ7, CMAJ9, EM7].iter().enumerate() {
        let len = if k == 3 { 6.3 } else { 6.6 };
        pad.chord(2.0 + 6.0 * k as f32, len, c, 0.55);
    }
    for &(t, l, n) in &[(7.0f32, 7.5f32, 76u8), (13.0, 7.0, 72), (18.0, 5.5, 79)] {
        flock.note(t, l, n, 0.55);
    }
    for &(t, n) in &[(4.0f32, 84u8), (6.5, 79), (10.0, 81), (12.5, 76), (16.0, 88), (18.5, 84), (21.0, 79), (23.5, 76)] {
        let v = 0.55 + 0.1 * bells.rand();
        bells.note(t, 1.5, n, v);
    }
    for &(t, l, n) in &[(9.0f32, 3.0f32, 69u8), (12.0, 2.0, 72), (14.0, 3.0, 71), (17.0, 2.0, 67), (19.0, 4.0, 69)] {
        line.note(t, l + 0.05, n, 0.65);
    }
    line.bend(9.0, 0.6, -0.15, 0.0);
    line.bend(19.0, 0.8, -0.15, 0.0);
    Song {
        name: "Slow Tide",
        style: "ambient drift · 60 BPM",
        tempo: bpm,
        parts: vec![("Endless Frond", -1.0), ("Shoreline", 5.0), ("Murmuration", -2.0), ("Prime Bells", -1.0), ("Space Signal", 0.0)],
        events: mix([drone, pad, flock, bells, line]),
    }
}

/// Funk at 104 BPM: a clav riff alone, then the kit and a slap bass, a scratching
/// guitar, brass stabs, a bridge on the fourth, and a last hit together.
fn funk() -> Song {
    let bpm = 104.0;
    let [mut kit, mut bass, mut clav, mut guitar, mut brass] = parts(bpm);
    const E7: [u8; 4] = [55, 59, 62, 64];
    const A9: [u8; 4] = [55, 59, 61, 64];
    let bars = 12;
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let bridge = (8..10).contains(&b) || b % 4 == 3 && b < 8;
        let (c, root) = if bridge { (A9, 33u8) } else { (E7, 28u8) };
        // the clav: sixteenths, accents on the one and the "a" of two
        for &(s, acc) in &[(0u8, true), (2, false), (3, false), (6, true), (8, false), (10, false), (11, true), (14, false)] {
            let v = if acc { 0.85 } else { 0.55 + 0.06 * clav.rand() };
            clav.chord(t + s as f32 * 0.25, 0.18, &c[1..], v);
        }
        if b >= 1 {
            // the kit: syncopated kick, backbeat, ghost notes and sixteenth hats
            for &(s, key, v) in &[(0.0f32, KICK, 1.0f32), (0.75, KICK, 0.7), (2.5, KICK, 0.9), (1.0, SNARE, 1.0), (3.0, SNARE, 1.0), (1.75, SNARE, 0.25), (2.25, SNARE, 0.2), (3.75, SNARE, 0.3)] {
                hit(&mut kit, t + s, key, v);
            }
            for s in 0..16 {
                if s == 14 && b % 2 == 1 {
                    hit(&mut kit, t + 3.5, OPEN, 0.55);
                } else {
                    hit(&mut kit, t + s as f32 * 0.25, CLOSED, if s % 2 == 0 { 0.55 } else { 0.3 });
                }
            }
            if b == 1 || b == 8 {
                hit(&mut kit, t, CRASH, 0.8);
            }
            if b == 7 || b == 11 {
                for (s, tom) in [(3.0f32, TOM_HI), (3.25, TOM_MID), (3.5, TOM_LO), (3.75, TOM_LO)] {
                    hit(&mut kit, t + s, tom, 0.8);
                }
            }
            // the slap bass: root, octave pops, a run up to the next bar
            for &(s, l, step, v) in &[(0.0f32, 0.4f32, 0u8, 1.0f32), (0.75, 0.2, 12, 0.8), (1.5, 0.25, 0, 0.75), (2.0, 0.2, 10, 0.7), (2.5, 0.4, 3, 0.85), (3.0, 0.2, 5, 0.7), (3.5, 0.2, 12, 0.85), (3.75, 0.2, 10, 0.65)] {
                bass.note(t + s, l, root + step, v);
            }
        }
        if b >= 2 {
            // the guitar: muted scratches with the backbeat accented
            for s in 0..16 {
                if s % 4 == 0 && s != 4 && s != 12 {
                    continue;
                }
                let v = if s == 4 || s == 12 { 0.8 } else { 0.35 };
                guitar.chord(t + s as f32 * 0.25, 0.12, &[c[2] + 12, c[3] + 12], v);
            }
        }
        if b >= 4 {
            let up = [c[1] + 12, c[2] + 12, c[3] + 12];
            if bridge && b >= 8 {
                brass.chord(t, 2.5, &up, 0.7);
                brass.chord(t + 3.5, 0.3, &up, 0.85);
            } else {
                brass.chord(t + 0.0, 0.3, &up, 0.85);
                brass.chord(t + 2.75, 0.2, &up, 0.75);
                if b % 2 == 1 {
                    brass.chord(t + 3.5, 0.3, &up, 0.8);
                }
            }
        }
    }
    // a last hit together, on E
    let t = bars as f32 * 4.0;
    hit(&mut kit, t, KICK, 1.0);
    hit(&mut kit, t, CRASH, 1.0);
    bass.note(t, 0.8, 28, 1.0);
    clav.chord(t, 0.5, &E7[1..], 0.9);
    guitar.chord(t, 0.5, &[E7[2] + 12, E7[3] + 12], 0.8);
    brass.chord(t, 0.8, &[E7[1] + 12, E7[2] + 12, E7[3] + 12], 0.9);
    Song {
        name: "Sunday Strut",
        style: "funk · 104 BPM",
        tempo: bpm,
        parts: vec![("Boom Kit", 0.0), ("FM Slap Bass", -2.0), ("Funk Clav", -3.0), ("Clean Funk", -8.0), ("Crowd Brass", -2.0)],
        events: mix([kit, bass, clav, guitar, brass]),
    }
}

/// Chiptune at 150 BPM: a fast arpeggio, a bouncing bass and glitch drums, then a square
/// lead with a tune in two halves, and a last chord.
fn chiptune() -> Song {
    let bpm = 150.0;
    let [mut lead, mut bass, mut arp, mut drums] = parts(bpm);
    let tones = [[60u8, 64, 67, 72], [59, 62, 67, 71], [57, 60, 64, 69], [57, 60, 65, 69]];
    let roots = [36u8, 31, 33, 29];
    let tune: [&[(f32, f32, u8)]; 8] = [
        &[(0.0, 0.5, 72), (0.5, 0.5, 76), (1.0, 1.0, 79), (2.0, 0.5, 76), (2.5, 0.5, 79), (3.0, 1.0, 84)],
        &[(0.0, 1.0, 83), (1.0, 0.5, 79), (1.5, 0.5, 74), (2.0, 1.0, 71), (3.0, 1.0, 74)],
        &[(0.0, 1.5, 76), (1.5, 0.5, 72), (2.0, 1.0, 69), (3.0, 0.5, 72), (3.5, 0.5, 76)],
        &[(0.0, 1.0, 77), (1.0, 1.0, 76), (2.0, 2.0, 74)],
        &[(0.0, 0.5, 72), (0.5, 0.5, 76), (1.0, 1.0, 79), (2.0, 0.5, 84), (2.5, 0.5, 83), (3.0, 1.0, 79)],
        &[(0.0, 0.5, 81), (0.5, 0.5, 79), (1.0, 1.0, 74), (2.0, 1.0, 79), (3.0, 1.0, 83)],
        &[(0.0, 1.0, 84), (1.0, 0.5, 83), (1.5, 0.5, 81), (2.0, 2.0, 76)],
        &[(0.0, 0.5, 77), (0.5, 0.5, 79), (1.0, 1.0, 81), (2.0, 2.0, 83)],
    ];
    let order = [0usize, 1, 2, 3, 2, 1, 0, 1, 2, 3, 2, 3, 1, 2, 3, 2];
    let bars = 16;
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let (c, root) = (tones[b % 4], roots[b % 4]);
        for (s, &o) in order.iter().enumerate() {
            let v = if s % 4 == 0 { 0.7 } else { 0.5 };
            arp.note(t + s as f32 * 0.25, 0.2, c[o], v);
        }
        if b >= 2 {
            for s in 0..8 {
                let n = if s % 2 == 0 { root } else { root + 12 };
                bass.note(t + s as f32 * 0.5, 0.4, n, if s % 2 == 0 { 0.9 } else { 0.7 });
            }
            for &(s, n, v) in &[(0.0f32, 36u8, 1.0f32), (1.0, 55, 0.8), (1.5, 36, 0.7), (2.0, 36, 0.9), (3.0, 55, 0.85)] {
                drums.note(t + s, 0.15, n, v);
            }
            for s in 0..4 {
                drums.note(t + s as f32 + 0.5, 0.08, 79, 0.35);
            }
            if b % 4 == 3 {
                for s in 0..4 {
                    drums.note(t + 3.0 + s as f32 * 0.25, 0.1, 60 - 3 * s as u8, 0.6 + 0.1 * s as f32);
                }
            }
        }
        if b >= 4 {
            // the tune twice; the second time ends climbing
            let k = if b >= 12 { if b == 15 { 7 } else { b - 12 } } else { b - 4 };
            for &(s, l, n) in tune[k] {
                let v = 0.75 + 0.08 * lead.rand();
                lead.note(t + s, l * 0.88, n, v);
            }
        }
    }
    let t = bars as f32 * 4.0;
    lead.note(t, 2.0, 84, 0.85);
    arp.chord(t, 2.0, &[60, 64, 67], 0.6);
    bass.note(t, 2.0, 36, 0.9);
    drums.note(t, 0.2, 36, 1.0);
    Song {
        name: "Pixel Quest",
        style: "chiptune · 150 BPM",
        tempo: bpm,
        parts: vec![("Square Lead", 4.0), ("Glider Bass", 1.0), ("Stepped Pulse", -1.0), ("Glitch Drums", 3.0)],
        events: mix([lead, bass, arp, drums]),
    }
}

/// Techno at 130 BPM: a four-on-the-floor kick builds into a ratcheting bass, metal hits,
/// minor stabs and a radio texture, with a break without the kick before the last run.
fn techno() -> Song {
    let bpm = 130.0;
    let [mut kit, mut bass, mut metal, mut stab, mut radio] = parts(bpm);
    let stab_chord = [57u8, 60, 64];
    let bars = 15; // 15 bars at 130 BPM ≈ 27.7 s
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let brk = (10..12).contains(&b);
        let last = b + 1 == bars;
        if !brk {
            for k in 0..4 {
                hit(&mut kit, t + k as f32, KICK, 1.0);
            }
        }
        if b >= 2 && !brk && !last {
            for k in 0..4 {
                hit(&mut kit, t + k as f32 + 0.5, OPEN, 0.5);
            }
        }
        if b >= 4 && !last {
            for s in 0..16 {
                if s % 4 != 2 {
                    hit(&mut kit, t + s as f32 * 0.25, CLOSED, if s % 2 == 0 { 0.35 } else { 0.25 });
                }
            }
            if !brk {
                hit(&mut kit, t + 1.0, CLAP, 0.8);
                hit(&mut kit, t + 3.0, CLAP, 0.8);
            }
        }
        if b == 11 {
            for s in 0..8 {
                hit(&mut kit, t + 2.0 + s as f32 * 0.25, CLAP, 0.4 + 0.07 * s as f32);
            }
        }
        if b == 4 || b == 12 {
            hit(&mut kit, t, CRASH, 0.7);
        }
        // the bass on the off-beats, its root moving down a tone every fourth bar
        if b >= 2 && !brk {
            let root = if b % 4 == 3 { 31u8 } else { 33 };
            for k in 0..4 {
                bass.note(t + k as f32 + 0.5, 0.45, root, if k % 2 == 0 { 0.85 } else { 0.7 });
            }
        }
        if b >= 4 && !last {
            for &(s, n) in &[(0u8, 57u8), (3, 64), (6, 57), (10, 62), (13, 64)] {
                let v = 0.5 + 0.15 * metal.rand().abs() + if s == 0 { 0.2 } else { 0.0 };
                metal.note(t + s as f32 * 0.25, 0.2, n, v);
            }
        }
        if b >= 6 && !last {
            if brk {
                if b == 10 {
                    stab.chord(t, 7.5, &stab_chord, 0.6);
                }
            } else {
                for &(s, l) in &[(0.75f32, 0.25f32), (2.5, 0.25), (3.25, 0.5)] {
                    let v = 0.7 + 0.08 * stab.rand();
                    stab.chord(t + s, l, &stab_chord, v);
                }
            }
        }
        if b == 8 || b == 12 {
            radio.note(t, 7.5, if b == 8 { 69 } else { 76 }, 0.6);
        }
    }
    let t = (bars - 1) as f32 * 4.0;
    stab.chord(t, 1.0, &stab_chord, 0.85);
    bass.note(t, 2.0, 33, 0.9);
    hit(&mut kit, t, CRASH, 0.8);
    Song {
        name: "Concrete Room",
        style: "techno · 130 BPM",
        tempo: bpm,
        parts: vec![("Sub Kick", -2.0), ("Gear Bass", 8.0), ("Sheet Metal", 2.0), ("Reso Sweep", -2.0), ("Shortwave", 0.0)],
        events: mix([kit, bass, metal, stab, radio]),
    }
}

/// A trance anthem at 138 BPM: a plucked riff and a pad, then the kick and an off-beat
/// bass, a break with a snare roll, and the riff again with a lead on top.
fn trance() -> Song {
    let bpm = 138.0;
    let [mut kit, mut pluck, mut bass, mut pad, mut lead] = parts(bpm);
    let prog = [AM, F, C, G];
    let tops = [[69u8, 72, 76], [69, 72, 77], [67, 72, 76], [67, 71, 74]];
    let roots = [45u8, 41, 48, 43];
    let riff: [(u8, usize); 10] = [(0, 0), (2, 1), (3, 2), (5, 1), (6, 2), (8, 0), (10, 1), (11, 2), (13, 1), (14, 0)];
    let bars = 15;
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let k = b % 4;
        let brk = (8..10).contains(&b);
        let full = (4..8).contains(&b) || b >= 10;
        pad.chord(t, 3.95, &prog[k], if brk { 0.7 } else { 0.55 });
        for &(s, i) in &riff {
            let n = tops[k][i];
            let v = if s % 4 == 0 { 0.85 } else { 0.65 } + 0.05 * pluck.rand();
            pluck.note(t + s as f32 * 0.25, 0.22, n, v);
            if b >= 10 {
                pluck.note(t + s as f32 * 0.25, 0.22, n + 12, v - 0.2);
            }
        }
        if full {
            for j in 0..4 {
                hit(&mut kit, t + j as f32, KICK, 1.0);
                hit(&mut kit, t + j as f32 + 0.5, OPEN, 0.55);
                bass.note(t + j as f32 + 0.5, 0.4, roots[k], 0.85);
            }
            hit(&mut kit, t + 1.0, CLAP, 0.85);
            hit(&mut kit, t + 3.0, CLAP, 0.85);
            for s in 0..8 {
                hit(&mut kit, t + s as f32 * 0.5 + 0.25, CLOSED, 0.3);
            }
            if b == 4 || b == 10 {
                hit(&mut kit, t, CRASH, 0.85);
            }
        }
        if b == 9 {
            // the roll: eighths, then sixteenths, louder and louder
            for s in 0..4 {
                hit(&mut kit, t + s as f32 * 0.5, SNARE, 0.3 + 0.05 * s as f32);
            }
            for s in 0..8 {
                hit(&mut kit, t + 2.0 + s as f32 * 0.25, SNARE, 0.5 + 0.06 * s as f32);
            }
        }
        if b >= 10 {
            let line: &[(f32, f32, u8)] = match b {
                10 => &[(0.0, 4.0, 76)],
                11 => &[(0.0, 3.0, 77), (3.0, 1.0, 76)],
                12 => &[(0.0, 2.0, 79), (2.0, 2.0, 76)],
                13 => &[(0.0, 4.0, 74)],
                _ => &[(0.0, 2.0, 76), (2.0, 2.0, 79)],
            };
            for &(s, l, n) in line {
                lead.note(t + s, l + 0.02, n, 0.75);
            }
        }
    }
    let t = bars as f32 * 4.0;
    pad.chord(t, 2.0, &AM, 0.65);
    pluck.note(t, 0.5, 81, 0.85);
    lead.note(t, 2.0, 81, 0.8);
    bass.note(t, 1.0, 33, 0.9);
    hit(&mut kit, t, KICK, 1.0);
    hit(&mut kit, t, CRASH, 0.9);
    Song {
        name: "First Light Anthem",
        style: "trance pluck anthem · 138 BPM",
        tempo: bpm,
        parts: vec![("Hall Kit", 3.0), ("Spin Pluck", -4.0), ("Scroll Bass", 3.0), ("Warm Ratios", -8.0), ("Hornet Lead", 5.0)],
        events: mix([kit, pluck, bass, pad, lead]),
    }
}

/// Dub at 72 BPM: a one-drop kit and a deep, walking bass, an organ skank on the
/// off-beats, a reed melody, and a drop to bass, drums and sonar pings.
fn dub() -> Song {
    let bpm = 72.0;
    let [mut kit, mut bass, mut organ, mut reed, mut ping] = parts(bpm);
    let skanks = [[57u8, 60, 64], [57, 62, 65]];
    let tune: [&[(f32, f32, u8)]; 8] = [
        &[],
        &[],
        &[(0.5, 1.0, 76), (1.5, 0.5, 72), (2.0, 1.5, 74), (3.5, 0.5, 76)],
        &[(0.0, 1.5, 79), (1.5, 0.5, 76), (2.0, 2.0, 74)],
        &[],
        &[],
        &[(0.0, 2.0, 77), (2.0, 1.0, 76), (3.0, 1.0, 74)],
        &[(0.0, 1.0, 74), (1.0, 1.0, 72), (2.0, 2.0, 69)],
    ];
    let bars = tune.len();
    for (b, phrase) in tune.iter().enumerate() {
        let t = b as f32 * 4.0;
        let minor_iv = b % 4 >= 2;
        let root: u8 = if minor_iv { 38 } else { 33 };
        let drop = (4..6).contains(&b);
        // one drop: kick and rim together on three, swung hats
        hit(&mut kit, t + 2.0, KICK, 1.0);
        hit(&mut kit, t + 2.0, RIM, 0.85);
        for s in 0..8 {
            let sw = if s % 2 == 1 { 0.1 } else { 0.0 };
            if !(drop && s % 2 == 1) {
                hit(&mut kit, t + s as f32 * 0.5 + sw, CLOSED, if s % 2 == 0 { 0.45 } else { 0.28 });
            }
        }
        if b % 2 == 1 {
            hit(&mut kit, t + 3.6, RIM, 0.5);
        }
        if b == 7 {
            for (s, tom) in [(3.0f32, TOM_HI), (3.3, TOM_MID), (3.6, TOM_LO)] {
                hit(&mut kit, t + s, tom, 0.75);
            }
        }
        for &(s, l, step, v) in &[(0.0f32, 0.9f32, 0u8, 0.95f32), (1.0, 0.4, 0, 0.7), (1.5, 0.4, 3, 0.75), (2.0, 0.9, 7, 0.9), (3.0, 0.45, 5, 0.75), (3.5, 0.4, 3, 0.7)] {
            bass.note(t + s, l, root + step, v);
        }
        if b >= 1 && !drop {
            for k in 0..4 {
                organ.chord(t + k as f32 + 0.5, 0.25, &skanks[minor_iv as usize], 0.7);
            }
        }
        for &(s, l, n) in *phrase {
            let v = 0.7 + 0.08 * reed.rand();
            reed.note(t + s, l * 0.95, n, v);
        }
        if b >= 4 {
            ping.note(t + 2.5, 0.4, if minor_iv { 81 } else { 76 }, 0.6);
        }
    }
    let t = bars as f32 * 4.0;
    hit(&mut kit, t, KICK, 1.0);
    hit(&mut kit, t, CRASH, 0.7);
    bass.note(t, 0.7, 33, 0.95);
    ping.note(t, 0.5, 81, 0.7);
    Song {
        name: "Echo Yard",
        style: "dub · 72 BPM",
        tempo: bpm,
        parts: vec![("Clank Kit", 1.0), ("Dub Plate", 4.0), ("Bubble Organ", -7.0), ("Piccolo Reed", 9.0), ("Sonar Ping", 0.0)],
        events: mix([kit, bass, organ, reed, ping]),
    }
}
