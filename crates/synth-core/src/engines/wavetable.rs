//! Scan: a wavetable synth. Two oscillators scan one of six procedural banks of 32
//! single-cycle waves (Classic, Pulse, Sync, Formant, Harmonic, Fold), Osc 2 detuned,
//! offset in the table and optionally on its own bank, plus a sine sub, into a 24 dB
//! ladder low-pass. The banks are mipmapped (1024 harmonics at the top, D56) and built
//! once per process in a `static OnceLock` (D36), shared read-only by every part.
//!
//! Position moves only through the macro: presets route Env 1, an LFO or Velocity to it
//! in the matrix. Smooth crossfades neighbouring frames; Step plays the nearest one and
//! changes frame only when the phase wraps, so it's stepped but never clicks.

use crate::dsp::ladder::Ladder;
use crate::dsp::soft_limit;
use crate::dsp::wavetable::{analyse, level_mix, Spectrum, Wavetable, TOP};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// Frames in every bank.
pub const FRAMES: usize = 32;
pub const BANKS: &[&str] = &["Classic", "Pulse", "Sync", "Formant", "Harmonic", "Fold"];
const BANKS_2: &[&str] = &["Same", "Classic", "Pulse", "Sync", "Formant", "Harmonic", "Fold"];
const SCANS: &[&str] = &["Smooth", "Step"];
/// Samples per cycle for the banks drawn in the time domain (Sync, Fold): fine enough
/// that their own folded-back harmonics sit far below the tables' noise.
const DRAW: usize = 16_384;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
pub mod m {
    pub const BANK: usize = 0;
    pub const POSITION: usize = 1;
    pub const FRAMES: usize = 2;
    pub const MIX: usize = 3;
    pub const DETUNE: usize = 4;
    pub const OFFSET: usize = 5;
    pub const SUB: usize = 6;
    pub const CUTOFF: usize = 7;
    pub const RESO: usize = 8;
    pub const KEYTRACK: usize = 9;
    pub const VELCUT: usize = 10;
    pub const BANK2: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "wavetable",
    name: "Scan",
    blurb: "A wavetable synth: scan through built-in tables of waves, then a resonant filter",
    macros: &[
        MacroSpec::new("bank", "Bank", (0.0, 5.0, 0.0), "", MacroScale::Choice(BANKS)).with_blurb("Which table of 32 waves to scan"),
        MacroSpec::new("position", "Position", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Where in the table: the wave's shape. Route an envelope or LFO here to sweep it"),
        MacroSpec::new("frames", "Scan", (0.0, 1.0, 0.0), "", MacroScale::Choice(SCANS)).with_blurb("Smooth blends between waves; Step jumps from wave to wave"),
        MacroSpec::new("mix", "Osc 2", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("The balance from oscillator 1 alone to oscillator 2 alone"),
        MacroSpec::new("detune", "Detune", (0.0, 50.0, 7.0), "ct", MacroScale::Linear).with_blurb("Oscillator 2's tuning above oscillator 1"),
        MacroSpec::new("offset", "Offset", (-0.5, 0.5, 0.0), "", MacroScale::Linear).with_blurb("Oscillator 2 reads the table this far from Position"),
        MacroSpec::new("sub", "Sub", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("A sine an octave below"),
        MacroSpec::new("cutoff", "Cutoff", (20.0, 20_000.0, 12_000.0), "Hz", MacroScale::Log).with_blurb("The filter's cutoff, at C4"),
        MacroSpec::new("reso", "Reso", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("The filter's resonance"),
        MacroSpec::new("keytrack", "Keytrack", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much the cutoff follows the note: 100% is an octave per octave, from C4"),
        MacroSpec::new("velcut", "Vel cutoff", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Velocity to cutoff: harder notes open the filter, up to 3 octaves"),
        MacroSpec::new("bank2", "Bank 2", (0.0, 6.0, 0.0), "", MacroScale::Choice(BANKS_2)).with_blurb("Oscillator 2's own table, or the Same as oscillator 1"),
    ],
};

/// The six banks, built once per process.
pub struct Banks {
    pub banks: Vec<Wavetable>,
}

static TABLES: OnceLock<Banks> = OnceLock::new();
static BUILDS: AtomicUsize = AtomicUsize::new(0);

/// The shared banks, built by the first caller (off the audio thread: in `reset`).
pub fn banks() -> &'static Banks {
    TABLES.get_or_init(|| {
        BUILDS.fetch_add(1, Ordering::Relaxed);
        build_banks()
    })
}

/// Build all six banks afresh (the shared set is built once with this; tests time it).
#[doc(hidden)]
pub fn build_banks() -> Banks {
    Banks { banks: (0..BANKS.len()).map(|b| Wavetable::build(FRAMES, |f, out| bank_spectrum(b, f, out))).collect() }
}

/// How many times the banks have been built in this process (once): for tests.
#[doc(hidden)]
pub fn builds() -> usize {
    BUILDS.load(Ordering::Relaxed)
}

/// Frame `f`'s place in its bank, 0..1.
fn place(f: usize) -> f32 {
    f as f32 / (FRAMES - 1) as f32
}

/// The sine-series coefficient of harmonic `n` of the classic shapes.
pub(crate) fn sine_c(n: usize) -> f32 {
    if n == 1 { 1.0 } else { 0.0 }
}
pub(crate) fn triangle_c(n: usize) -> f32 {
    if n.is_multiple_of(2) {
        return 0.0;
    }
    let sign = if (n / 2).is_multiple_of(2) { 1.0 } else { -1.0 };
    sign * 8.0 / (PI * PI * (n * n) as f32)
}
pub(crate) fn square_c(n: usize) -> f32 {
    if n.is_multiple_of(2) { 0.0 } else { 4.0 / (PI * n as f32) }
}
pub(crate) fn saw_c(n: usize) -> f32 {
    let sign = if n % 2 == 1 { 1.0 } else { -1.0 };
    sign * 2.0 / (PI * n as f32)
}

/// The vowels' first two formants (Hz), A E I O U, placed against a 130 Hz reference.
pub(crate) const VOWELS: [(f32, f32); 5] = [(730.0, 1090.0), (530.0, 1840.0), (270.0, 2290.0), (570.0, 840.0), (300.0, 870.0)];
pub(crate) const FORMANT_REF: f32 = 130.0;

fn bank_spectrum(bank: usize, f: usize, out: &mut Spectrum) {
    let t = place(f);
    match bank {
        // Classic: sine → triangle → square → saw, the coefficients morphing
        0 => {
            let seg = (t * 3.0).min(2.999_9);
            let (i, u) = (seg as usize, seg.fract());
            let shapes: [fn(usize) -> f32; 4] = [sine_c, triangle_c, square_c, saw_c];
            for (n, o) in out.iter_mut().enumerate().skip(1) {
                o.1 = (1.0 - u) * shapes[i](n) + u * shapes[i + 1](n);
            }
            // the last frame is exactly a saw
            if f == FRAMES - 1 {
                for (n, o) in out.iter_mut().enumerate().skip(1) {
                    o.1 = saw_c(n);
                }
            }
        }
        // Pulse: the width narrows from 50 % to 3 % (a cosine series, centred)
        1 => {
            let w = 0.5 + (0.03 - 0.5) * t;
            for (n, o) in out.iter_mut().enumerate().skip(1) {
                o.0 = 2.0 / (PI * n as f32) * (PI * n as f32 * w).sin();
            }
        }
        // Sync: a saw hard-synced to the cycle, its ratio rising from 1 to 8
        2 => {
            let ratio = 1.0 + 7.0 * t;
            let x: Vec<f32> = (0..DRAW)
                .map(|i| {
                    let p = ratio * i as f32 / DRAW as f32;
                    2.0 * (p - p.floor()) - 1.0
                })
                .collect();
            analyse(&x, out);
        }
        // Formant: a saw under two vowel formants moving A, E, I, O, U
        3 => {
            let seg = (t * 4.0).min(3.999_9);
            let (i, u) = (seg as usize, seg.fract());
            let lerp = |a: f32, b: f32| a + (b - a) * u;
            let (f1, f2) = (lerp(VOWELS[i].0, VOWELS[i + 1].0) / FORMANT_REF, lerp(VOWELS[i].1, VOWELS[i + 1].1) / FORMANT_REF);
            for (n, o) in out.iter_mut().enumerate().skip(1) {
                let h = n as f32;
                let bump = |c: f32| {
                    let d = (h - c) / (0.3 * c + 1.0);
                    (-d * d).exp()
                };
                o.1 = saw_c(n) * (0.08 + bump(f1) + 0.7 * bump(f2));
            }
        }
        // Harmonic: one bright harmonic climbing from the 1st to the 32nd over a soft
        // fundamental (fractional steps crossfade two neighbours)
        4 => {
            let h = 1.0 + 31.0 * t;
            let (lo, u) = (h.floor() as usize, h.fract());
            out[1].1 += 0.5;
            out[lo].1 += 1.0 - u;
            if u > 0.0 && lo < 32 {
                out[lo + 1].1 += u;
            }
        }
        // Fold: a sine through a wavefolder whose gain rises from 1 to 8
        _ => {
            let gain = 1.0 + 7.0 * t;
            let x: Vec<f32> = (0..DRAW)
                .map(|i| {
                    let v = gain * (TAU * i as f32 / DRAW as f32).sin();
                    ((v - 1.0).rem_euclid(4.0) - 2.0).abs() - 1.0
                })
                .collect();
            analyse(&x, out);
        }
    }
    // no DC, nothing above the top
    out[0] = (0.0, 0.0);
    let _ = TOP;
}

#[derive(Clone, Copy, Debug, Default)]
struct Ramped {
    position: f32,
    offset: f32,
    mix: f32,
    sub: f32,
    /// log2 of the cutoff, keytrack and velocity included.
    cutoff: f32,
    reso: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    /// Osc 1, Osc 2 and the sub, in cycles.
    phase: [f32; 3],
    /// Each oscillator's frame in Step mode (changes at a phase wrap).
    step: [usize; 2],
    ladder: Ladder,
    last: Ramped,
    running: bool,
}

#[derive(Default)]
pub struct Scan {
    sample_rate: f32,
    tables: Option<&'static Banks>,
    voices: Vec<Voice>,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

fn targets(ctx: &VoiceCtx) -> Ramped {
    let key = (ctx.note - 60.0) / 12.0;
    Ramped {
        position: mac(ctx, m::POSITION),
        offset: mac(ctx, m::OFFSET),
        mix: mac(ctx, m::MIX),
        sub: mac(ctx, m::SUB),
        cutoff: mac(ctx, m::CUTOFF).log2() + mac(ctx, m::KEYTRACK) * key + 3.0 * mac(ctx, m::VELCUT) * ctx.velocity,
        reso: mac(ctx, m::RESO),
    }
}

/// The nearest frame to a position (Step).
fn nearest(position: f32) -> usize {
    (position.clamp(0.0, 1.0) * (FRAMES - 1) as f32).round() as usize
}

impl Scan {
    /// The shared tables this instance reads (for the sharing test).
    #[doc(hidden)]
    pub fn tables_ptr(&self) -> *const Banks {
        self.tables.map_or(std::ptr::null(), |t| t as *const Banks)
    }
}

impl Instrument for Scan {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tables = Some(banks());
        self.voices = vec![Voice::default(); SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let to = targets(ctx);
        let s = [nearest(to.position), nearest(to.position + to.offset)];
        self.voices[voice] = Voice { step: s, last: to, ..Voice::default() };
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        let Some(tables) = self.tables else { return };
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let v = &mut self.voices[voice];
        let to = targets(ctx);
        let from = if v.running { v.last } else { to };
        v.running = true;
        v.last = to;
        let bank1 = (mac(ctx, m::BANK).round() as usize).min(BANKS.len() - 1);
        let bank2 = match mac(ctx, m::BANK2).round() as usize {
            0 => bank1,
            b => (b - 1).min(BANKS.len() - 1),
        };
        let tabs = [&tables.banks[bank1], &tables.banks[bank2]];
        let step_mode = mac(ctx, m::FRAMES) >= 0.5;
        let hz1 = note_hz(ctx.note);
        let hz2 = note_hz(ctx.note + mac(ctx, m::DETUNE) / 100.0);
        let dt = [hz1 / sr, hz2 / sr, 0.5 * hz1 / sr];
        let limit = 0.45 * sr;
        let levels = [level_mix(hz1, limit), level_mix(hz2, limit)];
        let step = 1.0 / n as f32;
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let top_cut = (0.45 * sr).log2();

        for i in 0..n {
            let t = (i + 1) as f32 * step;
            let pos = lerp(from.position, to.position, t);
            let offset = lerp(from.offset, to.offset, t);
            let mut osc = [0.0; 2];
            for (o, out) in osc.iter_mut().enumerate() {
                let p = if o == 0 { pos } else { pos + offset };
                let ph = v.phase[o];
                let (k1, k2, w) = levels[o];
                let read = |frame: usize| {
                    let a = tabs[o].read(frame, k1, ph);
                    if w > 0.0 { a + (tabs[o].read(frame, k2, ph) - a) * w } else { a }
                };
                *out = if step_mode {
                    read(v.step[o])
                } else {
                    let fp = p.clamp(0.0, 1.0) * (FRAMES - 1) as f32;
                    let f0 = (fp as usize).min(FRAMES - 2);
                    let u = fp - f0 as f32;
                    let a = read(f0);
                    if u > 0.0 { a + (read(f0 + 1) - a) * u } else { a }
                };
                let next = ph + dt[o];
                if next >= 1.0 {
                    // a new cycle: Step may move to another frame now, without a click
                    v.step[o] = nearest(p);
                }
                v.phase[o] = next - next.floor();
            }
            let sub = (TAU * v.phase[2]).sin();
            v.phase[2] += dt[2];
            v.phase[2] -= v.phase[2].floor();
            let mix = lerp(from.mix, to.mix, t);
            let s = lerp(from.sub, to.sub, t);
            let x = ((1.0 - mix) * osc[0] + mix * osc[1] + s * sub) / (1.0 + 0.5 * s);
            let cut = lerp(from.cutoff, to.cutoff, t).clamp(3.3, top_cut).exp2();
            let y = v.ladder.tick(x, cut, lerp(from.reso, to.reso, t), sr);
            let out = 1.15 * soft_limit(y);
            l[i] = out;
            r[i] = out;
        }
    }
}
