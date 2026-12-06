//! "Drip": water drops and bubbles tuned to the note. Each note is a stream of drops,
//! each one a bubble ringing with the rising "plink" of its Minnaert resonance (after
//! van den Doel): `a · e^(−d t) · sin(2π ∫ f_b (1 + ξ d t) dt)`, its damping d growing
//! with its pitch so small bubbles die faster. Each drop's base pitch is set so its pitch
//! at its half-life is the drawn one, so a rising drop is heard on the note.
//!
//! Drops fall at Rate a second, from Poisson (Regular 0) to a steady tap (Regular 1),
//! their pitches spread in cents around the note and snapped to the note, its octaves,
//! fifths or harmonics. Each drop also knocks a pool body (three resonators at 1, 2 and
//! 3 × the note) and, with Splash, a short noise click. Levels are scaled by the rate so
//! a brook is about as loud as a drip, and a 10 Hz DC blocker takes out the mean the
//! drops add up to. No drop falls after the key is let go.

use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{LN_2, TAU};

/// Drops ringing at once in a voice.
pub const DROPS: usize = 16;
/// The drop's attack, in samples: it never clicks.
const RISE: u32 = 8;
/// A drop below this envelope is over.
const DEAD: f32 = 1e-4;
/// The splash's decay time constant (s).
const SPLASH_TAU: f32 = 0.0007;
/// Ripples remembered for the backdrop.
const RIPPLES: usize = 15;
/// The splash log's length.
const LOG: usize = 16_384;
const OUT: f32 = 0.8;

pub const PITCHES: &[&str] = &["Free", "Note", "Octaves", "Fifths", "Harmonics"];

