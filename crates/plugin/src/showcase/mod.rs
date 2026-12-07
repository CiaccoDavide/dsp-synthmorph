//! Showcase music: a 15 s piece for every factory preset, written for what the preset
//! is good for (its [`Role`]), and 30 s multi-part songs. The showcase videos play
//! them (`synthmorph_live --record`), and `render_demos --showcase` / `--songs` render
//! them offline to check by ear and eye.
//!
//! A track is timed messages, like [`crate::demo::phrase`]: channel 1 for a preset's
//! piece, one channel per part in a song. Pieces end by [`PIECE_END`], so every note
//! has rung out inside its [`SLOT`].

mod songs_a;
mod songs_b;
mod table;

use crate::demo::Timed;
use crate::presets::{factory_parts, Preset};
use crate::specs::{Pp, P};
use synth_core::event::Ctl;
use synth_core::Msg;


/// A showcase table row: preset name, role, the role's piece, transpose in semitones.
pub type Row = (&'static str, Role, u8, i8);

/// Seconds each preset plays in a showcase video.
pub const SLOT: f32 = 15.0;
/// The last note-off of a preset's piece, so the tail rings out inside the slot.
pub const PIECE_END: f32 = 13.5;
/// A song's length in a video (its last notes end a second or two before).
pub const SONG_SLOT: f32 = 30.0;

/// What a preset is good for, and so what its piece plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Slow chords, held: pads, washes, ensembles.
    Pad,
    /// One long held note or fifth with slow movement above it.
    Drone,
    /// Chords with a moving top line: string sections, choirs.
    Strings,
    /// A bass line.
    Bass,
    /// A sixteenth-note acid line with accents and slides.
    AcidBass,
    /// Long low notes with glides: sub basses.
    SubBass,
    /// A melody.
    Lead,
    /// Short notes in a rhythm: plucks, stabs.
    Pluck,
    /// A fast arpeggio over chords.
    Arp,
    /// Two hands: chords and a melody, with the sustain pedal (pianos).
    Keys,
    /// Organ comping and held chords.
    Organ,
    /// A melody high up with space to ring: bells, mallets, chimes.
    Bells,
    /// A groove on the General MIDI drum keys (Kit).
    Drums,
    /// A rhythm on pitched hits (any engine that makes percussion).
    Percussion,
    /// Sparse, overlapping notes for sound design and effects.
    Texture,
    /// One word per note, sung as a melody (talking engines).
    Words,
    /// Legato notes that spell a word or draw on the spectrogram.
    Spell,
    /// A bass line below C4 and chords above, on one channel (split multis).
    Split,
    /// Soft then hard playing, for velocity layers.
    Dynamics,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Pad => "Pad",
            Role::Drone => "Drone",
            Role::Strings => "Ensemble",
            Role::Bass => "Bass",
            Role::AcidBass => "Acid bass",
            Role::SubBass => "Sub bass",
            Role::Lead => "Lead",
            Role::Pluck => "Pluck",
            Role::Arp => "Arpeggio",
            Role::Keys => "Keys",
            Role::Organ => "Organ",
            Role::Bells => "Bells",
            Role::Drums => "Drums",
            Role::Percussion => "Percussion",
            Role::Texture => "Texture",
            Role::Words => "Words",
            Role::Spell => "Spell",
            Role::Split => "Split",
            Role::Dynamics => "Dynamics",
        }
    }
}

/// A preset's showcase: its role, which of the role's pieces it plays (0..3), and a
/// transpose in semitones (for a preset that sounds best higher or lower).
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub role: Role,
    pub variant: u8,
    pub transpose: i8,
    /// The table group it comes from, whose own pieces are variants 3 and up.
    pub group: usize,
}

/// The showcase entry of a factory preset, by name.
pub fn entry(preset: &str) -> Option<Entry> {
    table::rows().find(|(_, e)| e.0 == preset).map(|(group, &(_, role, variant, transpose))| Entry { role, variant, transpose, group })
}

/// A piece of music and the tempo a host would give with it (synced LFOs follow it).
#[derive(Clone, Debug)]
pub struct Track {
    pub events: Vec<Timed>,
    pub tempo: f32,
    /// What the caption says about it ("Acid bass · 174 BPM").
    pub style: String,
}

/// A preset's 15 s piece.
pub fn piece(e: Entry) -> Track {
    let mut w = W::new(0);
    let own = if e.variant >= 3 { table::extra(e.group, &mut w, e.role, e.variant) } else { None };
    let (tempo, style) = match own {
        Some(x) => x,
        None => {
            w = W::new(0);
            play(&mut w, e.role, e.variant)
        }
    };
    let mut events = w.done();
    if e.transpose != 0 {
        transpose(&mut events, e.transpose);
    }
    Track { events, tempo, style: format!("{} · {}", e.role.label(), style) }
}

