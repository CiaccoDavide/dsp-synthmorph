//! Chorale's formant tables: five formants (frequency, bandwidth, level) for seven
//! vowels and three voices, and its eight words.
//!
//! F1–F3 are the averages of Peterson & Barney, "Control methods used in a study of
//! the vowels" (JASA 24, 1952) for men, women and children: "a" is their /ɑ/ (father),
//! "e" /ɛ/ (bed), "i" /i/ (beet), "o" /ɔ/ (bought), "u" /u/ (boot) and "oo" /ʊ/ (book).
//! F4 and F5 are standard values per voice (they barely move with the vowel). "mm" is
//! a nasal hum: a strong low first resonance and weak upper ones. The levels and
//! bandwidths follow the classic singing-voice tables (the bass and soprano formant
//! tables shipped with Csound), with F2 of "i" lifted so it reads at a choir's level.

/// The vowels, in Vowel knob order.
pub const VOWELS: [&str; 7] = ["a", "e", "i", "o", "u", "oo", "mm"];
pub const VOICES: [&str; 3] = ["Male", "Female", "Child"];

/// One vowel on one voice: five formant frequencies (Hz), levels (dB) and bandwidths.
#[derive(Clone, Copy, Debug)]
pub struct Vowel {
    pub hz: [f32; 5],
    pub db: [f32; 5],
    pub bw: [f32; 5],
}

/// F1–F3 per voice and vowel (Peterson & Barney; "mm" added).
const F123: [[[f32; 3]; 7]; 3] = [
    // male
    [[730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [270.0, 2290.0, 3010.0], [570.0, 840.0, 2410.0], [300.0, 870.0, 2240.0], [440.0, 1020.0, 2240.0], [250.0, 1100.0, 2200.0]],
    // female
    [[850.0, 1220.0, 2810.0], [610.0, 2330.0, 2990.0], [310.0, 2790.0, 3310.0], [590.0, 920.0, 2710.0], [370.0, 950.0, 2670.0], [470.0, 1160.0, 2680.0], [280.0, 1300.0, 2600.0]],
    // child
    [[1030.0, 1370.0, 3170.0], [690.0, 2610.0, 3570.0], [370.0, 3200.0, 3730.0], [680.0, 1060.0, 3180.0], [430.0, 1170.0, 3260.0], [560.0, 1410.0, 3310.0], [320.0, 1500.0, 3000.0]],
];
/// F4 and F5 per voice.
const F45: [[f32; 2]; 3] = [[3300.0, 3750.0], [3900.0, 4600.0], [4300.0, 5000.0]];
/// Levels in dB per vowel, F1 to F5.
const DB: [[f32; 5]; 7] = [
    [0.0, -7.0, -9.0, -9.0, -20.0],
    [0.0, -12.0, -9.0, -12.0, -18.0],
    [0.0, -18.0, -16.0, -22.0, -28.0],
    [0.0, -11.0, -21.0, -20.0, -40.0],
    [0.0, -20.0, -32.0, -28.0, -36.0],
    [0.0, -12.0, -26.0, -26.0, -40.0],
    [0.0, -24.0, -36.0, -40.0, -50.0],
];
/// Bandwidths in Hz per voice, F1 to F5.
const BW: [[f32; 5]; 3] = [[60.0, 70.0, 110.0, 120.0, 130.0], [80.0, 90.0, 120.0, 130.0, 140.0], [100.0, 110.0, 130.0, 140.0, 150.0]];

/// Vowel `vowel` (0..6) on voice `voice` (0..2).
pub fn vowel(voice: usize, vowel: usize) -> Vowel {
    let (voice, vowel) = (voice.min(2), vowel.min(6));
    let f = F123[voice][vowel];
    Vowel { hz: [f[0], f[1], f[2], F45[voice][0], F45[voice][1]], db: DB[vowel], bw: BW[voice] }
}

/// A point between vowels: `x` in 0..6, morphing neighbours in log-frequency (and
/// linearly in dB and bandwidth).
pub fn morph(voice: usize, x: f32) -> Vowel {
    let x = x.clamp(0.0, 6.0);
    let i = (x.floor() as usize).min(5);
    blend(vowel(voice, i), vowel(voice, i + 1), x - i as f32)
}

/// `t` (0..1) of the way from vowel `a` to vowel `b`.
pub fn blend(a: Vowel, b: Vowel, t: f32) -> Vowel {
    Vowel {
        hz: std::array::from_fn(|k| a.hz[k] * (b.hz[k] / a.hz[k]).powf(t)),
        db: std::array::from_fn(|k| a.db[k] + (b.db[k] - a.db[k]) * t),
        bw: std::array::from_fn(|k| a.bw[k] + (b.bw[k] - a.bw[k]) * t),
    }
}

/// The words, in Word knob order: each a list of vowel indices. Word 0 sings Vowel.
pub const WORD_NAMES: [&str; 8] = ["none", "a-o", "o-a-i", "u-a", "i-e-a-o-u", "mm-a", "a-i", "oo-a"];
pub const WORDS: [&[usize]; 8] = [&[], &[0, 3], &[3, 0, 2], &[4, 0], &[2, 1, 0, 3, 4], &[6, 0], &[0, 2], &[5, 0]];
