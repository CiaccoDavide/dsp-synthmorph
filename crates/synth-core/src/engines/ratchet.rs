//! "Ratchet": pitch becomes rhythm. Each note is a stream of short, pitched ticks whose
//! rate is the note's frequency divided down by Divide octaves, so pitch and tempo are
//! one thing at two speeds: a held chord ticks as a polyrhythm (a fifth three against
//! two), and at Divide 0 the ticks fuse back into a tone at the note's pitch, the accent
//! pattern turning into sub-harmonics.
//!
//! Per voice a tick phase counts ticks (f64, in ticks since the stream's origin); tick i
//! fires where the phase crosses i + its offset (Swing on odd ticks, Humanize's seeded
//! jitter), at its exact fractional sample: a two-sample raised-cosine impulse split
//! between the two samples around it. Step i is accented by the Euclidean pattern
//! (Hits over Steps, after Rotate); the other ticks play at 1 − Rests. Each tick excites
//! two-pole resonators (one a channel, so Width can throw ticks left and right) tuned to
//! the note + Grain pitch and ringing for Ring, then a one-pole low-pass (Tone).
//!
//! Lock Shared counts every voice's ticks from one origin on the part clock, set when a
//! note starts with no other key held, so the streams line up; a note joining a running
//! grid also ticks on its own note-on, and skips a grid tick less than half a period
//! later. Snap pulls each note's rate toward the nearest simple ratio (up to 8/7) of the
//! lowest held note's. The held keys are cross-voice state: written in `start`,
//! `release` and `begin_chunk` (D35), only read while voices render.

use crate::dsp::{flush, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_4, PI, SQRT_2, TAU};

pub const LOCKS: &[&str] = &["Free", "Shared"];
pub const GRAINS: &[&str] = &["Click", "Noise", "Chirp"];

/// Humanize moves a tick by up to this share of its period, and lowers it by up to 6 dB.
const JITTER: f64 = 0.1;
const HUMAN_DB: f32 = 6.0;
/// The Noise grain's burst length (s) and gain (its energy near a click's).
const NOISE_LEN: f32 = 0.001;
const NOISE_GAIN: f32 = 0.6;
/// Chirp: the resonator starts this many semitones high and falls with this time
/// constant (s), so it lands within a tenth of a semitone in about 8 ms ...
const CHIRP_ST: f32 = 24.0;
const CHIRP_TAU: f32 = 0.0015;
/// ... and the sweep is computed until it is this close (st).
const CHIRP_END: f32 = 0.02;
/// The resonators stay below this share of the sample rate.
const TOP: f32 = 0.45;
const LEVEL: f32 = 0.5;
/// How fast a tick's light fades on the backdrop (s).
const FLASH: f32 = 0.12;
/// Wheels the backdrop shows.
pub const WHEELS: usize = 12;

/// Every ratio p / q (p, q ≤ 8) within one octave, as log2: Snap's targets.
const RATIOS: [(u8, u8); 12] = [(1, 1), (8, 7), (7, 6), (6, 5), (5, 4), (4, 3), (7, 5), (3, 2), (8, 5), (5, 3), (7, 4), (2, 1)];

