//! Showcase songs 11–20: about 30 s each, every part on its own channel (part 1 on
//! channel 1). Each song writes one [`W`] per part and merges them. These are the
//! acoustic, jazz, world and film songs; each part is a different engine.

use super::{Song, W};
use crate::demo::Timed;

pub fn songs() -> Vec<Song> {
    vec![evening_room(), last_set(), gathering_storm(), little_invention(), dusk_raga(), sunday_light(), hill_road(), paper_lanterns(), hello_no(), far_signal()]
}

/// One writer a part, all at one tempo, part k on channel k.
fn band<const N: usize>(bpm: f32) -> [W; N] {
    std::array::from_fn(|k| {
        let mut w = W::new(k as u8);
        w.bpm(bpm);
        w
    })
}

/// Every part's messages, merged and sorted.
fn mix<const N: usize>(ws: [W; N]) -> Vec<Timed> {
    let mut it = ws.into_iter();
    let mut out = it.next().expect("a part");
    for w in it {
        out.take(w);
    }
    out.done()
}

/// A phrase of (start, length, note) in beats, from `t`; note 0 is a rest.
fn line(w: &mut W, t: f32, notes: &[(f32, f32, u8)], vel: f32) {
    for &(s, l, n) in notes {
        if n != 0 {
            let v = vel + 0.06 * w.rand();
            w.note(t + s, l, n, v);
        }
    }
}

/// A phrase of (length, note) in beats, one after another, from `t`; returns the end.
fn run(w: &mut W, t: f32, notes: &[(f32, u8)], vel: f32, legato: f32) -> f32 {
    let mut s = t;
    for &(l, n) in notes {
        if n != 0 {
            let v = vel + 0.06 * w.rand();
            w.note(s, l * legato, n, v);
        }
        s += l;
    }
    s
}

// ---------------------------------------------------------------------------------

/// A slow piano ballad; strings and a cello join in the third bar.
fn evening_room() -> Song {
    let bpm = 72.0;
    let [mut piano, mut strings, mut cello] = band::<3>(bpm);
    // the left hand's root, the third above it, the strings' chord
    let c = (48u8, 4u8, [60u8, 64, 67]);
    let am = (45, 3, [60, 64, 69]);
    let f = (41, 4, [60, 65, 69]);
    let g = (43, 4, [59, 62, 67]);
    // each bar: one or two (beats, chord)
    let bars = [vec![(4.0, c)], vec![(4.0, am)], vec![(4.0, f)], vec![(4.0, g)], vec![(4.0, c)], vec![(4.0, am)], vec![(2.0, f), (2.0, g)], vec![(4.0, c)]];
    let melody: [&[(f32, f32, u8)]; 8] = [
        &[(0.0, 0.9, 76), (1.0, 0.9, 74), (2.0, 0.9, 72), (3.0, 0.9, 74)],
        &[(0.0, 0.9, 76), (1.0, 0.9, 79), (2.0, 0.9, 76), (3.0, 0.9, 72)],
        &[(0.0, 0.9, 77), (1.0, 0.9, 76), (2.0, 0.9, 74), (3.0, 0.9, 72)],
        &[(0.0, 0.9, 74), (1.0, 0.9, 76), (2.0, 0.9, 71), (3.0, 0.9, 74)],
        &[(0.0, 1.4, 79), (1.5, 0.45, 77), (2.0, 0.9, 76), (3.0, 0.9, 74)],
        &[(0.0, 0.9, 72), (1.0, 0.9, 76), (2.0, 1.9, 81)],
        &[(0.0, 0.9, 81), (1.0, 0.9, 77), (2.0, 0.9, 74), (3.0, 0.9, 71)],
        &[(0.0, 3.6, 72)],
    ];
    for (b, chords) in bars.iter().enumerate() {
        let mut t = b as f32 * 4.0;
        let last = b + 1 == bars.len();
        for &(len, (root, third, top)) in chords {
            piano.sustain(t + 0.05, 0.0);
            piano.sustain(t + 0.15, 1.0);
            if last {
                // a rolled chord to end on
                for (j, n) in [root - 12, root - 5, root, root + third, root + 7, root + 12].into_iter().enumerate() {
                    piano.note(t + j as f32 * 0.12, 3.6 - j as f32 * 0.12, n, 0.5);
                }
            } else {
                let steps = [0u8, 7, 12, 12 + third, 19, 12 + third, 12, 7];
                for (j, &s) in steps.iter().take((len * 2.0) as usize).enumerate() {
                    piano.note(t + j as f32 * 0.5, 0.45, root + s, 0.42 + 0.05 * (j == 0) as u8 as f32);
                }
            }
            if b >= 2 {
                let vel = if b < 4 { 0.42 } else { 0.55 };
                strings.chord(t, len - 0.05, &top, if last { 0.45 } else { vel });
                if b >= 4 && !last && len > 2.0 {
                    cello.note(t, 1.95, root, 0.6);
                    cello.note(t + 2.0, 1.95, root + 7, 0.55);
                } else {
                    cello.note(t, len - 0.05, if last { root - 12 } else { root }, 0.6);
                }
            }
            t += len;
        }
        line(&mut piano, b as f32 * 4.0, melody[b], 0.76);
    }
    piano.sustain(31.7, 0.0);
    Song {
        name: "Evening Room",
        style: "piano and strings · 72 BPM",
        tempo: bpm,
        parts: vec![("Concert Stage", 0.0), ("Velvet Ensemble", -15.0), ("Cello", -12.0)],
        events: mix([piano, strings, cello]),
    }
}

