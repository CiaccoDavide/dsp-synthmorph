//! "Bloom": a plucked string in front of a loud amp. Each voice is a waveguide string
//! (shared with Strand, [`crate::dsp::string`]) heard through a pickup comb at the pluck
//! position, an amp (Drive into `tanh`) and a speaker low-pass (Tone). The speaker's
//! sound travels back to the string through the air (Distance / 343 m/s), a band-pass on
//! the chosen harmonic, a DC blocker and a coupling gain, and is added into the string.
//!
//! **The harmonic.** With a fixed Harmonic H the loop delay is trimmed to the whole number
//! of periods of `H × f0` nearest the Distance delay, less the phase the comb, the
//! speaker and the DC blocker add there, so the loop is exactly in phase at that
//! harmonic. Auto leaves the delay alone and has no band-pass: the harmonic whose loop
//! phase lands nearest a whole cycle, weighted by how loud the loop is there, wins.
//!
//! **Gain is the threshold.** Each render call sets the coupling so the loop gain at the
//! bloom harmonic is exactly Feedback: `c = Gain · (1 − g_H) / (comb · amp · speaker ·
//! blocker)`, where `1 / (1 − g_H)` is the string's own resonant gain there and the
//! amp's gain is its describing-function gain at the bloom's target level.
//!
//! **It never runs away.** Three bounds, each enough alone ([`Bounds`] turns them off for
//! tests): the amp's `tanh`; an AGC on the amp's input (10 ms attack, 300 ms release)
//! that turns the coupling down as `(target / level)^6` above `0.7 × Bloom level`; and a
//! soft clip of what is fed into the string to ±2. The coupling is set for the held
//! string, so after key-up the muted string can't hold the loop up. Sway drifts the
//! loop delay (on a fixed harmonic by at most 0.15 of its cycle, so it wavers but holds).