/// Macro indices, in spec order.
mod m {
    pub const DIVIDE: usize = 0;
    pub const SNAP: usize = 1;
    pub const LOCK: usize = 2;
    pub const STEPS: usize = 3;
    pub const HITS: usize = 4;
    pub const ROTATE: usize = 5;
    pub const RESTS: usize = 6;
    pub const SWING: usize = 7;
    pub const HUMANIZE: usize = 8;
    pub const GRAIN: usize = 9;
    pub const GPITCH: usize = 10;
    pub const RING: usize = 11;
    pub const TONE: usize = 12;
    pub const WIDTH: usize = 13;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "ratchet",
    name: "Ratchet",
    blurb: "Pitch becomes rhythm: each note ticks at its own rate, and chords become polyrhythms",
    macros: &[
        MacroSpec::new("divide", "Divide", (0.0, 10.0, 6.0), "oct", MacroScale::Linear).with_blurb("How many octaves below the note the ticks run: 0 is a tone, 6 is a rhythm"),
        MacroSpec::new("snap", "Snap", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Pulls each note's rate to a pure ratio of the lowest note, so the polyrhythm stops drifting"),
        MacroSpec::new("lock", "Lock", (0.0, 1.0, 1.0), "", MacroScale::Choice(LOCKS)).with_blurb("Shared: every note's ticks count from the same downbeat. Free: each from its own note-on"),
        MacroSpec::new("steps", "Steps", (1.0, 16.0, 8.0), "", MacroScale::Int).with_blurb("The length of the accent pattern"),
        MacroSpec::new("hits", "Hits", (1.0, 16.0, 5.0), "", MacroScale::Int).with_blurb("How many accents are spread evenly over the steps"),
        MacroSpec::new("rotate", "Rotate", (0.0, 15.0, 0.0), "", MacroScale::Int).with_blurb("Shifts where the pattern starts"),
        MacroSpec::new("rests", "Rests", (0.0, 1.0, 1.0), "%", MacroScale::Linear).with_blurb("How quiet the unaccented ticks are: 100% leaves them silent"),
        MacroSpec::new("swing", "Swing", (0.0, 0.5, 0.0), "%", MacroScale::Linear).with_blurb("Delays every other tick"),
        MacroSpec::new("humanize", "Humanize", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Random timing and level for each tick"),
        MacroSpec::new("grain", "Grain", (0.0, 2.0, 0.0), "", MacroScale::Choice(GRAINS)).with_blurb("What each tick is made of: a click, a burst of noise, or a falling chirp"),
        MacroSpec::new("gpitch", "Grain pitch", (-24.0, 24.0, 0.0), "st", MacroScale::Linear).with_blurb("The pitch each tick rings at, relative to the note"),
        MacroSpec::new("ring", "Ring", (0.001, 1.0, 0.06), "s", MacroScale::Log).with_blurb("How long each tick rings: dry clicks to bell-like pings"),
        MacroSpec::new("tone", "Tone", (200.0, 16000.0, 8000.0), "Hz", MacroScale::Log).with_blurb("A low-pass on the ticks"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("Throws alternate ticks left and right"),
    ],
};

/// True when step `j` (0..steps) of the Euclidean pattern of `hits` over `steps` is an
/// accent (Bresenham's form: the steps where ⌊j·hits / steps⌋ moves on).
pub fn is_hit(j: i64, hits: i64, steps: i64) -> bool {
    let steps = steps.max(1);
    let hits = hits.clamp(0, steps);
    let j = j.rem_euclid(steps);
    (j * hits).div_euclid(steps) != ((j - 1) * hits).div_euclid(steps)
}

/// `x` octaves above the lowest note, snapped to the nearest ratio of [`RATIOS`] (in log2).
pub fn snap_octaves(x: f32) -> f32 {
    let o = x.floor();
    let fr = x - o;
    let mut best = 0.0f32;
    let mut err = f32::MAX;
    for &(p, q) in &RATIOS {
        let r = (p as f32 / q as f32).log2();
        if (r - fr).abs() < err {
            err = (r - fr).abs();
            best = r;
        }
    }
    o + best
}

/// A seeded hash of tick `i`: two uniforms in [0, 1).
fn hash(seed: u64, i: i64) -> (f32, f32) {
    let mut z = seed ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f32 / (1u64 << 24) as f32, ((z >> 16) & 0xFF_FFFF) as f32 / (1u64 << 24) as f32)
}

#[derive(Clone, Copy, Default)]
struct Voice {
    /// Ticks since the stream's origin.
    phi: f64,
    /// The next tick's index and the phase it fires at.
    next_i: i64,
    next_at: f64,
    /// An extra tick on the first sample (Shared, joining a running grid).
    onset: bool,
    /// The rate the last call ended on (ticks a sample); 0 before the first call.
    rate: f32,
    /// Resonator input carried into the next sample (the impulse's second half).
    carry: [f32; 2],
    /// Resonator states (y1, y2) and its last two inputs, a channel.
    res: [[f32; 2]; 2],
    xin: [[f32; 2]; 2],
    /// Resonator coefficients the last call ended on: 2R cos w, R², input gain.
    coef: [f32; 3],
    /// Samples since the last chirp began (f32::MAX: none running).
    chirp: f32,
    /// Noise burst: samples left, gains a channel, and the noise state.
    noise_left: u32,
    noise_gain: [f32; 2],
    noise: u32,
    lp: [f32; 2],
    seed: u64,
    /// The note as it started, for Snap's interval.
    note0: f32,
    /// Samples since the last sounding tick, for the backdrop.
    since: f32,
}

pub struct Ratchet {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Held keys, a bit a slot.
    held: u64,
    /// The lowest held note (`note0`), when any is held.
    low: Option<f32>,
    /// The shared downbeat on the part clock.
    origin: u64,
    /// The slots rendering this chunk (from `begin_chunk`).
    busy: [bool; SLOTS],
    /// The pattern as last rendered, for the backdrop.
    pattern: [f32; 3],
}

impl Default for Ratchet {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), held: 0, low: None, origin: 0, busy: [false; SLOTS], pattern: [8.0, 5.0, 0.0] }
    }
}