/// A jazz trio with vibes: brushes and a walking bass, the piano comping, the vibes on
/// the tune, a short solo, and an ending chord.
fn last_set() -> Song {
    let bpm = 132.0;
    let [mut vibes, mut piano, mut bass, mut kit] = band::<4>(bpm);
    // rootless voicings: Gm9, C13, Fmaj9, D7♭9, and the roots below
    let gm = (43u8, 3u8, [53u8, 57, 58, 62]);
    let c7 = (36, 4, [52, 57, 58, 62]);
    let fm = (41, 4, [52, 55, 57, 60]);
    let d7 = (38, 4, [54, 57, 60, 63]);
    let prog = [gm, c7, fm, d7];
    let bars = 15; // 15 bars at 132 BPM ≈ 27.3 s
    let tri = 2.0 / 3.0; // the swung eighth
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let last = b + 1 == bars;
        let (root, third, voicing) = if last { fm } else { prog[b % 4] };
        let next = prog[(b + 1) % 4].0;
        // brushes: ride on the swing, hi-hat foot on 2 and 4, soft snare ghosts
        if last {
            kit.note(t, 0.2, 51, 0.8);
            kit.note(t, 0.2, 36, 0.6);
        } else {
            for (s, v) in [(0.0, 0.55), (1.0, 0.65), (1.0 + tri, 0.4), (2.0, 0.55), (3.0, 0.65), (3.0 + tri, 0.4)] {
                kit.note(t + s, 0.2, 51, v);
            }
            kit.note(t + 1.0, 0.1, 44, 0.5);
            kit.note(t + 3.0, 0.1, 44, 0.5);
            for k in 0..8 {
                let s = (k / 2) as f32 + if k % 2 == 1 { tri } else { 0.0 };
                if kit.rand() > 0.2 {
                    let v = 0.14 + 0.06 * kit.rand();
                    kit.note(t + s, 0.1, 38, v);
                }
            }
            if b % 4 == 3 {
                kit.note(t + 3.0 + tri, 0.1, 38, 0.5);
            }
        }
        // the walking bass, from the first bar: root, third, fifth, a step into the next
        if last {
            bass.note(t, 2.5, root, 0.85);
        } else {
            let walk = [root, root + third, root + 7, if b % 2 == 0 { next + 1 } else { next - 1 }];
            for (j, &n) in walk.iter().enumerate() {
                let v = 0.78 + 0.08 * bass.rand() + 0.08 * (j == 0) as u8 as f32;
                bass.note(t + j as f32, 0.92, n, v);
            }
        }
        // piano comping from bar 2: the Charleston and its variations
        if last {
            piano.chord(t, 2.5, &voicing, 0.55);
            piano.note(t, 2.5, root + 12, 0.5);
        } else if b >= 2 {
            let hits: &[(f32, f32)] = match b % 4 {
                0 => &[(0.0, 0.6), (1.0 + tri, 0.5)],
                1 => &[(0.0 + tri, 0.4), (2.0, 0.8)],
                2 => &[(0.0, 0.6), (1.0 + tri, 0.4), (3.0 + tri, 0.3)],
                _ => &[(1.0, 0.5), (2.0 + tri, 0.8)],
            };
            for &(s, l) in hits {
                let v = 0.5 + 0.05 * piano.rand();
                piano.chord(t + s, l, &voicing, v);
            }
        }
    }
    // the head, twice (bars 3–6 and 7–10), then a short solo (11–13) and the last note
    let x = tri;
    let head_a: &[(f32, f32, u8)] = &[
        (0.0, 0.9, 74), (1.0, x - 0.05, 77), (1.0 + x, 1.25, 81), (3.0, 0.9, 79),
        (4.0, x - 0.05, 76), (4.0 + x, 0.3, 77), (5.0, 0.9, 79), (6.0, 1.8, 76),
        (8.0, 0.9, 72), (9.0, x - 0.05, 74), (9.0 + x, 1.25, 76), (11.0, 0.9, 77),
        (12.0, 0.9, 78), (13.0, 0.9, 81), (14.0, 0.9, 84), (15.0, 0.9, 82),
    ];
    let head_b: &[(f32, f32, u8)] = &[
        (0.0, x - 0.05, 82), (x, 0.3, 81), (1.0, x - 0.05, 79), (1.0 + x, 0.3, 77), (2.0, 1.8, 74),
        (4.0, 0.9, 76), (5.0, x - 0.05, 79), (5.0 + x, 1.25, 82), (7.0, 0.9, 81),
        (8.0, 2.8, 81), (11.0, 0.9, 79),
        (12.0, x - 0.05, 78), (12.0 + x, 0.3, 79), (13.0, 0.9, 81), (14.0, 0.9, 84), (15.0, 0.9, 86),
    ];
    line(&mut vibes, 12.0, head_a, 0.72);
    line(&mut vibes, 28.0, head_b, 0.75);
    let solo: [[u8; 8]; 3] = [[86, 84, 82, 81, 79, 77, 74, 77], [76, 79, 82, 84, 86, 84, 82, 79], [81, 77, 74, 72, 74, 77, 81, 84]];
    for (k, bar) in solo.iter().enumerate() {
        let t = 44.0 + k as f32 * 4.0;
        for (j, &n) in bar.iter().enumerate() {
            let s = (j / 2) as f32 + if j % 2 == 1 { tri } else { 0.0 };
            let v = 0.62 + 0.1 * (j % 2 == 0) as u8 as f32 + 0.05 * vibes.rand();
            vibes.note(t + s, if j % 2 == 0 { x - 0.05 } else { 0.3 }, n, v);
        }
    }
    vibes.note(56.0, 2.5, 81, 0.75);
    vibes.note(56.0, 2.5, 76, 0.6);
    Song {
        name: "Last Set",
        style: "jazz trio · 132 BPM",
        tempo: bpm,
        parts: vec![("Dry Vibes", 0.0), ("Upright", -2.0), ("Gut Bass", -8.0), ("Dry Kit", -7.0)],
        events: mix([vibes, piano, bass, kit]),
    }
}

