//! Deterministic MIDI phrases for demos, screenshots and listening tests: the synth
//! plays them the way a keyboard player would. All on channel 1 unless noted.

use synth_core::event::Ctl;
use synth_core::Msg;

/// The phrases by name.
pub const PHRASES: [&str; 27] = ["chords", "bass", "lead", "arp", "split", "dynamics", "spell", "comp", "acid", "beat", "hits", "drone", "pedal", "funk", "breaths", "bowing", "steps", "count", "swoop", "meend", "swell", "waltz", "solo", "rub", "riff", "cadence", "nocturne"];

/// A timed message, in seconds from the start.
pub type Timed = (f32, Msg);

/// A pitch-bend slide from `from` to `to` (bend values, -1..1) over `len` seconds, in
/// 20 ms steps.
fn slide(out: &mut Vec<Timed>, start: f32, len: f32, from: f32, to: f32) {
    let steps = (len / 0.02).round().max(1.0) as usize;
    for k in 1..=steps {
        let t = k as f32 / steps as f32;
        out.push((start + len * t, Msg::PitchBend { channel: 0, value: from + (to - from) * t }));
    }
}

fn note(out: &mut Vec<Timed>, start: f32, len: f32, note: u8, velocity: f32) {
    out.push((start, Msg::note_on(0, note, velocity)));
    out.push((start + len, Msg::note_off(0, note)));
}