/// The resonator's 2R cos w, R² and input gain for `hz` and a −60 dB ring time. It is a
/// band-pass, `g (1 − z⁻²) / (1 − 2R cos w z⁻¹ + R² z⁻²)`: its zeros at DC and Nyquist
/// keep a train of one-sided clicks from building up an offset, and with g = ½ a click
/// rings at about 1, however long or low.
fn coefficients(hz: f32, ring: f32, sr: f32) -> [f32; 3] {
    let w = TAU * hz.clamp(1.0, TOP * sr) / sr;
    let r = 10f32.powf(-3.0 / (ring * sr));
    [2.0 * r * w.cos(), r * r, 0.5]
}

/// Equal-power gains for `pan` (−1..1), 1 each in the centre.
fn pan_gains(pan: f32) -> [f32; 2] {
    let (s, c) = ((1.0 + pan) * FRAC_PI_4).sin_cos();
    [c * SQRT_2, s * SQRT_2]
}

impl Ratchet {
    fn update_low(&mut self) {
        self.low = None;
        for v in 0..SLOTS {
            if self.held & (1u64 << v) != 0 {
                let n = self.voices[v].note0;
                self.low = Some(self.low.map_or(n, |l: f32| l.min(n)));
            }
        }
    }

    /// The voice's tick rate (ticks a sample).
    fn rate(&self, v: &Voice, note: f32, divide: f32, snap: f32) -> f32 {
        let mut oct = (note_hz(note) / self.sample_rate).log2() - divide;
        if let Some(low) = self.low {
            let x = (v.note0 - low) / 12.0;
            oct += snap * (snap_octaves(x) - x);
        }
        oct.exp2()
    }

    /// Where tick `i` fires: Swing on odd ticks, and Humanize's jitter.
    fn tick_at(v: &Voice, i: i64, swing: f32, human: f32) -> f64 {
        let mut at = i as f64;
        if i.rem_euclid(2) == 1 {
            at += swing as f64;
        }
        if human > 0.0 {
            at += human as f64 * JITTER * (2.0 * hash(v.seed, i).0 as f64 - 1.0);
        }
        at
    }
}