/// A film cue that builds: trembling strings, a storm that grows under them, drums
/// that gather, a horn theme, and one last hit with a gong.
fn gathering_storm() -> Song {
    let bpm = 90.0;
    let [mut strings, mut storm, mut horns, mut drums, mut gong] = band::<5>(bpm);
    // D minor: Dm B♭ F C | Dm B♭ Gm A | Dm
    let chords: [[u8; 4]; 8] = [[50, 57, 62, 65], [50, 58, 62, 65], [48, 57, 60, 65], [48, 55, 60, 64], [50, 57, 62, 65], [50, 58, 62, 65], [50, 55, 58, 62], [49, 57, 61, 64]];
    let bars = 10; // 10 bars at 90 BPM ≈ 26.7 s
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let last = b + 1 == bars;
        let c = if last { [50, 57, 62, 65] } else { chords[b % 8] };
        // the strings tremble on each chord, louder bar by bar
        let vel = (0.3 + 0.07 * b as f32).min(0.9);
        strings.chord(t, if last { 3.5 } else { 3.95 }, &c, vel);
        if b >= 4 {
            strings.note(t, if last { 3.5 } else { 3.95 }, c[0] - 12, vel);
        }
        // drums: a low tom pulse, then eighths, then a roll into the last hit
        match b {
            0 | 1 => {}
            2 | 3 => {
                drums.note(t, 0.3, 41, 0.6);
                drums.note(t + 2.0, 0.3, 41, 0.55);
                drums.note(t + 3.5, 0.3, 45, 0.4);
            }
            4..=7 => {
                for k in 0..8 {
                    let s = k as f32 * 0.5;
                    let key = [41u8, 41, 45, 41, 41, 45, 48, 45][k];
                    drums.note(t + s, 0.3, key, if k % 4 == 0 { 0.85 } else { 0.5 });
                }
                drums.note(t, 0.2, 36, 0.9);
                if b == 7 {
                    drums.note(t + 3.0, 0.2, 38, 0.8);
                    drums.note(t + 3.5, 0.2, 38, 0.9);
                }
            }
            8 => {
                for k in 0..16 {
                    let key = if k < 8 { 41 } else if k < 12 { 45 } else { 48 };
                    drums.note(t + k as f32 * 0.25, 0.2, key, 0.45 + 0.035 * k as f32);
                }
                drums.note(t, 0.2, 36, 1.0);
            }
            _ => {
                drums.note(t, 0.3, 36, 1.0);
                drums.note(t, 0.3, 49, 0.95);
                drums.note(t, 0.3, 41, 1.0);
            }
        }
    }
    // the storm: one long low note, the wheel building it, then a thunder strike
    storm.wheel(0.0, 0.0);
    storm.note(0.0, 35.8, 38, 0.6);
    for k in 0..=36 {
        storm.wheel(k as f32, (k as f32 / 36.0).powf(1.5));
    }
    storm.note(36.0, 3.5, 38, 0.95);
    // the horn theme from bar 4, again an octave up from bar 8
    let theme: &[(f32, f32, u8)] = &[
        (0.0, 1.9, 62), (2.0, 0.9, 65), (3.0, 0.9, 64),
        (4.0, 2.9, 62), (7.0, 0.9, 60),
        (8.0, 1.9, 60), (10.0, 1.9, 57),
        (12.0, 3.9, 55),
    ];
    line(&mut horns, 16.0, theme, 0.6);
    // a fifth below for the second half of the theme
    line(&mut horns, 24.0, &[(0.0, 1.9, 55), (2.0, 1.9, 50), (4.0, 3.9, 52)], 0.5);
    line(&mut horns, 32.0, &[(0.0, 1.9, 74), (2.0, 0.9, 77), (3.0, 0.9, 76), (0.0, 1.9, 69), (2.0, 0.9, 70), (3.0, 0.9, 69)], 0.8);
    horns.chord(36.0, 3.5, &[50, 57, 62, 65, 69, 74], 0.85);
    // the gong: a soft stroke at the start, a hard one on the last bar
    gong.note(0.0, 4.0, 38, 0.35);
    gong.note(16.0, 4.0, 38, 0.55);
    gong.note(36.0, 3.5, 38, 0.95);
    Song {
        name: "Gathering Storm",
        style: "cinematic build · 90 BPM",
        tempo: bpm,
        parts: vec![("Tremolo Bows", -4.0), ("Rising Storm", -6.0), ("Opal Horns", 0.0), ("Hall Kit", -3.0), ("Gong Hit", -9.0)],
        events: mix([strings, storm, horns, drums, gong]),
    }
}

