//! "Grain": granular synthesis. Each voice lays up to 24 short, windowed grains over
//! each other, read from one of eight built-in sources (`granular_tables`) that change
//! along their length, so Position picks a timbre and Scan moves through it.
//!
//! - **Cloud** (the classic mode): a scheduler starts a grain every 1 / Density seconds,
//!   moved by Scatter. Each grain reads the source at the note's pitch from its own
//!   position (Position + Scan + Spray, kept so the grain doesn't run off the end), at its own pitch (Jitter, Octaves), direction
//!   (Reverse) and pan (Spread). A grain's start is nudged by under one base period so
//!   it lines up with a running phase: with Spray and Jitter at 0, overlapping grains add
//!   up to a clean tone instead of comb-filtering.
//! - **Synchronous**: a grain starts on every cycle of the note, so the note's pitch
//!   comes from the grains' repetition, and each grain reads the source at the base pitch
//!   moved by Formant: the source's spectrum becomes a formant over the note (the buzzy,
//!   vocal sound of pitch-synchronous granular synthesis). Short grains smooth it.
//!
//! The sum is divided by the expected overlap (coherent when the grains line up, in
//! power when they don't), then a DC blocker and `soft_limit`. A xorshift per voice, seeded from the slot
//! and the note, makes every render repeatable. The part brings the amp envelope,
//! velocity, level, pan and pitch (D6).