use crate::dsp::string::{lowpass_delay, lowpass_gain, Comb, Tune, Waveguide};
use crate::dsp::svf::Svf;
use crate::dsp::{prewarp, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{PI, TAU};

/// The lowest note the string is sized for; lower notes (bent down) stop at it.
const LOWEST_NOTE: f32 = 24.0;
/// The longest Distance (m) and the speed of sound (m/s).
const MAX_DISTANCE: f32 = 10.0;
const SOUND: f32 = 343.0;
/// Sway at full drifts the loop delay this much either way.
const SWAY_DEPTH: f32 = 0.03;
/// Sway's random points are this far apart (s): about 0.3 Hz.
const SWAY_STEP: f32 = 1.6;
/// On a fixed harmonic Sway turns the loop at most this share of the harmonic's cycle.
const SWAY_TURN: f32 = 0.15;
/// The string's extra loss for higher harmonics, dB/s per Hz² (20 dB/s more at 630 Hz).
const LOSS: f32 = 5e-5;
/// The band-pass on the fixed harmonic: Q 6, as an SVF damping.
const BP_K: f32 = 1.0 / 6.0;
/// The DC blocker's corner (Hz).
const DC_HZ: f32 = 10.0;
/// The AGC's follower times (s) and how hard it pulls the coupling down above target.
const AGC_ATTACK: f32 = 0.010;
const AGC_RELEASE: f32 = 0.300;
/// The bloom settles at this × Bloom level at the amp's input (the pluck peaks near 1).
const TARGET: f32 = 0.7;
/// What is written into the string is soft-clipped to ± this.
const CLIP: f32 = 2.0;
/// The loop delay moves at most this many samples a sample (a jump of Distance glides).
const SLEW: f32 = 0.1;
/// The amp's drive range: `tanh(k x)`, k from 0.3 (clean) to 8 (thick).
const DRIVE_LO: f32 = 0.3;
const DRIVE_HI: f32 = 8.0;
/// The pick's low-pass at Pick 0 (Hz); Pick opens it 7 octaves.
const PICK_HZ: f32 = 300.0;
/// Harmonics Auto weighs.
const AUTO_MAX: usize = 8;
/// One period of the output in the scope.
const FIGURE: usize = 32;

pub const HARMONICS: &[&str] = &["Auto", "1", "2", "3", "4", "5", "6", "8"];
const HARMONIC_OF: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 8];

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const PICK: usize = 0;
    pub const POSITION: usize = 1;
    pub const SUSTAIN: usize = 2;
    pub const DRIVE: usize = 3;
    pub const TONE: usize = 4;
    pub const GAIN: usize = 5;
    pub const DISTANCE: usize = 6;
    pub const HARMONIC: usize = 7;
    pub const ONSET: usize = 8;
    pub const LEVEL: usize = 9;
    pub const SWAY: usize = 10;
    pub const MUTE: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "bloom",
    name: "Bloom",
    blurb: "A plucked string in front of a loud amp: held notes bloom into feedback on a harmonic",
    macros: &[
        MacroSpec::new("pick", "Pick", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How hard and bright the pluck is; harder notes are brighter still"),
        MacroSpec::new("position", "Position", (0.05, 0.5, 0.15), "", MacroScale::Linear).with_blurb("Where the string is plucked: near the bridge is thin, the middle is round"),
        MacroSpec::new("sustain", "Sustain", (0.5, 20.0, 4.0), "s", MacroScale::Log).with_blurb("How long the string rings on its own"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("How hard the amp is pushed: clean to thick"),
        MacroSpec::new("tone", "Tone", (500.0, 10_000.0, 3500.0), "Hz", MacroScale::Log).with_blurb("The speaker's brightness"),
        MacroSpec::new("gain", "Feedback", (0.0, 2.0, 1.3), "×", MacroScale::Linear).with_blurb("Loop gain at the bloom harmonic: above 1 the note blooms, higher blooms faster"),
        MacroSpec::new("distance", "Distance", (0.3, MAX_DISTANCE, 2.0), "m", MacroScale::Log).with_blurb("How far the string is from the amp; in Auto it picks the harmonic"),
        MacroSpec::new("harmonic", "Harmonic", (0.0, 7.0, 2.0), "", MacroScale::Choice(HARMONICS))
            .with_blurb("Which harmonic blooms; Auto lets the distance decide. A pluck Position of 1/H cancels harmonic H, so it can't bloom"),
        MacroSpec::new("onset", "Onset", (0.05, 5.0, 1.0), "s", MacroScale::Log).with_blurb("How long after the pluck the feedback comes in"),
        MacroSpec::new("level", "Bloom level", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How loud the feedback settles"),
        MacroSpec::new("sway", "Sway", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("The bloom wavers, as if the player moves"),
        MacroSpec::new("mute", "Mute", (0.01, 1.0, 0.1), "s", MacroScale::Log).with_blurb("How fast a released note and its feedback stop"),
    ],
};

/// The three bounds that keep the loop from running away. All on in the synth; a test
/// turns two off to show the third holds alone.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub tanh: bool,
    pub agc: bool,
    pub clip: bool,
}

impl Default for Bounds {
    fn default() -> Self {
        Self { tanh: true, agc: true, clip: true }
    }
}

/// The amp's `tanh` steepness at Drive 0..1.
pub fn drive_k(drive: f32) -> f32 {
    DRIVE_LO * (DRIVE_HI / DRIVE_LO).powf(drive.clamp(0.0, 1.0))
}

/// The amp: `tanh(k x)` with a make-up gain that puts an input of 0.5 out at 0.5.
#[inline]
pub fn amp(x: f32, k: f32) -> f32 {
    (k * x).tanh() * makeup(k)
}

fn makeup(k: f32) -> f32 {
    0.5 / (0.5 * k).tanh()
}

/// The amp's describing-function gain for a sine of amplitude `a`: its fundamental out
/// over `a` in (its small-signal gain as `a` goes to 0).
pub fn amp_gain(a: f32, k: f32) -> f32 {
    if a < 1e-6 {
        return k * makeup(k);
    }
    // b1 = (4/π) ∫₀^{π/2} f(a sin θ) sin θ dθ, by the midpoint rule
    const N: usize = 16;
    let mut sum = 0.0;
    for i in 0..N {
        let th = (i as f32 + 0.5) * (0.5 * PI / N as f32);
        let s = th.sin();
        sum += amp(a * s, k) * s;
    }
    (4.0 / PI) * (0.5 * PI / N as f32) * sum / a
}

/// The phase (rad) and magnitude of the pickup comb `1 − z^-d` at `w` rad/sample.
fn comb_at(d: f32, w: f32) -> (f32, f32) {
    let th = w * d;
    let (re, im) = (1.0 - th.cos(), th.sin());
    (im.atan2(re), (re * re + im * im).sqrt())
}

/// The phase (rad) and magnitude of the DC blocker `(1 − z^-1) / (1 − r z^-1)` at `w`.
fn blocker_at(r: f32, w: f32) -> (f32, f32) {
    let (c, s) = (w.cos(), w.sin());
    let (nr, ni) = (1.0 - c, s);
    let (dr, di) = (1.0 - r * c, r * s);
    let mag = ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt();
    (ni.atan2(nr) - di.atan2(dr), mag)
}

/// Wrap an angle into −π..π.
fn wrap(x: f32) -> f32 {
    x - TAU * (x / TAU).round()
}

/// A hash of a seed and an index, uniform in -1..1.
fn hash(seed: u32, i: u32) -> f32 {
    let mut x = seed ^ i.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

/// Sway's slow random drift at `t` seconds: smooth value noise in -1..1.
fn sway_at(seed: u32, t: f32) -> f32 {
    let x = t / SWAY_STEP;
    let i = x.floor();
    let f = x - i;
    let s = f * f * (3.0 - 2.0 * f);
    let (a, b) = (hash(seed, i as u32), hash(seed, i as u32 + 1));
    a + (b - a) * s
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

/// One render call's settings, ramped from the last call's.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    tune: Tune,
    /// The pickup comb's delay (samples).
    comb: f32,
    /// The loop delay the air and the trim ask for (samples).
    delay: f32,
    /// The coupling, with Onset and Mute in it.
    c: f32,
    drive: f32,
    tone: f32,
    /// The band-pass's prewarped gain (0: Auto, no band-pass).
    bp: f32,
    /// The AGC target, at the amp's input.
    target: f32,
}

#[derive(Clone, Debug)]
struct Voice {
    string: Waveguide,
    comb: Comb,
    /// The amp's output on its way back to the string.
    air: Vec<f32>,
    at: usize,
    /// The loop delay now (samples), slewed toward the asked one.
    delay: f32,
    /// The whole periods of the bloom harmonic in the trimmed delay (kept unless the
    /// Distance moves well past the next one, so a bend doesn't flip it).
    periods: f32,
    bp: Svf,
    tone_z: f32,
    dc_x: f32,
    dc_y: f32,
    /// The AGC's follower on the amp's input.
    env: f32,
    /// Samples since the pluck, and since key-up.
    age: u64,
    since: u64,
    released: bool,
    /// The loudest output in the last call (for `finished`).
    peak: f32,
    /// The bloom harmonic and how much of the coupling the AGC lets through (scope).
    harmonic: f32,
    open: f32,
    period: f32,
    last: Ramp,
    seed: u32,
    sway: u32,
    /// Test-only: a sine fed into the string in place of the loop (w, phase, level), and
    /// the loop's return, so a unit test can measure the open-loop gain.
    #[cfg(test)]
    probe: Option<(f32, f32, f32)>,
    #[cfg(test)]
    back: Vec<f32>,
}

pub struct Bloom {
    sample_rate: f32,
    voices: Vec<Voice>,
    burst: Vec<f32>,
    /// All on; tests turn them off one by one.
    pub bounds: Bounds,
}

impl Default for Bloom {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), burst: Vec::new(), bounds: Bounds::default() }
    }
}

