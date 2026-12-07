//! Showcase table, group 4: West, Sync, Granular, Chip, Speech, Theremin, Sitar, Reed. Each factory preset of these engines
//! (as the preset menu groups them, by first part) with its role, the role's piece and
//! a transpose in semitones. Pieces 0..=2 are the shared ones in `showcase/mod.rs`;
//! 3 and up are this group's own, written in [`extra`].

use crate::showcase::Role::{self, *};
use crate::showcase::{chords, gm, Row, PIECE_END, W};

pub static ENTRIES: &[Row] = &[
    // West
    ("Bongo Ping", Percussion, 0, 12),
    ("Folded Bass", Bass, 1, 0),
    ("Clang Bell", Bells, 0, 0),
    ("Growl Lead", Lead, 0, 0),
    ("Wood Drone", Drone, 0, 0),
    ("Vactrol Pluck", Pluck, 0, 0),
    ("Folded Pad", Pad, 0, 0),
    ("Ping Bass", Bass, 0, 0),
    ("Tin Drum", Percussion, 2, 0),
    ("Static Garden", Texture, 0, 0),
    // Sync
    ("Hard Sync Lead", Lead, 0, 0),
    ("Rip Bass", Bass, 0, 0),
    ("Rising Sync", Lead, 1, 0),
    ("Brass Stab", Pluck, 4, 0),
    ("Ring Mod Bell", Bells, 0, 0),
    ("Slow Tear", Pad, 1, 0),
    ("Zap Pluck", Arp, 0, 0),
    ("Bite Keys", Dynamics, 0, 0),
    ("Random Rip", Lead, 2, 0),
    ("Torn Lead", Lead, 7, 0),
    // Granular
    ("Glass Cloud", Pad, 0, 0),
    ("Choir Drift", Strings, 0, 0),
    ("Bell Dust", Bells, 2, 0),
    ("Morph Pad", Pad, 2, 0),
    ("Air Texture", Texture, 0, 0),
    ("Formant Voice", Lead, 2, 0),
    ("Grain Bass", Bass, 0, 0),
    ("Dusty Organ", Organ, 0, 0),
    ("Frozen Strings", Strings, 3, 0),
    ("Tape Stutter", Texture, 3, 0),
    ("Octave Halo", Pad, 1, 0),
    // Chip
    ("Square Lead", Lead, 8, 0),
    ("Triangle Bass", Bass, 3, 0),
    ("Tracker Chord", Arp, 4, 0),
    ("Sync Sweep", Arp, 5, 0),
    ("Laser Coin", Texture, 4, 0),
    ("Noise Kit", Drums, 3, 0),
    ("Bit Bells", Bells, 0, 0),
    ("Pulse Pad", Pad, 0, 0),
    ("Bit Bass", AcidBass, 1, 0),
    ("Zap Toms", Percussion, 0, 0),
    ("Power Up", Texture, 5, 0),
    // Speech: the Words pieces are written for how each preset picks its words
    ("Count In", Words, 3, 0),
    ("Robot Hello", Words, 0, 0),
    ("Ooh Machine", Pad, 0, 0),
    ("Speak Keys", Words, 4, 0),
    ("Morph Scrub", Drone, 0, 12),
    ("Big Voice", Words, 5, 0),
    ("Yeah Lead", Words, 6, 0),
    ("Hush Choir", Pad, 2, 0),
    ("Beat Talk", Percussion, 3, 0),
    ("Go Stop", Words, 7, 0),
    // Theremin
    ("Theremin", Lead, 9, 0),
    ("Space Signal", Lead, 10, 0),
    ("Ondes Palm", Lead, 2, 0),
    ("Gong Ondes", Bells, 2, 0),
    ("Nasal Ondes", Lead, 0, 0),
    ("Hum Bass", Bass, 1, 0),
    ("Ghost Pad", Pad, 1, 0),
    ("Night Whistle", Lead, 12, 0),
    ("Spring Pluck", Pluck, 1, 0),
    ("Singing Saw", Lead, 11, 0),
    // Sitar: the raga pieces are written on Sa = C and moved to each preset's Sa
    ("Sitar", Lead, 3, 1),
    ("Bright Jawari", Lead, 6, 1),
    ("Taraf Drone", Drone, 3, 0),
    ("Raga Arp", Arp, 3, 2),
    ("Dark Surbahar", Lead, 5, -11),
    ("Bloom Strings", Pad, 3, 1),
    ("Dry Wire", Pluck, 0, 0),
    ("Slide Sitar", Lead, 4, -3),
    ("Chikari Strum", Pluck, 3, 1),
    ("Marwa Dusk", Drone, 4, 0),
    // Reed
    ("Paris Musette", Lead, 13, 0),
    ("Harmonium", Organ, 1, 0),
    ("Blues Harp", Lead, 14, 0),
    ("Tango Reeds", Pluck, 5, 0),
    ("Reed Bass", Bass, 2, 0),
    ("Musette Waltz", Split, 3, 0),
    ("Drone Box", Drone, 0, 0),
    ("Grand Bellows", Pad, 0, 0),
    ("Piccolo Reed", Lead, 0, 0),
    ("Cupped Hands", Pad, 2, 0),
    ("Busker", Keys, 3, 0),
];

