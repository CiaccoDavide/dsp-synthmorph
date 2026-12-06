//! "Life": a one-dimensional cellular automaton plays the partials. Each note runs a row
//! of up to 32 cells; every cell is a partial, sounding while it lives, and at every step
//! the Rule rewrites the row from each cell and its neighbours (`life_rule`). So the
//! spectrogram draws the automaton's history: Rule 90 from one cell is a Sierpinski
//! triangle, Rule 30 a shell-like chaos, Rule 184 sliding traffic.
//!
//! Steps fall at Rate Hz from the note-on, at the exact sample (the call is split there),
//! the phase carried over so there is no drift. The seed row comes from the note and
//! velocity (Single, Key or Random), so a key at a velocity always grows the same pattern;
//! Mutation flips a seeded cell now and then, and Revive reseeds a row that dies or
//! loops. A cell coming alive rises over Fade and a dying one falls over Trail, both
//! raised-cosine (one envelope phase a cell, so a reversal mid-ramp stays smooth), in
//! pieces of at most [`PIECE`] samples through the shared partial bank. Cells map to
//! harmonics (Harmonic), odd harmonics (Odd) or a ladder of Spacing semitones (Ladder);
//! Tilt rolls the higher ones off, and the level is scaled by 1 / √(½ + Σ live levels²),
//! smoothed: the spec's 1 / √(live + 1), weighted by Tilt, so a full untilted row
//! isn't four times too loud.

use crate::dsp::partials::{Bank, MAX_PARTIALS};
use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::engines::life_rule::{self, Edges};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_4, PI, SQRT_2, TAU};

pub const SEEDS: &[&str] = &["Single", "Key", "Random"];
pub const EDGES: &[&str] = &["Ring", "Walls"];
pub const LAYOUTS: &[&str] = &["Harmonic", "Odd", "Ladder"];
pub const REVIVE: &[&str] = &["Off", "On"];
pub const CELLS: usize = 32;
/// Rows Revive compares against.
const LOOP: usize = 8;
/// Rows the backdrop shows.
pub const HISTORY: usize = 31;
/// The longest stretch rendered with one amplitude ramp (samples).
pub const PIECE: usize = 16;
/// Partials stay under this share of the sample rate.
const TOP: f32 = 0.45;
/// The live-cell gain's smoothing (s).
const GAIN_TIME: f32 = 0.02;
const LEVEL: f32 = 0.5;