/// A baroque prelude: the harpsichord's broken chords, an organ continuo, a viola
/// below and a flute above, in counterpoint.
fn little_invention() -> Song {
    let bpm = 100.0;
    let [mut harpsi, mut organ, mut viola, mut flute] = band::<4>(bpm);
    // each bar: (bass, triad) per half bar
    type Half = (u8, [u8; 3]);
    let c: Half = (48, [60, 64, 67]);
    let g_b: Half = (47, [62, 67, 71]);
    let am: Half = (45, [60, 64, 69]);
    let em_g: Half = (43, [59, 64, 67]);
    let f: Half = (41, [60, 65, 69]);
    let c_e: Half = (40, [60, 64, 67]);
    let g: Half = (43, [59, 62, 67]);
    let dm: Half = (38, [62, 65, 69]);
    let prog: [(Half, Half); 11] = [(c, c), (g_b, g_b), (am, am), (em_g, em_g), (f, f), (c_e, c_e), (f, f), (g, g), (am, am), (dm, g), (c, c)];
    for (b, &(h1, h2)) in prog.iter().enumerate() {
        let t = b as f32 * 4.0;
        let last = b + 1 == prog.len();
        if last {
            for (j, n) in [48u8, 55, 60, 64, 67, 72].into_iter().enumerate() {
                harpsi.note(t + j as f32 * 0.1, 3.0, n, 0.7);
            }
            organ.note(t, 3.0, 36, 0.7);
            organ.note(t, 3.0, 48, 0.55);
            continue;
        }
        // the prelude figure, twice a bar: bass, then the triad rising and repeating
        for (k, &(bass, tri)) in [h1, h2].iter().enumerate() {
            let s = t + k as f32 * 2.0;
            let fig = [bass + 12, tri[0], tri[1], tri[2] + 12, tri[0] + 12, tri[1] + 12, tri[2] + 12, tri[1] + 12];
            for (j, &n) in fig.iter().enumerate() {
                let v = if j == 0 { 0.75 } else { 0.55 + 0.05 * harpsi.rand() };
                harpsi.note(s + j as f32 * 0.25, 0.24, n, v);
            }
        }
        // the continuo from bar 2: the bass in half notes, an octave answer
        if b >= 2 {
            organ.note(t, 1.95, h1.0, 0.65);
            organ.note(t + 2.0, 1.95, if h1 == h2 { h1.0 - 12 } else { h2.0 }, 0.6);
        }
    }
    // the viola from bar 2: slow notes, a suspension resolving into bar 10
    let viola_line: &[(f32, u8)] = &[
        (2.0, 69), (2.0, 67), (2.0, 67), (2.0, 64), (2.0, 65), (2.0, 69), (2.0, 67), (2.0, 64),
        (2.0, 65), (2.0, 62), (4.0, 62), (2.0, 64), (2.0, 60), (2.0, 65), (1.0, 60), (1.0, 59), (3.0, 60),
    ];
    run(&mut viola, 8.0, viola_line, 0.5, 0.97);
    // the flute from bar 4
    let flute_line: &[(f32, u8)] = &[
        (1.5, 81), (0.5, 79), (1.0, 77), (1.0, 76),
        (1.0, 79), (1.0, 76), (1.5, 72), (0.5, 74),
        (1.0, 76), (0.5, 77), (0.5, 79), (1.0, 81), (1.0, 84),
        (2.0, 83), (1.0, 81), (1.0, 79),
        (1.5, 81), (0.5, 79), (1.0, 77), (1.0, 76),
        (1.0, 77), (1.0, 74), (1.0, 74), (1.0, 71),
        (3.0, 72),
    ];
    run(&mut flute, 16.0, flute_line, 0.7, 0.95);
    Song {
        name: "Little Invention",
        style: "baroque counterpoint · 100 BPM",
        tempo: bpm,
        parts: vec![("Concert Harpsichord", -4.0), ("Still Organ", -4.0), ("Solo Viola", -6.0), ("Concert Flute", -8.0)],
        events: mix([harpsi, organ, viola, flute]),
    }
}

/// An evening raga on D (sharp fourth): a slow opening over the drone, then the hand
/// drums, the line quickening, and a phrase played three times to land on the tonic.
fn dusk_raga() -> Song {
    let bpm = 76.0;
    let [mut drone, mut sitar, mut skin, mut hands] = band::<4>(bpm);
    // Sa Re Ga Ma Pa Dha Ni on D3
    const SA: u8 = 50;
    let deg = |d: i8| -> u8 {
        let steps = [0i8, 2, 4, 6, 7, 9, 11];
        let o = d.div_euclid(7);
        (SA as i8 + 12 * o + steps[d.rem_euclid(7) as usize]) as u8
    };
    // the drone: low Sa, Pa and Sa, held, struck again halfway
    for (s, l) in [(0.0f32, 17.9f32), (18.0, 15.9)] {
        drone.note(s, l, 38, 0.6);
        drone.note(s + 0.3, l - 0.3, 45, 0.5);
        drone.note(s + 0.6, l - 0.6, 50, 0.5);
    }
    // the opening: slow notes, each slid into from below
    let alap: &[(f32, f32, i8, f32)] = &[(0.0, 1.9, 0, 0.0), (2.0, 0.9, 1, -0.2), (3.0, 1.9, 2, -0.4), (5.0, 0.9, 1, 0.0), (6.0, 0.9, -1, 0.0), (7.0, 0.95, 0, -0.2)];
    for &(s, l, d, from) in alap {
        sitar.note(s, l, deg(d), 0.7);
        if from != 0.0 {
            sitar.bend(s, 0.4, from, 0.0);
        }
    }
    // the middle: eighths climbing, from beat 8
    let jor: [[i8; 8]; 3] = [[-1, 1, 2, 1, 2, 3, 4, 3], [2, 3, 5, 4, 3, 2, 1, 0], [4, 5, 6, 7, 6, 5, 4, 2]];
    for (k, bar) in jor.iter().enumerate() {
        for (j, &d) in bar.iter().enumerate() {
            let v = 0.62 + 0.1 * (j % 4 == 0) as u8 as f32 + 0.05 * sitar.rand();
            sitar.note(8.0 + k as f32 * 4.0 + j as f32 * 0.5, 0.48, deg(d), v);
        }
    }
    // faster: sixteenths for two bars, then the phrase three times onto Sa
    let gat: [[i8; 16]; 2] = [[7, 6, 5, 4, 5, 4, 3, 2, 3, 2, 1, 0, 1, 2, 3, 4], [4, 5, 6, 7, 8, 7, 6, 5, 6, 5, 4, 3, 4, 3, 2, 1]];
    for (k, bar) in gat.iter().enumerate() {
        for (j, &d) in bar.iter().enumerate() {
            let v = 0.6 + 0.12 * (j % 4 == 0) as u8 as f32 + 0.05 * sitar.rand();
            sitar.note(20.0 + k as f32 * 4.0 + j as f32 * 0.25, 0.24, deg(d), v);
        }
    }
    // tihai: (Dha Pa Ma Ga, rest) three times, the last Ga resolving to Sa on beat 32
    let tihai = [5i8, 4, 3, 2];
    for r in 0..3 {
        let t = 28.0 + r as f32 * 1.25;
        for (j, &d) in tihai.iter().enumerate() {
            sitar.note(t + j as f32 * 0.25, 0.24, deg(d), 0.75);
        }
    }
    sitar.note(32.0, 1.9, deg(0), 0.85);
    sitar.note(32.0, 1.9, deg(7), 0.6);
    // the hand drums from beat 8: an eight-stroke cycle, doubled from beat 20
    // (treble stroke, bass stroke): dha ge na ti na ka dhi na
    let theka: [(u8, bool); 8] = [(62, true), (0, true), (62, false), (69, false), (62, false), (57, false), (62, true), (62, false)];
    let mut t = 8.0;
    while t < 32.0 {
        let step = if t < 20.0 { 0.5 } else { 0.25 };
        for (j, &(treble, bass)) in theka.iter().enumerate() {
            let s = t + j as f32 * step;
            if treble != 0 {
                let r = hands.rand();
                hands.note(s, 0.2, treble, if j == 0 { 0.8 } else { 0.55 + 0.05 * r });
            }
            if bass {
                skin.note(s, step * 1.5, 38, if j == 0 { 0.85 } else { 0.65 });
            }
        }
        t += 8.0 * step;
    }
    hands.note(32.0, 0.3, 62, 0.85);
    skin.note(32.0, 1.5, 38, 0.9);
    Song {
        name: "Dusk Raga",
        style: "raga over a drone · 76 BPM",
        tempo: bpm,
        parts: vec![("Tanpura", -6.0), ("Sitar", 0.0), ("Talking Skin", -2.0), ("Hand Patter", 4.0)],
        events: mix([drone, sitar, skin, hands]),
    }
}

