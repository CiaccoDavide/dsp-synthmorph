//! Lexi's words: each one a short script of phonemes (how many 25 ms frames each lasts,
//! its loudness and the pitch contour across it), turned into frames once, outside the
//! audio thread.
//!
//! The phonemes' formants are written by hand from published averages: the vowels from
//! Peterson & Barney's adult male means (1952), the glides, liquids, nasals and
//! fricatives from the usual textbook values (Fant; Kent & Read, *Acoustic Analysis of
//! Speech*). Nothing comes from a speech chip or a product's ROM.

use std::sync::OnceLock;

/// One 25 ms frame: the three formants (Hz), the loudness (0..15, 0 is silent), voiced
/// or noise, the pitch offset (half-semitones) and whether it starts with a burst of
/// noise (a plosive's release).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub f: [f32; 3],
    pub energy: f32,
    pub voiced: bool,
    pub pitch: f32,
    pub burst: bool,
}

/// The frames a second.
pub const FRAME_RATE: f32 = 40.0;

pub const NAMES: &[&str] = &["Ah", "Ooh", "One", "Two", "Three", "Four", "Hello", "Yes", "No", "Morph", "Go", "Stop", "Yeah", "Synth"];

/// A phoneme: formants, voiced, and a burst at its first frame.
#[derive(Clone, Copy)]
struct Ph {
    f: [u16; 3],
    voiced: bool,
    burst: bool,
}

const fn v(f1: u16, f2: u16, f3: u16) -> Ph {
    Ph { f: [f1, f2, f3], voiced: true, burst: false }
}
const fn u(f1: u16, f2: u16, f3: u16) -> Ph {
    Ph { f: [f1, f2, f3], voiced: false, burst: false }
}
const fn burst(p: Ph) -> Ph {
    Ph { burst: true, ..p }
}

// vowels (Peterson & Barney, men)
const AA: Ph = v(730, 1090, 2440); // father
const AE: Ph = v(660, 1720, 2410); // bat
const AH: Ph = v(640, 1190, 2390); // but
const AO: Ph = v(570, 840, 2410); // bought
const EH: Ph = v(530, 1840, 2480); // bet
const IH: Ph = v(390, 1990, 2550); // bit
const IY: Ph = v(270, 2290, 3010); // beet
const UW: Ph = v(300, 870, 2240); // boot
const OW: Ph = v(500, 910, 2400); // the start of "no"
// glides, liquids, nasals
const W: Ph = v(300, 610, 2200);
const Y: Ph = v(260, 2300, 3000);
const L: Ph = v(360, 1050, 2650);
const R: Ph = v(420, 1250, 1600);
const M: Ph = v(250, 1000, 2200);
const N: Ph = v(250, 1600, 2600);
// fricatives, aspiration and plosives
const HH: Ph = u(530, 1840, 2480); // "h" before "e": the vowel's shape, breathed
const S: Ph = u(2700, 4300, 5800);
const TH: Ph = u(1400, 2600, 3800);
const F: Ph = u(1100, 2200, 3600);
const T: Ph = burst(u(1800, 2800, 3800));
const P: Ph = burst(u(800, 1600, 2500));
const G: Ph = burst(v(300, 1600, 2400));
const SIL: Ph = u(500, 1500, 2500);

/// One phoneme held for `n` frames, loudness from `e.0` to `e.1` and pitch from `p.0`
/// to `p.1` across them.
type Seg = (Ph, u8, (u8, u8), (i8, i8));

