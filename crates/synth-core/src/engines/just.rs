//! "Just": adaptive just intonation. Each voice is a clean oscillator (sine, triangle,
//! saw, through a low-pass), but held notes glide a few cents toward pure ratios with
//! each other, so chords stop beating.
//!
//! Every offset comes from equal temperament through a table: `Strength × table[(key −
//! reference) mod 12]` cents, where the reference stays at equal temperament (the
//! lowest held note, the most likely root, or a fixed Key). Nothing is measured from a
//! retuned pitch, so a progression never drifts.
//!
//! The chord is a snapshot of the held slots, rebuilt in `begin_chunk` (D35) before any
//! voice renders; a voice reads only the snapshot and its own state, so the order the
//! voices render in can't change anything. A slot that is held but no longer busy was
//! stolen, and leaves the chord. A new note starts at its target; held notes glide to
//! theirs with Retune.

use crate::dsp::blep;
use crate::dsp::svf::Svf;
use crate::dsp::prewarp;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{SQRT_2, TAU};

/// Cents from equal temperament for each interval above the reference, 5-limit:
/// 1/1, 16/15, 9/8, 6/5, 5/4, 4/3, 45/32, 3/2, 8/5, 5/3, 9/5, 15/8.
pub const FIVE: [f32; 12] = [0.0, 11.731_285, 3.910_002, 15.641_287, -13.686_286, -1.955_001, -9.776_284, 1.955_001, 13.686_286, -15.641_287, 17.596_287, -11.731_285];
/// The same with the 7-limit tritone (7/5) and minor seventh (7/4).
pub const SEVEN: [f32; 12] = [0.0, 11.731_285, 3.910_002, 15.641_287, -13.686_286, -1.955_001, -17.487_656, 1.955_001, 13.686_286, -15.641_287, -31.174_093, -11.731_285];
/// How much each interval above a candidate root says "this is the root": P5 3, M3 2,
/// m3 2, m7 1, M7 1, M2 0.5.
const ROOT_SCORE: [f32; 12] = [0.0, 0.0, 0.5, 2.0, 2.0, 0.0, 0.0, 3.0, 0.0, 0.0, 1.0, 1.0];
/// The longest chunk: a chord change is heard within this many samples.
const CHUNK: usize = 128;
/// The oscillator's level.
const OUT: f32 = 0.6;

pub const REFERENCES: &[&str] = &["Lowest", "Root", "Key"];
pub const KEYS: &[&str] = &["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub const LIMITS: &[&str] = &["5-limit", "7-limit"];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const REFERENCE: usize = 0;
    pub const KEY: usize = 1;
    pub const LIMIT: usize = 2;
    pub const STRENGTH: usize = 3;
    pub const RETUNE: usize = 4;
    pub const TIMBRE: usize = 5;
    pub const TONE: usize = 6;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "just",
    name: "Just",
    blurb: "Adaptive just intonation: held notes glide into pure ratios with each other, so chords stop beating",
    macros: &[
        MacroSpec::new("reference", "Reference", (0.0, 2.0, 1.0), "", MacroScale::Choice(REFERENCES)).with_blurb("Which note the chord is tuned from: the lowest, the chord's root, or a fixed key"),
        MacroSpec::new("key", "Key", (0.0, 11.0, 0.0), "", MacroScale::Choice(KEYS)).with_blurb("The tonic every note tunes from, with Reference on Key"),
        MacroSpec::new("limit", "Ratios", (0.0, 1.0, 0.0), "", MacroScale::Choice(LIMITS)).with_blurb("7-limit makes sevenths and tritones bluesier (7/4, 7/5)"),
        MacroSpec::new("strength", "Strength", (0.0, 1.0, 1.0), "%", MacroScale::Linear).with_blurb("Equal temperament (0) to fully just (1)"),
        MacroSpec::new("retune", "Retune", (0.005, 2.0, 0.15), "s", MacroScale::Log).with_blurb("How fast held notes glide into tune"),
        MacroSpec::new("timbre", "Timbre", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Sine, triangle, saw"),
        MacroSpec::new("tone", "Tone", (200.0, 16_000.0, 6000.0), "Hz", MacroScale::Log).with_blurb("A low-pass on the oscillator"),
    ],
};

/// The table for a Ratios choice.
fn table(limit: usize) -> &'static [f32; 12] {
    if limit == 1 {
        &SEVEN
    } else {
        &FIVE
    }
}