/// Slow gospel in a rolling triplet feel: the organ swells, the piano answers, the choir
/// joins, and it ends on an "amen".
fn sunday_light() -> Song {
    let bpm = 70.0;
    let [mut organ, mut piano, mut choir, mut bass] = band::<4>(bpm);
    // (root, organ chord, choir chord) per half bar
    type Half = (u8, [u8; 4], [u8; 3]);
    let c: Half = (36, [55, 60, 64, 67], [64, 67, 72]);
    let f_c: Half = (36, [57, 60, 65, 69], [65, 69, 72]);
    let f: Half = (41, [57, 60, 65, 69], [65, 69, 72]);
    let c_e: Half = (40, [55, 60, 64, 67], [64, 67, 72]);
    let gsus: Half = (43, [55, 60, 62, 67], [62, 67, 72]);
    let g7: Half = (43, [53, 59, 62, 67], [62, 65, 71]);
    let am: Half = (45, [57, 60, 64, 69], [64, 69, 72]);
    let em_g: Half = (43, [55, 59, 64, 67], [64, 67, 71]);
    let dm7: Half = (38, [57, 60, 62, 65], [62, 65, 69]);
    let prog: [(Half, Half); 8] = [(c, c), (f_c, f_c), (c, f), (gsus, g7), (am, em_g), (f, c_e), (dm7, g7), (f, c)];
    let tri = 1.0 / 3.0;
    for (b, &(h1, h2)) in prog.iter().enumerate() {
        let t = b as f32 * 4.0;
        let last = b + 1 == prog.len();
        for (k, &(root, oc, cc)) in [h1, h2].iter().enumerate() {
            let s = t + k as f32 * 2.0;
            let len = if last && k == 1 { 3.5 } else { 1.97 };
            // the organ holds, swelling louder through the song
            organ.chord(s, len, &oc, 0.45 + 0.04 * b as f32);
            // the piano: octave bass, then chords on the triplets
            if last && k == 1 {
                piano.chord(s, len, &[root, root + 12], 0.6);
                piano.chord(s, len, &cc.map(|n| n + 12), 0.55);
            } else {
                piano.chord(s, 0.9, &[root, root + 12], 0.55);
                for (j, off) in [(0.0f32), 1.0 + tri, 1.0 + 2.0 * tri].into_iter().enumerate() {
                    let v = 0.42 + 0.06 * (j == 0) as u8 as f32 + 0.04 * piano.rand();
                    piano.chord(s + off, 0.3, &cc.map(|n| n + 12), v);
                }
            }
            if b >= 2 {
                choir.chord(s, len, &cc, if last { 0.6 } else { 0.5 + 0.02 * b as f32 });
                // the bass: root, then a triplet pickup into the next half bar
                if last && k == 1 {
                    bass.note(s, len, root, 0.8);
                } else {
                    bass.note(s, 1.25, root, 0.8);
                    bass.note(s + 1.0 + 2.0 * tri, 0.3, root + 7, 0.6);
                }
            }
        }
        // a piano run at the end of the first bars
        if b < 2 {
            for (j, n) in [76u8, 79, 81, 84].into_iter().enumerate() {
                piano.note(t + 3.0 + j as f32 * 0.25, 0.25, n, 0.5);
            }
        }
    }
    Song {
        name: "Sunday Light",
        style: "slow gospel · 70 BPM",
        tempo: bpm,
        parts: vec![("Full Organ", -14.0), ("Parlour Grand", 2.0), ("Aah Choir", -7.0), ("Tine Bass", -8.0)],
        events: mix([organ, piano, choir, bass]),
    }
}