/// A rest in a [`line`].
const R: u8 = 0;
/// A rest in a [`raga`] line.
const RR: i8 = i8::MIN;

/// A note that is dropped if it would end after [`PIECE_END`].
fn n(w: &mut W, start: f32, len: f32, note: u8, vel: f32) {
    if w.at(start + len) <= PIECE_END + 1e-4 {
        w.note(start, len, note, vel);
    }
}

/// A melody of (beats, note), [`R`] a rest, from beat `t`. Legato notes touch the next
/// (glide and legato modes slide); detached ones are 85 % long. Returns the end beat.
fn line(w: &mut W, t: f32, notes: &[(f32, u8)], legato: bool, vel: f32) -> f32 {
    let mut t = t;
    for (k, &(len, m)) in notes.iter().enumerate() {
        if m != R {
            let next_rest = notes.get(k + 1).is_none_or(|x| x.1 == R);
            let l = if legato && !next_rest { len + 0.02 } else { len * 0.85 };
            let v = vel + 0.07 * w.rand();
            n(w, t, l, m, v);
        }
        t += len;
    }
    t
}

/// A raga line on Sa `sa`: (beats, semitones from Sa, slide into the next). A slide
/// overlaps the next note (a legato preset's meend); otherwise the next is plucked anew.
fn raga(w: &mut W, t: f32, sa: u8, notes: &[(f32, i8, bool)], vel: f32) -> f32 {
    let mut t = t;
    for &(len, s, slide) in notes {
        if s != RR {
            let l = if slide { len + 0.03 } else { len * 0.9 };
            let v = vel + 0.08 * w.rand();
            n(w, t, l, (sa as i8 + s) as u8, v);
        }
        t += len;
    }
    t
}

/// The diatonic third below `m` in A harmonic minor (for a melody in thirds).
fn third_below(m: u8) -> u8 {
    match m % 12 {
        // A→F, E→C, G♯→E are major thirds; the rest minor
        9 | 4 | 8 => m - 4,
        _ => m - 3,
    }
}