/// The named phrase, sorted by time; `None` for an unknown name.
pub fn phrase(name: &str) -> Option<Vec<Timed>> {
    let mut out = Vec::new();
    match name {
        // Am – F – C – G, a chord a second, then a long final chord
        "chords" => {
            let chords: [[u8; 4]; 5] = [[57, 60, 64, 69], [53, 57, 60, 65], [48, 55, 60, 64], [55, 59, 62, 67], [57, 60, 64, 69]];
            for (k, c) in chords.iter().enumerate() {
                let len = if k == 4 { 2.0 } else { 0.9 };
                for (j, &n) in c.iter().enumerate() {
                    note(&mut out, k as f32 + 0.008 * j as f32, len, n, 0.75 - 0.05 * j as f32);
                }
            }
        }
        // eighths at 110 BPM, root–octave movement
        "bass" => {
            let line = [33u8, 33, 45, 33, 36, 36, 48, 38, 29, 29, 41, 29, 31, 31, 43, 35];
            let eighth = 60.0 / 110.0 / 2.0;
            for (k, &n) in line.iter().enumerate() {
                note(&mut out, k as f32 * eighth, eighth * 0.8, n, if k % 2 == 0 { 0.9 } else { 0.7 });
            }
        }
        // a short melody with a held last note and a pitch-bend scoop
        "lead" => {
            let melody = [(76u8, 0.4f32), (74, 0.2), (72, 0.2), (74, 0.4), (76, 0.4), (79, 0.6), (77, 0.2), (76, 1.4)];
            let mut t = 0.0;
            for (n, len) in melody {
                note(&mut out, t, len * 0.95, n, 0.8);
                t += len;
            }
            out.push((t - 1.4, Msg::PitchBend { channel: 0, value: -0.5 }));
            out.push((t - 1.2, Msg::PitchBend { channel: 0, value: 0.0 }));
        }
        // sixteenths at 120 BPM over four chords
        "arp" => {
            let chords: [[u8; 4]; 4] = [[57, 60, 64, 69], [53, 57, 60, 65], [55, 59, 62, 67], [52, 56, 59, 64]];
            let six = 60.0 / 120.0 / 4.0;
            let mut k = 0;
            for c in chords {
                for step in [0usize, 1, 2, 3, 2, 1, 2, 3] {
                    note(&mut out, k as f32 * six, six * 0.9, c[step] + 12, 0.7);
                    k += 1;
                }
            }
        }
        // a bass line below C4 and chords from C4 up, together on one channel: for splits
        "split" => {
            let eighth = 60.0 / 110.0 / 2.0;
            let bars: [(u8, [u8; 3]); 4] = [(33, [60, 64, 69]), (29, [60, 65, 69]), (36, [60, 64, 67]), (31, [62, 67, 71])];
            for (b, (root, chord)) in bars.iter().enumerate() {
                let start = b as f32 * 4.0 * eighth;
                for (k, step) in [0u8, 0, 12, 0].into_iter().enumerate() {
                    note(&mut out, start + k as f32 * eighth, eighth * 0.8, root + step, if k % 2 == 0 { 0.9 } else { 0.7 });
                }
                for (j, &n) in chord.iter().enumerate() {
                    note(&mut out, start + 0.008 * j as f32, 4.0 * eighth - 0.08, n, 0.7);
                }
            }
            // the final A minor, held
            let end = 16.0 * eighth;
            note(&mut out, end, 1.6, 33, 0.9);
            for (j, n) in [60u8, 64, 69].into_iter().enumerate() {
                note(&mut out, end + 0.008 * j as f32, 1.6, n, 0.7);
            }
        }
        // each chord played softly, then hit hard: for velocity layers
        "dynamics" => {
            let chords: [[u8; 4]; 4] = [[57, 60, 64, 69], [53, 57, 60, 65], [48, 55, 60, 64], [52, 56, 59, 64]];
            for (k, c) in chords.iter().enumerate() {
                let t = 1.5 * k as f32;
                let last = k == chords.len() - 1;
                for (j, &n) in c.iter().enumerate() {
                    note(&mut out, t + 0.008 * j as f32, 0.65, n, 0.45 - 0.05 * j as f32);
                    note(&mut out, t + 0.75 + 0.004 * j as f32, if last { 1.4 } else { 0.5 }, n, 0.95 - 0.02 * j as f32);
                }
            }
        }
        // ten notes rising a whole tone at a time, 0.45 s apart (the whole word fits the
        // spectrogram's view), each held 50 ms into the next: Glyph's Spell mode writes one
        // letter a note, and the overlap keeps the word going
        "spell" => {
            for k in 0..10u8 {
                note(&mut out, 0.45 * k as f32, 0.5, 48 + 2 * k, 0.8);
            }
        }
        // jazz comping at 160 BPM over Gm7 – C9 – Fmaj7 – D7b9: short detached chords
        // (an organ's single-trigger percussion strikes on each), chords over a held bass
        // note and one chord tied into the next (no strike)
        "comp" => {
            let gm7 = [55u8, 58, 62, 65];
            let c9 = [52u8, 57, 58, 62];
            let fmaj7 = [53u8, 57, 60, 64];
            let d7b9 = [54u8, 57, 60, 63];
            let beat = 60.0 / 160.0;
            // (beat, length in beats, chord)
            let hits = [
                (0.0, 0.6, gm7),
                (1.5, 0.6, gm7),
                (4.0, 0.6, c9),
                (6.5, 1.0, c9),
                (8.0, 0.6, fmaj7),
                (9.5, 0.6, fmaj7),
                (11.0, 0.6, fmaj7),
                (12.0, 2.1, d7b9),
                (14.0, 1.8, gm7),
                (16.0, 2.5, fmaj7),
            ];
            for (b, len, chord) in hits {
                for (j, &n) in chord.iter().enumerate() {
                    note(&mut out, b * beat + 0.008 * (j + 1) as f32, len * beat, n, 0.7);
                }
            }
            // the left hand holds F2 under the Fmaj7 bar
            note(&mut out, 8.0 * beat, 3.9 * beat, 41, 0.7);
        }
        // a two-bar acid line in sixteenths at 130 BPM, played twice: A1 to E3, accents
        // (velocity 120) on about one note in four, three slides (a note held into the next)
        // and a few rests
        "acid" => {
            // (note, accented, slides into the next); 0 is a rest
            const A: bool = true;
            const N: bool = false;
            let line: [(u8, bool, bool); 32] = [
                (33, A, N), (33, N, N), (45, N, N), (0, N, N), (33, N, N), (36, N, A), (38, N, N), (33, A, N),
                (45, N, N), (0, N, N), (43, A, N), (33, N, N), (40, N, A), (45, A, N), (33, N, N), (31, N, N),
                (33, A, N), (33, N, N), (48, N, N), (45, N, N), (0, N, N), (36, A, N), (38, N, A), (41, N, N),
                (33, N, N), (45, A, N), (57, N, N), (33, N, N), (43, N, N), (0, N, N), (52, A, N), (40, N, N),
            ];
            let six = 60.0 / 130.0 / 4.0;
            for pass in 0..2 {
                for (k, &(n, accent, slide)) in line.iter().enumerate() {
                    if n == 0 {
                        continue;
                    }
                    let t = (pass * 32 + k) as f32 * six;
                    let len = if slide { 1.3 * six } else { 0.5 * six };
                    note(&mut out, t, len, n, if accent { 120.0 / 127.0 } else { 80.0 / 127.0 });
                }
            }
        }
        // a two-bar drum pattern in sixteenths at 110 BPM on the General MIDI drum keys,
        // then a last kick and crash: kick, snare (and a ghost note), clap, closed hats in
        // eighths with accents, open hats each choked by the next closed hat, a tom fill
        // and the crash
        "beat" => {
            const KICK: u8 = 36;
            const SNARE: u8 = 38;
            const CLAP: u8 = 39;
            const CLOSED: u8 = 42;
            const OPEN: u8 = 46;
            const CRASH: u8 = 49;
            let six = 60.0 / 110.0 / 4.0;
            let mut hit = |step: usize, key: u8, velocity: f32| note(&mut out, step as f32 * six, 0.05, key, velocity);
            for bar in 0..2 {
                let s = 16 * bar;
                for k in [0, 7, 10] {
                    hit(s + k, KICK, if k == 0 { 1.0 } else { 0.8 });
                }
                hit(s + 4, SNARE, 0.9);
                hit(s + 12, SNARE, 0.95);
                // closed hats on the eighths, accented on the beats; an open hat on the
                // last eighth of bar 1 and the "and" of beat 2 in bar 2
                let open = if bar == 0 { 14 } else { 6 };
                let last = if bar == 0 { 16 } else { 12 };
                for k in (0..last).step_by(2) {
                    if k == open {
                        hit(s + k, OPEN, 0.7);
                    } else {
                        hit(s + k, CLOSED, if k % 4 == 0 { 0.85 } else { 0.55 });
                    }
                }
            }
            hit(0, CRASH, 0.8);
            hit(15, SNARE, 0.35); // a ghost note
            hit(16 + 12, CLAP, 0.9);
            // the fill: high, mid and low toms
            for (k, tom) in [(13, 48), (14, 45), (15, 41)] {
                hit(16 + k, tom, 0.85);
            }
            hit(32, KICK, 1.0);
            hit(32, CRASH, 0.9);
        }
        // a few low hits, spaced so each rings out: C2, G1, D2 and a hard C1
        "hits" => {
            for (k, &(n, v)) in [(36u8, 0.8), (31, 0.7), (38, 0.75), (24, 1.0)].iter().enumerate() {
                note(&mut out, 1.6 * k as f32, 0.4, n, v);
            }
        }
        // two long notes a fifth apart (A2 and E3), each held 6 s: for sounds that move
        // while they are held
        "drone" => {
            note(&mut out, 0.0, 6.0, 45, 0.75);
            note(&mut out, 0.5, 6.0, 52, 0.7);
        }
        // a slow left-hand arpeggio under a melody, 2 s a chord (C, A minor, F, then a
        // held C): the keys are let go early and the sustain pedal holds them, lifted and
        // pressed again just after each new bass note, as a pianist changes the pedal
        "pedal" => {
            let chords: [[u8; 5]; 4] = [[36, 43, 48, 52, 55], [33, 40, 45, 48, 52], [29, 36, 41, 45, 48], [36, 43, 48, 52, 55]];
            let melody: [[u8; 2]; 4] = [[76, 74], [72, 76], [77, 72], [72, 0]];
            for (k, (c, mel)) in chords.iter().zip(melody).enumerate() {
                let t = 2.0 * k as f32;
                if k > 0 {
                    out.push((t, Msg::sustain(0, false)));
                }
                out.push((t + 0.08, Msg::sustain(0, true)));
                for (j, &n) in c.iter().enumerate() {
                    note(&mut out, t + 0.28 * j as f32, 0.35, n, 0.55 + 0.05 * (j == 0) as u8 as f32);
                }
                for (j, &n) in mel.iter().enumerate().filter(|(_, n)| **n > 0) {
                    note(&mut out, t + 0.6 + 0.8 * j as f32, 0.7, n, 0.7);
                }
            }
            out.push((7.48, Msg::sustain(0, false)));
        }
        // a one-bar funk riff in sixteenths at 100 BPM around E minor, played three
        // times: short notes with gaps (so each key-up is heard), ghost notes at velocity
        // 0.3 and two-note stabs
        "funk" => {
            // (sixteenth, notes, velocity, length in sixteenths); a 0 note is unused
            let riff: [(usize, [u8; 2], f32, f32); 12] = [
                (0, [52, 0], 0.95, 0.6),
                (1, [52, 0], 0.3, 0.4),
                (2, [55, 0], 0.8, 0.6),
                (3, [57, 0], 0.85, 0.6),
                (5, [52, 0], 0.3, 0.4),
                (6, [59, 64], 0.9, 0.7),
                (8, [52, 0], 0.9, 1.5),
                (10, [50, 0], 0.8, 0.6),
                (11, [52, 0], 0.3, 0.4),
                (12, [57, 62], 0.9, 0.7),
                (14, [55, 0], 0.8, 0.6),
                (15, [52, 0], 0.3, 0.4),
            ];
            let six = 60.0 / 100.0 / 4.0;
            for pass in 0..3 {
                for &(step, notes, velocity, len) in &riff {
                    let t = (16 * pass + step) as f32 * six;
                    for n in notes.into_iter().filter(|&n| n > 0) {
                        note(&mut out, t, len * six, n, velocity);
                    }
                }
            }
        }
        // a wind player's line at 80 BPM: eight notes over two bars, mostly slurred
        // (each key overlaps the next, so a mono part glides into it), two re-tongued
        // (a short gap first) and a last note held for 2 s
        "breaths" => {
            // (beat, note, length in beats, re-tongued)
            let line: [(f32, u8, f32, bool); 8] = [
                (0.0, 74, 1.0, false),
                (1.0, 76, 0.5, false),
                (1.5, 78, 0.5, false),
                (2.0, 79, 1.5, false),
                (3.5, 78, 0.5, true),
                (4.0, 76, 1.0, false),
                (5.0, 74, 0.5, true),
                (5.5, 71, 2.0 / 0.75, false),
            ];
            let beat = 60.0 / 80.0;
            for (k, &(at, n, len, _)) in line.iter().enumerate() {
                // a slurred key lets go just after the next one goes down; before a
                // re-tongued note it lets go a little early
                let end = match line.get(k + 1) {
                    Some(&(_, _, _, true)) => len * beat - 0.08,
                    Some(_) => len * beat + 0.03,
                    None => len * beat,
                };
                note(&mut out, at * beat, end, n, 0.7 + 0.05 * (k % 3) as f32);
            }
        }
        // a slow cello line at 72 BPM (notes 36 to 60): six bow strokes, two of them
        // slurred into the next note, the others lifted a little early, and a last note
        // held for 3 s so the free ring after it shows
        "bowing" => {
            // (beat, note, length in beats, slurred into the next)
            let line: [(f32, u8, f32, bool); 6] = [(0.0, 48, 1.5, false), (1.5, 50, 1.0, true), (2.5, 52, 1.0, false), (3.5, 55, 0.5, true), (4.0, 53, 1.0, false), (5.0, 48, 3.0 / 0.833_333, false)];
            let beat = 60.0 / 72.0;
            for (k, &(at, n, len, slur)) in line.iter().enumerate() {
                let end = if slur { len * beat + 0.04 } else if k + 1 < line.len() { len * beat - 0.1 } else { len * beat };
                note(&mut out, at * beat, end, n, 0.65 + 0.1 * (k % 2) as f32);
            }
        }
        // a step sequencer at 100 BPM: eight eighth-note steps in A minor pentatonic, two
        // of them rests, each step at its own velocity and with a short gate, played
        // twice, so a pinged gate shows how far each hit opens it
        "count" => {
            // a four-note tune in detached quarters at 120 BPM, twice: Cycle mode counts
            // "one, two, three, four" on it
            let tune = [60u8, 62, 64, 67];
            for k in 0..8 {
                note(&mut out, k as f32 * 0.5, 0.35, tune[k % 4], 0.85);
            }
        }
        "steps" => {
            // (note, velocity out of 127); 0 is a rest
            let steps: [(u8, u8); 8] = [(57, 127), (64, 64), (0, 0), (60, 96), (67, 40), (62, 112), (0, 0), (69, 80)];
            let eighth = 60.0 / 100.0 / 2.0;
            for k in 0..16 {
                let (n, vel) = steps[k % 8];
                if n > 0 {
                    note(&mut out, k as f32 * eighth, 0.08, n, f32::from(vel) / 127.0);
                }
            }
        }
        // a slow theremin line at 60 BPM: every key overlaps the next (a legato part
        // slides into it), with an octave leap up and a sixth down, the long notes held
        // 1.5 s so the hand's overshoot and the late vibrato both show
        "swoop" => {
            // (beat, note, length in beats)
            let line: [(f32, u8, f32); 7] = [(0.0, 69, 1.5), (1.5, 81, 1.5), (3.0, 79, 0.4), (3.4, 77, 0.4), (3.8, 76, 0.4), (4.2, 67, 1.5), (5.7, 69, 1.75)];
            for (k, &(at, n, len)) in line.iter().enumerate() {
                let end = if k + 1 < line.len() { len + 0.05 } else { len };
                note(&mut out, at, end, n, 0.7);
            }
        }
        // an alap-like sitar line at 70 BPM in Yaman on C#, for a Bend range of 5: long
        // notes pulled up 2, 1 and 4 semitones and let back (meend), one legato step
        // between overlapping notes, and a held last note
        "meend" => {
            let beat = 60.0 / 70.0;
            let semis = |s: f32| s / 5.0;
            note(&mut out, 0.0, 2.0 * beat, 61, 0.8);
            slide(&mut out, 1.0 * beat, 0.4, 0.0, semis(2.0));
            slide(&mut out, 1.0 * beat + 0.7, 0.3, semis(2.0), 0.0);
            // a legato step: 65 overlaps 67
            note(&mut out, 2.0 * beat, 1.0 * beat + 0.05, 65, 0.75);
            note(&mut out, 3.0 * beat, 1.5 * beat, 67, 0.75);
            slide(&mut out, 3.5 * beat, 0.3, 0.0, semis(1.0));
            slide(&mut out, 4.2 * beat, 0.2, semis(1.0), 0.0);
            note(&mut out, 4.5 * beat, 1.0 * beat, 70, 0.8);
            note(&mut out, 5.5 * beat, 2.5 * beat, 68, 0.8);
            slide(&mut out, 6.0 * beat, 0.6, 0.0, semis(4.0));
            slide(&mut out, 6.0 * beat + 0.9, 0.5, semis(4.0), 0.0);
        }
        // three held chords, each swelled by the mod wheel from 0.2 to full and back
        // over 2 s, in 20 ms steps (a preset routes the wheel to the bellows)
        "swell" => {
            let wheel = |out: &mut Vec<Timed>, t: f32, v: f32| out.push((t, Msg::Control { channel: 0, ctl: Ctl::ModWheel, value: v }));
            wheel(&mut out, 0.0, 0.2);
            let chords: [[u8; 4]; 3] = [[48, 55, 60, 64], [53, 57, 60, 65], [55, 59, 62, 67]];
            for (k, c) in chords.iter().enumerate() {
                let start = 2.2 * k as f32;
                for (j, &n) in c.iter().enumerate() {
                    note(&mut out, start + 0.01 * j as f32, 2.1, n, 0.7);
                }
                for step in 1..=100 {
                    let t = step as f32 / 100.0;
                    let v = 0.2 + 0.8 * (std::f32::consts::PI * t).sin();
                    wheel(&mut out, start + 0.05 + 2.0 * t, if step == 100 { 0.2 } else { v });
                }
            }
        }
        // a waltz at 160 BPM for a split at 72: the left hand on Stradella buttons (the
        // bass button on beat 1, the chord button on beats 2 and 3: majors from key 48,
        // minors from 60), the right hand's melody from 72, C – Am – F – G – C
        "waltz" => {
            let beat = 60.0 / 160.0;
            let bars: [(u8, u8); 5] = [(36, 48), (45, 69), (41, 53), (43, 55), (36, 48)];
            for (k, &(bass, chord)) in bars.iter().enumerate() {
                let bar = 3.0 * beat * k as f32;
                note(&mut out, bar, 0.9 * beat, bass, 0.8);
                if k + 1 < bars.len() {
                    note(&mut out, bar + beat, 0.6 * beat, chord, 0.6);
                    note(&mut out, bar + 2.0 * beat, 0.6 * beat, chord, 0.6);
                } else {
                    note(&mut out, bar + beat, 4.0 * beat, chord, 0.6);
                }
            }
            // (beat, note, beats)
            let melody: [(f32, u8, f32); 11] = [(0.0, 76, 2.0), (2.0, 79, 1.0), (3.0, 81, 2.0), (5.0, 76, 1.0), (6.0, 77, 1.0), (7.0, 76, 1.0), (8.0, 74, 1.0), (9.0, 74, 2.0), (11.0, 77, 1.0), (12.0, 76, 4.5), (12.0, 72, 4.5)];
            for (at, n, len) in melody {
                note(&mut out, at * beat, len * beat * 0.95, n, 0.75);
            }
        }
        // one note, C3, held 7.4 s: a single voice's evolution on its own (Fern's
        // unfurling detail)
        "solo" => note(&mut out, 0.0, 7.4, 48, 0.8),
        // a held C4, then D♭4, G4 and B4 added one by one every 1.75 s, all held to
        // 7.4 s: the clash (C–D♭), the bloom (C–G) and the beat (B–C) in turn (Sympathy)
        "rub" => {
            for (k, n) in [60u8, 61, 67, 71].into_iter().enumerate() {
                let at = 1.75 * k as f32;
                note(&mut out, at, 7.4 - at, n, 0.75);
            }
        }
        "riff" => {
            // A minor pentatonic in eighths at 110 BPM, then A3 held 5 s, bent up a
            // semitone at 3 s
            let e = 60.0 / 110.0 / 2.0;
            for (k, n) in [57u8, 60, 62, 64, 67, 64, 62, 60].into_iter().enumerate() {
                note(&mut out, e * k as f32, 0.9 * e, n, if k % 2 == 0 { 0.85 } else { 0.7 });
            }
            let hold = 8.0 * e;
            note(&mut out, hold, 5.0, 57, 0.9);
            slide(&mut out, hold + 3.0, 0.3, 0.0, 0.5);
            out.push((hold + 5.05, Msg::PitchBend { channel: 0, value: 0.0 }));
        }
        "cadence" => {
            // the comma pump C – Am – Dm – G – C, four voices, common tones held across
            // the changes, 0.75 s a chord, played twice
            const CHORDS: [[u8; 4]; 5] = [[48, 64, 67, 72], [45, 64, 69, 72], [50, 65, 69, 74], [43, 67, 71, 74], [48, 64, 67, 72]];
            let mut held: [u8; 4] = [0; 4];
            for (k, chord) in CHORDS.iter().chain(CHORDS[1..].iter()).enumerate() {
                let t = 0.75 * k as f32;
                for &n in held.iter().filter(|n| **n != 0 && !chord.contains(n)) {
                    out.push((t, Msg::note_off(0, n)));
                }
                for &n in chord.iter().filter(|n| !held.contains(n)) {
                    out.push((t, Msg::note_on(0, n, 0.7)));
                }
                held = *chord;
            }
            for &n in &held {
                out.push((0.75 * 9.0, Msg::note_off(0, n)));
            }
        }
        // a slow, soft piece for the felt piano: a C major chord pressed silently
        // and held throughout, so its strings ring only in sympathy; staccato notes in the
        // treble over it; then a soft bass note under half a pedal (0.45: part way on
        // Ivory, and just short of down for engines that hear a switch), a few notes, and
        // the pedal let up by degrees
        "nocturne" => {
            for n in [48u8, 55, 64] {
                note(&mut out, 0.0, 7.2, n, 0.01);
            }
            let melody = [(0.4f32, 79u8, 0.35f32), (0.9, 76, 0.3), (1.4, 72, 0.3), (1.9, 76, 0.35), (2.4, 84, 0.4), (2.9, 79, 0.3)];
            for (t, n, v) in melody {
                note(&mut out, t, 0.12, n, v);
            }
            out.push((3.45, Msg::Sustain { channel: 0, depth: 0.45 }));
            note(&mut out, 3.5, 0.6, 33, 0.35);
            let line = [(4.0f32, 69u8, 0.3f32), (4.6, 72, 0.28), (5.2, 76, 0.32), (5.8, 74, 0.25)];
            for (t, n, v) in line {
                note(&mut out, t, 0.4, n, v);
            }
            out.push((6.4, Msg::Sustain { channel: 0, depth: 0.3 }));
            out.push((6.9, Msg::Sustain { channel: 0, depth: 0.0 }));
        }
        _ => return None,
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Some(out)
}

/// The phrase's tempo in BPM, which demo mode and `render_demos` hand the synth as a
/// host would (synced LFOs follow it).
pub fn tempo(name: &str) -> f32 {
    match name {
        "bass" | "split" => 110.0,
        "comp" => 160.0,
        "acid" => 130.0,
        "beat" => 110.0,
        "funk" => 100.0,
        "breaths" => 80.0,
        "bowing" => 72.0,
        "steps" => 100.0,
        "count" => 120.0,
        "swoop" => 60.0,
        "meend" => 70.0,
        "waltz" => 160.0,
        "riff" => 110.0,
        "cadence" => 80.0,
        "nocturne" => 60.0,
        // eighths of 0.2 s
        "lead" => 150.0,
        // "chords": a chord every two beats; "arp": sixteenths
        _ => 120.0,
    }
}

/// The phrase's length, including a little tail room.
pub fn length(phrase: &[Timed]) -> f32 {
    phrase.last().map_or(0.0, |e| e.0) + 1.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrases_are_sorted_and_balanced() {
        for name in PHRASES {
            let p = phrase(name).unwrap();
            assert!(p.windows(2).all(|w| w[0].0 <= w[1].0), "{name} sorted");
            let ons = p.iter().filter(|e| matches!(e.1, Msg::NoteOn { .. })).count();
            let offs = p.iter().filter(|e| matches!(e.1, Msg::NoteOff { .. })).count();
            assert_eq!(ons, offs, "{name}: every note ends");
            assert!(length(&p) < 9.0, "{name} fits a 10 s demo");
        }
        assert!(phrase("kazoo").is_none());
    }

    #[test]
    fn the_beat_phrase_plays_the_whole_kit_with_accents_and_a_choke() {
        let p = phrase("beat").unwrap();
        let ons: Vec<(f32, u8, f32)> = p.iter().filter_map(|e| if let Msg::NoteOn { note, velocity, .. } = e.1 { Some((e.0, note, velocity)) } else { None }).collect();
        for key in [36, 38, 39, 41, 42, 45, 46, 48, 49] {
            assert!(ons.iter().any(|&(_, n, _)| n == key), "key {key} plays");
        }
        // every open hat is cut by a closed hat within a quarter note
        for &(t, _, _) in ons.iter().filter(|&&(_, n, _)| n == 46) {
            assert!(ons.iter().any(|&(u, n, _)| n == 42 && u > t && u - t < 0.3), "the open hat at {t:.2} s is choked");
        }
        let (lo, hi) = ons.iter().fold((1.0f32, 0.0f32), |(a, b), &(_, _, v)| (a.min(v), b.max(v)));
        assert!(hi - lo >= 0.4, "velocities from {lo} to {hi}");
    }

    #[test]
    fn the_pedal_phrase_changes_the_pedal_at_each_chord_and_ends_with_it_up() {
        let p = phrase("pedal").unwrap();
        let pedals: Vec<(f32, bool)> = p.iter().filter_map(|e| if let Msg::Sustain { depth, .. } = e.1 { Some((e.0, depth >= 0.5)) } else { None }).collect();
        assert!(pedals.len() >= 8, "{} pedal moves", pedals.len());
        assert!(pedals.windows(2).all(|w| w[0].1 != w[1].1), "presses and lifts alternate: {pedals:?}");
        assert!(pedals[0].1, "it starts with a press");
        assert!(!pedals.last().unwrap().1, "it ends with the pedal up");
        // every key is let go while the pedal still holds it (it rings on the pedal)
        let offs: Vec<f32> = p.iter().filter(|e| matches!(e.1, Msg::NoteOff { .. })).map(|e| e.0).collect();
        let held = |t: f32| pedals.iter().rev().find(|(u, _)| *u <= t).is_some_and(|(_, on)| *on);
        assert!(offs.iter().filter(|&&t| held(t)).count() * 10 >= offs.len() * 9, "most keys end under the pedal");
    }

    #[test]
    fn the_nocturne_phrase_plays_staccato_over_a_silent_chord_and_half_pedals() {
        let p = phrase("nocturne").unwrap();
        let mut notes: Vec<(f32, f32, f32)> = Vec::new();
        for (i, e) in p.iter().enumerate() {
            if let Msg::NoteOn { note, velocity, .. } = e.1 {
                let end = p[i..].iter().find(|f| matches!(f.1, Msg::NoteOff { note: m, .. } if m == note)).unwrap().0;
                notes.push((e.0, end - e.0, velocity));
            }
        }
        let silent: Vec<_> = notes.iter().filter(|n| n.2 < 0.02).collect();
        assert!(silent.len() >= 3 && silent.iter().all(|n| n.1 > 6.0), "a silent chord held throughout");
        assert!(notes.iter().filter(|n| n.1 <= 0.2).count() >= 5, "staccato notes");
        assert!(notes.iter().all(|n| n.2 <= 0.4), "all soft");
        let depths: Vec<f32> = p.iter().filter_map(|e| if let Msg::Sustain { depth, .. } = e.1 { Some(depth) } else { None }).collect();
        assert!(depths.iter().any(|d| (0.25..0.75).contains(d)), "half pedal: {depths:?}");
        assert_eq!(depths.last(), Some(&0.0), "and it ends up");
    }

    #[test]
    fn the_funk_phrase_has_ghost_notes_stabs_and_gaps() {
        let p = phrase("funk").unwrap();
        let ons: Vec<(f32, f32)> = p.iter().filter_map(|e| if let Msg::NoteOn { velocity, .. } = e.1 { Some((e.0, velocity)) } else { None }).collect();
        assert!(ons.iter().filter(|(_, v)| *v <= 0.35).count() >= 9, "ghost notes");
        let stabs = ons.windows(2).filter(|w| w[0].0 == w[1].0).count();
        assert!(stabs >= 6, "{stabs} two-note stabs");
        // every key is let go before the next note starts, so each key-up is heard
        let mut events: Vec<(f32, bool)> = p.iter().filter_map(|e| match e.1 {
            Msg::NoteOn { .. } => Some((e.0, true)),
            Msg::NoteOff { .. } => Some((e.0, false)),
            _ => None,
        }).collect();
        events.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut held = 0i32;
        for (t, on) in events {
            if on {
                assert!(held == 0 || ons.iter().any(|(u, _)| *u == t), "a note starts at {t:.2} s over a held key");
                held += 1;
            } else {
                held -= 1;
            }
        }
    }

    #[test]
    fn the_breaths_phrase_slurs_most_notes_tongues_two_and_holds_the_last() {
        let p = phrase("breaths").unwrap();
        let mut notes: Vec<(f32, f32)> = Vec::new();
        for (i, e) in p.iter().enumerate() {
            if let Msg::NoteOn { note, .. } = e.1 {
                let end = p[i..].iter().find(|f| matches!(f.1, Msg::NoteOff { note: m, .. } if m == note)).unwrap().0;
                notes.push((e.0, end));
            }
        }
        assert_eq!(notes.len(), 8);
        let slurred = notes.windows(2).filter(|w| w[0].1 > w[1].0).count();
        let tongued = notes.windows(2).filter(|w| w[0].1 < w[1].0).count();
        assert!(slurred >= 5 && tongued == 2, "{slurred} slurred, {tongued} tongued");
        let last = notes.last().unwrap();
        assert!(last.1 - last.0 >= 2.0, "the last note lasts {:.2} s", last.1 - last.0);
    }

    #[test]
    fn the_bowing_phrase_slurs_two_strokes_and_holds_the_last_in_the_cello_range() {
        let p = phrase("bowing").unwrap();
        let mut notes: Vec<(f32, f32, u8)> = Vec::new();
        for (i, e) in p.iter().enumerate() {
            if let Msg::NoteOn { note, .. } = e.1 {
                let end = p[i..].iter().find(|f| matches!(f.1, Msg::NoteOff { note: m, .. } if m == note)).unwrap().0;
                notes.push((e.0, end, note));
            }
        }
        assert_eq!(notes.len(), 6);
        assert!(notes.iter().all(|n| (36..=60).contains(&n.2)), "the cello's range");
        let slurred = notes.windows(2).filter(|w| w[0].1 > w[1].0).count();
        assert_eq!(slurred, 2, "two slurs");
        let last = notes.last().unwrap();
        assert!(last.1 - last.0 >= 3.0, "the last note lasts {:.2} s", last.1 - last.0);
    }

    #[test]
    fn the_solo_phrase_holds_one_note() {
        let p = phrase("solo").unwrap();
        assert_eq!(p.len(), 2);
        assert!(matches!(p[0].1, Msg::NoteOn { note: 48, .. }));
        assert!(p[1].0 >= 7.0, "held {:.1} s", p[1].0);
    }

    #[test]
    fn the_swell_phrase_holds_chords_while_the_wheel_rises_and_falls_back() {
        let p = phrase("swell").unwrap();
        let wheel: Vec<(f32, f32)> = p.iter().filter_map(|e| if let Msg::Control { ctl: Ctl::ModWheel, value, .. } = e.1 { Some((e.0, value)) } else { None }).collect();
        assert_eq!(wheel.first().map(|w| w.1), Some(0.2), "the wheel starts at 0.2");
        assert_eq!(wheel.last().map(|w| w.1), Some(0.2), "the wheel comes back to 0.2");
        assert!(wheel.iter().any(|w| w.1 > 0.99), "the wheel reaches full");
        assert!(wheel.windows(2).all(|w| (w[1].1 - w[0].1).abs() < 0.05), "the wheel moves in small steps");
        let ons = p.iter().filter(|e| matches!(e.1, Msg::NoteOn { .. })).count();
        assert_eq!(ons, 12, "three four-note chords");
    }

    #[test]
    fn the_waltz_phrase_plays_bass_on_one_chords_on_two_and_three_and_a_melody_above() {
        let p = phrase("waltz").unwrap();
        let beat = 60.0 / tempo("waltz");
        for e in &p {
            if let Msg::NoteOn { note, .. } = e.1 {
                let pos = (e.0 / beat).round() as i32 % 3;
                match note {
                    0..=47 => assert_eq!(pos, 0, "a bass button at {:.2} s is off beat 1", e.0),
                    48..=71 => assert_ne!(pos, 0, "a chord button at {:.2} s is on beat 1", e.0),
                    _ => {}
                }
            }
        }
        let melody = p.iter().filter(|e| matches!(e.1, Msg::NoteOn { note, .. } if note >= 72)).count();
        assert!(melody >= 8, "{melody} melody notes");
        // the A minor chord is on the minor row
        assert!(p.iter().any(|e| matches!(e.1, Msg::NoteOn { note: 69, .. })));
    }

    #[test]
    fn the_meend_phrase_bends_up_and_back_and_steps_legato_once() {
        let p = phrase("meend").unwrap();
        let bends: Vec<f32> = p.iter().filter_map(|e| if let Msg::PitchBend { value, .. } = e.1 { Some(value) } else { None }).collect();
        assert_eq!(bends.last().copied(), Some(0.0), "the bend comes back to 0");
        let most = bends.iter().fold(0.0f32, |m, &b| m.max(b));
        assert!((most * 5.0 - 4.0).abs() < 1e-4, "the widest slide is {} semitones", most * 5.0);
        let mut notes: Vec<(f32, f32)> = Vec::new();
        for (i, e) in p.iter().enumerate() {
            if let Msg::NoteOn { note, .. } = e.1 {
                let end = p[i..].iter().find(|f| matches!(f.1, Msg::NoteOff { note: m, .. } if m == note)).unwrap().0;
                notes.push((e.0, end));
            }
        }
        let overlaps = notes.windows(2).filter(|w| w[0].1 > w[1].0).count();
        assert_eq!(overlaps, 1, "one legato step");
        // every bend happens while a note sounds
        for e in p.iter().filter(|e| matches!(e.1, Msg::PitchBend { .. })) {
            assert!(notes.iter().any(|n| n.0 <= e.0 && e.0 <= n.1), "a bend at {:.2} s with no note", e.0);
        }
    }

    #[test]
    fn the_swoop_phrase_slides_legato_through_wide_leaps_and_long_notes() {
        let p = phrase("swoop").unwrap();
        assert!(p.windows(2).all(|w| w[0].0 <= w[1].0), "sorted");
        let mut notes: Vec<(f32, f32, u8)> = Vec::new();
        for (i, e) in p.iter().enumerate() {
            if let Msg::NoteOn { note, .. } = e.1 {
                let end = p[i..].iter().find(|f| matches!(f.1, Msg::NoteOff { note: m, .. } if m == note)).unwrap().0;
                notes.push((e.0, end, note));
            }
        }
        assert!(notes.windows(2).all(|w| w[0].1 > w[1].0), "every key overlaps the next");
        let leaps: Vec<i32> = notes.windows(2).map(|w| i32::from(w[1].2) - i32::from(w[0].2)).collect();
        assert!(leaps.contains(&12), "an octave up: {leaps:?}");
        assert!(leaps.iter().any(|l| (-9..=-8).contains(l)), "a sixth down: {leaps:?}");
        let long = notes.iter().filter(|n| n.1 - n.0 >= 1.5).count();
        assert!(long >= 3, "{long} notes of 1.5 s or more");
    }

    #[test]
    fn the_count_phrase_plays_eight_detached_quarters_on_a_four_note_tune() {
        let p = phrase("count").unwrap();
        assert!(p.windows(2).all(|w| w[0].0 <= w[1].0), "sorted");
        let ons: Vec<(f32, u8)> = p.iter().filter_map(|e| if let Msg::NoteOn { note, .. } = e.1 { Some((e.0, note)) } else { None }).collect();
        let offs = p.iter().filter(|e| matches!(e.1, Msg::NoteOff { .. })).count();
        assert_eq!((ons.len(), offs), (8, 8));
        for (k, w) in ons.windows(2).enumerate() {
            assert!((w[1].0 - w[0].0 - 0.5).abs() < 1e-6, "quarter {k}");
        }
        // detached: every note is off before the next starts
        let mut sounding = 0i32;
        for e in &p {
            sounding += match e.1 {
                Msg::NoteOn { .. } => 1,
                Msg::NoteOff { .. } => -1,
                _ => 0,
            };
            assert!((0..=1).contains(&sounding), "notes overlap");
        }
        assert_eq!(ons[..4].iter().map(|n| n.1).collect::<Vec<_>>(), ons[4..].iter().map(|n| n.1).collect::<Vec<_>>(), "played twice");
    }

    #[test]
    fn the_steps_phrase_loops_eight_steps_with_rests_and_distinct_velocities() {
        let p = phrase("steps").unwrap();
        let ons: Vec<(f32, u8, f32)> = p.iter().filter_map(|e| if let Msg::NoteOn { note, velocity, .. } = e.1 { Some((e.0, note, velocity)) } else { None }).collect();
        assert_eq!(ons.len(), 12, "six notes a pass, two passes");
        let first: Vec<f32> = ons[..6].iter().map(|n| n.2).collect();
        for (i, a) in first.iter().enumerate() {
            assert!((40.0 / 127.0 - 1e-6..=1.0).contains(a), "velocity {a}");
            assert!(first[i + 1..].iter().all(|b| (a - b).abs() > 1e-3), "velocities repeat in one pass");
        }
        // the second pass repeats the first, one bar later
        for (a, b) in ons[..6].iter().zip(&ons[6..]) {
            assert!((b.0 - a.0 - 2.4).abs() < 1e-4 && a.1 == b.1 && a.2 == b.2);
        }
        // A minor pentatonic
        assert!(ons.iter().all(|n| [0, 3, 5, 7, 10].contains(&((n.1 + 3) % 12))), "out of the scale");
    }

    #[test]
    fn the_dynamics_phrase_plays_soft_and_hard_chords() {
        let p = phrase("dynamics").expect("the dynamics phrase");
        let vels: Vec<f32> = p.iter().filter_map(|e| if let Msg::NoteOn { velocity, .. } = e.1 { Some(velocity) } else { None }).collect();
        // velocity layers split around MIDI 90 (0.71)
        let soft = vels.iter().filter(|&&v| v * 127.0 < 80.0).count();
        let hard = vels.iter().filter(|&&v| v * 127.0 > 100.0).count();
        assert!(soft >= 12 && hard >= 12, "soft {soft}, hard {hard}");
        assert_eq!(soft + hard, vels.len(), "nothing in between");
    }

    #[test]
    fn the_spell_phrase_overlaps_every_note_with_the_next() {
        let p = phrase("spell").unwrap();
        let ons: Vec<f32> = p.iter().filter(|e| matches!(e.1, Msg::NoteOn { .. })).map(|e| e.0).collect();
        let offs: Vec<f32> = p.iter().filter(|e| matches!(e.1, Msg::NoteOff { .. })).map(|e| e.0).collect();
        assert_eq!(ons.len(), 10, "one note a letter of SYNTHMORPH");
        for k in 0..9 {
            assert!(offs[k] > ons[k + 1], "note {k} ends before the next starts: the word would restart");
        }
    }

    #[test]
    fn the_comp_phrase_has_detached_chords_and_chords_under_held_keys() {
        // a single-trigger organ strikes when a note starts with no key down
        let p = phrase("comp").unwrap();
        let (mut held, mut strikes, mut covered, mut last_on) = (0usize, 0, 0, f32::MIN);
        for (t, msg) in p {
            match msg {
                Msg::NoteOn { .. } => {
                    // a new chord, not the next note of the same one
                    let first = t - last_on > 0.02;
                    if held == 0 {
                        strikes += 1;
                    } else if first {
                        covered += 1;
                    }
                    held += 1;
                    last_on = t;
                }
                Msg::NoteOff { .. } => held -= 1,
                _ => {}
            }
        }
        assert!(strikes >= 5, "{strikes} chords start with no key held");
        assert!(covered >= 3, "{covered} chords start under a held key");
    }

    #[test]
    fn the_acid_phrase_has_accents_and_three_slides_a_pass() {
        let p = phrase("acid").unwrap();
        let vels: Vec<f32> = p.iter().filter_map(|e| if let Msg::NoteOn { velocity, .. } = e.1 { Some(velocity) } else { None }).collect();
        let accents = vels.iter().filter(|&&v| (v * 127.0).round() == 120.0).count();
        let plain = vels.iter().filter(|&&v| (v * 127.0).round() == 80.0).count();
        assert_eq!(accents + plain, vels.len(), "every note is accented (120) or plain (80)");
        let share = accents as f32 / vels.len() as f32;
        assert!((0.2..=0.35).contains(&share), "{accents} accents in {} notes", vels.len());
        // a slide is a note that starts while another is still held
        let mut held = 0usize;
        let mut slides = 0;
        for (_, msg) in &p {
            match msg {
                Msg::NoteOn { .. } => {
                    slides += (held > 0) as usize;
                    held += 1;
                }
                Msg::NoteOff { .. } => held -= 1,
                _ => {}
            }
        }
        assert_eq!(slides, 6, "three slides in each of the two passes");
    }

    #[test]
    fn every_phrase_has_a_tempo_that_fits_its_notes() {
        // the bass line's eighths land on the tempo's eighths
        let bass = phrase("bass").unwrap();
        let eighth = 60.0 / tempo("bass") / 2.0;
        assert!(bass.iter().filter(|e| matches!(e.1, Msg::NoteOn { .. })).all(|e| ((e.0 / eighth) - (e.0 / eighth).round()).abs() < 1e-3));
        for p in PHRASES {
            assert!((60.0..=200.0).contains(&tempo(p)), "{p}");
        }
    }
}