mod m {
    pub const RULE: usize = 0;
    pub const RATE: usize = 1;
    pub const SEED: usize = 2;
    pub const CELLS: usize = 3;
    pub const EDGES: usize = 4;
    pub const LAYOUT: usize = 5;
    pub const SPACING: usize = 6;
    pub const TILT: usize = 7;
    pub const FADE: usize = 8;
    pub const TRAIL: usize = 9;
    pub const MUTATION: usize = 10;
    pub const REVIVE: usize = 11;
    pub const WIDTH: usize = 12;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "life",
    name: "Life",
    blurb: "A cellular automaton plays the partials: watch its pattern grow on the spectrogram",
    macros: &[
        MacroSpec::new("rule", "Rule", (0.0, 255.0, 90.0), "", MacroScale::Int).with_blurb("The automaton's rule: 90 draws triangles, 30 is chaos, 110 is complex, 184 is traffic"),
        MacroSpec::new("rate", "Rate", (0.1, 50.0, 6.0), "Hz", MacroScale::Log).with_blurb("How many generations per second"),
        MacroSpec::new("seed", "Seed", (0.0, 2.0, 0.0), "", MacroScale::Choice(SEEDS)).with_blurb("How the first row is made: one cell, from the key and velocity, or scattered"),
        MacroSpec::new("cells", "Cells", (8.0, 32.0, 32.0), "", MacroScale::Int).with_blurb("How many cells, so how many partials"),
        MacroSpec::new("edges", "Edges", (0.0, 1.0, 0.0), "", MacroScale::Choice(EDGES)).with_blurb("Whether the row wraps around"),
        MacroSpec::new("layout", "Layout", (0.0, 2.0, 2.0), "", MacroScale::Choice(LAYOUTS)).with_blurb("Which partial each cell plays: harmonics, odd harmonics, or a ladder of equal steps"),
        MacroSpec::new("spacing", "Spacing", (0.25, 12.0, 1.0), "st", MacroScale::Log).with_blurb("Ladder: the interval between neighbouring cells"),
        MacroSpec::new("tilt", "Tilt", (0.0, 2.0, 0.7), "", MacroScale::Linear).with_blurb("How much quieter the higher cells are"),
        MacroSpec::new("fade", "Fade", (0.001, 0.5, 0.01), "s", MacroScale::Log).with_blurb("How fast a cell sounds when it comes alive"),
        MacroSpec::new("trail", "Trail", (0.001, 3.0, 0.04), "s", MacroScale::Log).with_blurb("How long a cell rings after it dies: short is crisp, long leaves a haze"),
        MacroSpec::new("mutation", "Mutation", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("The chance per step that one random cell flips"),
        MacroSpec::new("revive", "Revive", (0.0, 1.0, 1.0), "", MacroScale::Choice(REVIVE)).with_blurb("Reseeds a row that dies or loops, so the pattern never stops"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Spreads neighbouring cells left and right"),
    ],
};

#[derive(Clone, Copy)]
struct Voice {
    bank: Bank,
    row: u32,
    seed: u32,
    /// The last LOOP rows (for Revive) and the last HISTORY rows (for the backdrop).
    recent: [u32; LOOP],
    history: [u32; HISTORY],
    /// Steps taken since the note began.
    steps: u64,
    /// The step clock: a step falls at the first sample this reaches 1.
    clock: f64,
    /// Each cell's envelope phase, 0 (silent) to 1 (full): raised-cosine.
    env: [f32; CELLS],
    gain: f32,
    rng: u32,
    /// The row length last rendered, for the backdrop.
    cells: u32,
}

impl Default for Voice {
    fn default() -> Self {
        Self { bank: Bank::default(), row: 0, seed: 0, recent: [0; LOOP], history: [0; HISTORY], steps: 0, clock: 0.0, env: [0.0; CELLS], gain: 0.0, rng: 1, cells: CELLS as u32 }
    }
}

#[derive(Default)]
pub struct Life {
    sample_rate: f32,
    voices: Vec<Voice>,
}

fn edges(v: f32) -> Edges {
    if v > 0.5 { Edges::Walls } else { Edges::Ring }
}

impl Life {
    /// `voice`'s current row (cell i is bit i).
    pub fn row(&self, voice: usize) -> u32 {
        self.voices[voice].row
    }

    /// Replace `voice`'s row and seed (for tests: an exact pattern).
    pub fn set_row(&mut self, voice: usize, row: u32) {
        let v = &mut self.voices[voice];
        v.row = row;
        v.seed = row;
        v.recent = [row; LOOP];
        v.history = [0; HISTORY];
        v.history[HISTORY - 1] = row;
    }

    fn remember(v: &mut Voice) {
        v.recent[(v.steps as usize) % LOOP] = v.row;
        v.history.copy_within(1.., 0);
        v.history[HISTORY - 1] = v.row;
    }

    /// One generation: the rule, Mutation and Revive.
    fn step(v: &mut Voice, rule: u8, cells: u32, edges: Edges, mutation: f32, revive: bool) {
        let mut row = life_rule::step(v.row, rule, cells, edges);
        if mutation > 0.0 {
            v.rng ^= v.rng << 13;
            v.rng ^= v.rng >> 17;
            v.rng ^= v.rng << 5;
            if ((v.rng >> 8) as f32 / (1u32 << 24) as f32) < mutation {
                row ^= 1 << (v.rng % cells);
            }
        }
        v.steps += 1;
        if revive && life_rule::stuck(row, &v.recent) {
            row = life_rule::hash(u64::from(v.seed) ^ v.steps << 32) & life_rule::mask(cells);
            if row == 0 {
                row = v.seed & life_rule::mask(cells);
            }
        }
        v.row = row;
        Self::remember(v);
    }
}

impl Instrument for Life {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let cells = mac(m::CELLS) as u32;
        let seed = match mac(m::SEED) as usize {
            1 => life_rule::keyed(cells, ctx.key, ctx.played_velocity),
            2 => life_rule::scattered(cells, ctx.key, ctx.played_velocity),
            _ => life_rule::single(cells),
        };
        let v = &mut self.voices[voice];
        *v = Voice { row: seed, seed, recent: [seed; LOOP], rng: life_rule::hash((voice as u64) << 8 | u64::from(ctx.key)) | 1, ..Voice::default() };
        v.history[HISTORY - 1] = seed;
        v.gain = -1.0;
        // phases spread per cell, so the partials don't start in step
        let mut phase = [0.0f32; MAX_PARTIALS];
        for (i, p) in phase.iter_mut().enumerate().take(CELLS) {
            *p = TAU * life_rule::hash(0x5EED ^ i as u64) as f32 / u32::MAX as f32;
        }
        v.bank.start_at(&phase, &[0.0; MAX_PARTIALS], &[0.0; MAX_PARTIALS]);
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        if n == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let rule = mac(m::RULE).clamp(0.0, 255.0) as u8;
        let cells = (mac(m::CELLS) as u32).clamp(1, CELLS as u32);
        let edges = edges(mac(m::EDGES));
        let layout = mac(m::LAYOUT) as usize;
        let (spacing, tilt) = (mac(m::SPACING), mac(m::TILT).max(0.0));
        let rise = 1.0 / (mac(m::FADE) * sr);
        let fall = 1.0 / (mac(m::TRAIL) * sr);
        let mutation = mac(m::MUTATION).clamp(0.0, 1.0);
        let revive = mac(m::REVIVE) > 0.5;
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let inc = mac(m::RATE) as f64 / sr as f64;
        let f0 = note_hz(ctx.note);
        // each cell's frequency, its Tilt level and its pan
        let mut w = [0.0f32; MAX_PARTIALS];
        let mut lvl = [0.0f32; CELLS];
        let mut pan = [[0.0f32; 2]; CELLS];
        for i in 0..cells as usize {
            let (hz, t) = match layout {
                0 => (f0 * (i + 1) as f32, ((i + 1) as f32).powf(-tilt)),
                1 => (f0 * (2 * i + 1) as f32, ((2 * i + 1) as f32).powf(-tilt)),
                _ => {
                    let oct = i as f32 * spacing / 12.0;
                    (f0 * oct.exp2(), (-tilt * oct).exp2())
                }
            };
            if hz < TOP * sr {
                w[i] = TAU * hz / sr;
                lvl[i] = t;
            }
            let p = if i % 2 == 0 { -width } else { width };
            let (s, c) = ((1.0 + p) * FRAC_PI_4).sin_cos();
            pan[i] = [c * SQRT_2, s * SQRT_2];
        }
        let v = &mut self.voices[voice];
        v.cells = cells;
        let mut j = 0;
        while j < n {
            if v.clock >= 1.0 {
                v.clock -= 1.0;
                Self::step(v, rule, cells, edges, mutation, revive);
            }
            let until = (((1.0 - v.clock) / inc).ceil() as usize).max(1);
            let len = (n - j).min(PIECE).min(until);
            let mut gl = [0.0f32; MAX_PARTIALS];
            let mut gr = [0.0f32; MAX_PARTIALS];
            let mut power = 0.5;
            for (i, l) in lvl.iter().enumerate() {
                if v.row >> i & 1 == 1 {
                    power += l * l;
                }
            }
            let target = 1.0 / power.sqrt();
            v.gain = if v.gain < 0.0 { target } else { v.gain + (target - v.gain) * (1.0 - (-(len as f32) / (GAIN_TIME * sr)).exp()) };
            for i in 0..CELLS {
                let alive = i < cells as usize && v.row >> i & 1 == 1;
                let e = &mut v.env[i];
                *e = if alive { (*e + rise * len as f32).min(1.0) } else { (*e - fall * len as f32).max(0.0) };
                if *e > 0.0 && lvl[i] > 0.0 {
                    let a = (0.5 - 0.5 * (PI * *e).cos()) * lvl[i] * v.gain * LEVEL;
                    gl[i] = a * pan[i][0];
                    gr[i] = a * pan[i][1];
                }
            }
            v.bank.render(&w, &gl, &gr, &mut l[j..j + len], &mut r[j..j + len]);
            v.clock += inc * len as f64;
            j += len;
        }
        for (a, b) in l[..n].iter_mut().zip(r[..n].iter_mut()) {
            *a = soft_limit(*a);
            *b = soft_limit(*b);
        }
    }

    /// The automaton's history: [cells, rows], then each row (oldest first) as its low
    /// and high 16 bits.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let shown = (v.steps as usize + 1).min(HISTORY);
        out[0] = v.cells as f32;
        out[1] = shown as f32;
        for (k, &row) in v.history[HISTORY - shown..].iter().enumerate() {
            out[2 + 2 * k] = (row & 0xFFFF) as f32;
            out[3 + 2 * k] = (row >> 16) as f32;
        }
        2 + 2 * shown
    }
}