mod m {
    pub const RATE: usize = 0;
    pub const REGULAR: usize = 1;
    pub const SPREAD: usize = 2;
    pub const PITCHES: usize = 3;
    pub const CHIRP: usize = 4;
    pub const DAMP: usize = 5;
    pub const POOL: usize = 6;
    pub const SPLASH: usize = 7;
    pub const WIDTH: usize = 8;
    pub const TONE: usize = 9;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "drip",
    name: "Drip",
    blurb: "Water drops and bubbles tuned to the note: from a single drip to a babbling brook",
    macros: &[
        MacroSpec::new("rate", "Rate", (0.5, 400.0, 6.0), "/s", MacroScale::Log).with_blurb("How many drops fall a second"),
        MacroSpec::new("regular", "Regular", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Random drops, or a steady drip"),
        MacroSpec::new("spread", "Spread", (0.0, 1200.0, 150.0), "ct", MacroScale::Linear).with_blurb("How far the drops' pitches stray from the note"),
        MacroSpec::new("pitches", "Pitches", (0.0, 4.0, 0.0), "", MacroScale::Choice(PITCHES)).with_blurb("Which pitches the drops may land on"),
        MacroSpec::new("chirp", "Chirp", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How far each drop's pitch rises as it rings"),
        MacroSpec::new("damp", "Damp", (0.25, 4.0, 1.0), "×", MacroScale::Log).with_blurb("How quickly each drop dies: lower rings longer"),
        MacroSpec::new("pool", "Pool", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("A pool under the drops, ringing at the note"),
        MacroSpec::new("splash", "Splash", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("The click of each drop hitting the surface"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How far the drops scatter in stereo"),
        MacroSpec::new("tone", "Tone", (200.0, 16_000.0, 12_000.0), "Hz", MacroScale::Log).with_blurb("A gentle low-pass on the output"),
    ],
};

/// sin(2π x) by a 9th-order polynomial (error under 1e-6): a std sin per drop per
/// sample was most of the engine's cost.
fn sin_cycles(x: f32) -> f32 {
    let mut x = x - x.round();
    if x > 0.25 {
        x = 0.5 - x;
    } else if x < -0.25 {
        x = -0.5 - x;
    }
    let y = TAU * x;
    let y2 = y * y;
    y * (1.0 + y2 * (-1.0 / 6.0 + y2 * (1.0 / 120.0 + y2 * (-1.0 / 5040.0 + y2 / 362_880.0))))
}

/// A drop's damping (per second) at base pitch `fb`, scaled by Damp.
pub fn damping(fb: f32, damp: f32) -> f32 {
    damp * (0.13 * fb + 0.0072 * fb * fb.sqrt())
}

/// The chirp ξ for Chirp `c` (0..1).
pub fn rise(c: f32) -> f32 {
    0.5 * c.clamp(0.0, 1.0)
}

/// The base pitch and damping of a drop heard at `hz`: its pitch at its half-life is
/// `hz`, and since d depends on the base pitch, a few fixed-point steps solve both.
pub fn drop_pitch(hz: f32, chirp: f32, damp: f32) -> (f32, f32) {
    let xi = rise(chirp);
    // f(t_half) = fb (1 + ξ d ln2 / d) = fb (1 + ξ ln 2): independent of d
    let fb = hz / (1.0 + xi * LN_2);
    (fb, damping(fb, damp))
}

#[derive(Clone, Copy, Default)]
struct Drop {
    phase: f32,
    /// Cycles per sample, and its growth per sample.
    inc: f32,
    grow: f32,
    env: f32,
    mult: f32,
    age: u32,
    gl: f32,
    gr: f32,
    live: bool,
}

#[derive(Clone, Copy, Default)]
struct Reso {
    y1: f32,
    y2: f32,
}

#[derive(Clone, Copy)]
struct Voice {
    drops: [Drop; DROPS],
    /// Samples to the next drop.
    wait: f32,
    /// Extra drops of a hard note, as sample offsets from its start (u32::MAX: none).
    extra: [u32; 3],
    pool: [Reso; 3],
    splash: f32,
    splash_age: u32,
    hp: f32,
    lp: f32,
    tone: [f32; 2],
    /// The DC blocker's last input and output, per side.
    dc: [(f32, f32); 2],
    rng: u32,
    released: bool,
    /// Samples since the note started.
    clock: u64,
    /// The last drops for the backdrop: (pan, cents from the note, start sample).
    ripples: [(f32, f32, u64); RIPPLES],
    ripple_at: usize,
    ripple_count: usize,
}

impl Default for Voice {
    fn default() -> Self {
        Self { drops: [Drop::default(); DROPS], wait: 0.0, extra: [u32::MAX; 3], pool: [Reso::default(); 3], splash: 0.0, splash_age: 0, hp: 0.0, lp: 0.0, tone: [0.0; 2], dc: [(0.0, 0.0); 2], rng: 1, released: false, clock: 0, ripples: [(0.0, 0.0, 0); RIPPLES], ripple_at: 0, ripple_count: 0 }
    }
}

impl Voice {
    fn unit(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        ((self.rng >> 8) as f32 + 0.5) / 16_777_216.0
    }

    fn gauss(&mut self) -> f32 {
        let (u, w) = (self.unit(), self.unit());
        (-2.0 * u.ln()).sqrt() * (TAU * w).cos()
    }

    /// The interval to the next drop, in samples.
    fn interval(&mut self, rate: f32, regular: f32, sr: f32) -> f32 {
        let mean = sr / rate.max(0.01);
        let e = -self.unit().ln();
        mean * ((1.0 - regular) * e + regular)
    }
}

/// The cents of a drop drawn with spread `sd` and snapped by `mode`.
fn draw_cents(v: &mut Voice, sd: f32, mode: usize) -> f32 {
    if mode == 1 {
        return 0.0;
    }
    let c = (v.gauss() * sd).clamp(-2.5 * sd, 2.5 * sd);
    match mode {
        2 => (c / 1200.0).round() * 1200.0,
        3 => {
            let oct = (c / 1200.0).floor() * 1200.0;
            [oct, oct + 702.0, oct + 1200.0].into_iter().min_by(|a, b| (a - c).abs().total_cmp(&(b - c).abs())).unwrap_or(0.0)
        }
        4 => {
            let k = (2f32.powf(c / 1200.0)).round().clamp(1.0, 8.0);
            1200.0 * k.log2()
        }
        _ => c,
    }
}

pub struct Drip {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Every drop: (voice, sample within its note, its heard pitch in Hz).
    log: Vec<(usize, u64, f32)>,
}

impl Default for Drip {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), log: Vec::new() }
    }
}

impl Drip {
    /// The drops so far (for tests): the voice, the sample within its note it started
    /// on, and the pitch it is heard at (its half-life pitch).
    pub fn drops(&self) -> &[(usize, u64, f32)] {
        &self.log
    }

    /// Start a drop heard at `hz` with level `level` (0..1), at `place` (pan −1..1, cents
    /// from the note).
    fn spawn(&mut self, voice: usize, hz: f32, level: f32, place: (f32, f32), ctx: &VoiceCtx, at: u64) {
        let (pan, cents) = place;
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let (fb, d) = drop_pitch(hz, mac(m::CHIRP), mac(m::DAMP));
        if fb >= 0.45 * sr {
            return;
        }
        let v = &mut self.voices[voice];
        // a free slot, or the quietest drop
        let k = v.drops.iter().position(|d| !d.live).unwrap_or_else(|| {
            (0..DROPS).min_by(|&a, &b| v.drops[a].env.total_cmp(&v.drops[b].env)).unwrap_or(0)
        });
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let inc = fb / sr;
        v.drops[k] = Drop { phase: 0.0, inc, grow: inc * rise(mac(m::CHIRP)) * d / sr, env: level, mult: (-d / sr).exp(), age: 0, gl: a.cos(), gr: a.sin(), live: true };
        // the pool hears every drop, at its level
        for r in &mut v.pool {
            r.y1 += level;
        }
        let splash = mac(m::SPLASH) * level;
        if splash > v.splash * (-(v.splash_age as f32) / (SPLASH_TAU * sr)).exp() {
            v.splash = splash;
            v.splash_age = 0;
        }
        v.ripple_at = (v.ripple_at + 1) % RIPPLES;
        v.ripples[v.ripple_at] = (pan, cents, at);
        v.ripple_count = (v.ripple_count + 1).min(RIPPLES);
        if self.log.len() < self.log.capacity() {
            self.log.push((voice, at, hz));
        }
    }

    /// A drop from the stream: its pitch drawn, its level and pan random.
    fn spawn_drawn(&mut self, voice: usize, ctx: &VoiceCtx, f0: f32, at: u64) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let mode = (mac(m::PITCHES).round() as usize).min(PITCHES.len() - 1);
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let v = &mut self.voices[voice];
        let cents = draw_cents(v, mac(m::SPREAD).max(0.0), mode);
        let level = 10f32.powf(-9.0 * v.unit() / 20.0);
        let pan = width * (2.0 * v.unit() - 1.0);
        self.spawn(voice, f0 * (cents / 1200.0).exp2(), level, (pan, cents), ctx, at);
    }
}

impl Instrument for Drip {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.log = Vec::with_capacity(LOG);
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let seed = 0x2545_F491 ^ (voice as u32 + 1).wrapping_mul(0x9E37_79B9) ^ (u32::from(ctx.key) + 1).wrapping_mul(0x85EB_CA6B);
        let mut v = Voice { rng: seed | 1, ..Voice::default() };
        // a hard note splashes: up to 3 more drops within its first 30 ms
        let extra = (((ctx.velocity - 0.6) / 0.4 * 3.0).ceil().max(0.0) as usize).min(3);
        for k in 0..extra {
            v.extra[k] = (1.0 + v.unit() * 0.03 * self.sample_rate) as u32;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        v.wait = v.interval(mac(m::RATE), mac(m::REGULAR).clamp(0.0, 1.0), self.sample_rate);
        self.voices[voice] = v;
        // the first drop: on the note's first sample, at the note's pitch, centred
        self.spawn(voice, note_hz(ctx.note), 1.0, (0.0, 0.0), ctx, 0);
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let rate = mac(m::RATE).max(0.01);
        let regular = mac(m::REGULAR).clamp(0.0, 1.0);
        let pool = mac(m::POOL).clamp(0.0, 1.0);
        let f0 = note_hz(ctx.note);
        // the rate's scaling: a brook no louder than a drip
        let (_, d0) = drop_pitch(f0, mac(m::CHIRP), mac(m::DAMP));
        let drop_gain = 1.0 / (1.0 + rate * 6.9 / d0).sqrt();
        let t60 = 0.1 * 30f32.powf(pool);
        let pool_gain = 0.7 * pool / (1.0 + rate * t60).sqrt();
        let rr = 10f32.powf(-3.0 / (t60 * sr));
        let mut coef = [(0.0f32, 0.0f32, 0.0f32); 3];
        for (k, c) in coef.iter_mut().enumerate() {
            let w = TAU * f0 * (k + 1) as f32 / sr;
            if w < 0.9 * std::f32::consts::PI {
                *c = (2.0 * rr * w.cos(), rr * rr, w.sin() / (k + 1) as f32);
            }
        }
        let tone_a = 1.0 - (-TAU * mac(m::TONE).min(0.45 * sr) / sr).exp();
        let dc_r = 1.0 - TAU * 10.0 / sr;
        let splash_mult = (-1.0 / (SPLASH_TAU * sr)).exp();
        let splash_lp = 1.0 - (-TAU * (6000.0f32).min(0.4 * sr) / sr).exp();
        for j in 0..n {
            let at = self.voices[voice].clock + j as u64;
            // new drops (none after release)
            if !self.voices[voice].released {
                let v = &mut self.voices[voice];
                v.wait -= 1.0;
                let due = v.wait <= 0.0;
                let extra = v.extra.iter().position(|&e| u64::from(e) == at);
                if due {
                    v.wait += v.interval(rate, regular, sr);
                }
                if due {
                    self.spawn_drawn(voice, ctx, f0, at);
                }
                if let Some(k) = extra {
                    self.voices[voice].extra[k] = u32::MAX;
                    self.spawn_drawn(voice, ctx, f0, at);
                }
            }
            let v = &mut self.voices[voice];
            let (mut sl, mut sr_) = (0.0f32, 0.0f32);
            for d in v.drops.iter_mut().filter(|d| d.live) {
                let a = d.env * (d.age.min(RISE) as f32 / RISE as f32);
                let y = a * sin_cycles(d.phase);
                sl += d.gl * y;
                sr_ += d.gr * y;
                d.phase += d.inc;
                d.phase -= d.phase.floor();
                d.inc += d.grow;
                d.env *= d.mult;
                d.age += 1;
                if d.env < DEAD || d.inc >= 0.45 {
                    d.live = false;
                }
            }
            // the pool
            let mut body = 0.0;
            for (res, &(a1, a2, g)) in v.pool.iter_mut().zip(&coef) {
                let y = a1 * res.y1 - a2 * res.y2;
                res.y2 = res.y1;
                res.y1 = y;
                body += g * res.y2;
            }
            // the splash: band-passed noise, rising over the drop's attack
            v.rng ^= v.rng << 13;
            v.rng ^= v.rng >> 17;
            v.rng ^= v.rng << 5;
            let noise = (v.rng >> 8) as f32 / 8_388_608.0 - 1.0;
            let hp = noise - v.hp;
            v.hp = noise;
            v.lp += splash_lp * (hp - v.lp);
            let click = 0.5 * v.lp * v.splash * (v.splash_age.min(RISE) as f32 / RISE as f32);
            v.splash *= splash_mult;
            v.splash_age = v.splash_age.saturating_add(1);
            let centre = pool_gain * body + drop_gain * click;
            let out = [drop_gain * sl * std::f32::consts::SQRT_2 + centre, drop_gain * sr_ * std::f32::consts::SQRT_2 + centre];
            for (ch, &x) in out.iter().enumerate() {
                // each drop starts at phase 0, so it has a small mean: a stream of them is
                // a DC offset unless it is blocked
                let (x1, y1) = v.dc[ch];
                let y = x - x1 + dc_r * y1;
                v.dc[ch] = (x, y);
                v.tone[ch] += tone_a * (y - v.tone[ch]);
            }
            l[j] = soft_limit(OUT * v.tone[0]);
            r[j] = soft_limit(OUT * v.tone[1]);
        }
        let v = &mut self.voices[voice];
        v.clock += n as u64;
        for res in &mut v.pool {
            if res.y1.abs() < 1e-20 && res.y2.abs() < 1e-20 {
                *res = Reso::default();
            }
        }
        for t in &mut v.tone {
            if t.abs() < 1e-20 {
                *t = 0.0;
            }
        }
        for d in &mut v.dc {
            if d.1.abs() < 1e-20 {
                d.1 = 0.0;
            }
        }
        if v.splash < 1e-12 {
            v.splash = 0.0;
        }
    }

    /// The ripples: [count], then per drop, newest first, (pan −1..1, cents from the
    /// note / 1200, seconds since it fell).
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let n = v.ripple_count;
        out[0] = n as f32;
        for k in 0..n {
            let (pan, cents, at) = v.ripples[(v.ripple_at + RIPPLES - k) % RIPPLES];
            out[1 + 3 * k] = pan;
            out[2 + 3 * k] = cents / 1200.0;
            out[3 + 3 * k] = v.clock.saturating_sub(at) as f32 / self.sample_rate;
        }
        1 + 3 * n
    }
}
