//! "Glyph": each note plays a small picture as sound, so it appears on the
//! spectrogram. The picture's 16 pixel rows are 16 sines ([`crate::dsp::partials`]),
//! the bottom one at the note and each row Row step semitones above the last; its
//! columns are read left to right at Speed, a lit pixel sounding its row. Levels
//! cross-fade between columns over Smear, so column edges never click.
//!
//! A note picks its glyph by Mode: Fixed (the Glyph knob), Key (the key's place in the
//! octave, counting from Glyph) or Spell (the next letter of Word). Spell keeps one
//! letter counter for the whole part: it moves on at each note and starts the word
//! again when a note begins with no other key held. The engine counts held keys
//! itself, through `start` and `release`.

use super::glyph_data::{of_char, GLYPHS, GLYPH_NAMES, ROWS, WORDS};
use crate::dsp::partials::{Bank, MAX_PARTIALS};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

const MODES: &[&str] = &["Fixed", "Spell", "Key"];
const LOOPS: &[&str] = &["Once", "Loop"];
/// One lit pixel alone at Normalise 1: its sine's level.
const PIXEL: f32 = 0.6;
/// Tilt at full quietens the top row this many dB.
const TILT_DB: f32 = 12.0;
/// A row at or above this fraction of the sample rate is silent.
const NYQUIST: f32 = 0.49;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const MODE: usize = 0;
    pub const GLYPH: usize = 1;
    pub const WORD: usize = 2;
    pub const SPEED: usize = 3;
    pub const ROWSTEP: usize = 4;
    pub const SMEAR: usize = 5;
    pub const LOOP: usize = 6;
    pub const NORMALISE: usize = 7;
    pub const TILT: usize = 8;
    pub const SHIMMER: usize = 9;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "glyph",
    name: "Glyph",
    blurb: "Draws pictures on the spectrogram: each note plays a small image as sound",
    macros: &[
        MacroSpec::new("mode", "Mode", (0.0, 2.0, 0.0), "", MacroScale::Choice(MODES))
            .with_blurb("How a note picks its picture: Fixed (Glyph), Spell (the next letter of Word) or Key (the key's place in the octave, from Glyph on)"),
        MacroSpec::new("glyph", "Glyph", (0.0, 49.0, 0.0), "", MacroScale::Choice(&GLYPH_NAMES)).with_blurb("Which picture: a letter, a digit or a shape"),
        MacroSpec::new("word", "Word", (0.0, 15.0, 0.0), "", MacroScale::Choice(&WORDS))
            .with_blurb("The word Spell mode spells, a letter a note; lift every key to start it again"),
        MacroSpec::new("speed", "Speed", (2.0, 200.0, 20.0), "/s", MacroScale::Log).with_blurb("How fast the picture is read, in columns per second"),
        MacroSpec::new("rowstep", "Row step", (0.5, 3.0, 1.0), "st", MacroScale::Linear).with_blurb("The pitch between pixel rows, in semitones: the picture's height"),
        MacroSpec::new("smear", "Smear", (0.001, 0.05, 0.008), "s", MacroScale::Log).with_blurb("The cross-fade between columns: sharp edges or a blurred picture"),
        MacroSpec::new("loop", "Loop", (0.0, 1.0, 0.0), "", MacroScale::Choice(LOOPS)).with_blurb("Play the picture once, or repeat it while the key is held"),
        MacroSpec::new("normalise", "Normalise", (0.0, 1.0, 1.0), "%", MacroScale::Linear).with_blurb("Evens out columns with many lit pixels, so they are no louder than sparse ones"),
        MacroSpec::new("tilt", "Tilt", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Quietens the higher rows: a softer, less shrill picture"),
        MacroSpec::new("shimmer", "Shimmer", (0.0, 20.0, 0.0), "ct", MacroScale::Linear).with_blurb("Detunes each row a little at random: a blurry, chorused picture"),
    ],
};

#[derive(Clone, Copy, Debug)]
struct Voice {
    bank: Bank,
    glyph: usize,
    /// The read position, in columns.
    pos: f32,
    /// Each row's level, eased toward its pixel over Smear through two one-poles (half
    /// the time each), so a fade has no sharp corner to splash across the spectrum.
    ease: [f32; ROWS],
    level: [f32; ROWS],
    /// Each row's detune for Shimmer, -1..1.
    shimmer: [f32; ROWS],
    /// The key is down (this voice counts in `Glyph::held`).
    held: bool,
    released: bool,
    /// The picture has finished: silence until the part ends the voice.
    done: bool,
}

pub struct Glyph {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Keys held on this part, for Spell.
    held: usize,
    /// Spell's place in the word.
    letter: usize,
}