/// A jig in D: a twelve-string sets it going, the flute takes the tune, the bass, a
/// wooden drum and the accordion's off-beats join, and it ends on one strum.
fn hill_road() -> Song {
    let bpm = 104.0; // dotted quarters; the writers count in eighths
    let [mut guitar, mut flute, mut accordion, mut bass, mut drum] = band::<5>(bpm * 3.0);
    let d = (38u8, [50u8, 57, 62, 66], [62u8, 66, 69]);
    let gg = (43, [43, 50, 55, 59], [62, 67, 71]);
    let a = (45, [45, 52, 57, 61], [61, 64, 69]);
    let bm = (47, [47, 54, 59, 62], [62, 66, 71]);
    let tune_a: [&[(f32, u8)]; 8] = [
        &[(2.0, 69), (1.0, 66), (2.0, 69), (1.0, 74)],
        &[(2.0, 76), (1.0, 74), (1.0, 73), (1.0, 71), (1.0, 69)],
        &[(2.0, 71), (1.0, 74), (2.0, 79), (1.0, 78)],
        &[(2.0, 76), (1.0, 73), (1.0, 69), (1.0, 71), (1.0, 73)],
        &[(2.0, 74), (1.0, 69), (2.0, 66), (1.0, 69)],
        &[(2.0, 71), (1.0, 67), (1.0, 71), (1.0, 74), (1.0, 71)],
        &[(1.0, 69), (1.0, 71), (1.0, 73), (2.0, 76), (1.0, 73)],
        &[(5.0, 74), (1.0, 69)],
    ];
    let tune_b: [&[(f32, u8)]; 8] = [
        &[(2.0, 79), (1.0, 78), (2.0, 76), (1.0, 74)],
        &[(2.0, 78), (1.0, 76), (2.0, 74), (1.0, 69)],
        &[(2.0, 71), (1.0, 74), (2.0, 78), (1.0, 74)],
        &[(3.0, 76), (1.0, 73), (1.0, 71), (1.0, 69)],
        &[(2.0, 71), (1.0, 74), (2.0, 79), (1.0, 81)],
        &[(2.0, 78), (1.0, 74), (2.0, 69), (1.0, 66)],
        &[(2.0, 64), (1.0, 69), (1.0, 73), (1.0, 76), (1.0, 73)],
        &[(5.0, 74), (1.0, 69)],
    ];
    let chords_a = [d, d, gg, a, d, gg, a, d];
    let chords_b = [gg, d, bm, a, gg, d, a, d];
    // bars: 2 intro, tune A (8), tune B (8), the last half of A (4), the last strum
    type Chord = (u8, [u8; 4], [u8; 3]);
    type Tune<'a> = Option<&'a [(f32, u8)]>;
    let mut bars: Vec<(Chord, Tune)> = vec![(d, None), (d, None)];
    bars.extend((0..8).map(|k| (chords_a[k], Some(tune_a[k]))));
    bars.extend((0..8).map(|k| (chords_b[k], Some(tune_b[k]))));
    bars.extend((4..8).map(|k| (chords_a[k], Some(tune_a[k]))));
    let n = bars.len();
    for (b, &((root, strum, stab), tune)) in bars.iter().enumerate() {
        let t = b as f32 * 6.0;
        // the twelve-string: strong strums on 1 and 4, light ones between
        for (s, v) in [(0.0f32, 0.75), (2.0, 0.45), (3.0, 0.65), (5.0, 0.45)] {
            let v = v + 0.04 * guitar.rand();
            guitar.chord(t + s, 0.9, &strum, v);
        }
        if let Some(tune) = tune {
            run(&mut flute, t, tune, 0.68, 0.92);
            // the bass: root on 1, fifth on 4
            bass.note(t, 1.8, root, 0.8);
            bass.note(t + 3.0, 1.8, root + 7, 0.65);
            // the drum: 1 and 4 strong, the eighths between soft, a fill every 4 bars
            for k in 0..6 {
                let strong = k % 3 == 0;
                let key = if strong { 43 } else { 50 };
                let r = drum.rand();
                drum.note(t + k as f32, 0.3, key, if strong { 0.8 } else { 0.35 + 0.05 * r });
            }
            if b % 4 == 1 {
                drum.note(t + 4.5, 0.3, 50, 0.5);
                drum.note(t + 5.5, 0.3, 48, 0.55);
            }
            // the accordion's off-beats from the second tune
            if b >= 10 {
                accordion.chord(t + 1.0, 0.6, &stab, 0.55);
                accordion.chord(t + 4.0, 0.6, &stab, 0.55);
            }
        }
    }
    // the last strum, all together
    let t = n as f32 * 6.0;
    guitar.chord(t, 5.0, &d.1, 0.8);
    flute.note(t, 5.0, 74, 0.7);
    accordion.chord(t, 4.0, &d.2, 0.6);
    bass.note(t, 5.0, 38, 0.85);
    drum.note(t, 0.3, 43, 0.9);
    Song {
        name: "Hill Road",
        style: "a folk jig · 104 BPM",
        tempo: bpm,
        parts: vec![("Twelve String", -2.0), ("Breath Flute", -2.0), ("Busker", -4.0), ("Pizz Bass", -10.0), ("Log Drum", -12.0)],
        events: mix([guitar, flute, accordion, bass, drum]),
    }
}