const WORDS: [&[Seg]; 14] = [
    // Ah
    &[(AA, 3, (9, 14), (0, 0)), (AA, 14, (14, 14), (0, -1)), (AA, 3, (14, 11), (-1, -2))],
    // Ooh
    &[(UW, 3, (8, 13), (0, 0)), (UW, 14, (13, 13), (0, -1)), (UW, 3, (13, 10), (-1, -2))],
    // One
    &[(W, 3, (9, 11), (2, 2)), (AH, 7, (13, 13), (2, 0)), (N, 5, (9, 6), (0, -2))],
    // Two
    &[(T, 1, (11, 11), (0, 0)), (u(300, 900, 2300), 1, (7, 7), (0, 0)), (UW, 9, (12, 12), (2, 0)), (UW, 3, (12, 7), (0, -3))],
    // Three
    &[(TH, 4, (6, 6), (0, 0)), (R, 2, (9, 10), (2, 2)), (IY, 10, (12, 12), (2, -1)), (IY, 3, (12, 7), (-1, -3))],
    // Four
    &[(F, 4, (6, 6), (0, 0)), (AO, 6, (14, 14), (2, 0)), (R, 6, (12, 7), (0, -3))],
    // Hello
    &[(HH, 2, (7, 7), (0, 0)), (EH, 4, (12, 13), (3, 2)), (L, 3, (10, 10), (1, 1)), (OW, 5, (13, 13), (1, -1)), (UW, 4, (12, 7), (-1, -4))],
    // Yes
    &[(Y, 2, (9, 10), (2, 2)), (EH, 7, (13, 13), (2, -1)), (S, 5, (10, 10), (0, 0)), (S, 2, (10, 6), (0, 0))],
    // No
    &[(N, 4, (8, 9), (2, 2)), (OW, 6, (13, 13), (2, 0)), (UW, 4, (12, 7), (0, -3))],
    // Morph
    &[(M, 4, (7, 8), (1, 1)), (AO, 6, (14, 14), (1, 0)), (R, 4, (11, 10), (0, -1)), (F, 5, (6, 4), (0, 0))],
    // Go
    &[(G, 1, (8, 8), (2, 2)), (OW, 7, (13, 13), (2, 0)), (UW, 5, (12, 7), (0, -3))],
    // Stop
    &[(S, 5, (10, 10), (0, 0)), (SIL, 1, (0, 0), (0, 0)), (T, 1, (11, 11), (0, 0)), (AA, 7, (14, 14), (2, -1)), (SIL, 2, (0, 0), (0, 0)), (P, 1, (8, 8), (0, 0))],
    // Yeah
    &[(Y, 2, (9, 10), (1, 1)), (EH, 5, (13, 13), (1, 0)), (AE, 4, (13, 13), (0, -1)), (AH, 4, (13, 8), (-1, -3))],
    // Synth
    &[(S, 5, (10, 10), (0, 0)), (IH, 5, (12, 12), (2, 0)), (N, 4, (9, 8), (0, -1)), (TH, 4, (5, 3), (0, 0))],
];

/// A voiced phoneme glides into its formants over this many frames from the voiced one
/// before it (coarticulation); noise and bursts change at once.
const GLIDE: usize = 2;

pub struct Words {
    pub frames: Vec<Vec<Frame>>,
    /// Each word's last voiced frame (End: Hold keeps it).
    pub last_voiced: Vec<usize>,
}

fn build() -> Words {
    let mut frames = Vec::with_capacity(WORDS.len());
    let mut last_voiced = Vec::with_capacity(WORDS.len());
    for word in WORDS {
        let mut out: Vec<Frame> = Vec::new();
        let mut prev: Option<[f32; 3]> = None;
        for &(ph, n, (e0, e1), (p0, p1)) in word {
            let n = usize::from(n);
            let target = ph.f.map(f32::from);
            for m in 0..n {
                let t = if n > 1 { m as f32 / (n - 1) as f32 } else { 0.0 };
                let w = ((m + 1) as f32 / GLIDE as f32).min(1.0);
                let f = match prev {
                    Some(from) if ph.voiced => [0, 1, 2].map(|i| from[i] + (target[i] - from[i]) * w),
                    _ => target,
                };
                out.push(Frame {
                    f,
                    energy: f32::from(e0) + (f32::from(e1) - f32::from(e0)) * t,
                    voiced: ph.voiced,
                    pitch: f32::from(p0) + (f32::from(p1) - f32::from(p0)) * t,
                    burst: ph.burst && m == 0,
                });
            }
            prev = if ph.voiced { Some(target) } else { None };
        }
        last_voiced.push(out.iter().rposition(|f| f.voiced && f.energy > 0.0).unwrap_or(0));
        frames.push(out);
    }
    Words { frames, last_voiced }
}

/// The words' frames, built on first use (allocates: call it from `reset`).
pub fn words() -> &'static Words {
    static WORDS_: OnceLock<Words> = OnceLock::new();
    WORDS_.get_or_init(build)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_has_frames_and_a_voiced_one() {
        let w = words();
        assert_eq!(w.frames.len(), NAMES.len());
        for (i, f) in w.frames.iter().enumerate() {
            assert!((8..=40).contains(&f.len()), "{}: {} frames", NAMES[i], f.len());
            assert!(f[w.last_voiced[i]].voiced, "{}", NAMES[i]);
        }
    }

    #[test]
    fn the_table_is_small() {
        let frames: usize = words().frames.iter().map(Vec::len).sum();
        // 3 formants (u16), energy, voiced, pitch and burst: 10 bytes a frame packed
        assert!(frames * 10 < 3000, "{frames} frames");
    }
}