use super::granular_tables::{self as src, Tables};
use crate::dsp::{flush, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::FRAC_PI_2;
use std::sync::OnceLock;

/// Grains per voice.
pub const GRAINS: usize = 24;
pub const WINDOWS: &[&str] = &["Smooth", "Gauss", "Flat", "Perc", "Swell"];
pub const MODES: &[&str] = &["Cloud", "Synchronous"];
const SYNCHRONOUS: usize = 1;
/// Points in each window table (plus one for interpolation).
const WINDOW_POINTS: usize = 256;
/// The quietest the sum is ever turned up (sparse grains with gaps between them).
const MIN_DIVISOR: f32 = 0.7;
const IN: f32 = 1.8;
const OUT: f32 = 0.49;
const DC_HZ: f32 = 20.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const SOURCE: usize = 0;
    pub const POSITION: usize = 1;
    pub const SCAN: usize = 2;
    pub const SIZE: usize = 3;
    pub const DENSITY: usize = 4;
    pub const SCATTER: usize = 5;
    pub const SPRAY: usize = 6;
    pub const JITTER: usize = 7;
    pub const OCTAVES: usize = 8;
    pub const WINDOW: usize = 9;
    pub const REVERSE: usize = 10;
    pub const SPREAD: usize = 11;
    pub const MODE: usize = 12;
    pub const FORMANT: usize = 13;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "granular",
    name: "Grain",
    blurb: "Granular synthesis: clouds of tiny pitched grains read from built-in evolving sounds",
    macros: &[
        MacroSpec::new("source", "Source", (0.0, 7.0, 0.0), "", MacroScale::Choice(src::NAMES)).with_blurb("Which built-in sound the grains are read from"),
        MacroSpec::new("position", "Position", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Where in the source the grains start: picks the timbre"),
        MacroSpec::new("scan", "Scan", (-1.0, 1.0, 0.0), "/s", MacroScale::Linear).with_blurb("Moves Position while the note is held, in source lengths a second; it wraps"),
        MacroSpec::new("size", "Size", (0.005, 0.5, 0.08), "s", MacroScale::Log).with_blurb("How long each grain lasts"),
        MacroSpec::new("density", "Density", (1.0, 200.0, 30.0), "Hz", MacroScale::Log).with_blurb("Grains started a second (Cloud)"),
        MacroSpec::new("scatter", "Scatter", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Random timing between grains: even to irregular"),
        MacroSpec::new("spray", "Spray", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("A random position for each grain, up to half the source"),
        MacroSpec::new("jitter", "Jitter", (0.0, 100.0, 0.0), "ct", MacroScale::Linear).with_blurb("A random pitch for each grain"),
        MacroSpec::new("octaves", "Octaves", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("The chance that a grain plays an octave up or down"),
        MacroSpec::new("window", "Window", (0.0, 4.0, 0.0), "", MacroScale::Choice(WINDOWS)).with_blurb("The grain's shape: Hann, Gaussian, flat-top, fast attack or fast release"),
        MacroSpec::new("reverse", "Reverse", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("The chance that a grain plays backwards"),
        MacroSpec::new("spread", "Spread", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("A random pan for each grain: mono to wide"),
        MacroSpec::new("mode", "Mode", (0.0, 1.0, 0.0), "", MacroScale::Choice(MODES)).with_blurb("Cloud: grains at Density. Synchronous: a grain every cycle of the note, the source as a formant"),
        MacroSpec::new("formant", "Formant", (-24.0, 24.0, 0.0), "st", MacroScale::Linear).with_blurb("Synchronous: shifts the grains' content, so the formant moves while the pitch stays"),
    ],
};

/// The five window shapes, and each one's mean and mean square.
struct Windows {
    table: [[f32; WINDOW_POINTS + 1]; 5],
    mean: [f32; 5],
    mean_sq: [f32; 5],
}

fn windows() -> &'static Windows {
    static W: OnceLock<Windows> = OnceLock::new();
    W.get_or_init(|| {
        let mut table = [[0.0f32; WINDOW_POINTS + 1]; 5];
        let hann = |x: f32| 0.5 - 0.5 * (std::f32::consts::TAU * x).cos();
        #[allow(clippy::needless_range_loop)] // `i` is also the window's x
        for i in 0..=WINDOW_POINTS {
            let x = i as f32 / WINDOW_POINTS as f32;
            // Gaussian (sigma 0.15), lowered and rescaled so it ends at 0
            let g = |x: f32| (-0.5 * ((x - 0.5) / 0.15).powi(2)).exp();
            let gauss = (g(x) - g(0.0)) / (1.0 - g(0.0));
            // flat-top: Hann ramps over the first and last quarter
            let flat = if x < 0.25 { hann(2.0 * x) } else if x > 0.75 { hann(2.0 * x - 1.0) } else { 1.0 };
            // fast attack (5 %), then a smooth fall to 0
            let perc = if x < 0.05 { hann(x / 0.1) } else { (1.0 - (x - 0.05) / 0.95).powi(2) };
            let swell = {
                let y = 1.0 - x;
                if y < 0.05 { hann(y / 0.1) } else { (1.0 - (y - 0.05) / 0.95).powi(2) }
            };
            for (s, v) in [hann(x), gauss, flat, perc, swell].into_iter().enumerate() {
                table[s][i] = v;
            }
        }
        let mut mean = [0.0; 5];
        let mut mean_sq = [0.0; 5];
        for s in 0..5 {
            mean[s] = table[s][..WINDOW_POINTS].iter().sum::<f32>() / WINDOW_POINTS as f32;
            mean_sq[s] = table[s][..WINDOW_POINTS].iter().map(|v| v * v).sum::<f32>() / WINDOW_POINTS as f32;
        }
        Windows { table, mean, mean_sq }
    })
}

#[derive(Clone, Copy, Debug, Default)]
struct Grain {
    active: bool,
    /// Periodic reading: `pos` is where in the source's timbre the grain is (frames,
    /// moving at real time) and `phase` where in the waveform (cycles of the base pitch,
    /// moving at the note's pitch). Classic reading: `pos` is the read position.
    periodic: bool,
    pos: f64,
    phase: f64,
    /// The read speed against the voice's base speed (Jitter and Octaves), signed by
    /// direction.
    mul: f32,
    /// Samples since the grain began (fractional: grains start between samples) and its
    /// length.
    age: f32,
    len: f32,
    /// The mip level for this render call.
    lvl: usize,
    /// Window points a sample of age.
    wscale: f32,
    gain_l: f32,
    gain_r: f32,
}

#[derive(Clone, Debug, Default)]
struct Voice {
    rng: u64,
    /// The note's running phase (cycles), which grains line up with.
    phase: f64,
    /// Samples to the next nominal grain time and to the next actual start (Cloud).
    nominal: f64,
    onset: f64,
    /// Scan's travel so far (source lengths).
    travel: f64,
    /// The base read speed (frames a sample) at the end of the last call.
    speed: f32,
    divisor: f32,
    /// The most grains sounding at once since the note began (for the cap's test).
    peak_grains: usize,
    /// The DC blockers' last input and output, left and right: grains repeated at the
    /// note's rate (Synchronous) carry each grain's own small offset.
    dc: [(f32, f32); 2],
}

impl Voice {
    fn random(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        (x >> 40) as f32 / (1u64 << 24) as f32
    }
}

pub struct Grainer {
    sample_rate: f32,
    tables: &'static Tables,
    voices: Vec<Voice>,
    grains: Vec<Grain>,
}

impl Default for Grainer {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, tables: src::tables(), voices: Vec::new(), grains: Vec::new() }
    }
}

fn choice(ctx: &VoiceCtx, i: usize, n: usize) -> usize {
    (INFO.macros[i].map(ctx.macros[i]).round().max(0.0) as usize).min(n - 1)
}

/// `x` brought back into 0..`n`, for an `x` at most one `n` outside it (cheaper than
/// `rem_euclid` in the grain loop).
#[inline]
fn wrap(x: f64, n: f64) -> f64 {
    if x >= n {
        x - n
    } else if x < 0.0 {
        x + n
    } else {
        x
    }
}

/// The mip level for reading at `speed` frames a sample.
#[inline]
fn level(speed: f32) -> usize {
    if speed <= 1.0 { 0 } else { (speed.log2().ceil() as usize).min(src::LEVELS - 1) }
}

/// The settings of one render call.
struct Params {
    mode: usize,
    source: usize,
    window: usize,
    position: f32,
    size: f32,
    density: f32,
    scatter: f32,
    spray: f32,
    jitter: f32,
    octaves: f32,
    reverse: f32,
    spread: f32,
    formant: f32,
}

impl Params {
    fn new(ctx: &VoiceCtx) -> Self {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        Self {
            mode: choice(ctx, m::MODE, MODES.len()),
            source: choice(ctx, m::SOURCE, src::SOURCES),
            window: choice(ctx, m::WINDOW, WINDOWS.len()),
            position: mac(m::POSITION),
            size: mac(m::SIZE),
            density: mac(m::DENSITY),
            scatter: mac(m::SCATTER),
            spray: mac(m::SPRAY),
            jitter: mac(m::JITTER),
            octaves: mac(m::OCTAVES),
            reverse: mac(m::REVERSE),
            spread: mac(m::SPREAD),
            formant: (mac(m::FORMANT) / 12.0).exp2(),
        }
    }
}

impl Grainer {
    /// The base read speed for a note: the source's base pitch read at the note's pitch.
    fn speed(&self, note: f32) -> f32 {
        note_hz(note) / src::BASE_HZ * src::TABLE_RATE / self.sample_rate
    }

    /// The divisor for the expected overlap: `n` grains on average, lined up or not.
    fn divisor(p: &Params, n: f32) -> f32 {
        let w = windows();
        let n = n.min(GRAINS as f32);
        let coherent = n * w.mean[p.window];
        let power = (n * w.mean_sq[p.window]).sqrt();
        // anything that breaks the grains' alignment makes them add in power; synchronous
        // grains are copies a period apart, and unpitched sources never line up
        let loose = if p.mode == SYNCHRONOUS || !src::PERIODIC[p.source] {
            1.0
        } else {
            (p.spray + p.jitter / 20.0 + p.octaves * 2.0 + p.reverse * 2.0).min(1.0)
        };
        (coherent.max(1e-6).powf(1.0 - loose) * power.max(1e-6).powf(loose)).max(MIN_DIVISOR)
    }
}

impl Instrument for Grainer {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.tables = src::tables();
        windows();
        self.voices = vec![Voice::default(); SLOTS];
        self.grains = vec![Grain::default(); SLOTS * GRAINS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let speed = self.speed(ctx.note);
        let p = Params::new(ctx);
        let n = if p.mode == SYNCHRONOUS { note_hz(ctx.note) * p.size } else { p.density * p.size };
        let v = &mut self.voices[voice];
        *v = Voice {
            rng: 0x9E37_79B9_7F4A_7C15 ^ ((voice as u64 + 1) << 32) ^ (u64::from(ctx.key) << 8) ^ 1,
            speed,
            divisor: Self::divisor(&p, n),
            ..Voice::default()
        };
        for g in &mut self.grains[voice * GRAINS..(voice + 1) * GRAINS] {
            g.active = false;
        }
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let p = Params::new(ctx);
        let scan = INFO.macros[m::SCAN].map(ctx.macros[m::SCAN]);
        let hz = note_hz(ctx.note);
        let to_speed = self.speed(ctx.note);
        let tables = self.tables;
        let win = &windows().table[p.window];
        let sync = p.mode == SYNCHRONOUS;
        // a synchronous grain lasts at most as many periods as there are grains, so none
        // is ever skipped and the pulse train stays even
        let size = if sync { p.size.min((GRAINS as f32 - 1.0) / hz) } else { p.size };
        let len = (size * sr).max(2.0);
        let n = if sync { hz * size } else { (p.density * size).min(GRAINS as f32 - 1.0) };
        let to_div = Self::divisor(&p, n);
        // never more grains a second than the cap can hold at this size: a full cloud
        // stays evenly spread instead of starting in bursts and skipping the rest
        let interval = f64::from((sr / p.density).max(len / (GRAINS as f32 - 1.0)));
        let v = &mut self.voices[voice];
        let grains = &mut self.grains[voice * GRAINS..(voice + 1) * GRAINS];
        let (from_speed, from_div) = (v.speed, v.divisor);
        v.speed = to_speed;
        v.divisor = to_div;
        let step = 1.0 / l.len().max(1) as f32;
        // each grain's mip level for this call, from its fastest speed
        let top_speed = from_speed.max(to_speed);
        let travel_step = f64::from(scan) / f64::from(sr);
        let dc = (-std::f32::consts::TAU * DC_HZ / sr).exp();
        // the source's own time, in frames a sample, and the synchronous read speed
        let real = src::TABLE_RATE / sr;
        let formant = p.formant * real;
        let grain_level = |g: &Grain| {
            if g.periodic || !sync { level(top_speed * g.mul.abs()) } else { level((formant * g.mul).abs()) }
        };
        for g in grains.iter_mut().filter(|g| g.active) {
            g.lvl = grain_level(g);
        }
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let speed = from_speed + (to_speed - from_speed) * t;
            let div = from_div + (to_div - from_div) * t;
            // the note's running phase
            let dphase = f64::from(speed) / src::PERIOD;
            v.phase += dphase;
            let wrapped = v.phase >= 1.0;
            v.phase -= v.phase.floor();
            v.travel = (v.travel + travel_step).rem_euclid(1.0);
            // start the grains due at this sample: `x` samples ago
            let mut due = [0.0f32; 4];
            let mut count = 0;
            if sync {
                // a grain on every cycle of the note; the first at once
                if wrapped || v.onset == 0.0 {
                    due[0] = if wrapped { (v.phase / dphase) as f32 } else { 0.0 };
                    count = 1;
                    v.onset = -1.0;
                }
            } else {
                while v.onset <= 0.0 && count < due.len() {
                    due[count] = (-v.onset) as f32;
                    count += 1;
                    v.nominal += interval;
                    let scatter = (v.random() - 0.5) * p.scatter;
                    v.onset = v.nominal + f64::from(scatter) * interval;
                }
                if v.onset <= 0.0 {
                    // more were due than a sample can start: catch up without them
                    v.nominal = v.nominal.max(0.0) + interval;
                    v.onset = v.nominal;
                }
                v.nominal -= 1.0;
                v.onset -= 1.0;
            }
            for &x in &due[..count] {
                let Some(g) = grains.iter_mut().find(|g| !g.active) else { continue };
                let reverse = v.random() < p.reverse;
                let octave = v.random();
                let mut mul = (p.jitter * (2.0 * v.random() - 1.0) / 1200.0).exp2();
                if octave < 0.5 * p.octaves {
                    mul *= 2.0;
                } else if octave < p.octaves {
                    mul *= 0.5;
                }
                let spray = (v.random() - 0.5) * 0.5 * p.spray;
                let pan = 0.5 + p.spread * (v.random() - 0.5);
                let dir = if reverse { -1.0 } else { 1.0 };
                let periodic = !sync && src::PERIODIC[p.source];
                // how far the grain moves through the source: at real time when periodic,
                // at its read speed when classic
                let travel = if periodic { real } else { (if sync { formant } else { speed }) * mul };
                // where the grain starts, kept so it reaches the end of the source (or,
                // backwards, its start) without wrapping round to the other end
                let frames = src::FRAMES as f64;
                let reach = (f64::from(travel * len) + 2.0 * src::PERIOD).min(frames);
                let raw = f64::from(p.position + spray) + v.travel;
                let start = if (0.0..=1.0).contains(&raw) { raw } else { raw.rem_euclid(1.0) } * frames;
                let start = if reverse { start.max(reach) } else { start.min(frames - reach) };
                // a synchronous grain is centred on one of the source's periods starting
                // (its pulse), so each grain holds one formant response
                let start = if sync && src::PERIODIC[p.source] {
                    let centre = (start / src::PERIOD).round() * src::PERIOD;
                    (centre - 0.5 * f64::from(travel * len) * f64::from(dir)).rem_euclid(frames)
                } else {
                    start
                };
                let ago = f64::from(x * dir);
                let g = {
                    *g = Grain {
                    active: true,
                    periodic,
                    pos: (start + ago * f64::from(travel)).rem_euclid(frames),
                    // a periodic grain starts on the note's phase: lined up with the others
                    phase: (v.phase - f64::from(x) * dphase + ago * dphase * f64::from(mul)).rem_euclid(1.0),
                    mul: mul * dir,
                    age: x,
                    len,
                    gain_l: std::f32::consts::SQRT_2 * (pan * FRAC_PI_2).cos(),
                    gain_r: std::f32::consts::SQRT_2 * (pan * FRAC_PI_2).sin(),
                    lvl: 0,
                    wscale: WINDOW_POINTS as f32 / len,
                };
                    g
                };
                g.lvl = grain_level(g);
            }
            // the grains
            let (mut out_l, mut out_r) = (0.0f32, 0.0f32);
            let mut sounding = 0;
            let frames = src::FRAMES as f64;
            for g in grains.iter_mut().filter(|g| g.active) {
                if g.age >= g.len {
                    g.active = false;
                    continue;
                }
                sounding += 1;
                let s = if g.periodic {
                    // the waveform at this phase in the period at `pos` and the next,
                    // crossfaded by how far `pos` is between them. Counting periods from
                    // `pos` less the phase keeps the read point continuous when the phase
                    // wraps
                    let k = g.pos * (1.0 / src::PERIOD) - g.phase;
                    let (whole, f) = (k.floor(), (k - k.floor()) as f32);
                    // `whole` is at least -1, so one period below zero at most
                    let i0 = wrap((whole + g.phase) * src::PERIOD, frames);
                    let (a0, a1) = (tables.read(p.source, g.lvl, i0), tables.read(p.source, g.lvl, i0 + src::PERIOD));
                    g.pos = wrap(g.pos + f64::from(real * g.mul.signum()), frames);
                    g.phase = wrap(g.phase + f64::from(speed * g.mul) / src::PERIOD, 1.0);
                    a0 + (a1 - a0) * f
                } else {
                    let rate = (if sync { formant } else { speed }) * g.mul;
                    let s = tables.read(p.source, g.lvl, g.pos);
                    g.pos = wrap(g.pos + f64::from(rate), frames);
                    s
                };
                let wx = g.age * g.wscale;
                let wi = (wx as usize).min(WINDOW_POINTS - 1);
                let w = win[wi] + (win[wi + 1] - win[wi]) * (wx - wi as f32);
                let y = s * w;
                out_l += y * g.gain_l;
                out_r += y * g.gain_r;
                g.age += 1.0;
            }
            v.peak_grains = v.peak_grains.max(sounding);
            let g = IN / div;
            let block = |x: f32, s: &mut (f32, f32)| {
                let y = x - s.0 + dc * s.1;
                *s = (x, flush(y));
                y
            };
            let (yl, yr) = (block(out_l * g, &mut v.dc[0]), block(out_r * g, &mut v.dc[1]));
            *a = OUT * soft_limit(yl);
            *b = OUT * soft_limit(yr);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::MACROS;

    fn ctx(note: f32, set: &[(usize, f32)]) -> VoiceCtx {
        let mut macros = [0.0f32; MACROS];
        for (i, spec) in INFO.macros.iter().enumerate() {
            macros[i] = spec.unmap(spec.default);
        }
        for &(i, v) in set {
            macros[i] = INFO.macros[i].unmap(v);
        }
        VoiceCtx { note, key: note as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: 48_000.0, sustain: false, soft: false }
    }

    #[test]
    fn no_more_than_24_grains_ever_sound_in_a_voice() {
        let mut e = Grainer::default();
        e.reset(48_000.0, 256);
        let c = ctx(60.0, &[(m::DENSITY, 200.0), (m::SIZE, 0.5)]);
        e.start(0, &c);
        let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
        for _ in 0..400 {
            e.render(0, &c, &mut l, &mut r);
        }
        assert_eq!(e.voices[0].peak_grains, GRAINS, "the cloud should fill up, and no further");
    }

    #[test]
    fn every_window_starts_and_ends_at_zero() {
        let w = windows();
        for (s, t) in w.table.iter().enumerate() {
            assert!(t[0].abs() < 1e-6 && t[WINDOW_POINTS].abs() < 1e-6, "{}: {} .. {}", WINDOWS[s], t[0], t[WINDOW_POINTS]);
            assert!(t.iter().cloned().fold(0.0, f32::max) > 0.99, "{} never reaches 1", WINDOWS[s]);
        }
    }
}