/// A chamber waltz in A minor: harp and quartet set the three-four, the clarinet sings
/// the tune, and the glockenspiel answers it at the end.
fn paper_lanterns() -> Song {
    let bpm = 144.0;
    let [mut quartet, mut clarinet, mut harp, mut glock] = band::<4>(bpm);
    // (bass, quartet chord, harp arpeggio)
    type Ch = (u8, [u8; 3], [u8; 3]);
    let am: Ch = (45, [57, 60, 64], [57, 64, 69]);
    let dm: Ch = (38, [57, 62, 65], [57, 62, 65]);
    let e: Ch = (40, [56, 59, 62], [56, 59, 64]);
    let f: Ch = (41, [57, 60, 65], [57, 60, 65]);
    let c: Ch = (36, [55, 60, 64], [55, 60, 64]);
    let tune: [&[(f32, f32, u8)]; 16] = [
        &[(0.0, 1.9, 69), (2.0, 0.9, 72)],
        &[(0.0, 1.4, 76), (1.5, 0.45, 74), (2.0, 0.9, 72)],
        &[(0.0, 1.9, 74), (2.0, 0.9, 77)],
        &[(0.0, 1.9, 74), (2.0, 0.9, 72)],
        &[(0.0, 1.9, 71), (2.0, 0.9, 68)],
        &[(0.0, 0.9, 71), (1.0, 0.9, 74), (2.0, 0.9, 71)],
        &[(0.0, 1.9, 72), (2.0, 0.9, 71)],
        &[(0.0, 2.9, 69)],
        &[(0.0, 1.9, 72), (2.0, 0.9, 77)],
        &[(0.0, 1.4, 81), (1.5, 0.45, 79), (2.0, 0.9, 77)],
        &[(0.0, 1.9, 76), (2.0, 0.9, 72)],
        &[(0.0, 1.9, 79), (2.0, 0.9, 76)],
        &[(0.0, 0.9, 77), (1.0, 0.9, 74), (2.0, 0.9, 77)],
        &[(0.0, 1.9, 74), (2.0, 0.9, 71)],
        &[(0.0, 1.9, 72), (2.0, 0.9, 76)],
        &[(0.0, 2.9, 69)],
    ];
    let prog_tune = [am, am, dm, dm, e, e, am, am, f, f, c, c, dm, e, am, am];
    // bars: 2 intro, the tune (16), a coda (Dm E Am), the last chord
    type Tune<'a> = Option<&'a [(f32, f32, u8)]>;
    let mut bars: Vec<(Ch, Tune)> = vec![(am, None), (am, None)];
    bars.extend((0..16).map(|k| (prog_tune[k], Some(tune[k]))));
    bars.extend([(dm, None), (e, None), (am, None)]);
    let n = bars.len();
    for (b, &((bass, chord, arp), tune)) in bars.iter().enumerate() {
        let t = b as f32 * 3.0;
        // the harp: the bass on one, a rising arpeggio on the eighths
        harp.note(t, 2.9, bass, 0.75);
        for (j, &m) in arp.iter().chain(arp.iter().rev().take(2)).enumerate() {
            let r = harp.rand();
            harp.note(t + 0.5 + j as f32 * 0.5, 0.9, m, 0.45 + 0.05 * r);
        }
        // the quartet: oom-pah-pah, the off-beats held a little
        quartet.chord(t + 1.0, 0.8, &chord, 0.5);
        quartet.chord(t + 2.0, 0.8, &chord, 0.45);
        if let Some(tune) = tune {
            line(&mut clarinet, t, tune, 0.68);
        }
        // the glockenspiel: the tune's opening, high, in the coda
        if b >= 18 {
            let reply: &[(f32, f32, u8)] = match b - 18 {
                0 => &[(0.0, 0.9, 86), (1.0, 0.9, 89), (2.0, 0.9, 86)],
                1 => &[(0.0, 1.9, 83), (2.0, 0.9, 80)],
                _ => &[(0.0, 2.0, 81)],
            };
            line(&mut glock, t, reply, 0.6);
        }
        if (10..18).contains(&b) && b % 2 == 0 {
            glock.note(t, 1.0, arp[2] + 24, 0.4);
        }
    }
    // the last chord
    let t = n as f32 * 3.0;
    harp.chord(t, 2.0, &[33, 45, 57, 64, 69], 0.7);
    quartet.chord(t, 2.0, &[57, 60, 64], 0.55);
    clarinet.note(t, 2.0, 69, 0.65);
    glock.note(t, 2.0, 93, 0.45);
    Song {
        name: "Paper Lanterns",
        style: "chamber waltz · 144 BPM",
        tempo: bpm,
        parts: vec![("String Quartet", 0.0), ("Low Clarinet", -8.0), ("Harp", -10.0), ("Glockenspiel", -6.0)],
        events: mix([quartet, clarinet, harp, glock]),
    }
}