/// The reference key of a chord (Lowest: 0, Root: 1), from its keys. `None` when empty.
pub fn reference(keys: &[u8], mode: usize) -> Option<u8> {
    let lowest = *keys.iter().min()?;
    if mode != 1 {
        return Some(lowest);
    }
    // every held pitch class tried as the root, scored by the others above it; a tie
    // goes to the candidate with the lowest note
    let mut best: Option<(f32, u8)> = None;
    for &cand in keys {
        let pc = cand % 12;
        let low = keys.iter().copied().filter(|k| k % 12 == pc).min().unwrap_or(cand);
        let mut seen = [false; 12];
        let mut score = 0.0;
        for &k in keys {
            let i = ((k % 12) + 12 - pc) as usize % 12;
            if !seen[i] {
                seen[i] = true;
                score += ROOT_SCORE[i];
            }
        }
        best = match best {
            Some((s, l)) if s > score || (s == score && l <= low) => Some((s, l)),
            _ => Some((score, low)),
        };
    }
    best.map(|(_, l)| l)
}

/// Cents for `key` tuned from `reference`, at full Strength.
pub fn just_cents(key: u8, reference: u8, limit: usize) -> f32 {
    table(limit)[((key % 12) + 12 - reference % 12) as usize % 12]
}

pub struct Just {
    sample_rate: f32,
    /// The key each slot plays, and whether it is held (in the chord).
    key: [u8; SLOTS],
    held: [bool; SLOTS],
    /// A slot whose first render hasn't come yet: it starts at its target.
    fresh: [bool; SLOTS],
    /// Each slot's Reference and Ratios, as its own last call saw them.
    mode: [(usize, usize); SLOTS],
    /// The snapshot: each slot's cents at full Strength (Lowest and Root).
    snapshot: [f32; SLOTS],
    /// Which slots the snapshot holds.
    chord: [bool; SLOTS],
    /// The current offset in cents, and the phase in cycles.
    offset: [f32; SLOTS],
    phase: [f32; SLOTS],
    filter: [Svf; SLOTS],
    tone_g: [f32; SLOTS],
    newest: usize,
}

impl Default for Just {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            key: [0; SLOTS],
            held: [false; SLOTS],
            fresh: [false; SLOTS],
            mode: [(1, 0); SLOTS],
            snapshot: [0.0; SLOTS],
            chord: [false; SLOTS],
            offset: [0.0; SLOTS],
            phase: [0.0; SLOTS],
            filter: [Svf::default(); SLOTS],
            tone_g: [0.0; SLOTS],
            newest: 0,
        }
    }
}

impl Just {
    /// Voice `v`'s current offset from equal temperament, in cents (a test hook).
    pub fn offset(&self, voice: usize) -> f32 {
        self.offset[voice]
    }

    /// The target, in cents, for voice `v` under this context.
    fn target(&self, voice: usize, ctx: &VoiceCtx) -> f32 {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let strength = mac(m::STRENGTH).clamp(0.0, 1.0);
        let limit = mac(m::LIMIT).round().clamp(0.0, 1.0) as usize;
        let reference = mac(m::REFERENCE).round().clamp(0.0, 2.0) as usize;
        if reference == 2 {
            // Key: from this voice's own key, whatever else is held (legato moves too)
            let tonic = mac(m::KEY).round().clamp(0.0, 11.0) as u8;
            return strength * just_cents(ctx.key, tonic, limit);
        }
        if !self.chord[voice] {
            return self.offset[voice];
        }
        strength * self.snapshot[voice]
    }
}