/// A multi-part song: its parts (part preset names, from [`crate::presets::factory_parts`],
/// each on its own channel, part 1 on channel 1) with a level offset in dB, and its music.
#[derive(Clone, Debug)]
pub struct Song {
    pub name: &'static str,
    pub style: &'static str,
    pub tempo: f32,
    pub parts: Vec<(&'static str, f32)>,
    pub events: Vec<Timed>,
}

/// The 20 showcase songs.
pub fn songs() -> Vec<Song> {
    let mut out = songs_a::songs();
    out.extend(songs_b::songs());
    out
}

/// A song as a multi preset: each part's sound from the factory part presets, on
/// its own channel (part 1 on channel 1), its level moved by the song's offset.
pub fn song_preset(song: &Song) -> Preset {
    let parts = factory_parts();
    let mut p = Preset::init(song.name);
    for (k, &(name, db)) in song.parts.iter().enumerate() {
        let sound = parts.iter().find(|x| x.name == name).unwrap_or_else(|| panic!("{}: no part preset '{name}'", song.name));
        sound.apply_to(&mut p, k);
        let level = p.get(P::Part(k, Pp::Level));
        p = p.part(k, Pp::On, 1.0).part(k, Pp::Channel, (k + 1) as f32).part(k, Pp::Level, (level + db).clamp(-48.0, 6.0));
    }
    p
}

fn transpose(events: &mut [Timed], by: i8) {
    for (_, m) in events.iter_mut() {
        match m {
            Msg::NoteOn { note, .. } | Msg::NoteOff { note, .. } => *note = (*note as i16 + by as i16).clamp(0, 127) as u8,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------------
// Writing music

/// A writer of timed messages on one channel, with a tempo for beat positions.
pub struct W {
    out: Vec<Timed>,
    pub ch: u8,
    /// Seconds per beat.
    pub beat: f32,
    seed: u32,
}

impl W {
    pub fn new(ch: u8) -> Self {
        Self { out: Vec::new(), ch, beat: 0.5, seed: 0x9e37_79b9 ^ ch as u32 }
    }

    /// Set the tempo in BPM; returns it.
    pub fn bpm(&mut self, bpm: f32) -> f32 {
        self.beat = 60.0 / bpm;
        bpm
    }

    /// Beats to seconds.
    pub fn at(&self, beats: f32) -> f32 {
        beats * self.beat
    }

    /// A small deterministic random number, -1..1.
    pub fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// A note at `start` beats lasting `len` beats.
    pub fn note(&mut self, start: f32, len: f32, note: u8, velocity: f32) {
        let (t, l) = (self.at(start), self.at(len));
        self.note_s(t, l, note, velocity);
    }

    /// A note in seconds.
    pub fn note_s(&mut self, t: f32, len: f32, note: u8, velocity: f32) {
        let t = t.max(0.0);
        self.out.push((t, Msg::note_on(self.ch, note, velocity.clamp(0.05, 1.0))));
        self.out.push((t + len.max(0.01), Msg::note_off(self.ch, note)));
    }

    /// A chord, its notes a few ms apart from the bottom up.
    pub fn chord(&mut self, start: f32, len: f32, notes: &[u8], velocity: f32) {
        for (k, &n) in notes.iter().enumerate() {
            let t = self.at(start) + 0.006 * k as f32;
            let l = self.at(len) - 0.006 * k as f32;
            self.note_s(t, l, n, velocity - 0.03 * k as f32);
        }
    }

    pub fn sustain(&mut self, start: f32, depth: f32) {
        let t = self.at(start);
        self.out.push((t, Msg::Sustain { channel: self.ch, depth }));
    }

    pub fn wheel(&mut self, start: f32, value: f32) {
        let t = self.at(start);
        self.out.push((t, Msg::Control { channel: self.ch, ctl: Ctl::ModWheel, value }));
    }

    /// A pitch-bend move from `from` to `to` (-1..1) over `len` beats, in 20 ms steps.
    pub fn bend(&mut self, start: f32, len: f32, from: f32, to: f32) {
        let (t0, l) = (self.at(start), self.at(len));
        let steps = (l / 0.02).round().max(1.0) as usize;
        for k in 0..=steps {
            let x = k as f32 / steps as f32;
            self.out.push((t0 + l * x, Msg::PitchBend { channel: self.ch, value: from + (to - from) * x }));
        }
    }

    /// The messages, sorted by time (note-offs before note-ons at the same time).
    pub fn done(mut self) -> Vec<Timed> {
        let rank = |m: &Msg| if matches!(m, Msg::NoteOff { .. }) { 0 } else { 1 };
        self.out.sort_by(|a, b| a.0.total_cmp(&b.0).then(rank(&a.1).cmp(&rank(&b.1))));
        self.out
    }

    /// Append another writer's messages (another channel of a song).
    pub fn take(&mut self, other: W) {
        self.out.extend(other.out);
    }
}

/// Chords as MIDI notes (close voicings around middle C, voice-led).
pub mod chords {
    pub const AM: [u8; 4] = [57, 60, 64, 69];
    pub const F: [u8; 4] = [57, 60, 65, 69];
    pub const C: [u8; 4] = [55, 60, 64, 67];
    pub const G: [u8; 4] = [55, 59, 62, 67];
    pub const EM: [u8; 4] = [55, 59, 64, 67];
    pub const DM: [u8; 4] = [57, 62, 65, 69];
    pub const E: [u8; 4] = [56, 59, 64, 68];
    // sevenths and ninths
    pub const DM9: [u8; 4] = [53, 57, 60, 64];
    pub const G13: [u8; 4] = [53, 59, 64, 65];
    pub const CMAJ9: [u8; 4] = [52, 55, 59, 62];
    pub const AM9: [u8; 4] = [55, 59, 60, 64];
    pub const FMAJ7: [u8; 4] = [53, 57, 60, 64];
    pub const EM7: [u8; 4] = [55, 59, 62, 64];
}

/// The bass root (an octave and more below the chord) of each progression chord.
fn roots(prog: &[[u8; 4]]) -> Vec<u8> {
    prog.iter().map(bass_of).collect()
}

fn bass_of(c: &[u8; 4]) -> u8 {
    use chords::*;
    match *c {
        x if x == AM || x == AM9 => 33,
        x if x == F || x == FMAJ7 => 29,
        x if x == C || x == CMAJ9 => 36,
        x if x == G || x == G13 => 31,
        x if x == EM || x == EM7 || x == E => 28,
        x if x == DM || x == DM9 => 38,
        _ => 33,
    }
}

const MINOR: [[u8; 4]; 4] = [chords::AM, chords::F, chords::C, chords::G];
const JAZZ: [[u8; 4]; 4] = [chords::DM9, chords::G13, chords::CMAJ9, chords::AM9];
const DARK: [[u8; 4]; 4] = [chords::EM, chords::C, chords::AM, chords::E];

/// Write one role's piece on `w`; returns the tempo and a short style text.
fn play(w: &mut W, role: Role, variant: u8) -> (f32, String) {
    let v = variant % 3;
    match role {
        Role::Pad => {
            let (bpm, prog, name) = [(70.0, MINOR, "slow chords"), (64.0, JAZZ, "ninth chords"), (72.0, DARK, "dark chords")][v as usize];
            w.bpm(bpm);
            let bar = 4.0;
            // a chord a bar, each held into the next, the last one longer
            // a chord a bar, and a last one held to the end when a whole bar doesn't fit
            let whole = (PIECE_END / w.at(bar)).floor() as usize;
            let left = (PIECE_END - w.at(whole as f32 * bar)) / w.at(1.0) - 1.0;
            let n = if left >= 1.5 { whole + 1 } else { whole };
            for k in 0..n {
                let c = prog[k % 4];
                let len = if k == whole { left + 0.3 } else if k + 1 == n { bar } else { bar + 0.15 };
                w.chord(k as f32 * bar, len - 0.3, &c, 0.62);
                if v != 1 {
                    w.note(k as f32 * bar, len - 0.3, bass_of(&c) + 12, 0.55);
                }
            }
            (bpm, format!("{name} · {bpm:.0} BPM"))
        }
        Role::Drone => {
            let bpm = w.bpm(60.0);
            let (root, fifth) = [(33u8, 40u8), (38, 45), (28, 35)][v as usize];
            w.note(0.0, 13.0, root, 0.7);
            w.note(0.5, 12.5, fifth, 0.6);
            // a slow line above: the octave, then the minor third and fourth
            let top = [root + 24, root + 27, root + 29, root + 24];
            for (k, &n) in top.iter().enumerate() {
                w.note(1.0 + 3.0 * k as f32, 3.4, n, 0.5);
            }
            (bpm, "a held drone with a slow line".into())
        }
        Role::Strings => {
            let (bpm, prog) = [(76.0, MINOR), (66.0, JAZZ), (80.0, DARK)][v as usize];
            w.bpm(bpm);
            let n = (PIECE_END / w.at(4.0)).floor() as usize;
            let melody = [[76u8, 74, 72, 74], [72, 72, 71, 72], [76, 77, 76, 74], [74, 72, 74, 71]];
            for k in 0..n {
                let c = prog[k % 4];
                w.chord(k as f32 * 4.0, 3.9, &c[..3], 0.55);
                w.note(k as f32 * 4.0, 3.9, bass_of(&c) + 12, 0.5);
                for (j, &m) in melody[k % 4].iter().enumerate() {
                    w.note(k as f32 * 4.0 + j as f32, 0.98, m, 0.6 + 0.1 * (j == 0) as u8 as f32);
                }
            }
            (bpm, format!("chords and a line · {bpm:.0} BPM"))
        }
        Role::Bass => match v {
            0 => {
                // a syncopated groove at 118 BPM, root and octave with passing notes
                let bpm = w.bpm(118.0);
                let bar: [(f32, f32, i8); 8] = [(0.0, 0.4, 0), (0.75, 0.2, 0), (1.5, 0.4, 12), (2.0, 0.2, 0), (2.5, 0.4, 7), (3.0, 0.2, 10), (3.5, 0.4, 12), (3.75, 0.2, 0)];
                bars(w, &roots(&MINOR), 4.0, |w, t, root| {
                    for &(s, l, step) in &bar {
                        w.note(t + s, l, (root as i8 + step) as u8, if s.fract() == 0.0 { 0.9 } else { 0.7 });
                    }
                });
                (bpm, "a syncopated groove · 118 BPM".into())
            }
            1 => {
                // a slow, round line: half notes with octave pickups
                let bpm = w.bpm(84.0);
                bars(w, &roots(&DARK), 4.0, |w, t, root| {
                    w.note(t, 1.8, root, 0.85);
                    w.note(t + 2.0, 1.3, root, 0.75);
                    w.note(t + 3.5, 0.45, root + 12, 0.7);
                });
                (bpm, "a slow line · 84 BPM".into())
            }
            _ => {
                // walking quarters over ii–V–I–vi
                let bpm = w.bpm(126.0);
                let walks: [[u8; 4]; 4] = [[38, 41, 45, 44], [43, 41, 40, 38], [36, 40, 43, 42], [45, 43, 41, 40]];
                let n = (PIECE_END / w.at(4.0)).floor() as usize;
                for k in 0..n {
                    for (j, &m) in walks[k % 4].iter().enumerate() {
                        let v = 0.8 + 0.1 * w.rand();
                        w.note((k * 4 + j) as f32, 0.9, m - 12, v);
                    }
                }
                (bpm, "a walking line · 126 BPM".into())
            }
        },
        Role::AcidBass => {
            let bpm = w.bpm([174.0, 132.0, 150.0][v as usize]);
            // (step, semitones above A1, accent, slide into the next)
            let pat: [(u8, i8, bool, bool); 12] = [
                (0, 0, true, false), (2, 12, false, false), (3, 0, false, true), (4, 3, false, false), (6, 0, true, false), (7, 12, false, false),
                (8, 10, false, true), (9, 12, true, false), (11, 0, false, false), (12, 7, true, true), (13, 5, false, false), (14, 3, false, true),
            ];
            let bar_len = 4.0;
            let n = (PIECE_END / w.at(bar_len)).floor() as usize;
            let shift = [0i8, 0, 5, -2];
            for b in 0..n {
                for &(s, step, accent, slide) in &pat {
                    let t = b as f32 * bar_len + s as f32 * 0.25;
                    let len = if slide { 0.32 } else { 0.13 };
                    let note = (33 + step + shift[b % 4]) as u8;
                    w.note(t, len, note, if accent { 0.95 } else { 0.62 });
                }
            }
            let name = ["drum-and-bass", "acid house", "acid techno"][v as usize];
            (bpm, format!("{name} line · {bpm:.0} BPM"))
        }
        Role::SubBass => {
            let bpm = w.bpm(140.0);
            let line: [(f32, f32, u8); 6] = [(0.0, 3.5, 33), (4.0, 1.5, 33), (6.0, 1.8, 36), (8.0, 3.5, 29), (12.0, 1.5, 31), (14.0, 1.8, 28)];
            let mut t0 = 0.0;
            while w.at(t0 + 16.0) <= PIECE_END + 0.3 || t0 == 0.0 {
                for &(s, l, n) in &line {
                    if w.at(t0 + s + l) <= PIECE_END {
                        w.note(t0 + s, l, n, 0.9);
                    }
                }
                t0 += 16.0;
            }
            (bpm, "half-time sub line · 140 BPM".into())
        }
        Role::Lead => {
            let (bpm, line): (f32, &[(f32, u8)]) = match v {
                // (beats, note); 0 is a rest
                0 => (112.0, &[(1.0, 69), (0.5, 72), (0.5, 76), (1.5, 74), (0.5, 72), (1.0, 71), (1.0, 72), (2.0, 76), (1.0, 79), (0.5, 77), (0.5, 76), (1.0, 74), (1.0, 72), (3.0, 74), (1.0, 0), (1.0, 76), (0.5, 77), (0.5, 79), (1.0, 81), (1.0, 79), (2.0, 76), (1.0, 74), (1.0, 72), (4.0, 69)]),
                1 => (138.0, &[(0.5, 81), (0.5, 79), (0.5, 76), (0.5, 79), (1.0, 81), (0.5, 84), (0.5, 83), (1.0, 79), (1.0, 76), (0.5, 74), (0.5, 76), (0.5, 79), (0.5, 76), (2.0, 74), (0.5, 81), (0.5, 79), (0.5, 76), (0.5, 79), (1.0, 84), (1.0, 83), (0.5, 81), (0.5, 79), (1.0, 76), (2.0, 79), (0.5, 81), (0.5, 79), (0.5, 76), (0.5, 74), (4.0, 76)]),
                _ => (72.0, &[(2.0, 64), (1.0, 67), (1.0, 69), (3.0, 72), (1.0, 71), (2.0, 69), (2.0, 67), (4.0, 64), (1.0, 0), (1.0, 67), (2.0, 74)]),
            };
            w.bpm(bpm);
            let mut t = 0.0;
            // the fast line is short: it plays twice
            let times = if v == 1 { 2 } else { 1 };
            let all: Vec<(f32, u8)> = line.iter().copied().cycle().take(line.len() * times).collect();
            for (k, &(len, n)) in all.iter().enumerate() {
                if w.at(t + len) > PIECE_END {
                    break;
                }
                if n != 0 {
                    // legato: each note touches the next (glide and legato modes slide)
                    let next_rest = all.get(k + 1).is_none_or(|x| x.1 == 0);
                    let l = if next_rest || v == 1 { len * 0.85 } else { len + 0.02 };
                    let vel = 0.75 + 0.08 * w.rand();
                    w.note(t, l, n, vel);
                }
                t += len;
            }
            if v == 2 {
                // a scoop into the last note
                let last = t - 2.0;
                w.bend(last, 0.25, -0.3, 0.0);
            }
            let name = ["a melody", "a fast line", "a slow, singing line"][v as usize];
            (bpm, format!("{name} · {bpm:.0} BPM"))
        }
        Role::Pluck => {
            let bpm = w.bpm([124.0, 100.0, 90.0][v as usize]);
            let prog = [MINOR, JAZZ, DARK][v as usize];
            // off-beat stabs and a moving top note, two bars a chord
            let n = (PIECE_END / w.at(4.0)).floor() as usize;
            for k in 0..n {
                let c = prog[(k / 2) % 4];
                let t = k as f32 * 4.0;
                for (j, s) in [0.0f32, 0.75, 1.5, 2.0, 2.75, 3.5].into_iter().enumerate() {
                    if v == 2 && j % 2 == 1 {
                        continue;
                    }
                    let top = c[3] + if j % 3 == 2 { 2 } else { 0 };
                    w.note(t + s, 0.25, top, 0.8);
                    w.note(t + s, 0.25, c[1], 0.7);
                }
            }
            (bpm, format!("stabs · {bpm:.0} BPM"))
        }
        Role::Arp => {
            let bpm = w.bpm([128.0, 110.0, 140.0][v as usize]);
            let prog = [MINOR, JAZZ, DARK][v as usize];
            let n = (PIECE_END / w.at(4.0)).floor() as usize;
            // sixteenths over two octaves, up and down
            let order = [0usize, 1, 2, 3, 4, 5, 6, 7, 6, 5, 4, 3, 2, 1, 2, 3];
            for k in 0..n {
                let c = prog[k % 4];
                let tones: Vec<u8> = c.iter().chain(c.iter()).enumerate().map(|(j, &x)| if j >= 4 { x + 12 } else { x }).collect();
                for (s, &o) in order.iter().enumerate() {
                    w.note(k as f32 * 4.0 + s as f32 * 0.25, 0.22, tones[o], if s % 4 == 0 { 0.85 } else { 0.65 });
                }
            }
            (bpm, format!("sixteenth arpeggio · {bpm:.0} BPM"))
        }
        Role::Keys => {
            match v {
                0 => {
                    // a ballad: broken chords in the left hand, a melody in the right,
                    // the pedal changed with each chord
                    let bpm = w.bpm(78.0);
                    let prog = [chords::C, chords::AM, chords::F, chords::G];
                    let melody = [[76u8, 74, 72, 74], [76, 79, 76, 72], [77, 76, 74, 72], [74, 76, 71, 74]];
                    let n = (PIECE_END / w.at(4.0)).floor() as usize;
                    for k in 0..n {
                        let c = prog[k % 4];
                        let t = k as f32 * 4.0;
                        w.sustain(t + 0.05, 0.0);
                        w.sustain(t + 0.15, 1.0);
                        let root = bass_of(&c) + 12;
                        for (j, n) in [root, root + 7, c[1] + 12, root + 12].into_iter().enumerate() {
                            w.note(t + j as f32 * 0.5, 0.45, n, 0.55);
                        }
                        for (j, &m) in melody[k % 4].iter().enumerate() {
                            let vel = 0.7 + 0.05 * w.rand();
                            w.note(t + j as f32, 0.9, m, vel);
                        }
                    }
                    w.sustain(PIECE_END / w.beat - 0.2, 0.0);
                    (bpm, "a ballad, with the pedal · 78 BPM".into())
                }
                1 => {
                    // comping: syncopated seventh chords over a bass note
                    let bpm = w.bpm(96.0);
                    let n = (PIECE_END / w.at(4.0)).floor() as usize;
                    for k in 0..n {
                        let c = JAZZ[k % 4];
                        let t = k as f32 * 4.0;
                        w.note(t, 1.8, bass_of(&c) + 12, 0.7);
                        for (s, l) in [(0.0f32, 0.6f32), (1.5, 0.4), (2.5, 0.9), (3.5, 0.3)] {
                            let vel = 0.62 + 0.06 * w.rand();
                            w.chord(t + s, l, &c, vel);
                        }
                    }
                    (bpm, "seventh-chord comping · 96 BPM".into())
                }
                _ => {
                    // a waltz: bass on one, chords on two and three, a melody
                    let bpm = w.bpm(150.0);
                    let prog = [chords::C, chords::G, chords::AM, chords::F];
                    let melody = [72u8, 74, 76, 74, 72, 71, 72, 76, 79, 77, 76, 74];
                    let n = (PIECE_END / w.at(3.0)).floor() as usize;
                    for k in 0..n {
                        let c = prog[(k / 2) % 4];
                        let t = k as f32 * 3.0;
                        w.note(t, 0.9, bass_of(&c) + 12, 0.7);
                        w.chord(t + 1.0, 0.8, &c[..3], 0.5);
                        w.chord(t + 2.0, 0.8, &c[..3], 0.45);
                        w.note(t, 2.9, melody[k % melody.len()] + 12, 0.7);
                    }
                    (bpm, "a waltz · 150 BPM".into())
                }
            }
        }
        Role::Organ => {
            let bpm = w.bpm([100.0, 72.0, 120.0][v as usize]);
            let n = (PIECE_END / w.at(4.0)).floor() as usize;
            for k in 0..n {
                let c = [MINOR, JAZZ, MINOR][v as usize][k % 4];
                let t = k as f32 * 4.0;
                w.note(t, 3.9, bass_of(&c), 0.75);
                match v {
                    1 => w.chord(t, 3.9, &c, 0.7),
                    _ => {
                        for (s, l) in [(0.0f32, 1.4f32), (1.5, 0.4), (2.5, 0.4), (3.0, 0.9)] {
                            w.chord(t + s, l, &c, 0.75);
                        }
                    }
                }
            }
            let name = ["gospel comping", "held chords", "rock stabs"][v as usize];
            (bpm, format!("{name} · {bpm:.0} BPM"))
        }
        Role::Bells => {
            let bpm = w.bpm([90.0, 132.0, 66.0][v as usize]);
            match v {
                1 => {
                    // an eighth-note ostinato, two voices
                    let pat = [81u8, 76, 79, 76, 84, 76, 79, 76];
                    let n = (PIECE_END / w.at(4.0)).floor() as usize;
                    for k in 0..n {
                        let shift = [0i8, -4, -7, -2][k % 4];
                        for (s, &m) in pat.iter().enumerate() {
                            w.note(k as f32 * 4.0 + s as f32 * 0.5, 0.45, (m as i8 + shift) as u8, if s % 2 == 0 { 0.8 } else { 0.6 });
                        }
                    }
                }
                _ => {
                    // a phrase and its answer: fills the slot at 90 BPM, the slower one stops early
                    let line: [(f32, u8); 16] = [
                        (0.0, 84), (1.0, 79), (1.5, 81), (2.0, 76), (4.0, 77), (5.0, 81), (6.0, 84), (8.0, 83),
                        (9.0, 79), (10.0, 76), (12.0, 81), (13.0, 84), (14.0, 88), (15.0, 86), (16.0, 83), (17.0, 84),
                    ];
                    for &(t, m) in &line {
                        if w.at(t + 1.5) <= PIECE_END {
                            w.note(t, 1.5, if v == 2 { m - 12 } else { m }, 0.75);
                        }
                    }
                }
            }
            let name = ["a bell melody", "a mallet ostinato", "slow chimes"][v as usize];
            (bpm, format!("{name} · {bpm:.0} BPM"))
        }
        Role::Drums => {
            let (bpm, name) = [(122.0, "house"), (174.0, "drum-and-bass"), (92.0, "hip-hop")][v as usize];
            w.bpm(bpm);
            let n = (PIECE_END / w.at(4.0)).floor() as usize;
            for b in 0..n {
                groove(w, b as f32 * 4.0, v, b + 1 == n, b);
            }
            (bpm, format!("{name} groove · {bpm:.0} BPM"))
        }
        Role::Percussion => {
            let bpm = w.bpm([110.0, 96.0, 128.0][v as usize]);
            // low, mid and high hits in a two-bar pattern
            let pat: [(f32, u8, f32); 10] = [(0.0, 36, 1.0), (0.75, 48, 0.6), (1.5, 43, 0.8), (2.0, 55, 0.7), (2.5, 36, 0.8), (3.0, 48, 0.9), (3.5, 60, 0.6), (4.75, 43, 0.7), (6.0, 36, 0.9), (7.0, 52, 0.8)];
            let n = (PIECE_END / w.at(8.0)).floor() as usize;
            for k in 0..n {
                for &(s, m, vel) in &pat {
                    let m = if v == 2 { m + 12 } else { m };
                    w.note(k as f32 * 8.0 + s, 0.2, m, vel);
                }
            }
            (bpm, format!("a pitched rhythm · {bpm:.0} BPM"))
        }
        Role::Texture => {
            let bpm = w.bpm(60.0);
            // notes entering one by one, overlapping, in different registers
            let notes: [(f32, f32, u8); 6] = [(0.0, 6.0, 45), (2.0, 6.0, 64), (4.0, 5.5, 57), (6.5, 6.0, 72), (8.0, 5.0, 52), (9.5, 3.8, 69)];
            for &(t, l, m) in &notes {
                let m = (m as i8 + [0i8, -12, 7][v as usize]) as u8;
                w.note(t, l, m, 0.7);
            }
            (bpm, "overlapping notes".into())
        }
        Role::Words => {
            let bpm = w.bpm(96.0);
            let line = [57u8, 60, 64, 62, 60, 57, 55, 57, 60, 62, 64, 67, 64, 62, 60, 57];
            // a word a beat, twice as fast, or every beat and a half, lower and longer
            let (step, len, shift) = [(1.0f32, 0.9f32, 0i8), (0.5, 0.45, 0), (1.5, 1.4, -5)][v as usize];
            for (k, &m) in line.iter().enumerate() {
                let t = k as f32 * step;
                if w.at(t + len) <= PIECE_END {
                    w.note(t, len, (m as i8 + shift) as u8, 0.8);
                }
            }
            let name = ["a word a note", "words, quickly", "words, slowly and lower"][v as usize];
            (bpm, name.into())
        }
        Role::Spell => {
            let bpm = w.bpm(100.0);
            // legato notes (each touches the next) so a word keeps spelling, then a pause
            let mut t = 0.0;
            for phrase in 0..2 {
                for k in 0..9u8 {
                    w.note(t, 0.78, 48 + 2 * k + 5 * phrase, 0.8);
                    t += 0.75;
                }
                t += 2.0;
            }
            (bpm, "legato notes".into())
        }
        Role::Split => {
            let bpm = w.bpm(110.0);
            let n = (PIECE_END / w.at(4.0)).floor() as usize;
            for k in 0..n {
                let c = MINOR[k % 4];
                let root = bass_of(&c);
                let t = k as f32 * 4.0;
                for (j, step) in [0u8, 0, 12, 0, 7, 0, 12, 10].into_iter().enumerate() {
                    w.note(t + j as f32 * 0.5, 0.4, root + step, if j % 2 == 0 { 0.9 } else { 0.7 });
                }
                w.chord(t, 1.4, &[c[1] + 4, c[2] + 4, c[3]], 0.65);
                w.chord(t + 2.0, 1.8, &[c[1] + 4, c[2] + 4, c[3]], 0.6);
            }
            (bpm, "bass below C4, chords above · 110 BPM".into())
        }
        Role::Dynamics => {
            let bpm = w.bpm(84.0);
            let n = (PIECE_END / w.at(4.0)).floor() as usize;
            for k in 0..n {
                let c = MINOR[k % 4];
                // soft, then harder, bar by bar
                let vel = 0.2 + 0.8 * k as f32 / (n - 1).max(1) as f32;
                w.chord(k as f32 * 4.0, 1.8, &c, vel);
                w.chord(k as f32 * 4.0 + 2.0, 1.8, &c, vel);
            }
            (bpm, "soft to hard · 84 BPM".into())
        }
    }
}

/// Call `f(w, start_beat, root)` for each bar (of `bar` beats) of a progression's roots
/// that fits in the piece.
fn bars(w: &mut W, roots: &[u8], bar: f32, mut f: impl FnMut(&mut W, f32, u8)) {
    let n = (PIECE_END / w.at(bar)).floor() as usize;
    for k in 0..n {
        f(w, k as f32 * bar, roots[k % roots.len()]);
    }
}

/// General MIDI drum keys (Kit's map).
pub mod gm {
    pub const KICK: u8 = 36;
    pub const RIM: u8 = 37;
    pub const SNARE: u8 = 38;
    pub const CLAP: u8 = 39;
    pub const TOM_LO: u8 = 41;
    pub const CLOSED: u8 = 42;
    pub const TOM_MID: u8 = 45;
    pub const OPEN: u8 = 46;
    pub const TOM_HI: u8 = 48;
    pub const CRASH: u8 = 49;
    pub const COWBELL: u8 = 56;
}

/// One bar of a drum groove at `t` beats: 0 house, 1 drum-and-bass, 2 hip-hop. `last`
/// ends on a fill; `bar` varies the pattern.
pub fn groove(w: &mut W, t: f32, kind: u8, last: bool, bar: usize) {
    use gm::*;
    let hit = |w: &mut W, s: f32, key: u8, v: f32| w.note(t + s, 0.1, key, v);
    match kind {
        0 => {
            for b in 0..4 {
                hit(w, b as f32, KICK, 1.0);
                hit(w, b as f32 + 0.5, if b == 3 && bar % 2 == 1 { OPEN } else { CLOSED }, 0.7);
                hit(w, b as f32 + 0.25, CLOSED, 0.35);
                hit(w, b as f32 + 0.75, CLOSED, 0.4);
            }
            hit(w, 1.0, CLAP, 0.9);
            hit(w, 3.0, CLAP, 0.9);
            if bar % 4 == 3 {
                hit(w, 3.75, RIM, 0.6);
            }
        }
        1 => {
            // two-step: kick on 1 and the "and" of 3, snare on 2 and 4, ghost notes
            hit(w, 0.0, KICK, 1.0);
            hit(w, 2.5, KICK, 0.9);
            hit(w, 1.0, SNARE, 1.0);
            hit(w, 3.0, SNARE, 1.0);
            hit(w, 1.75, SNARE, 0.3);
            hit(w, 3.25, SNARE, 0.3);
            for k in 0..8 {
                hit(w, k as f32 * 0.5, CLOSED, if k % 2 == 0 { 0.7 } else { 0.45 });
            }
            if bar % 2 == 1 {
                hit(w, 3.5, OPEN, 0.6);
            }
        }
        _ => {
            // boom-bap with a swung sixteenth
            let swing = 0.08;
            hit(w, 0.0, KICK, 1.0);
            hit(w, 1.75 + swing, KICK, 0.7);
            hit(w, 2.5, KICK, 0.9);
            hit(w, 1.0, SNARE, 1.0);
            hit(w, 3.0, SNARE, 1.0);
            for k in 0..8 {
                let s = k as f32 * 0.5 + if k % 2 == 1 { swing } else { 0.0 };
                hit(w, s, CLOSED, if k % 2 == 0 { 0.65 } else { 0.4 });
            }
        }
    }
    if last {
        for (s, tom) in [(3.0f32, TOM_HI), (3.25, TOM_MID), (3.5, TOM_LO), (3.75, TOM_LO)] {
            hit(w, s, tom, 0.85);
        }
    }
    if bar == 0 {
        hit(w, 0.0, CRASH, 0.8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::{factory, factory_parts};

    #[test]
    fn every_factory_preset_has_a_showcase_entry() {
        let missing: Vec<String> = factory().into_iter().filter(|p| entry(&p.name).is_none()).map(|p| p.name).collect();
        assert!(missing.is_empty(), "no showcase entry for {missing:?}");
        let mut seen = std::collections::HashSet::new();
        for (_, (name, ..)) in table::rows() {
            assert!(factory().iter().any(|p| p.name == *name), "showcase entry for an unknown preset '{name}'");
            assert!(seen.insert(*name), "two showcase entries for '{name}'");
        }
    }

    #[test]
    fn every_piece_ends_in_time_and_plays_notes() {
        for (group, &(name, role, variant, transpose)) in table::rows() {
            let t = piece(Entry { role, variant, transpose, group });
            let ons = t.events.iter().filter(|e| matches!(e.1, Msg::NoteOn { .. })).count();
            assert!(ons > 0, "{name}: no notes");
            let end = t.events.iter().map(|e| e.0).fold(0.0f32, f32::max);
            assert!(end <= PIECE_END + 0.01, "{name}: ends at {end:.2} s");
            assert!(t.events.windows(2).all(|w| w[0].0 <= w[1].0), "{name}: unsorted");
            // every note-on has its note-off
            let offs = t.events.iter().filter(|e| matches!(e.1, Msg::NoteOff { .. })).count();
            assert_eq!(ons, offs, "{name}");
        }
    }

    #[test]
    fn there_are_20_songs_with_parts_that_exist_each_about_30_s() {
        let s = songs();
        let parts = factory_parts();
        for song in &s {
            assert!((3..=5).contains(&song.parts.len()), "{}: {} parts", song.name, song.parts.len());
            for (p, _) in &song.parts {
                assert!(parts.iter().any(|x| x.name == *p), "{}: no part preset '{p}'", song.name);
            }
            let end = song.events.iter().map(|e| e.0).fold(0.0f32, f32::max);
            assert!((26.0..=SONG_SLOT - 1.0).contains(&end), "{}: ends at {end:.1} s", song.name);
            let mut used = [false; 8];
            for (_, m) in &song.events {
                if let Msg::NoteOn { channel, .. } = m {
                    assert!((*channel as usize) < song.parts.len(), "{}: a note on channel {} with no part", song.name, channel + 1);
                    used[*channel as usize] = true;
                }
            }
            assert!(used[..song.parts.len()].iter().all(|&u| u), "{}: a part that never plays", song.name);
            assert!(song.events.windows(2).all(|w| w[0].0 <= w[1].0), "{}: unsorted", song.name);
        }
        let mut names: Vec<&str> = s.iter().map(|x| x.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), s.len(), "song names are unique");
        // last, so each half (songs_a, songs_b) can be checked on its own first
        assert_eq!(s.len(), 20);
    }
}
