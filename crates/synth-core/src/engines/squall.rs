//! "Squall": pitched weather. Each note is a small storm tuned to its key:
//! - **Rain:** drops arrive as a Poisson stream (Drops × Intensity a second, swelling
//!   with the gust), each starting one of 8 all-pole resonators at f0 × k in sine phase
//!   (no broadband click), k drawn from 1 to Harmonics weighted 1/k, ringing for Drop
//!   ring, at a random level and pan. A free or silent resonator is taken at once;
//!   otherwise the quietest fades out over 2 ms before it is retuned.
//! - **Wind:** white noise through two cascaded band-pass state-variable filters at the
//!   note (Howl narrows them, capped short of self-oscillation; the level is normalised
//!   by the bandwidth), bent by ±Bend cents with the gust, its level following the gust.
//!   Two noises, blended by Width, give its stereo.
//! - **Thunder:** brown noise through a resonant low-pass at f0 / 2. Strikes arrive at
//!   Rumble × Intensity a second, each a slow swell that also opens the filter; between
//!   them a faint rumble stays at Intensity × −24 dB. A hard note (velocity > 0.8) strikes
//!   at once.
//! - **The gust:** a random target drawn at about Gust rate (irregular intervals) and
//!   followed through two one-poles: smooth, never a regular LFO. Its depth is Gust, and
//!   Intensity raises its floor.
//! - **The storm passes on release:** the wind dies first, then the rain thins, while the
//!   thunder rolls on under the part's release.
//!
//! Every random stream is seeded from the slot and the note. The streams are scheduled
//! as time-varying Poisson processes (an exponential "mass" used up at the current rate),
//! so moving Intensity mid-note changes the rate at once and the counts hold at any
//! sample rate.

use crate::dsp::soft_limit;
use crate::dsp::svf::Svf;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_4, SQRT_2, TAU};

/// Drop resonators per voice.
pub const POOL: usize = 8;
/// Drops each voice remembers for the backdrop.
const RECENT: usize = 16;
/// The backdrop shows drops this long after they land (s).
const RECENT_AGE: f32 = 0.6;
/// Partials at or above this share of the sample rate are left out.
const TOP: f32 = 0.45;
/// The wind filter's damping (1/Q) from Howl 0 to Howl 1, exponentially: a broad,
/// breathy band to a sharp whistle that still never rings on its own.
const HOWL_K: (f32, f32) = (2.4, 0.041);
/// The gust's floor at Intensity 1 (a gale never fully calms).
const FLOOR: f32 = 0.6;
/// Thunder between strikes, at Intensity 1: −24 dB.
const RUMBLE_FLOOR: f32 = 0.063;
/// The storm passing: the wind fades with this time constant (s), the rain thins with
/// this one.
const PASS_WIND: f32 = 0.25;
const PASS_RAIN: f32 = 1.0;
/// The element gains.
const RAIN_GAIN: f32 = 0.85;
const WIND_GAIN: f32 = 0.8;
const THUNDER_GAIN: f32 = 0.6;
/// A ringing resonator fades over this long (s) before a new drop takes it: retuning
/// or cutting a ring mid-way would click. A quiet one is taken at once.
const FADE: f32 = 0.002;
/// Quiet enough to take at once (its level, −60 dB).
const QUIET: f32 = 1e-3;
/// The drop test log's length (entries).
const LOG: usize = 8192;