impl Instrument for Just {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        *self = Self { sample_rate, ..Self::default() };
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        self.key[voice] = ctx.key;
        self.held[voice] = true;
        self.fresh[voice] = true;
        self.chord[voice] = false;
        self.mode[voice] = (mac(m::REFERENCE).round().clamp(0.0, 2.0) as usize, mac(m::LIMIT).round().clamp(0.0, 1.0) as usize);
        self.offset[voice] = 0.0;
        self.phase[voice] = 0.0;
        self.filter[voice].reset();
        self.tone_g[voice] = prewarp(mac(m::TONE).min(0.45 * self.sample_rate), self.sample_rate);
        self.newest = voice;
    }

    fn release(&mut self, voice: usize) {
        self.held[voice] = false;
    }

    fn max_chunk(&self) -> usize {
        CHUNK
    }

    fn begin_chunk(&mut self, _len: usize, busy: &[bool; SLOTS]) {
        // a held slot that no longer renders was stolen: it leaves the chord
        for (v, &on) in busy.iter().enumerate() {
            if self.held[v] && !on {
                self.held[v] = false;
            }
            self.chord[v] = self.held[v];
        }
        // the chord's mode comes from its lowest-numbered slot (each slot writes only
        // its own, so this doesn't depend on render order)
        let Some(first) = (0..SLOTS).find(|&v| self.chord[v]) else {
            return;
        };
        let (mode, limit) = self.mode[first];
        let mut keys = [0u8; SLOTS];
        let mut count = 0;
        for v in 0..SLOTS {
            if self.chord[v] {
                keys[count] = self.key[v];
                count += 1;
            }
        }
        let reference = reference(&keys[..count], mode).unwrap_or(0);
        for v in 0..SLOTS {
            if self.chord[v] {
                self.snapshot[v] = just_cents(self.key[v], reference, limit);
            }
        }
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        // each slot records only its own mode; the next snapshot reads it
        self.mode[voice] = (mac(m::REFERENCE).round().clamp(0.0, 2.0) as usize, mac(m::LIMIT).round().clamp(0.0, 1.0) as usize);
        let target = self.target(voice, ctx);
        let from = if self.fresh[voice] { target } else { self.offset[voice] };
        self.fresh[voice] = false;
        let k = 1.0 - (-(n as f32) / (mac(m::RETUNE).max(1e-3) * sr)).exp();
        let to = from + (target - from) * k;
        self.offset[voice] = to;
        let timbre = mac(m::TIMBRE).clamp(0.0, 1.0);
        // sine → triangle (0 to 0.5), triangle → saw (0.5 to 1)
        let (ws, wt, wa) = if timbre < 0.5 { (1.0 - 2.0 * timbre, 2.0 * timbre, 0.0) } else { (0.0, 2.0 - 2.0 * timbre, 2.0 * timbre - 1.0) };
        let g_to = prewarp(mac(m::TONE).min(0.45 * sr), sr);
        let g_from = self.tone_g[voice];
        self.tone_g[voice] = g_to;
        let inc_from = note_hz(ctx.note + from / 100.0) / sr;
        let inc_to = note_hz(ctx.note + to / 100.0) / sr;
        let step = 1.0 / n as f32;
        let mut ph = self.phase[voice];
        let f = &mut self.filter[voice];
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let dt = (inc_from + (inc_to - inc_from) * t).min(0.45);
            // each shape starts at 0 rising, so a note starts without a step
            let mut x = 0.0;
            if ws > 0.0 {
                x += ws * (TAU * ph).sin();
            }
            if wt > 0.0 {
                let p = ph + 0.25;
                x += wt * blep::triangle(p - p.floor(), dt);
            }
            if wa > 0.0 {
                let p = ph + 0.5;
                x += wa * blep::saw(p - p.floor(), dt);
            }
            let g = g_from + (g_to - g_from) * t;
            let y = OUT * f.tick_g(x, g, SQRT_2).lp;
            *a = y;
            *b = y;
            ph += dt;
            ph -= ph.floor();
        }
        self.phase[voice] = ph;
    }

    fn scope(&self, _voice: usize, out: &mut [f32; SCOPE]) -> usize {
        // [count, then each held note's key and its offset in cents]
        let mut count = 0;
        for v in 0..SLOTS {
            if self.chord[v] && self.held[v] && 1 + 2 * count + 2 <= SCOPE {
                out[1 + 2 * count] = self.key[v] as f32;
                out[2 + 2 * count] = self.offset[v];
                count += 1;
            }
        }
        if count == 0 {
            return 0;
        }
        out[0] = count as f32;
        1 + 2 * count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::MACROS;

    #[test]
    fn the_tables_are_the_ratios_in_cents() {
        let five = [1.0, 16.0 / 15.0, 9.0 / 8.0, 6.0 / 5.0, 5.0 / 4.0, 4.0 / 3.0, 45.0 / 32.0, 3.0 / 2.0, 8.0 / 5.0, 5.0 / 3.0, 9.0 / 5.0, 15.0 / 8.0];
        for (i, &r) in five.iter().enumerate() {
            let want = 1200.0 * f64::log2(r) - 100.0 * i as f64;
            assert!((FIVE[i] as f64 - want).abs() < 0.01, "5-limit {i}: {} against {want}", FIVE[i]);
            let r7 = match i {
                6 => 7.0 / 5.0,
                10 => 7.0 / 4.0,
                _ => r,
            };
            let want7 = 1200.0 * f64::log2(r7) - 100.0 * i as f64;
            assert!((SEVEN[i] as f64 - want7).abs() < 0.01, "7-limit {i}: {} against {want7}", SEVEN[i]);
        }
    }

    #[test]
    fn root_reads_every_inversion_of_c_major_from_c() {
        for chord in [[60u8, 64, 67], [52, 55, 60], [55, 60, 64]] {
            assert_eq!(reference(&chord, 1).map(|k| k % 12), Some(0), "{chord:?}");
        }
        assert_eq!(reference(&[52, 55, 60], 0), Some(52), "Lowest is E");
    }

    fn ctx(key: u8, macros: [f32; MACROS]) -> VoiceCtx {
        VoiceCtx { note: key as f32, key, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: 48_000.0, sustain: false, soft: false }
    }

    /// Four voices through a chord change, chunk by chunk, rendering the voices in
    /// `order`; each voice's output.
    fn chunked(order: &[usize]) -> Vec<Vec<f32>> {
        let mut macros = [0.0f32; MACROS];
        for (i, spec) in INFO.macros.iter().enumerate() {
            macros[i] = spec.default_norm();
        }
        let mut e = Just::default();
        e.reset(48_000.0, 256);
        let first = [48u8, 64, 67, 72];
        let second = [45u8, 64, 69, 72];
        let mut out = vec![Vec::new(); 4];
        let mut keys = first;
        for (v, &k) in keys.iter().enumerate() {
            e.start(v, &ctx(k, macros));
        }
        let busy: [bool; SLOTS] = std::array::from_fn(|v| v < 4);
        for chunk in 0..200 {
            if chunk == 100 {
                // the chord changes: slots 0 and 2 move, 1 and 3 hold
                for v in [0usize, 2] {
                    e.release(v);
                    e.start(v, &ctx(second[v], macros));
                }
                keys = second;
            }
            e.begin_chunk(128, &busy);
            for &v in order {
                for _ in 0..4 {
                    let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
                    e.render(v, &ctx(keys[v], macros), &mut l, &mut r);
                    out[v].extend_from_slice(&l);
                }
            }
        }
        out
    }

    #[test]
    fn the_order_voices_render_in_changes_nothing() {
        assert_eq!(chunked(&[0, 1, 2, 3]), chunked(&[3, 2, 1, 0]));
    }
}