impl Default for Glyph {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), held: 0, letter: 0 }
    }
}

/// xorshift32, uniform in -1..1.
fn noise(seed: &mut u32) -> f32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// The rows' target levels at column `col` of glyph `g`.
fn column(g: usize, col: usize, ctx: &VoiceCtx) -> [f32; ROWS] {
    let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
    let glyph = &GLYPHS[g];
    let lit: [bool; ROWS] = std::array::from_fn(|r| glyph.lit(col, r));
    let count = lit.iter().filter(|&&on| on).count().max(1) as f32;
    // each pixel's level: 1/sqrt(lit) evens out the columns' loudness (Normalise 1);
    // at 0 every column is scaled as if it were full
    let n = mac(m::NORMALISE);
    let pixel = PIXEL * count.powf(-0.5 * n) * (ROWS as f32).powf(-0.5 * (1.0 - n));
    let tilt = mac(m::TILT);
    std::array::from_fn(|r| if lit[r] { pixel * 10f32.powf(-tilt * TILT_DB / 20.0 * r as f32 / (ROWS - 1) as f32) } else { 0.0 })
}

impl Instrument for Glyph {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    /// Each pixel row's level (0..1), bottom row first.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        out[..ROWS].copy_from_slice(&v.level);
        ROWS
    }


    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.held = 0;
        self.letter = 0;
        let blank = Voice { bank: Bank::default(), glyph: 0, pos: 0.0, ease: [0.0; ROWS], level: [0.0; ROWS], shimmer: [0.0; ROWS], held: false, released: false, done: true };
        self.voices = vec![blank; SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        if self.voices[voice].held {
            // the slot was taken from a key still down (stolen): it no longer counts
            self.held = self.held.saturating_sub(1);
        }
        let glyph = match mac(m::MODE) as usize {
            1 => {
                // a new phrase starts the word again
                self.letter = if self.held == 0 { 0 } else { self.letter + 1 };
                let word = WORDS[(mac(m::WORD) as usize).min(WORDS.len() - 1)].as_bytes();
                of_char(word[self.letter % word.len()]).unwrap_or(0)
            }
            2 => (mac(m::GLYPH) as usize + (ctx.note.round().max(0.0) as usize % 12)) % GLYPHS.len(),
            _ => (mac(m::GLYPH) as usize).min(GLYPHS.len() - 1),
        };
        self.held += 1;
        let v = &mut self.voices[voice];
        v.held = true;
        v.released = false;
        v.done = false;
        v.glyph = glyph;
        v.pos = 0.0;
        let mut seed = (0x9E37_79B9u32.wrapping_mul(voice as u32 + 1) ^ ctx.note.to_bits()).max(1);
        v.shimmer = std::array::from_fn(|_| noise(&mut seed));
        // from silence, every sine at phase 0: the first column fades in over Smear
        v.ease = [0.0; ROWS];
        v.level = [0.0; ROWS];
        v.bank.start(&[0.0; MAX_PARTIALS], &[0.0; MAX_PARTIALS]);
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        if v.held {
            v.held = false;
            self.held = self.held.saturating_sub(1);
        }
        v.released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let v = &mut self.voices[voice];
        let secs = l.len() as f32 / sr;
        let width = GLYPHS[v.glyph].width() as f32;
        let looping = mac(m::LOOP) >= 0.5;
        if !v.done && v.pos >= width {
            // the end of a pass: once, or the last pass after key-up, stops
            if looping && !v.released {
                v.pos -= width * (v.pos / width).floor();
            } else {
                v.done = true;
            }
        }
        let target = if v.done { [0.0; ROWS] } else { column(v.glyph, v.pos as usize, ctx) };
        let k = 1.0 - (-2.0 * secs / mac(m::SMEAR)).exp();
        for ((e, lv), t) in v.ease.iter_mut().zip(v.level.iter_mut()).zip(target) {
            *e += (t - *e) * k;
            *lv += (*e - *lv) * k;
            if e.abs() < 1e-9 && lv.abs() < 1e-9 {
                *e = 0.0;
                *lv = 0.0;
            }
        }
        v.pos += mac(m::SPEED) * secs;
        let step = mac(m::ROWSTEP);
        let shimmer = mac(m::SHIMMER) / 100.0;
        let mut w = [0.0; MAX_PARTIALS];
        let mut g = [0.0; MAX_PARTIALS];
        for row in 0..ROWS {
            let hz = note_hz(ctx.note + row as f32 * step + shimmer * v.shimmer[row]);
            if hz < NYQUIST * sr {
                w[row] = TAU * hz / sr;
                g[row] = v.level[row];
            }
        }
        l.fill(0.0);
        r.fill(0.0);
        v.bank.render(&w, &g, &g, l, r);
    }
}