impl Instrument for Ratchet {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.held = 0;
        self.low = None;
        self.origin = 0;
        self.busy = [false; SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let shared = mac(m::LOCK) > 0.5;
        let others = self.held & !(1u64 << voice) != 0;
        if !others {
            self.origin = ctx.clock;
        }
        let key = u64::from(ctx.key);
        let seed = 0x5851_F42D_4C95_7F2D ^ (voice as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ key.wrapping_mul(0xD6E8_FEB8_6659_FD93);
        self.voices[voice] = Voice {
            seed,
            noise: (seed as u32 ^ (seed >> 32) as u32) | 1,
            note0: ctx.note,
            chirp: f32::MAX,
            since: f32::MAX,
            ..Voice::default()
        };
        self.held |= 1u64 << voice;
        self.update_low();
        let (swing, human) = (mac(m::SWING), mac(m::HUMANIZE));
        let rate = self.rate(&self.voices[voice], ctx.note, mac(m::DIVIDE), mac(m::SNAP));
        let v = &mut self.voices[voice];
        if shared && others {
            // join the running grid: tick now, and skip a grid tick under half a period away
            v.phi = rate as f64 * (ctx.clock - self.origin.min(ctx.clock)) as f64;
            v.next_i = v.phi.ceil() as i64;
            if Self::tick_at(v, v.next_i, swing, human) - v.phi < 0.5 {
                v.next_i += 1;
            }
            v.onset = true;
        }
        v.next_at = Self::tick_at(v, v.next_i, swing, human);
    }

    fn release(&mut self, voice: usize) {
        self.held &= !(1u64 << voice);
        self.update_low();
    }

    fn begin_chunk(&mut self, _len: usize, busy: &[bool; SLOTS]) {
        self.busy = *busy;
        let mut held = self.held;
        for (v, &b) in busy.iter().enumerate() {
            if !b {
                held &= !(1u64 << v);
            }
        }
        if held != self.held {
            self.held = held;
            self.update_low();
        }
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let steps = mac(m::STEPS).max(1.0) as i64;
        let hits = mac(m::HITS) as i64;
        let rotate = mac(m::ROTATE) as i64;
        let rests = mac(m::RESTS).clamp(0.0, 1.0);
        let (swing, human) = (mac(m::SWING), mac(m::HUMANIZE).clamp(0.0, 1.0));
        let grain = mac(m::GRAIN) as usize;
        let ring = mac(m::RING);
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let res_hz = note_hz(ctx.note + mac(m::GPITCH));
        let lp_a = 1.0 - (-TAU * mac(m::TONE).min(TOP * sr) / sr).exp();
        self.pattern = [steps as f32, hits.clamp(1, steps) as f32, rotate as f32];
        let rate1 = self.rate(&self.voices[voice], ctx.note, mac(m::DIVIDE), mac(m::SNAP));
        let coef1 = coefficients(res_hz, ring, sr);
        let rr = coef1[1].sqrt();
        let v = &mut self.voices[voice];
        let rate0 = if v.rate > 0.0 { v.rate } else { rate1 };
        let coef0 = if v.coef[1] > 0.0 { v.coef } else { coef1 };
        // a tick through a long ring would pile up at audio rates: each is scaled by
        // 1 − R^period, the share a train of them adds at resonance
        let norm = 1.0 - rr.powf(1.0 / rate1.max(1e-9));
        let noise_len = (NOISE_LEN * sr) as u32;
        let inv = 1.0 / n as f32;
        for j in 0..n {
            let t = (j + 1) as f32 * inv;
            let inc = rate0 + (rate1 - rate0) * t;
            let mut input = v.carry;
            v.carry = [0.0; 2];
            let fire = |v: &mut Voice, input: &mut [f32; 2], f: f32, amp: f32, pan: f32| {
                let g = pan_gains(pan);
                let w0 = 0.5 * (1.0 + (PI * f).cos());
                for c in 0..2 {
                    let a = amp * g[c] * norm;
                    match grain {
                        1 => v.noise_gain[c] = a * NOISE_GAIN,
                        _ => {
                            input[c] += a * w0;
                            v.carry[c] += a * (1.0 - w0);
                        }
                    }
                }
                if grain == 1 {
                    v.noise_left = noise_len;
                }
                if grain == 2 {
                    v.chirp = -f;
                }
                v.since = -f;
            };
            if v.onset {
                v.onset = false;
                fire(v, &mut input, 0.0, 1.0, 0.0);
            }
            while v.next_at < v.phi + inc as f64 {
                let f = ((v.next_at - v.phi) / inc as f64).clamp(0.0, 1.0) as f32;
                let i = v.next_i;
                let mut amp = if is_hit(i + rotate, hits, steps) { 1.0 } else { 1.0 - rests };
                if human > 0.0 {
                    amp *= 10f32.powf(-HUMAN_DB * human * hash(v.seed, i).1 / 20.0);
                }
                if amp > 0.0 {
                    let side = if i.rem_euclid(2) == 0 { -width } else { width };
                    fire(v, &mut input, f, amp, side);
                }
                v.next_i += 1;
                v.next_at = Self::tick_at(v, v.next_i, swing, human);
            }
            v.phi += inc as f64;
            if v.noise_left > 0 {
                v.noise_left -= 1;
                v.noise ^= v.noise << 13;
                v.noise ^= v.noise >> 17;
                v.noise ^= v.noise << 5;
                let x = (v.noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
                input[0] += x * v.noise_gain[0];
                input[1] += x * v.noise_gain[1];
            }
            let mut k = [0.0f32; 3];
            for (q, kk) in k.iter_mut().enumerate() {
                *kk = coef0[q] + (coef1[q] - coef0[q]) * t;
            }
            if v.chirp < f32::MAX {
                let st = CHIRP_ST * (-v.chirp.max(0.0) / (CHIRP_TAU * sr)).exp();
                if st < CHIRP_END {
                    v.chirp = f32::MAX;
                } else {
                    k = coefficients(res_hz * (st / 12.0).exp2(), ring, sr);
                    v.chirp += 1.0;
                }
            }
            for (c, &x) in input.iter().enumerate() {
                let [y1, y2] = v.res[c];
                let [x1, x2] = v.xin[c];
                let y = k[2] * (x - x2) + k[0] * y1 - k[1] * y2;
                v.res[c] = [flush(y), flush(y1)];
                v.xin[c] = [x, x1];
                v.lp[c] = flush(v.lp[c] + lp_a * (y - v.lp[c]));
            }
            l[j] = soft_limit(LEVEL * v.lp[0]);
            r[j] = soft_limit(LEVEL * v.lp[1]);
            v.since += 1.0;
        }
        v.rate = rate1;
        v.coef = coef1;
    }

    /// The rhythm wheels: [steps, hits, rotate, count], then per wheel (lowest note
    /// first, up to [`WHEELS`]) its place in the pattern (in steps, rotated), its note
    /// and its light (1 on a sounding tick, fading).
    fn scope(&self, _voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let [steps, hits, rotate] = self.pattern;
        out[0] = steps;
        out[1] = hits;
        out[2] = rotate;
        let mut taken = 0u64;
        let mut count = 0;
        while count < WHEELS {
            // the lowest busy note not yet taken
            let mut pick = None;
            for (v, &b) in self.busy.iter().enumerate() {
                if b && taken & (1u64 << v) == 0 && pick.is_none_or(|p: usize| self.voices[v].note0 < self.voices[p].note0) {
                    pick = Some(v);
                }
            }
            let Some(v) = pick else { break };
            taken |= 1u64 << v;
            let vo = &self.voices[v];
            let at = 4 + 3 * count;
            out[at] = (vo.phi + rotate as f64).rem_euclid(steps.max(1.0) as f64) as f32;
            out[at + 1] = vo.note0;
            out[at + 2] = (-vo.since.max(0.0) / (FLASH * self.sample_rate)).exp();
            count += 1;
        }
        out[3] = count as f32;
        4 + 3 * count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(hits: i64, steps: i64) -> Vec<i64> {
        (0..steps).filter(|&j| is_hit(j, hits, steps)).collect()
    }

    #[test]
    fn the_euclid_pattern_spreads_its_hits() {
        assert_eq!(pattern(3, 8), [0, 3, 6]);
        assert_eq!(pattern(5, 8), [0, 2, 4, 5, 7]);
        assert_eq!(pattern(7, 16), [0, 3, 5, 7, 10, 12, 14]);
        assert_eq!(pattern(20, 8), (0..8).collect::<Vec<_>>());
        assert_eq!(pattern(1, 1), [0]);
    }

    #[test]
    fn snap_finds_the_pure_ratio_of_tempered_intervals() {
        for (st, p, q) in [(7.0, 3.0, 2.0), (5.0, 4.0, 3.0), (4.0, 5.0, 4.0), (19.0, 3.0, 1.0)] {
            let got = snap_octaves(st / 12.0);
            assert!((got - (p / q as f32).log2()).abs() < 1e-6, "{st} st snapped to {got}");
        }
    }

    #[test]
    fn the_held_mask_follows_starts_releases_and_steals() {
        let mut e = Ratchet::default();
        e.reset(48_000.0, 256);
        let mut ctx = VoiceCtx { note: 60.0, key: 60, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: crate::engines::EngineKind::Ratchet.default_macros(), sample_rate: 48_000.0, sustain: false, soft: false };
        ctx.note = 60.0;
        e.start(0, &ctx);
        ctx.note = 55.0;
        e.start(1, &ctx);
        assert_eq!((e.held, e.low), (0b11, Some(55.0)));
        e.release(1);
        assert_eq!((e.held, e.low), (0b01, Some(60.0)));
        // slot 0 restarted for another note (stolen): still one key
        ctx.note = 64.0;
        e.start(0, &ctx);
        assert_eq!((e.held, e.low), (0b01, Some(64.0)));
        // slot 0 stops without a release: the busy flags drop it
        e.begin_chunk(32, &[false; SLOTS]);
        assert_eq!((e.held, e.low), (0, None));
    }
}