/// This call's settings for voice `v`; `periods` is updated with the trim's hysteresis.
fn plan(sr: f32, v: &mut Voice, ctx: &VoiceCtx) -> Ramp {
    {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let note = ctx.note.max(LOWEST_NOTE);
        let hz = note_hz(note).min(0.45 * sr);
        let sustain = mac(m::SUSTAIN);
        let mute = mac(m::MUTE);
        let t60 = if v.released { mute.min(sustain) } else { sustain };
        let tune = Tune::new(hz, sr, t60, LOSS, 0.0);
        // the coupling is set for the held string: a muted one then can't hold the loop up
        let held = Tune::new(hz, sr, sustain, LOSS, 0.0);
        let w = tune.w;
        let comb = mac(m::POSITION) * TAU / w;
        let drive = drive_k(mac(m::DRIVE));
        let p = (-TAU * mac(m::TONE).min(0.45 * sr) / sr).exp();
        let r = 1.0 - TAU * DC_HZ / sr;
        let target = TARGET * mac(m::LEVEL).clamp(0.0, 1.0);
        let a_gain = amp_gain(target, drive);
        let gain = mac(m::GAIN).max(0.0);
        let t = v.age as f32 / sr;
        let sway = SWAY_DEPTH * mac(m::SWAY).clamp(0.0, 1.0) * sway_at(v.sway, t);
        let air = mac(m::DISTANCE) / SOUND * sr;
        // the loop's gain and phase at harmonic n, less its delay and coupling
        let at = |n: f32| {
            let wn = n * w;
            let (pc, gc) = comb_at(comb, wn);
            let (pd, gd) = blocker_at(r, wn);
            let lag = lowpass_delay(p, wn) * wn;
            let g = held.gain * lowpass_gain(held.pole, wn);
            (pc + pd - lag, gc, gd * lowpass_gain(p, wn) * a_gain / (1.0 - g).max(1e-6))
        };
        let choice = HARMONIC_OF[(mac(m::HARMONIC).round().max(0.0) as usize).min(HARMONIC_OF.len() - 1)];
        let (delay, c, bp, harmonic) = if choice == 0 {
            // Auto: no trim; the harmonic the loop favours most sets the coupling
            let mut best = (0.0f32, 0.0f32);
            for n in 1..=AUTO_MAX {
                let wn = n as f32 * w;
                if wn > 0.9 * PI {
                    break;
                }
                let (ph, gc, rest) = at(n as f32);
                let l = gc * rest * wrap(ph - wn * air).cos();
                if l > best.0 {
                    best = (l, n as f32);
                }
            }
            let c = if best.0 > 1e-9 { gain / best.0 } else { 0.0 };
            (air * (1.0 + sway), c, 0.0, best.1)
        } else {
            // the highest harmonic up to H that fits under Nyquist
            let mut h = choice as f32;
            while h > 1.0 && h * w > 0.9 * PI {
                h -= 1.0;
            }
            let wh = h * w;
            let (ph, gc, rest) = at(h);
            // in phase at harmonic h: delay = whole periods + the phase the rest adds
            let period = TAU / wh;
            let offset = wrap(ph) / wh;
            let want = (air - offset) / period;
            if (want - v.periods).abs() > 0.6 || v.periods < 1.0 {
                v.periods = want.round().max(1.0);
            }
            let mut delay = v.periods * period + offset;
            while delay < 2.0 {
                delay += period;
            }
            // a cancelled harmonic can't bloom: the comb's notch is not made up
            let c = gain / (gc.max(0.05) * rest);
            // Sway wavers the bloom but never turns the loop more than 0.15 of a cycle
            let drift = (sway * delay).clamp(-SWAY_TURN * period, SWAY_TURN * period);
            (delay + drift, c, prewarp((h * hz).min(0.45 * sr), sr), h)
        };
        // Onset fades the coupling in (raised cosine); key-up fades it out over Mute
        let onset = (t / mac(m::ONSET).max(1e-3)).min(1.0);
        let fade_in = 0.5 - 0.5 * (PI * onset).cos();
        let fade_out = if v.released { (1.0 - v.since as f32 / (mute * sr)).max(0.0) } else { 1.0 };
        v.harmonic = harmonic;
        v.period = TAU / w;
        let max_delay = (v.air.len() - 4) as f32;
        Ramp { tune, comb, delay: delay.clamp(1.0, max_delay), c: c * fade_in * fade_out, drive, tone: p, bp, target }
    }
}