/// Talking pop in B major. The voice speaks a word for each key (Hello on F♯, No on G♯,
/// Go on A♯, Stop on B, Ooh on C♯), so the tune writes the lyric. It counts itself in
/// on D, D♯, E, F: one, two, three, four.
fn hello_no() -> Song {
    let bpm = 112.0;
    let [mut voice, mut kit, mut bass, mut keys, mut pluck] = band::<5>(bpm);
    // I V vi IV: B F♯ G♯m E (root, chord, pluck arpeggio)
    let b_ = (35u8, [59u8, 63, 66], [71u8, 75, 78, 83]);
    let fs = (30, [58, 61, 66], [70, 73, 78, 82]);
    let gsm = (32, [59, 63, 68], [71, 75, 80, 83]);
    let e = (28, [59, 64, 68], [71, 76, 80, 83]);
    let prog = [b_, fs, gsm, e];
    // the count-in, spoken
    for (k, n) in [62u8, 63, 64, 65].into_iter().enumerate() {
        voice.note(k as f32, 0.8, n, 0.8);
        kit.note(k as f32, 0.1, 42, 0.5 + 0.1 * k as f32);
    }
    // verse: hello hello ooh / go go stop / no no three two / hello ooh
    let verse: [&[(f32, f32, u8)]; 4] = [
        &[(0.0, 0.9, 66), (1.0, 0.9, 66), (2.0, 1.4, 61)],
        &[(0.0, 0.9, 70), (1.0, 0.9, 70), (2.0, 1.4, 71)],
        &[(0.0, 0.9, 68), (1.0, 0.9, 68), (2.0, 0.9, 64), (3.0, 0.9, 63)],
        &[(0.0, 1.9, 66), (2.0, 1.4, 61)],
    ];
    // chorus: stop go stop go / hello hello / no no no / ooh
    let chorus: [&[(f32, f32, u8)]; 4] = [
        &[(0.0, 0.45, 71), (1.0, 0.45, 70), (2.0, 0.45, 71), (3.0, 0.45, 70)],
        &[(0.0, 0.9, 78), (1.5, 0.9, 78), (3.0, 0.9, 73)],
        &[(0.0, 0.45, 80), (0.5, 0.45, 80), (1.0, 0.9, 80), (2.5, 1.4, 75)],
        &[(0.0, 1.9, 78), (2.0, 1.9, 73)],
    ];
    let bars = 13; // 13 bars at 112 BPM ≈ 27.9 s
    for b in 1..bars {
        let t = b as f32 * 4.0;
        let last = b + 1 == bars;
        let (root, chord, arp) = if last { b_ } else { prog[(b - 1) % 4] };
        let section = (b - 1) / 4; // 0 verse, 1 chorus, 2 chorus again
        if last {
            voice.note(t, 1.5, 71, 0.85);
            kit.note(t, 0.1, 36, 1.0);
            kit.note(t, 0.1, 49, 0.8);
            bass.note(t, 2.0, root, 0.9);
            keys.chord(t, 2.0, &chord, 0.6);
            pluck.note(t, 1.0, arp[3], 0.6);
            continue;
        }
        let words = if section == 0 { verse[(b - 1) % 4] } else { chorus[(b - 1) % 4] };
        line(&mut voice, t, words, 0.8);
        // drums: kick 1 and the and of 3, snare 2 and 4, eighth hats
        for k in 0..8 {
            let v = if k % 2 == 0 { 0.55 } else { 0.35 };
            let r = kit.rand();
            kit.note(t + k as f32 * 0.5, 0.1, if section == 2 && k == 7 { 46 } else { 42 }, v + 0.05 * r);
        }
        kit.note(t, 0.1, 36, 0.95);
        kit.note(t + 2.5, 0.1, 36, 0.8);
        kit.note(t + 1.0, 0.1, 38, 0.85);
        kit.note(t + 3.0, 0.1, 38, 0.9);
        if b == 4 || b == 8 {
            for (s, k) in [(3.25f32, 38u8), (3.5, 38), (3.75, 38)] {
                kit.note(t + s, 0.1, k, 0.7);
            }
        }
        // the bass: eighths, root and octave
        for (s, l, up) in [(0.0f32, 0.9f32, 0u8), (1.5, 0.4, 0), (2.0, 0.4, 12), (2.5, 0.9, 0), (3.5, 0.4, 7)] {
            bass.note(t + s, l, root + up, if s == 0.0 { 0.9 } else { 0.7 });
        }
        // the keys: an off-beat pattern
        for (s, l) in [(0.0f32, 1.4f32), (1.5, 0.4), (2.5, 1.4)] {
            let r = keys.rand();
            keys.chord(t + s, l, &chord, 0.5 + 0.04 * r);
        }
        // the pluck: an arpeggio in the choruses
        if section >= 1 {
            for k in 0..8 {
                pluck.note(t + k as f32 * 0.5, 0.4, arp[[0, 1, 2, 3, 2, 1, 2, 3][k]], 0.5 + 0.1 * (k % 2 == 0) as u8 as f32);
            }
        }
    }
    Song {
        name: "Hello No",
        style: "talking pop · 112 BPM",
        tempo: bpm,
        parts: vec![("Speak Keys", 4.0), ("Dusty Kit", -6.0), ("Kink Bass", -14.0), ("Dream Tines", -14.0), ("Spin Pluck", -4.0)],
        events: mix([voice, kit, bass, keys, pluck]),
    }
}

/// A broken transmission from far out: a pad that drifts, bells that grow as they
/// fade, a ticking stream, then a glitch kit and a restless bass, and back to the pad.
fn far_signal() -> Song {
    let bpm = 96.0;
    let [mut pad, mut bells, mut ticks, mut kit, mut bass] = band::<5>(bpm);
    // E minor: Em9, Cmaj7, Am9, B7sus, two bars each
    let chords: [(u8, [u8; 4]); 4] = [(28, [55, 59, 62, 66]), (24, [55, 59, 64, 67]), (33, [55, 59, 60, 64]), (35, [57, 59, 64, 66])];
    let bars = 11; // 11 bars at 96 BPM ≈ 27.5 s
    for b in 0..bars {
        let t = b as f32 * 4.0;
        let last = b + 1 == bars;
        let (root, c) = if last { chords[0] } else { chords[(b / 2) % 4] };
        if b % 2 == 0 || last {
            pad.chord(t, if last { 3.6 } else { 7.9 }, &c, 0.55);
        }
        // the bells: a few high notes a bar
        if !(5..9).contains(&b) || b % 2 == 0 {
            let pick = [(0.0f32, 3usize), (1.5, 1), (2.5, 2)];
            for &(s, i) in pick.iter().take(if last { 1 } else { 3 }) {
                let r = bells.rand();
                bells.note(t + s, 1.2, c[i] + 12, 0.5 + 0.1 * r);
            }
        }
        // the ticks: from bar 2, one held note a bar
        if (2..10).contains(&b) {
            ticks.note(t, 3.9, if b % 2 == 0 { 64 } else { 71 }, 0.6);
        }
        // the glitch kit and the bass, bars 4 to 8
        if (4..9).contains(&b) {
            for k in 0..16 {
                let s = k as f32 * 0.25;
                if [0, 6, 10].contains(&k) {
                    kit.note(t + s, 0.2, 36, 0.9);
                }
                if k == 4 || k == 12 {
                    kit.note(t + s, 0.2, 38, 0.85);
                }
                if k % 2 == 0 || kit.rand() > 0.4 {
                    kit.note(t + s, 0.1, 42, 0.35 + 0.15 * (k % 4 == 2) as u8 as f32);
                }
            }
            for (s, l, up) in [(0.0f32, 1.4f32, 0u8), (1.5, 0.4, 12), (2.5, 0.9, 0), (3.5, 0.4, 7)] {
                bass.note(t + s, l, root + 12 + up, 0.8);
            }
        }
        if b == 9 {
            bass.note(t, 3.9, root + 12, 0.7);
        }
    }
    Song {
        name: "Far Signal",
        style: "glitchy space · 96 BPM",
        tempo: bpm,
        parts: vec![("Moss Pad", -6.0), ("Cell Bells", 6.0), ("Tick Arp", -4.0), ("Glitch Drums", -2.0), ("Strange Bass", -14.0)],
        events: mix([pad, bells, ticks, kit, bass]),
    }
}