mod m {
    pub const INTENSITY: usize = 0;
    pub const RAIN: usize = 1;
    pub const WIND: usize = 2;
    pub const THUNDER: usize = 3;
    pub const DROPS: usize = 4;
    pub const RING: usize = 5;
    pub const HARMONICS: usize = 6;
    pub const HOWL: usize = 7;
    pub const GUST: usize = 8;
    pub const GUST_RATE: usize = 9;
    pub const BEND: usize = 10;
    pub const RUMBLE: usize = 11;
    pub const WIDTH: usize = 12;
    pub const TONE: usize = 13;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "squall",
    name: "Squall",
    blurb: "Pitched weather: each note is a small storm of rain, howling wind and far thunder",
    macros: &[
        MacroSpec::new("intensity", "Intensity", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The storm's strength: more drops, stronger wind, more thunder"),
        MacroSpec::new("rain", "Rain", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("Level of the raindrops"),
        MacroSpec::new("wind", "Wind", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("Level of the howling wind"),
        MacroSpec::new("thunder", "Thunder", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Level of the low rumble"),
        MacroSpec::new("drops", "Drops", (1.0, 400.0, 40.0), "/s", MacroScale::Log).with_blurb("How many drops fall per second at full intensity"),
        MacroSpec::new("ring", "Drop ring", (0.002, 0.2, 0.025), "s", MacroScale::Log).with_blurb("How long each drop rings"),
        MacroSpec::new("harmonics", "Harmonics", (1.0, 16.0, 6.0), "", MacroScale::Int).with_blurb("How high above the note the drops can land"),
        MacroSpec::new("howl", "Howl", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How sharply the wind whistles at the note"),
        MacroSpec::new("gust", "Gust", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How much the wind and rain swell and drop"),
        MacroSpec::new("gust_rate", "Gust rate", (0.05, 4.0, 0.4), "Hz", MacroScale::Log).with_blurb("How quickly gusts come and go"),
        MacroSpec::new("bend", "Bend", (0.0, 200.0, 30.0), "ct", MacroScale::Linear).with_blurb("How far gusts bend the wind's pitch"),
        MacroSpec::new("rumble", "Rumble", (0.02, 1.0, 0.15), "/s", MacroScale::Log).with_blurb("How often thunder rolls at full intensity"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("How far drops and wind spread in stereo"),
        MacroSpec::new("tone", "Tone", (300.0, 16_000.0, 9000.0), "Hz", MacroScale::Log).with_blurb("A gentle low-pass on the storm"),
    ],
};

#[derive(Clone, Copy, Default)]
struct Drop {
    /// The harmonic it rings on (0: idle).
    k: usize,
    y1: f32,
    y2: f32,
    /// Pending impulse for the next sample.
    hit: f32,
    gl: f32,
    gr: f32,
    /// Its level now, for picking the quietest.
    env: f32,
    /// Its coefficients this call: 2R cos w and the impulse's gain 2 sin w.
    c: f32,
    s: f32,
    /// Samples left of a 2 ms fade before a waiting drop takes it over, and that drop:
    /// (harmonic, hit, left gain, right gain, level).
    fade: u32,
    next: (usize, f32, f32, f32, f32),
}

#[derive(Clone, Copy)]
struct Voice {
    rng: u32,
    velocity: f32,
    drops: [Drop; POOL],
    /// Exponential "mass" left before the next drop, strike and gust target.
    rain_due: f32,
    strike_due: f32,
    gust_due: f32,
    /// The gust walk: the target and two one-pole stages (0..1).
    gust_target: f32,
    gust_a: f32,
    gust_b: f32,
    /// Two cascaded band-passes a channel: 24 dB/octave skirts, so the wind stays a
    /// whistle, not a hiss.
    wind: [Svf; 4],
    brown: f32,
    thunder: Svf,
    /// The strike envelope (0..1), rising at `rise` a sample, then falling by `fall`.
    strike: f32,
    rise: f32,
    fall: f32,
    rising: bool,
    tone: [f32; 2],
    released: bool,
    /// Seconds since release.
    since: f32,
    /// Ramps' end values from the last call: rain, wind, thunder levels.
    level: [f32; 3],
    fresh: bool,
    /// The last drops: (seconds since, harmonic / Harmonics, pan), newest at `recent_at`.
    recent: [[f32; 3]; RECENT],
    recent_at: usize,
    /// The last call's gust and wind level for the backdrop.
    shown: [f32; 3],
    /// The wind filter's last centre (Hz), for tests.
    wind_hz: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            rng: 1,
            velocity: 1.0,
            drops: [Drop::default(); POOL],
            rain_due: 0.0,
            strike_due: 1.0,
            gust_due: 1.0,
            gust_target: 0.5,
            gust_a: 0.5,
            gust_b: 0.5,
            wind: [Svf::default(); 4],
            brown: 0.0,
            thunder: Svf::default(),
            strike: 0.0,
            rise: 0.0,
            fall: 1.0,
            rising: false,
            tone: [0.0; 2],
            released: false,
            since: 0.0,
            level: [0.0; 3],
            fresh: true,
            recent: [[f32::MAX, 0.0, 0.0]; RECENT],
            recent_at: 0,
            shown: [0.0; 3],
            wind_hz: 0.0,
        }
    }
}

impl Voice {
    fn next(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Uniform in (0, 1].
    fn unit(&mut self) -> f32 {
        ((self.next() >> 8) as f32 + 1.0) / 16_777_216.0
    }

    /// Uniform in [−1, 1).
    fn bipolar(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// An exponential draw with mean 1.
    fn exp(&mut self) -> f32 {
        -self.unit().ln()
    }

    /// A harmonic from 1 to `top`, weighted 1/k.
    fn harmonic(&mut self, top: usize) -> usize {
        let total: f32 = (1..=top).map(|k| 1.0 / k as f32).sum();
        let mut x = self.unit() * total;
        for k in 1..=top {
            x -= 1.0 / k as f32;
            if x <= 0.0 {
                return k;
            }
        }
        top
    }

    /// Start a thunder strike: a 0.3 to 1 s swell, then a 1 to 4 s decay.
    fn thunderclap(&mut self, sr: f32) {
        let attack = 0.3 + 0.7 * self.unit();
        let decay = 1.0 + 3.0 * self.unit();
        self.rise = 1.0 / (attack * sr);
        self.fall = (-6.91 / (decay * sr)).exp();
        self.rising = true;
    }
}

pub struct Squall {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Every drop: (voice, the voice's sample count, Hz), for tests.
    log: Vec<(usize, u64, f32)>,
    clock: Vec<u64>,
}

impl Default for Squall {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), log: Vec::new(), clock: Vec::new() }
    }
}

impl Squall {
    /// The drops that fell, oldest first, up to the log's length (for tests): the voice,
    /// the sample within that voice's note, and the frequency.
    pub fn drops(&self) -> &[(usize, u64, f32)] {
        &self.log
    }

    /// The centre of `voice`'s wind filter at the end of the last call (for tests).
    pub fn wind_hz(&self, voice: usize) -> f32 {
        self.voices[voice].wind_hz
    }
}

impl Instrument for Squall {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.log = Vec::with_capacity(LOG);
        self.clock = vec![0; SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sr = self.sample_rate;
        let mut v = Voice {
            rng: (0x9E37_79B9 ^ (voice as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ (u32::from(ctx.key) + 1).wrapping_mul(0xC2B2_AE35)) | 1,
            velocity: ctx.velocity.clamp(0.0, 1.0),
            ..Voice::default()
        };
        // the gust starts at a seeded random point; the first drop falls at once
        let g = v.unit();
        v.gust_target = g;
        v.gust_a = g;
        v.gust_b = g;
        v.gust_due = 0.5 + v.unit();
        v.rain_due = 0.0;
        v.strike_due = v.exp();
        if v.velocity > 0.8 {
            v.thunderclap(sr);
        }
        self.voices[voice] = v;
        self.clock[voice] = 0;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let f0 = note_hz(ctx.note);
        let intensity = mac(m::INTENSITY).clamp(0.0, 1.0);
        let drops = mac(m::DROPS);
        let ring = mac(m::RING).max(1e-3);
        let top = (mac(m::HARMONICS).round() as usize).clamp(1, 16);
        let howl = mac(m::HOWL).clamp(0.0, 1.0);
        let gust = mac(m::GUST).clamp(0.0, 1.0);
        let gust_rate = mac(m::GUST_RATE);
        let bend = mac(m::BEND);
        let rumble = mac(m::RUMBLE);
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let tone_a = 1.0 - (-TAU * mac(m::TONE).min(TOP * sr) / sr).exp();
        let v = &mut self.voices[voice];
        // the storm passing after release
        if v.released {
            v.since += n as f32 / sr;
        }
        let (wind_pass, rain_pass) = if v.released { ((-v.since / PASS_WIND).exp(), (-v.since / PASS_RAIN).exp()) } else { (1.0, 1.0) };
        // dense rain: as many drops ring at once as rate × ring (at most the pool), and
        // their sum grows as its square root, so the level is divided by that
        let overlap = (mac(m::DROPS) * intensity * mac(m::RING)).clamp(1.0, POOL as f32);
        let targets = [mac(m::RAIN).clamp(0.0, 1.0) * RAIN_GAIN / overlap.sqrt(), mac(m::WIND).clamp(0.0, 1.0) * WIND_GAIN * (0.4 + 0.6 * intensity) * wind_pass, mac(m::THUNDER).clamp(0.0, 1.0) * THUNDER_GAIN];
        if v.fresh {
            v.level = targets;
            v.fresh = false;
        }
        let steps: [f32; 3] = std::array::from_fn(|i| (targets[i] - v.level[i]) / n as f32);
        // the drops' coefficients follow the note
        let rr = (-6.91 / (ring * sr)).exp();
        // the impulse's gain is 2 sin w: the ring's amplitude is then twice the hit
        let tune = |k: usize| {
            let w = TAU * f0 * k as f32 / sr;
            (2.0 * rr * w.cos(), 2.0 * w.sin())
        };
        for d in &mut v.drops {
            let hz = f0 * d.k as f32;
            if d.k == 0 || hz >= TOP * sr {
                d.k = 0;
                d.y1 = 0.0;
                d.y2 = 0.0;
                d.env = 0.0;
                d.fade = 0;
            } else {
                (d.c, d.s) = tune(d.k);
            }
        }
        let fade_by = (-6.91 / (FADE * sr)).exp();
        let fade_len = (FADE * sr) as u32;
        let r2 = rr * rr;
        let decay_n = rr.powi(n as i32);
        // the wind: resonance from Howl; band-passed noise carries power in proportion to
        // its bandwidth (f0 × k), so the level is normalised by it: Howl and the note
        // don't change the wind's loudness
        let k = HOWL_K.0 * (HOWL_K.1 / HOWL_K.0).powf(howl);
        // (two cascaded band-passes pass half the noise bandwidth of one: × √2)
        let wind_norm = 0.55 * (2.0 * sr / (f0.min(TOP * sr) * k)).sqrt();
        // the gust's one-poles follow the target at about the gust rate
        let gust_a = 1.0 - (-TAU * gust_rate * 1.5 / sr).exp();
        let floor = FLOOR * intensity;
        let rain_rate = drops * intensity / sr;
        let strike_rate = rumble * intensity / sr;
        let target_rate = gust_rate / sr;
        let brown_leak = 1.0 - TAU * 20.0 / sr;
        let mut lv = v.level;
        let mut shown_gust = 0.0;
        for j in 0..n {
            for (x, s) in lv.iter_mut().zip(&steps) {
                *x += s;
            }
            // the gust: a new random target now and then, followed by two one-poles
            v.gust_due -= target_rate;
            if v.gust_due <= 0.0 {
                v.gust_target = v.unit();
                v.gust_due += 0.5 + v.unit();
            }
            v.gust_a += gust_a * (v.gust_target - v.gust_a);
            v.gust_b += gust_a * (v.gust_a - v.gust_b);
            let walk = v.gust_b;
            let swell = 1.0 - gust * (1.0 - walk.max(floor));
            shown_gust = swell;
            // rain: a time-varying Poisson stream, swelling with the gust
            v.rain_due -= rain_rate * swell * rain_pass;
            if v.rain_due <= 0.0 {
                v.rain_due += v.exp();
                let h = v.harmonic(top);
                let hz = f0 * h as f32;
                if hz < TOP * sr {
                    // the quietest resonator takes it
                    let (mut q, mut least) = (0, f32::MAX);
                    for (i, d) in v.drops.iter().enumerate() {
                        if d.env < least {
                            least = d.env;
                            q = i;
                        }
                    }
                    let level = 10f32.powf(-12.0 * v.unit() / 20.0);
                    let pan = width * v.bipolar();
                    let (s, c) = (FRAC_PI_4 * (1.0 + pan)).sin_cos();
                    let hit = 0.5 * level * swell.max(0.25);
                    let d = &mut v.drops[q];
                    if d.env < QUIET {
                        let (cc, ss) = tune(h);
                        *d = Drop { k: h, hit, gl: c * SQRT_2, gr: s * SQRT_2, env: level, c: cc, s: ss, ..Drop::default() };
                    } else {
                        // still ringing: it fades for 2 ms, then this drop takes it
                        d.fade = fade_len.max(1);
                        d.next = (h, hit, c * SQRT_2, s * SQRT_2, level);
                        d.env = f32::MAX;
                    }
                    if self.log.len() < LOG {
                        self.log.push((voice, self.clock[voice] + j as u64, hz));
                    }
                    v.recent_at = (v.recent_at + 1) % RECENT;
                    v.recent[v.recent_at] = [-(j as f32) / sr, h as f32 / top as f32, pan];
                }
            }
            let (mut rl, mut rgt) = (0.0f32, 0.0f32);
            for d in &mut v.drops {
                if d.k == 0 {
                    continue;
                }
                let x = d.hit;
                d.hit = 0.0;
                // all-pole, so the ring starts in sine phase: no click at the drop
                let y = d.c * d.y1 - r2 * d.y2 + x * d.s;
                d.y2 = d.y1;
                d.y1 = y;
                if d.fade > 0 {
                    d.y1 *= fade_by;
                    d.y2 *= fade_by;
                    d.fade -= 1;
                    if d.fade == 0 {
                        let (k, hit, gl, gr, level) = d.next;
                        let (cc, ss) = tune(k);
                        *d = Drop { k, hit, gl, gr, env: level, c: cc, s: ss, ..Drop::default() };
                    }
                }
                rl += y * d.gl;
                rgt += y * d.gr;
            }
            // wind: two noises through band-passes at the note, bent by the gust
            let cents = bend * gust * (2.0 * walk - 1.0);
            let hz = (f0 * (cents / 1200.0).exp2()).min(TOP * sr);
            let (na, nb) = (v.bipolar(), v.bipolar());
            let g = crate::dsp::prewarp(hz, sr);
            let wa = v.wind[0].tick_g(na, g, k).bp;
            let wa = v.wind[1].tick_g(wa, g, k).bp;
            let wb = v.wind[2].tick_g(nb, g, k).bp;
            let wb = v.wind[3].tick_g(wb, g, k).bp;
            v.wind_hz = hz;
            let wind = lv[1] * wind_norm * swell;
            let (wl, wr) = (wa * wind, (wa + width * (wb - wa)) * wind);
            // thunder: brown noise through a low-pass at f0 / 2 that a strike opens
            v.strike_due -= strike_rate;
            if v.strike_due <= 0.0 {
                v.strike_due += v.exp();
                v.thunderclap(sr);
            }
            if v.rising {
                v.strike += v.rise;
                if v.strike >= 1.0 {
                    v.strike = 1.0;
                    v.rising = false;
                }
            } else {
                v.strike *= v.fall;
                if v.strike < 1e-6 {
                    v.strike = 0.0;
                }
            }
            let white = v.bipolar();
            v.brown = brown_leak * v.brown + 0.05 * white;
            let fc = (0.5 * f0 * (1.0 + 1.5 * v.strike)).clamp(20.0, TOP * sr);
            let low = v.thunder.tick(v.brown, fc, 0.6, sr).lp;
            let thunder = low * lv[2] * (RUMBLE_FLOOR * intensity + v.strike);
            let mix = [rl * lv[0] + wl + thunder, rgt * lv[0] + wr + thunder];
            for (ch, x) in mix.into_iter().enumerate() {
                v.tone[ch] += tone_a * (x - v.tone[ch]);
            }
            l[j] = soft_limit(v.tone[0]);
            r[j] = soft_limit(v.tone[1]);
        }
        for d in &mut v.drops {
            if d.fade == 0 {
                d.env *= decay_n;
            }
            if d.y1.abs() < 1e-20 && d.y2.abs() < 1e-20 {
                d.y1 = 0.0;
                d.y2 = 0.0;
            }
        }
        for t in &mut v.tone {
            if t.abs() < 1e-20 {
                *t = 0.0;
            }
        }
        if v.brown.abs() < 1e-20 {
            v.brown = 0.0;
        }
        for rec in &mut v.recent {
            if rec[0] != f32::MAX {
                rec[0] += n as f32 / sr;
            }
        }
        v.level = targets;
        v.shown = [shown_gust, targets[1] / WIND_GAIN, v.strike];
        self.clock[voice] += n as u64;
    }

    /// The storm: [gust (0..1), wind level (0..1), thunder strike (0..1), drops], then
    /// each drop seen in the last 0.6 s as (age 0..1, harmonic height 0..1, pan −1..1).
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        out[0] = v.shown[0];
        out[1] = v.shown[1].clamp(0.0, 1.0);
        out[2] = v.shown[2];
        let mut at = 4;
        let mut count = 0;
        for i in 0..RECENT {
            let rec = v.recent[(v.recent_at + RECENT - i) % RECENT];
            if rec[0] < 0.0 || rec[0] > RECENT_AGE {
                continue;
            }
            out[at] = rec[0] / RECENT_AGE;
            out[at + 1] = rec[1];
            out[at + 2] = rec[2];
            at += 3;
            count += 1;
        }
        out[3] = count as f32;
        at
    }
}