impl Bloom {
    #[cfg(test)]
    fn probe(&mut self, voice: usize, w: f32, level: f32) {
        let v = &mut self.voices[voice];
        v.probe = Some((w, 0.0, level));
        v.back.clear();
    }
}

impl Instrument for Bloom {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let longest = (sample_rate / note_hz(LOWEST_NOTE)).ceil() as usize + 2;
        // the air for 10 m and Sway, plus a period of the lowest note for the trim
        let air = ((MAX_DISTANCE / SOUND * (1.0 + SWAY_DEPTH) * sample_rate) as usize + longest + 8).next_power_of_two();
        self.voices = (0..SLOTS)
            .map(|i| Voice {
                string: Waveguide::new(longest),
                comb: Comb::new(longest / 2 + 2),
                air: vec![0.0; air],
                at: 0,
                delay: 1.0,
                periods: 0.0,
                bp: Svf::default(),
                tone_z: 0.0,
                dc_x: 0.0,
                dc_y: 0.0,
                env: 0.0,
                age: 0,
                since: 0,
                released: false,
                peak: 0.0,
                harmonic: 0.0,
                open: 0.0,
                period: 1.0,
                last: Ramp::default(),
                seed: 0x2545_F491u32.wrapping_mul(i as u32 + 1),
                sway: 0,
                #[cfg(test)]
                probe: None,
                #[cfg(test)]
                back: Vec::with_capacity(1 << 20),
            })
            .collect();
        self.burst = vec![0.0; longest];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let v = &mut self.voices[voice];
        v.released = false;
        v.age = 0;
        v.since = 0;
        v.periods = 0.0;
        v.bp.reset();
        v.tone_z = 0.0;
        v.dc_x = 0.0;
        v.dc_y = 0.0;
        v.env = 0.0;
        v.peak = 1.0;
        v.open = 0.0;
        v.air.fill(0.0);
        v.at = 0;
        v.comb.clear();
        v.sway = (voice as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ (ctx.key as u32).wrapping_mul(0xC2B2_AE35);
        let ramp = plan(sr, v, ctx);
        v.delay = ramp.delay;
        v.last = ramp;

        // the burst: noise and a soft pulse, low-passed by the pick's hardness
        let (len, _) = ramp.tune.split();
        let n = len.min(self.burst.len());
        let pick = mac(m::PICK).clamp(0.0, 1.0);
        let hard = (pick - 0.35 * (1.0 - ctx.velocity)).clamp(0.0, 1.0);
        let width = (n / 3).max(2) as f32;
        let burst = &mut self.burst[..n];
        for (i, b) in burst.iter_mut().enumerate() {
            let pulse = if (i as f32) < width { 0.5 - 0.5 * (TAU * i as f32 / width).cos() } else { 0.0 };
            *b = (0.3 + 0.7 * hard) * noise(&mut v.seed) + (1.0 - hard) * 1.6 * pulse;
        }
        let cut = (PICK_HZ * (7.0 * hard).exp2()).max(2.0 * note_hz(ctx.note.max(LOWEST_NOTE)));
        if cut < 0.45 * sr {
            let c = (-TAU * cut / sr).exp();
            let mut z = 0.0;
            for _ in 0..2 {
                for b in burst.iter_mut() {
                    z = (1.0 - c) * *b + c * z;
                    *b = z;
                }
            }
        }
        let mean = burst.iter().sum::<f32>() / n.max(1) as f32;
        for b in burst.iter_mut() {
            *b -= mean;
        }
        // the comb's peak round one period sets the scale: a full pick peaks near 1
        let d = mac(m::POSITION) * n as f32;
        let (di, df) = (d.floor() as usize, d - d.floor());
        let mut top = 0.0f32;
        for i in 0..n {
            let a = burst[(i + 2 * n - di) % n];
            let b = burst[(i + 2 * n - di - 1) % n];
            top = top.max((burst[i] - (a + (b - a) * df)).abs());
        }
        let scale = if top > 1e-9 { (0.5 + 0.5 * pick) / top } else { 0.0 };
        for b in burst.iter_mut() {
            *b *= scale;
        }
        let quiet = (0..n).min_by(|&a, &b| burst[a].abs().total_cmp(&burst[b].abs())).unwrap_or(0);
        burst.rotate_left(quiet);
        v.string.pluck(burst, len);
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        v.released = true;
        v.since = 0;
    }