/// This group's own pieces: `variant` 3 and up of a role. Write ~13.5 s of music into `w`
/// (channel 1; [`W::bpm`] first) and return the tempo and the caption's style words
/// ("a slow waltz · 84 BPM"); `None` falls back to the shared piece `variant % 3`.
pub fn extra(w: &mut W, role: Role, variant: u8) -> Option<(f32, String)> {
    let (bpm, style): (f32, &str) = match (role, variant) {
        // ---- Lead ------------------------------------------------------------------
        (Lead, 3) => {
            // an alap in Yaman: a rising phrase, a climb to upper Sa, a slide home
            let bpm = w.bpm(84.0);
            let sa = 48;
            raga(w, 0.0, sa, &[
                (1.0, -1, false), (0.5, 2, true), (1.5, 4, false), (0.5, 6, false), (0.5, 4, true), (1.0, 2, true), (1.5, 0, false), (0.5, RR, false),
                (0.5, 4, false), (0.5, 6, false), (0.5, 7, false), (0.5, 9, true), (1.0, 11, true), (2.0, 12, false),
                (0.5, 11, false), (0.5, 9, false), (0.5, 7, false), (0.5, 6, true), (1.0, 4, true), (1.0, 2, true), (1.8, 0, false),
            ], 0.75);
            (bpm, "an alap in Yaman")
        }
        (Lead, 4) => {
            // Asavari with long slides between the notes
            let bpm = w.bpm(96.0);
            let sa = 48;
            raga(w, 0.0, sa, &[
                (0.5, 0, false), (0.5, 2, true), (1.0, 5, true), (1.5, 7, false), (0.5, 8, true), (1.0, 7, false), (0.5, 5, false), (0.5, 3, true), (1.0, 2, true), (1.5, 0, false), (0.5, RR, false),
                (0.5, 7, false), (0.5, 8, false), (0.5, 10, true), (1.5, 12, false), (0.5, 10, false), (0.5, 8, true), (1.0, 7, false),
                (0.5, 8, false), (0.5, 7, true), (0.5, 5, true), (1.0, 3, true), (1.0, 2, true), (1.8, 0, false),
            ], 0.8);
            (bpm, "a sliding line in Asavari")
        }
        (Lead, 5) => {
            // a slow, low alap: notes pulled up two semitones by the bend and let back
            let bpm = w.bpm(60.0);
            let sa = 48;
            n(w, 0.0, 2.5, sa, 0.85);
            n(w, 3.0, 3.0, sa + 2, 0.8);
            w.bend(3.8, 0.8, 0.0, 0.4);
            w.bend(5.2, 0.6, 0.4, 0.0);
            n(w, 6.5, 2.5, sa + 7, 0.85);
            w.bend(7.2, 0.7, 0.0, 0.4);
            w.bend(8.3, 0.5, 0.4, 0.0);
            n(w, 9.3, 1.0, sa + 11, 0.7);
            n(w, 10.3, 1.0, sa + 12, 0.8);
            n(w, 11.4, 1.7, sa, 0.85);
            (bpm, "a low alap with bends")
        }
        (Lead, 6) => {
            // a pop riff on the pentatonic, short and hard
            let bpm = w.bpm(120.0);
            let riff = [(0.5, 60u8), (0.5, 60), (0.5, 67), (0.5, 69), (0.5, 72), (0.5, 69), (0.5, 67), (0.5, 64)];
            let ends: [[(f32, u8); 6]; 3] = [
                [(0.5, 62), (0.5, 64), (0.5, 62), (0.5, 60), (1.0, 57), (1.0, 60)],
                [(0.5, 64), (0.5, 67), (0.5, 64), (0.5, 62), (1.0, 60), (1.0, 55)],
                [(0.5, 62), (0.5, 64), (0.5, 62), (0.5, 60), (1.5, 60), (0.5, R)],
            ];
            let mut t = 0.0;
            for e in &ends {
                t = line(w, t, &riff, false, 0.85);
                t = line(w, t, e, false, 0.8);
            }
            (bpm, "a sixties riff")
        }
        (Lead, 7) => {
            // a driving minor-pentatonic line, legato, with a long note to bend on
            let bpm = w.bpm(120.0);
            line(w, 0.0, &[
                (0.5, 69), (0.5, 72), (1.0, 74), (0.5, 76), (0.5, 74), (1.0, 72), (0.5, 74), (1.5, 69), (2.0, R),
                (0.5, 76), (0.5, 79), (1.0, 81), (0.5, 79), (0.5, 76), (3.0, 74), (1.0, R),
                (0.5, 72), (0.5, 74), (0.5, 76), (0.5, 79), (1.0, 81), (1.0, 84), (2.0, 81), (0.5, 79), (0.5, 76), (2.5, 69),
            ], true, 0.8);
            (bpm, "a driving line")
        }
        (Lead, 8) => {
            // a chiptune melody: fast runs and octave leaps in C
            let bpm = w.bpm(150.0);
            line(w, 0.0, &[
                (0.5, 72), (0.5, 76), (0.5, 79), (0.5, 84), (1.0, 83), (1.0, 79),
                (1.5, 81), (0.5, 79), (0.5, 77), (0.5, 76), (1.0, 74),
                (0.5, 74), (0.5, 77), (0.5, 81), (0.5, 86), (1.0, 84), (1.0, 81),
                (1.5, 83), (0.5, 81), (0.5, 79), (0.5, 77), (1.0, 79),
                (0.5, 72), (0.5, 76), (0.5, 79), (0.5, 84), (1.0, 83), (1.0, 79),
                (1.5, 81), (0.5, 83), (0.5, 84), (0.5, 86), (1.0, 88),
                (0.5, 86), (0.5, 84), (0.5, 83), (0.5, 81), (0.5, 79), (0.5, 77), (0.5, 76), (0.5, 74),
                (1.0, 72), (1.0, 79), (1.5, 72),
            ], false, 0.8);
            (bpm, "a chiptune melody")
        }
        (Lead, 9) => {
            // a singing melody with wide leaps for the hand to swoop through
            let bpm = w.bpm(66.0);
            line(w, 0.0, &[(1.0, 62), (2.0, 74), (0.5, 72), (0.5, 71), (2.0, 69), (1.0, 65), (2.0, 74), (0.5, 72), (0.5, 76), (4.0, 74)], true, 0.8);
            (bpm, "a gliding, singing melody")
        }
        (Lead, 10) => {
            // whole-tone leaps, slow: the flying-saucer film score
            let bpm = w.bpm(60.0);
            line(w, 0.0, &[(2.0, 64), (1.0, 70), (1.0, 68), (2.0, 76), (1.0, 74), (1.0, 70), (2.0, 72), (3.0, 64)], true, 0.8);
            (bpm, "an eerie whole-tone line")
        }
        (Lead, 11) => {
            // a slow tune in E minor, every note slid into
            let bpm = w.bpm(62.0);
            line(w, 0.0, &[(1.5, 64), (1.0, 67), (1.0, 71), (2.5, 76), (1.0, 74), (1.0, 72), (1.5, 71), (1.0, 67), (2.5, 64)], true, 0.8);
            (bpm, "a slow, wavering tune")
        }
        (Lead, 12) => {
            // a folk tune in G to whistle, swooping up into its long notes
            let bpm = w.bpm(90.0);
            line(w, 0.0, &[
                (1.0, 62), (0.5, 67), (0.5, 69), (1.0, 71), (1.0, 74), (2.0, 71), (1.0, 69), (0.5, 67), (0.5, 64), (2.0, 62), (1.0, R),
                (1.0, 67), (1.0, 71), (1.0, 69), (1.0, 66), (3.0, 67),
            ], true, 0.75);
            (bpm, "a whistled folk tune")
        }
        (Lead, 13) => {
            // a musette waltz tune in thirds, A minor; the wheel is the bellows
            let bpm = w.bpm(168.0);
            w.wheel(0.0, 0.7);
            w.wheel(18.0, 0.85);
            w.wheel(24.0, 0.7);
            let tune: &[(f32, u8)] = &[
                (1.0, 76), (1.0, 74), (1.0, 76), (2.0, 81), (1.0, 76),
                (1.0, 77), (1.0, 76), (1.0, 77), (2.0, 74), (1.0, 77),
                (1.0, 80), (1.0, 81), (1.0, 83), (2.0, 80), (1.0, 76),
                (1.0, 72), (1.0, 74), (1.0, 76), (3.0, 81),
                (1.0, 77), (1.0, 81), (1.0, 86), (1.0, 84), (1.0, 81), (1.0, 76),
                (1.0, 80), (1.0, 83), (1.0, 80), (2.5, 81),
            ];
            let mut t = 0.0;
            for &(len, m) in tune {
                if m != R {
                    let v = if t % 3.0 == 0.0 { 0.8 } else { 0.65 };
                    n(w, t, len * 0.9, m, v);
                    n(w, t, len * 0.9, third_below(m), v - 0.1);
                }
                t += len;
            }
            w.wheel(t + 0.5, 0.0);
            (bpm, "a waltz in thirds")
        }
        (Lead, 14) => {
            // a slow blues in G on a C harp: scoops into the draw notes
            let bpm = w.bpm(90.0);
            let t = 0.0;
            w.bend(t, 0.4, -0.5, 0.0);
            let t = line(w, t, &[(1.5, 74), (0.5, 72), (0.67, 70), (0.33, 67), (1.0, 70)], true, 0.8);
            let t = line(w, t, &[(2.0, 67), (1.0, R), (0.67, 65), (0.33, 67)], true, 0.7);
            w.bend(t + 2.0, 0.4, -0.5, 0.0);
            let t = line(w, t, &[(1.0, 70), (0.67, 72), (0.33, 73), (1.0, 74), (1.0, 77)], true, 0.85);
            let t = line(w, t, &[(0.67, 74), (0.33, 72), (1.0, 70), (1.0, 67), (1.0, 65)], true, 0.75);
            w.bend(t, 0.5, -0.5, 0.0);
            line(w, t, &[(3.0, 67)], true, 0.9);
            (bpm, "a slow blues with bends")
        }
        // ---- Drone -----------------------------------------------------------------
        (Drone, 3) => {
            // Sa and Pa plucked low, a slow Bilawal line above, the taraf humming on A
            let bpm = w.bpm(72.0);
            let sa: u8 = 45;
            for t in [0.0f32, 5.0] {
                n(w, t, 4.5, sa, 0.85);
                n(w, t + 0.4, 4.1, sa + 7, 0.7);
            }
            raga(w, 1.5, sa + 12, &[(1.5, 0, false), (1.0, 2, false), (2.0, 4, false), (1.0, 5, false), (1.0, 4, false), (1.5, 2, false), (1.0, 7, false), (1.0, 5, false), (1.5, 4, false), (2.0, 0, false)], 0.7);
            (bpm, "Sa and Pa with a slow line")
        }
        (Drone, 4) => {
            // low Sa, and Marwa's flat second and sharp fourth above it
            let bpm = w.bpm(66.0);
            let sa: u8 = 48;
            for t in [0.0f32, 5.5] {
                n(w, t, 5.0, sa - 12, 0.8);
                n(w, t + 0.3, 4.7, sa, 0.6);
            }
            raga(w, 1.0, sa + 12, &[(1.0, -1, false), (1.5, 1, false), (1.0, 4, false), (1.0, 6, false), (2.0, 9, false), (1.0, 6, false), (1.0, 4, false), (1.5, 1, false), (1.0, -1, false), (2.0, 0, false)], 0.7);
            (bpm, "a Marwa phrase over Sa")
        }
        // ---- Arp -------------------------------------------------------------------
        (Arp, 3) => {
            // Bhairavi broken into sixteenths, a low Sa each bar
            let bpm = w.bpm(90.0);
            let sa: u8 = 48;
            let shapes: [[i8; 4]; 5] = [[0, 3, 7, 12], [1, 5, 8, 13], [-2, 3, 7, 10], [0, 5, 8, 12], [0, 3, 7, 12]];
            let order = [0usize, 1, 2, 3, 2, 1, 2, 3, 0, 1, 2, 3, 3, 2, 1, 0];
            for (b, s) in shapes.iter().enumerate() {
                let t = b as f32 * 4.0;
                if b + 1 == shapes.len() {
                    n(w, t, 2.0, sa - 12, 0.8);
                    for (j, &x) in s.iter().enumerate() {
                        n(w, t + j as f32 * 0.25, 0.22, (sa as i8 + x) as u8, 0.75);
                    }
                    n(w, t + 1.0, 1.5, sa + 12, 0.8);
                    continue;
                }
                n(w, t, 1.0, sa - 12, 0.8);
                for (j, &o) in order.iter().enumerate() {
                    let v = if j % 4 == 0 { 0.85 } else { 0.62 };
                    n(w, t + j as f32 * 0.25, 0.22, (sa as i8 + s[o]) as u8, v);
                }
            }
            (bpm, "Bhairavi arpeggios")
        }
        (Arp, 4) => {
            // one key a chord: a game's harmony in a dotted rhythm, C F G C A♭ B♭ C
            let bpm = w.bpm(140.0);
            let roots = [60u8, 65, 67, 60, 56, 58];
            for (b, &r) in roots.iter().enumerate() {
                let t = b as f32 * 4.0;
                for (s, l, v) in [(0.0f32, 0.6f32, 0.9f32), (0.75, 0.5, 0.65), (1.5, 0.8, 0.8), (2.5, 0.4, 0.65), (3.0, 0.9, 0.75)] {
                    n(w, t + s, l, r, v);
                }
            }
            n(w, 24.0, 3.0, 72, 0.9);
            (bpm, "tracker chords, one key each")
        }
        (Arp, 5) => {
            // a one-voice sixteenth arpeggio, three tones over two octaves
            let bpm = w.bpm(150.0);
            let triads: [[u8; 3]; 4] = [[57, 60, 64], [53, 57, 60], [48, 52, 55], [55, 59, 62]];
            let order = [0usize, 1, 2, 3, 4, 5, 4, 3, 2, 1, 2, 3, 4, 5, 4, 3];
            for b in 0..8 {
                let c = triads[b % 4];
                let tones = [c[0], c[1], c[2], c[0] + 12, c[1] + 12, c[2] + 12];
                let t = b as f32 * 4.0;
                for (j, &o) in order.iter().enumerate() {
                    n(w, t + j as f32 * 0.25, 0.2, tones[o], if j % 4 == 0 { 0.85 } else { 0.6 });
                }
            }
            (bpm, "a one-voice arpeggio")
        }
        // ---- Pad -------------------------------------------------------------------
        (Pad, 3) => {
            // open voicings from Yaman, each plucked chord left to bloom
            let bpm = w.bpm(60.0);
            let prog: [[u8; 4]; 4] = [[48, 55, 64, 67], [47, 54, 62, 66], [45, 52, 60, 64], [50, 57, 62, 66]];
            for (k, c) in prog.iter().enumerate() {
                w.chord(k as f32 * 2.6, 2.5, c, 0.7);
            }
            n(w, 10.4, 1.4, 48, 0.75);
            n(w, 10.4, 1.4, 55, 0.65);
            n(w, 10.45, 1.35, 60, 0.6);
            (bpm, "chords that bloom")
        }
        // ---- Pluck -----------------------------------------------------------------
        (Pluck, 3) => {
            // jhala: a melody note, then the drone strings struck three times
            let bpm = w.bpm(100.0);
            let mel = [64u8, 66, 67, 69, 71, 72, 71, 69, 67, 69, 67, 66, 64, 62, 64, 66, 67, 66, 64, 62];
            for (k, &m) in mel.iter().enumerate() {
                let t = k as f32;
                n(w, t, 0.24, m, 0.9);
                for j in 1..4 {
                    let v = 0.5 + 0.05 * w.rand();
                    n(w, t + j as f32 * 0.25, 0.2, 48, v);
                }
            }
            n(w, 20.0, 1.0, 60, 0.9);
            n(w, 20.0, 1.0, 48, 0.8);
            (bpm, "jhala strokes")
        }
        (Pluck, 4) => {
            // funk brass hits in D minor
            let bpm = w.bpm(104.0);
            let prog = [chords::DM, chords::DM, chords::F, chords::G, chords::DM];
            for (b, c) in prog.iter().enumerate() {
                let t = b as f32 * 4.0;
                let hits: &[(f32, f32, f32)] = if b + 1 == prog.len() { &[(0.0, 0.3, 1.0), (0.75, 0.25, 0.8), (1.5, 1.2, 0.95)] } else { &[(0.0, 0.3, 1.0), (0.75, 0.2, 0.7), (1.5, 0.5, 0.85), (2.75, 0.2, 0.7), (3.0, 0.7, 0.9)] };
                for &(s, l, v) in hits {
                    w.chord(t + s, l, c, v);
                    n(w, t + s, l, c[0] - 12, v - 0.1);
                }
            }
            (bpm, "brass hits")
        }
        (Pluck, 5) => {
            // tango: four marcato beats, then the 3-3-2, and the closing chan-chan
            let bpm = w.bpm(116.0);
            let prog = [chords::AM, chords::E, chords::DM, chords::E, chords::AM, chords::E];
            let bass = [45u8, 40, 38, 40, 45, 40];
            for (b, c) in prog.iter().enumerate() {
                let t = b as f32 * 4.0;
                let hits: &[(f32, f32)] = if b % 2 == 0 { &[(0.0, 1.0), (1.0, 0.7), (2.0, 0.85), (3.0, 0.7)] } else { &[(0.0, 1.0), (1.5, 0.85), (3.0, 0.9)] };
                for &(s, v) in hits {
                    w.chord(t + s, 0.3, &c[1..], v);
                    n(w, t + s, 0.35, bass[b], v);
                }
            }
            w.chord(24.0, 0.3, &chords::E[1..], 0.85);
            n(w, 24.0, 0.3, 40, 0.85);
            w.chord(25.0, 0.4, &chords::AM[1..], 1.0);
            n(w, 25.0, 0.4, 33, 1.0);
            (bpm, "a tango rhythm")
        }
        // ---- Strings ---------------------------------------------------------------
        (Strings, 3) => {
            // slow chords that swell in, a top line in half notes
            let bpm = w.bpm(60.0);
            let prog = [(chords::AM, 45u8, [76u8, 74]), (chords::F, 41, [72, 77]), (chords::E, 40, [76, 71])];
            for (k, (c, b, top)) in prog.iter().enumerate() {
                let t = k as f32 * 3.6;
                w.chord(t, 3.5, &c[..3], 0.6);
                n(w, t, 3.5, *b, 0.55);
                n(w, t, 1.8, top[0], 0.65);
                n(w, t + 1.8, 1.7, top[1], 0.6);
            }
            (bpm, "slow chords, a long line")
        }
        // ---- Texture ---------------------------------------------------------------
        (Texture, 3) => {
            let bpm = w.bpm(60.0);
            for (t, l, m) in [(0.0, 2.8, 57u8), (3.0, 2.8, 64), (6.0, 2.8, 60), (9.0, 3.5, 55)] {
                n(w, t, l, m, 0.75);
            }
            (bpm, "long notes, one at a time")
        }
        (Texture, 4) => {
            // coins, laser volleys and a jump, high up
            let bpm = w.bpm(120.0);
            let coin = |w: &mut W, t: f32| {
                n(w, t, 0.12, 83, 0.8);
                n(w, t + 0.125, 0.6, 88, 0.85);
            };
            coin(w, 0.0);
            coin(w, 2.0);
            for (k, m) in [79u8, 77, 76, 74, 72, 71, 69, 67].into_iter().enumerate() {
                n(w, 4.0 + k as f32 * 0.25, 0.2, m, 0.8 - 0.03 * k as f32);
            }
            coin(w, 7.0);
            for (k, m) in [60u8, 64, 67, 72, 76, 79, 84].into_iter().enumerate() {
                n(w, 9.0 + k as f32 * 0.125, 0.12, m, 0.75);
            }
            coin(w, 11.0);
            coin(w, 12.0);
            for (k, m) in [72u8, 72, 72, 67].into_iter().enumerate() {
                n(w, 14.0 + k as f32 * 0.5, 0.3, m, 0.8);
            }
            coin(w, 17.0);
            coin(w, 19.0);
            for (k, m) in [84u8, 79, 76, 72, 67, 64, 60].into_iter().enumerate() {
                n(w, 21.0 + k as f32 * 0.25, 0.2, m, 0.8);
            }
            coin(w, 24.0);
            (bpm, "game sounds")
        }
        (Texture, 5) => {
            // power-up jingles: rising arpeggios, each a step higher
            let bpm = w.bpm(120.0);
            for (k, r) in [60u8, 62, 65, 67].into_iter().enumerate() {
                let t = k as f32 * 6.0;
                for (j, s) in [0u8, 4, 7, 12].into_iter().enumerate() {
                    n(w, t + j as f32 * 0.5, 0.45, r + s, 0.75);
                }
                n(w, t + 2.0, 1.5, r + 16, 0.8);
            }
            (bpm, "power-up jingles")
        }
        // ---- Bass ------------------------------------------------------------------
        (Bass, 3) => {
            // octave-jumping eighths: the chip's bass channel
            let bpm = w.bpm(150.0);
            let roots = [45u8, 41, 48, 43];
            for b in 0..8 {
                let r = roots[b % 4];
                let t = b as f32 * 4.0;
                for (j, s) in [0u8, 12, 0, 12, 7, 12, 0, 12].into_iter().enumerate() {
                    let s = if b % 4 == 3 && j >= 6 { [10u8, 11][j - 6] } else { s };
                    n(w, t + j as f32 * 0.5, 0.42, r + s, if j % 2 == 0 { 0.9 } else { 0.7 });
                }
            }
            (bpm, "a chiptune bass line")
        }
        // ---- Drums -----------------------------------------------------------------
        (Drums, 3) => {
            use gm::*;
            let bpm = w.bpm(140.0);
            for b in 0..7 {
                let t = b as f32 * 4.0;
                let hit = |w: &mut W, s: f32, k: u8, v: f32| n(w, t + s, 0.1, k, v);
                hit(w, 0.0, KICK, 1.0);
                hit(w, 1.5, KICK, 0.8);
                hit(w, 2.5, KICK, 0.9);
                hit(w, 1.0, SNARE, 1.0);
                hit(w, 3.0, SNARE, 1.0);
                for k in 0..8 {
                    let key = if k == 7 && b % 2 == 1 { OPEN } else { CLOSED };
                    hit(w, k as f32 * 0.5, key, if k % 2 == 0 { 0.75 } else { 0.5 });
                }
                if b == 0 || b == 4 {
                    hit(w, 0.0, CRASH, 0.8);
                }
                if b == 3 {
                    hit(w, 3.5, CLAP, 0.8);
                    hit(w, 3.75, CLAP, 0.9);
                }
                if b == 6 {
                    for (s, k) in [(3.0f32, TOM_HI), (3.25, TOM_MID), (3.5, TOM_LO), (3.75, KICK)] {
                        hit(w, s, k, 0.9);
                    }
                }
            }
            (bpm, "a chip beat")
        }
        // ---- Words -----------------------------------------------------------------
        (Words, 3) => {
            // Cycle counts one to four: groups of four notes, so it keeps count
            let bpm = w.bpm(104.0);
            let mut t = 0.0;
            for (len, group) in [(1.0f32, [60u8, 62, 64, 67]), (1.0, [67, 65, 64, 62]), (0.5, [60, 62, 64, 65]), (0.5, [67, 69, 71, 72]), (1.0, [72, 67, 64, 60])] {
                for (k, &m) in group.iter().enumerate() {
                    n(w, t, len * 0.85, m, if k == 0 { 0.9 } else { 0.75 });
                    t += len;
                }
            }
            for (len, m) in [(1.0f32, 60u8), (1.0, 64), (1.0, 67), (2.0, 72)] {
                n(w, t, len * 0.9, m, 0.85);
                t += len;
            }
            (bpm, "counting one to four")
        }
        (Words, 4) => {
            // Key mode: each key says its word, so the keys spell the sentence
            let bpm = w.bpm(84.0);
            // F♯ hello, G yes, G♯ no, D..F one to four, A♯ go, B stop, C♯ ooh, C ah, A morph
            for (t, m, l) in [
                (0.0, 66u8, 0.9), (1.0, 54, 0.9), (2.5, 67, 0.8), (3.5, 56, 0.9),
                (5.0, 62, 0.8), (6.0, 63, 0.8), (7.0, 64, 0.8), (8.0, 65, 0.9),
                (9.5, 70, 0.8), (10.5, 59, 0.9), (12.0, 73, 0.8), (13.0, 72, 0.9), (14.5, 57, 1.5),
            ] {
                n(w, t, l, m, 0.85);
            }
            (bpm, "a word on every key")
        }
        (Words, 5) => {
            // a giant's slow chant, low
            let bpm = w.bpm(72.0);
            line(w, 0.0, &[(2.0, 50), (2.0, 53), (1.0, 52), (1.0, 50), (2.0, 48), (2.0, 50), (1.0, 53), (1.0, 55), (2.0, 50)], false, 0.85);
            (bpm, "a slow, low chant")
        }
        (Words, 6) => {
            // a sung hook, every note detached so it says its word again
            let bpm = w.bpm(100.0);
            line(w, 0.0, &[
                (1.0, 69), (1.0, 72), (2.0, 74), (1.0, R), (0.5, 72), (0.5, 74), (1.0, 76), (1.0, 74), (2.0, 72), (1.0, R),
                (1.0, 69), (1.0, 72), (1.0, 74), (1.0, 79), (3.0, 76),
            ], false, 0.8);
            (bpm, "a sung hook")
        }
        (Words, 7) => {
            // go up, stop down: Cycle alternates the two words
            let bpm = w.bpm(80.0);
            for (k, (go, stop)) in [(60u8, 55u8), (64, 60), (67, 62), (72, 67)].into_iter().enumerate() {
                let t = k as f32 * 4.0;
                n(w, t, 1.3, go, 0.85);
                n(w, t + 1.5, if k == 3 { 2.2 } else { 1.3 }, stop, 0.8);
            }
            (bpm, "go, stop, slowly")
        }
        // ---- Percussion ------------------------------------------------------------
        (Percussion, 3) => {
            // Key mode as a kit: go is the kick, stop the snare, yes the hat
            let bpm = w.bpm(100.0);
            let (go, stop, yes, two) = (46u8, 59u8, 67u8, 63u8);
            for b in 0..5 {
                let t = b as f32 * 4.0;
                let mut pat: Vec<(u8, u8, f32)> = vec![(0, go, 1.0), (2, yes, 0.6), (4, stop, 0.95), (6, go, 0.85), (7, yes, 0.45), (10, go, 0.9), (12, stop, 0.95), (14, yes, 0.6), (15, two, 0.5)];
                if b == 4 {
                    // the last bar counts it out
                    pat = vec![(0, go, 1.0), (4, stop, 0.95), (8, 62, 0.85), (10, 63, 0.85), (12, 64, 0.9), (14, 65, 0.95)];
                } else if b % 2 == 1 {
                    pat.push((8, yes, 0.5));
                }
                for (s, m, v) in pat {
                    n(w, t + s as f32 * 0.25, 0.2, m, v);
                }
            }
            (bpm, "a talking beat")
        }
        // ---- Split -----------------------------------------------------------------
        (Split, 3) => {
            // Stradella buttons below C5 (bass keys under C3, major chords from C3,
            // minor from C4), a musette tune above
            let bpm = w.bpm(150.0);
            // (bass key, alternate bass key, chord button) per bar: Am Am Dm Dm E E Am Am E Am
            let am = (45u8, 40u8, 69u8);
            let dm = (38, 45, 62);
            let e = (40, 47, 52);
            let bars = [am, am, dm, dm, e, e, am, am, e, am];
            for (b, &(bass, alt, button)) in bars.iter().enumerate() {
                let t = b as f32 * 3.0;
                n(w, t, 0.9, if b % 2 == 0 { bass } else { alt }, 0.75);
                if b + 1 < bars.len() {
                    n(w, t + 1.0, 0.6, button, 0.55);
                    n(w, t + 2.0, 0.6, button, 0.5);
                }
            }
            line(w, 0.0, &[
                (1.0, 72), (1.0, 76), (1.0, 81), (2.0, 84), (1.0, 83),
                (1.0, 77), (1.0, 76), (1.0, 74), (3.0, 77),
                (1.0, 76), (1.0, 80), (1.0, 83), (2.0, 86), (1.0, 83),
                (1.0, 84), (1.0, 83), (1.0, 81), (2.0, 76), (1.0, 72),
                (1.0, 80), (1.0, 83), (1.0, 86), (2.5, 81),
            ], false, 0.75);
            (bpm, "a musette waltz: buttons and a tune")
        }
        // ---- Keys ------------------------------------------------------------------
        (Keys, 3) => {
            // an oom-pah polka in C: bass, off-beat chords and a tune on top
            let bpm = w.bpm(120.0);
            let harm: [(u8, u8, [u8; 3]); 12] = [
                (48, 43, [60, 64, 67]), (48, 43, [60, 64, 67]), (43, 50, [59, 62, 67]), (43, 50, [59, 62, 65]),
                (43, 50, [59, 62, 65]), (43, 50, [59, 62, 67]), (48, 43, [60, 64, 67]), (48, 43, [60, 64, 67]),
                (41, 48, [60, 65, 69]), (48, 43, [60, 64, 67]), (43, 50, [59, 62, 65]), (48, 43, [60, 64, 67]),
            ];
            for (b, &(r, f, c)) in harm.iter().enumerate() {
                let t = b as f32 * 2.0;
                n(w, t, 0.4, r, 0.8);
                n(w, t + 1.0, 0.4, f, 0.7);
                if b + 1 < harm.len() {
                    w.chord(t + 0.5, 0.3, &c, 0.55);
                    w.chord(t + 1.5, 0.3, &c, 0.5);
                }
            }
            line(w, 0.0, &[
                (0.5, 76), (0.5, 79), (0.5, 84), (0.5, 79), (0.5, 76), (0.5, 72), (1.0, 76),
                (0.5, 74), (0.5, 77), (0.5, 83), (0.5, 77), (0.5, 74), (0.5, 71), (1.0, 74),
                (0.5, 74), (0.5, 77), (0.5, 79), (0.5, 77), (0.5, 74), (0.5, 77), (1.0, 83),
                (0.5, 72), (0.5, 76), (0.5, 79), (0.5, 84), (1.0, 84), (1.0, 79),
                (0.5, 77), (0.5, 81), (0.5, 84), (0.5, 81), (0.5, 79), (0.5, 76), (0.5, 72), (0.5, 76),
                (0.5, 74), (0.5, 77), (0.5, 79), (0.5, 83), (1.0, 84),
            ], false, 0.8);
            (bpm, "an oom-pah polka")
        }
        _ => return None,
    };
    Some((bpm, format!("{style} · {bpm:.0} BPM")))
}