    fn finished(&self, voice: usize) -> bool {
        let v = &self.voices[voice];
        v.released && v.open <= 0.0 && v.peak < 1e-5
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let bounds = self.bounds;
        let v = &mut self.voices[voice];
        let to = plan(sr, v, ctx);
        let from = v.last;
        v.last = to;
        let att = 1.0 - (-1.0 / (AGC_ATTACK * sr)).exp();
        let rel = 1.0 - (-1.0 / (AGC_RELEASE * sr)).exp();
        let r_dc = 1.0 - TAU * DC_HZ / sr;
        let mask = v.air.len() - 1;
        let steady = from.tune.delay == to.tune.delay && from.tune.w == to.tune.w;
        let split = to.tune.split();
        let step = 1.0 / n as f32;
        let mut peak = 0.0f32;
        let mut open = 0.0f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let lerp = |x: f32, y: f32| x + (y - x) * t;
            let tune = from.tune.lerp(&to.tune, t);
            let (len, frac) = if steady { split } else { tune.split() };
            // the air: read the amp's output `delay` samples back
            let want = lerp(from.delay, to.delay);
            v.delay += (want - v.delay).clamp(-SLEW, SLEW);
            let d = v.delay;
            let (di, df) = (d as usize, d - d.floor());
            let x0 = v.air[(v.at + mask + 1 - di) & mask];
            let x1 = v.air[(v.at + mask - di) & mask];
            let mut back = x0 + (x1 - x0) * df;
            let bp = lerp(from.bp, to.bp);
            if bp > 0.0 {
                back = v.bp.tick_g(back, bp, BP_K).bp;
            }
            let y = back - v.dc_x + r_dc * v.dc_y;
            v.dc_x = back;
            v.dc_y = y;
            // the AGC: above target, the coupling falls as (target / level)^6
            let target = lerp(from.target, to.target);
            let agc = if !bounds.agc {
                1.0
            } else if v.env > target {
                let q = target / v.env;
                let q2 = q * q;
                q2 * q2 * q2
            } else {
                1.0
            };
            let c = lerp(from.c, to.c) * agc;
            open = open.max(c);
            let mut feed = c * y;
            if bounds.clip {
                feed = CLIP * (feed / CLIP).tanh();
            }
            #[cfg(test)]
            if let Some((w, ph, level)) = v.probe {
                v.back.push(feed);
                feed = level * ph.sin();
                let next = ph + w;
                v.probe = Some((w, next - TAU * (next / TAU).floor(), level));
            }
            v.string.excite(feed, len);
            let s = v.string.tick(len, frac, &tune);
            let h = v.comb.tick(s, lerp(from.comb, to.comb));
            let e = h.abs();
            v.env += (if e > v.env { att } else { rel }) * (e - v.env);
            let k = lerp(from.drive, to.drive);
            let x = if bounds.tanh { amp(h, k) } else { h * k * makeup(k) };
            let p = lerp(from.tone, to.tone);
            v.tone_z = (1.0 - p) * x + p * v.tone_z;
            let out = v.tone_z;
            v.air[v.at] = out;
            v.at = (v.at + 1) & mask;
            let out = soft_limit(out);
            peak = peak.max(out.abs());
            *a = out;
            *b = out;
        }
        v.string.settle();
        v.tone_z = crate::dsp::flush(v.tone_z);
        v.dc_y = crate::dsp::flush(v.dc_y);
        v.env = crate::dsp::flush(v.env);
        v.peak = peak;
        // the share of Feedback the AGC lets through, for the scope
        v.open = if to.c > 1e-12 { (open / to.c.max(1e-12)).min(1.0) } else { 0.0 };
        v.age += n as u64;
        if v.released {
            v.since += n as u64;
        }
    }

    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        // [the bloom harmonic, the feedback let through, then one period of the output]
        out[0] = v.harmonic;
        out[1] = v.open;
        let mask = v.air.len() - 1;
        let period = v.period.min((v.air.len() - 4) as f32);
        for k in 0..FIGURE {
            let back = period * (1.0 - k as f32 / FIGURE as f32);
            let i = back.round() as usize;
            out[2 + k] = v.air[(v.at + mask + 1 - i.max(1)) & mask];
        }
        2 + FIGURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::MACROS;

    fn ctx(note: f32, set: &[(usize, f32)]) -> VoiceCtx {
        let mut macros = [0.0f32; MACROS];
        for (i, spec) in INFO.macros.iter().enumerate() {
            macros[i] = spec.default_norm();
        }
        for &(i, v) in set {
            macros[i] = INFO.macros[i].unmap(v);
        }
        VoiceCtx { note, key: note as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: 48_000.0, sustain: false, soft: false }
    }

    /// The open loop's gain and phase (degrees) at harmonic `h` of note 45: a small sine
    /// fed into the string, against what the loop brings back.
    fn open_loop(h: usize, set: &[(usize, f32)]) -> (f32, f32) {
        let sr = 48_000.0;
        let mut e = Bloom::default();
        e.reset(sr, 256);
        let c = ctx(45.0, set);
        e.start(0, &c);
        // let the pluck die away first: silence the string, then probe
        let w = h as f32 * TAU * note_hz(45.0) / sr;
        e.voices[0].string.pluck(&[], 0);
        e.probe(0, w, 1e-3);
        let total = (8.0 * sr) as usize;
        let mut done = 0;
        while done < total {
            let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
            e.render(0, &c, &mut l, &mut r);
            done += 32;
        }
        let back = &e.voices[0].back;
        let n = (2.0 * sr) as usize;
        let start = back.len() - n;
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &x) in back[start..].iter().enumerate() {
            let ph = (w as f64) * (start + i) as f64;
            re += x as f64 * ph.sin();
            im += x as f64 * ph.cos();
        }
        let mag = 2.0 * (re * re + im * im).sqrt() / n as f64 / 1e-3;
        (mag as f32, im.atan2(re).to_degrees() as f32)
    }

    #[test]
    fn the_coupling_gives_the_loop_gain_feedback_asks_for() {
        for h in [1usize, 2, 3] {
            let choice = HARMONIC_OF.iter().position(|&x| x == h).unwrap() as f32;
            let (g, ph) = open_loop(h, &[(m::HARMONIC, choice), (m::GAIN, 1.5), (m::DRIVE, 0.0), (m::ONSET, 0.05), (m::SWAY, 0.0), (m::LEVEL, 1.0)]);
            assert!((g - 1.5).abs() < 0.075 && ph.abs() < 20.0, "harmonic {h}: gain {g:.3}, phase {ph:.1}°");
        }
    }
}
