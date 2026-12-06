//! "Sympathy": resonator notes that ring each other. Every voice is a bank of up to 16
//! two-pole resonators tuned like a stiff string's partials (f0 · k · √(1 + B k²)), set
//! ringing by a pluck, a mallet or a bow. Notes held together excite each other's
//! matching partials, like a sitar's or a harp's open strings: consonant chords bloom on
//! their shared harmonics, near-misses beat, and Buzz turns the beating into a rasp.
//!
//! **How voices hear each other (D35, D79):** at the end of every render call a voice
//! publishes each partial's frequency and amplitude (a 10 ms follower). In `begin_chunk`
//! the engine snapshots every busy voice's published state and, for each partial of each
//! voice, picks the single best partner partial among the *other* voices: the largest
//! A · w, with w = exp(−(Δcents / Reach)²). A is the partial's own ring (a 10 ms
//! follower) plus half its sympathetic sine: smooth, so the loop between voices is a
//! plain decay and doesn't depend on chunk timing. During the chunk a voice reads only those
//! choices, so slot order never matters; it hears the others one chunk late, and asks
//! for chunks of at most 256 samples (`max_chunk`) so that lag stays near 5 ms.
//!
//! **The sympathetic answer:** each partial has a sine at its partner's frequency, whose
//! amplitude moves toward Coupling × 0.9 × A × w at the partial's own decay rate: how a
//! resonator tuned near a drive answers it. It sounds beside the partial's own ring, so a
//! near-miss beats at the difference. One partner each (a max, not a sum) and a gain of at
//! most 0.9 keep the loop between voices below 1 whatever the chord.

use crate::dsp::soft_limit;
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, SQRT_2, TAU};

pub const EXCITERS: &[&str] = &["Pluck", "Strike", "Bow"];
/// The most partials a note has.
pub const PARTIALS: usize = 16;
/// The longest chunk the part renders at once: voices hear each other this late (D79).
pub const CHUNK: usize = 256;
/// The sympathetic gain at Coupling 1 (below 1, so the loop between voices decays).
const LOOP: f32 = 0.9;
/// The published level is the partial's own ring plus this share of its sympathetic
/// sine (D79): a smooth measure (no beating in it), and a loop gain of LOOP × FEED.
const FEED: f32 = 0.5;
/// Partials at or above this share of the sample rate are left out.
const TOP: f32 = 0.45;
/// The partials' fall-off, 1 / k^TILT, before Hardness.
const TILT: f32 = 0.7;
/// The output level, after the 1 / √(Σ tilt²) normalisation.
const LEVEL: f32 = 0.45;
/// Velocity adds up to this much Hardness.
const VEL_HARD: f32 = 0.3;
/// Pluck: a noise burst this long (s), soft to hard; Strike: a pulse this wide (s).
const PLUCK: (f32, f32) = (0.02, 0.002);
const STRIKE: (f32, f32) = (0.008, 0.000_25);
/// The exciters' low-pass (Hz), soft to hard.
const BRIGHT: (f32, f32) = (300.0, 12_000.0);
/// The bow drives each partial with a sine at its own frequency, settling at this
/// amplitude (× the partial's tilt), plus a little noise for the rosin (per √(1 − R),
/// so its share doesn't follow the ring time). White noise alone (the spec) made a
/// long-ringing partial's level wander by several dB (D79).
const BOW: f32 = 0.8;
const ROSIN: f32 = 0.15;
/// Release ramps the ring time to Damper over this long (s); the bow stops as fast.
const RELEASE: f32 = 0.02;
/// The follower's time constant (s).
const FOLLOW: f32 = 0.01;
/// Buzz's bridge: the voice's sum is folded back above this level.
const BRIDGE: f32 = 0.3;
const SILENT: f32 = 1e-5;
/// Work in pieces this long inside a render call.
const PIECE: usize = 64;

mod m {
    pub const EXCITER: usize = 0;
    pub const HARDNESS: usize = 1;
    pub const PARTIALS: usize = 2;
    pub const DECAY: usize = 3;
    pub const DAMPING: usize = 4;
    pub const STRETCH: usize = 5;
    pub const COUPLING: usize = 6;
    pub const REACH: usize = 7;
    pub const BUZZ: usize = 8;
    pub const DAMPER: usize = 9;
    pub const TONE: usize = 10;
    pub const WIDTH: usize = 11;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "sympathy",
    name: "Sympathy",
    blurb: "Resonator notes that ring each other: chords bloom on shared harmonics, clashes buzz",
    macros: &[
        MacroSpec::new("exciter", "Exciter", (0.0, 2.0, 0.0), "", MacroScale::Choice(EXCITERS)).with_blurb("How each note is set ringing: plucked, struck or bowed"),
        MacroSpec::new("hardness", "Hardness", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How bright the attack is; harder playing adds to it"),
        MacroSpec::new("partials", "Partials", (4.0, 16.0, 12.0), "", MacroScale::Int).with_blurb("How many harmonics each note has (read at note start)"),
        MacroSpec::new("decay", "Decay", (0.2, 20.0, 4.0), "s", MacroScale::Log).with_blurb("How long the fundamental rings"),
        MacroSpec::new("damping", "Damping", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("How much faster the high partials die"),
        MacroSpec::new("stretch", "Stretch", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("Stretches the partials upward, like a stiff string"),
        MacroSpec::new("coupling", "Coupling", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("How strongly held notes ring each other"),
        MacroSpec::new("reach", "Reach", (1.0, 100.0, 15.0), "ct", MacroScale::Log).with_blurb("How close two partials must be to ring each other"),
        MacroSpec::new("buzz", "Buzz", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("A sitar-like bridge that makes clashes rasp"),
        MacroSpec::new("damper", "Damper", (0.05, 5.0, 0.3), "s", MacroScale::Log).with_blurb("How fast a note dies once released (the sustain pedal holds it)"),
        MacroSpec::new("tone", "Tone", (200.0, 16_000.0, 9000.0), "Hz", MacroScale::Log).with_blurb("A gentle low-pass on the output"),
        MacroSpec::new("width", "Width", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Spreads odd and even partials across the stereo field"),
    ],
};

#[derive(Clone, Copy)]
struct Voice {
    /// Partials this note has (read at start).
    count: usize,
    exciter: usize,
    /// Resonator state and the coefficients (2R cos w, R²) the last call ended on.
    y1: [f32; PARTIALS],
    y2: [f32; PARTIALS],
    c1: [f32; PARTIALS],
    r2: [f32; PARTIALS],
    fresh: bool,
    /// The sympathetic sines: a rotor (re, im) per partial and its amplitude.
    re: [f32; PARTIALS],
    /// The bow's sines: a rotor per partial at its own frequency, and its last two
    /// input samples.
    bre: [f32; PARTIALS],
    bim: [f32; PARTIALS],
    bu: [[f32; 2]; PARTIALS],
    im: [f32; PARTIALS],
    drive: [f32; PARTIALS],
    follow: [f32; PARTIALS],
    /// The exciter's and the bow's last two input samples.
    ex: [f32; 2],
    bw: [f32; 2],
    /// Samples into the pluck or strike, and its length.
    at: usize,
    len: usize,
    lp: f32,
    lp_a: f32,
    noise: u32,
    /// The bow's level: 1 while held, falling over RELEASE after.
    bow: f32,
    released: bool,
    /// 0 → 1 over RELEASE after the key is let go: the ring time moves to Damper.
    rel: f32,
    tone: [f32; 2],
    /// The DC blocker after the bridge (which is one-sided, so it adds DC): its last
    /// input and output per channel.
    dc: [[f32; 2]; 2],
    norm: f32,
    age: usize,
    quiet: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            count: 12,
            exciter: 0,
            y1: [0.0; PARTIALS],
            y2: [0.0; PARTIALS],
            c1: [0.0; PARTIALS],
            r2: [0.0; PARTIALS],
            fresh: true,
            re: [1.0; PARTIALS],
            bre: [1.0; PARTIALS],
            bim: [0.0; PARTIALS],
            bu: [[0.0; 2]; PARTIALS],
            im: [0.0; PARTIALS],
            drive: [0.0; PARTIALS],
            follow: [0.0; PARTIALS],
            ex: [0.0; 2],
            bw: [0.0; 2],
            at: 0,
            len: 0,
            lp: 0.0,
            lp_a: 1.0,
            noise: 1,
            bow: 0.0,
            released: false,
            rel: 0.0,
            tone: [0.0; 2],
            dc: [[0.0; 2]; 2],
            norm: 1.0,
            age: 0,
            quiet: true,
        }
    }
}

/// What a voice publishes after each call, and what `begin_chunk` snapshots.
#[derive(Clone, Copy, Default)]
struct Published {
    hz: [f32; PARTIALS],
    amp: [f32; PARTIALS],
    count: usize,
    reach: f32,
    coupling: f32,
}

pub struct Sympathy {
    sample_rate: f32,
    voices: Vec<Voice>,
    published: Vec<Published>,
    snapshot: Vec<Published>,
    /// log2 of the snapshot's frequencies, for the distance in cents.
    log: Vec<[f32; PARTIALS]>,
    /// Each partial's partner, chosen in `begin_chunk`: its frequency and the
    /// sympathetic sine's target amplitude.
    target_hz: Vec<[f32; PARTIALS]>,
    target: Vec<[f32; PARTIALS]>,
    busy: [bool; SLOTS],
}

impl Default for Sympathy {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), published: Vec::new(), snapshot: Vec::new(), log: Vec::new(), target_hz: Vec::new(), target: Vec::new(), busy: [false; SLOTS] }
    }
}

/// Linear to 0.7, then a tanh knee that never reaches 1: unison stacks of coupled
/// voices can't pass full scale.
fn ceiling(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.7 { x } else { x.signum() * (0.7 + 0.3 * ((a - 0.7) / 0.3).tanh()) }
}

/// Partial `k` (0-based) of a note at `f0` with stretch coefficient `b`.
fn partial_hz(f0: f32, k: usize, b: f32) -> f32 {
    let n = (k + 1) as f32;
    f0 * n * (1.0 + b * n * n).sqrt()
}

/// Stretch (0..1) as the stiffness coefficient B (0 to 0.001).
fn stretch(x: f32) -> f32 {
    x.clamp(0.0, 1.0) * 0.001
}

impl Sympathy {
    /// The sum of `voice`'s sympathetic targets this chunk (for tests): zero once no
    /// other voice it heard is busy.
    pub fn drive_target(&self, voice: usize) -> f32 {
        self.target[voice].iter().sum()
    }

    /// The amplitude `voice` last published for partial `k` (for tests).
    pub fn published_amp(&self, voice: usize, k: usize) -> f32 {
        self.published[voice].amp[k]
    }
}

impl Instrument for Sympathy {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.published = vec![Published::default(); SLOTS];
        self.snapshot = vec![Published::default(); SLOTS];
        self.log = vec![[0.0; PARTIALS]; SLOTS];
        self.target_hz = vec![[0.0; PARTIALS]; SLOTS];
        self.target = vec![[0.0; PARTIALS]; SLOTS];
        self.busy = [false; SLOTS];
    }

    fn max_chunk(&self) -> usize {
        CHUNK
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let count = (mac(m::PARTIALS).round() as usize).clamp(4, PARTIALS);
        let exciter = (mac(m::EXCITER).round() as usize).min(2);
        let velocity = ctx.velocity.clamp(0.0, 1.0);
        let hard = (mac(m::HARDNESS) + VEL_HARD * velocity).clamp(0.0, 1.0);
        let f0 = note_hz(ctx.note);
        let len = match exciter {
            0 => (PLUCK.0 * (PLUCK.1 / PLUCK.0).powf(hard) * sr) as usize,
            // a pulse longer than 0.6 periods would barely move the fundamental
            1 => ((STRIKE.0 * (STRIKE.1 / STRIKE.0).powf(hard)).min(0.6 / f0) * sr) as usize,
            // the bow has no attack pulse
            _ => 0,
        };
        let len = if exciter == 2 { 0 } else { len.max(2) };
        let fc = (BRIGHT.0 * (BRIGHT.1 / BRIGHT.0).powf(hard)).min(TOP * sr);
        let norm = 1.0 / (0..count).map(|k| ((k + 1) as f32).powf(-2.0 * TILT)).sum::<f32>().sqrt();
        let key = u32::from(ctx.key);
        self.voices[voice] = Voice {
            count,
            exciter,
            len,
            lp_a: 1.0 - (-TAU * fc / sr).exp(),
            // seeded by the key and velocity, not the slot: a chord sounds the same
            // whichever slots its notes land in
            noise: (0x9E37_79B9 ^ ((velocity * 127.0) as u32 + 1).wrapping_mul(0x85EB_CA6B) ^ (key + 1).wrapping_mul(0xC2B2_AE35)) | 1,
            bow: if exciter == 2 { 1.0 } else { 0.0 },
            norm,
            quiet: false,
            ..Voice::default()
        };
        // what the others hear of it until its first call: its tuning, no level yet
        let b = stretch(mac(m::STRETCH));
        let p = &mut self.published[voice];
        p.count = count;
        for k in 0..PARTIALS {
            p.hz[k] = partial_hz(f0, k, b);
            p.amp[k] = 0.0;
        }
        // the sympathetic rotors run from the note's start at the partials' own
        // frequencies, so their phase doesn't depend on when the first chunk begins
        self.target_hz[voice] = p.hz;
        self.target[voice] = [0.0; PARTIALS];
        p.reach = mac(m::REACH);
        p.coupling = mac(m::COUPLING);
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn finished(&self, voice: usize) -> bool {
        let v = &self.voices[voice];
        v.quiet
    }

    fn begin_chunk(&mut self, _len: usize, busy: &[bool; SLOTS]) {
        self.busy = *busy;
        for (v, &on) in busy.iter().enumerate() {
            if on {
                self.snapshot[v] = self.published[v];
                for k in 0..self.snapshot[v].count {
                    self.log[v][k] = self.snapshot[v].hz[k].max(1e-3).log2();
                }
            } else {
                self.snapshot[v].amp = [0.0; PARTIALS];
                self.snapshot[v].count = 0;
            }
        }
        for (v, &on) in busy.iter().enumerate() {
            if !on {
                self.target[v] = [0.0; PARTIALS];
                continue;
            }
            let me = &self.snapshot[v];
            let (reach, gain) = (me.reach.max(1e-3), LOOP * me.coupling.clamp(0.0, 1.0));
            let cut = 3.0 * reach / 1200.0;
            for k in 0..me.count {
                let lk = self.log[v][k];
                let (mut best, mut hz) = (0.0f32, self.target_hz[v][k]);
                if gain > 0.0 {
                    for (u, &heard) in busy.iter().enumerate() {
                        if u == v || !heard {
                            continue;
                        }
                        let other = &self.snapshot[u];
                        for j in 0..other.count {
                            let a = other.amp[j];
                            let d = self.log[u][j] - lk;
                            if a <= best || d.abs() >= cut {
                                continue;
                            }
                            let c = d * 1200.0 / reach;
                            let s = a * (-c * c).exp();
                            if s > best {
                                best = s;
                                hz = other.hz[j];
                            }
                        }
                    }
                }
                self.target[v][k] = gain * best;
                self.target_hz[v][k] = hz;
            }
            for k in me.count..PARTIALS {
                self.target[v][k] = 0.0;
            }
        }
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let f0 = note_hz(ctx.note);
        let b = stretch(mac(m::STRETCH));
        let decay = mac(m::DECAY).max(0.01);
        let damping = mac(m::DAMPING).clamp(0.0, 1.0);
        let damper = mac(m::DAMPER).max(0.01);
        let buzz = mac(m::BUZZ).clamp(0.0, 1.0);
        let width = mac(m::WIDTH).clamp(0.0, 1.0);
        let tone_a = 1.0 - (-TAU * mac(m::TONE).min(TOP * sr) / sr).exp();
        let follow_a = 1.0 - (-1.0 / (FOLLOW * sr)).exp();
        let v = &mut self.voices[voice];
        if v.released {
            v.rel = (v.rel + n as f32 / (RELEASE * sr)).min(1.0);
        }
        let count = v.count;
        // this call's coefficients, ramped from the last call's
        let mut hz = [0.0f32; PARTIALS];
        let mut c1t = [0.0f32; PARTIALS];
        let mut r2t = [0.0f32; PARTIALS];
        let mut keep = [0.0f32; PARTIALS];
        let mut live = 0;
        for k in 0..count {
            hz[k] = partial_hz(f0, k, b);
            if hz[k] >= TOP * sr {
                break;
            }
            live = k + 1;
            let shorten = 1.0 + damping * k as f32;
            let (ring, damp) = (decay / shorten, damper / shorten);
            let t60 = (ring.ln() + (ring.min(damp).ln() - ring.ln()) * v.rel).exp();
            let rr = (-6.91 / (t60 * sr)).exp();
            keep[k] = rr;
            c1t[k] = 2.0 * rr * (TAU * hz[k] / sr).cos();
            r2t[k] = rr * rr;
        }
        // partials bent above the top fall silent
        for k in live..PARTIALS {
            v.y1[k] = 0.0;
            v.y2[k] = 0.0;
            v.drive[k] = 0.0;
            v.follow[k] = 0.0;
        }
        if v.fresh {
            v.c1 = c1t;
            v.r2 = r2t;
            v.fresh = false;
        }
        let mut done = 0;
        let mut loud = 0.0f32;
        while done < n {
            let len = (n - done).min(PIECE);
            // the exciter and the bow, shared by every partial (with two samples of history)
            let mut ex = [0.0f32; PIECE + 2];
            let mut bw = [0.0f32; PIECE + 2];
            let mut level = [0.0f32; PIECE];
            ex[..2].copy_from_slice(&v.ex);
            bw[..2].copy_from_slice(&v.bw);
            let bow_step = 1.0 / (RELEASE * sr);
            for i in 0..len {
                let mut e = 0.0;
                let mut w = 0.0;
                if v.exciter == 2 || v.at < v.len {
                    v.noise ^= v.noise << 13;
                    v.noise ^= v.noise >> 17;
                    v.noise ^= v.noise << 5;
                    let x = (v.noise as f32 / u32::MAX as f32) * 2.0 - 1.0;
                    v.lp += v.lp_a * (x - v.lp);
                }
                if v.at < v.len {
                    let ph = TAU * v.at as f32 / v.len as f32;
                    let win = 0.5 - 0.5 * ph.cos();
                    e = match v.exciter {
                        // a noise burst in a raised-cosine window, about unit spectrum
                        0 => v.lp * win * (8.0 / (3.0 * v.len as f32)).sqrt() * 2.0,
                        // a raised-cosine pulse of unit area
                        _ => 2.0 * win / v.len as f32,
                    };
                    v.at += 1;
                }
                if v.bow > 0.0 {
                    w = v.lp * v.bow;
                    if v.released {
                        v.bow = (v.bow - bow_step).max(0.0);
                    }
                }
                ex[i + 2] = e;
                bw[i + 2] = w;
                level[i] = v.bow;
            }
            v.ex = [ex[len], ex[len + 1]];
            v.bw = [bw[len], bw[len + 1]];
            let mut sum_l = [0.0f32; PIECE];
            let mut sum_r = [0.0f32; PIECE];
            let total = n as f32;
            let tgt = &self.target[voice];
            let thz = &self.target_hz[voice];
            for k in 0..live {
                let tilt = ((k + 1) as f32).powf(-TILT);
                let h = 0.5 * tilt;
                let hb = ROSIN * tilt * (1.0 - keep[k]).sqrt();
                // the bow's sine through a gain that makes the resonator's peak 1
                let wk = TAU * hz[k] / sr;
                let rk = keep[k];
                let peak = (1.0 - rk) * (1.0 - 2.0 * rk * (2.0 * wk).cos() + rk * rk).sqrt() / (2.0 * wk.sin()).max(1e-6);
                let bamp = BOW * tilt * peak;
                let (bs, bc) = wk.sin_cos();
                let (mut bre, mut bim) = (v.bre[k], v.bim[k]);
                let [mut bu1, mut bu2] = v.bu[k];
                // the bow's and the sympathetic sine's work, only while they sound
                let bowing = v.exciter == 2 && (level[..len].iter().any(|&b| b > 0.0) || bu1 != 0.0 || bu2 != 0.0);
                // ramp the coefficients across the whole call
                let (dc1, dr2) = ((c1t[k] - v.c1[k]) / total, (r2t[k] - v.r2[k]) / total);
                let mut c1 = v.c1[k] + dc1 * done as f32;
                let mut r2 = v.r2[k] + dr2 * done as f32;
                let (mut y1, mut y2) = (v.y1[k], v.y2[k]);
                // the sympathetic sine: a rotor at the partner's frequency, its amplitude
                // moving toward the target at this partial's own decay rate
                let (rs, rc) = (TAU * thz[k] / sr).sin_cos();
                let (mut re, mut im) = (v.re[k], v.im[k]);
                let mut d = v.drive[k];
                let (target, chase) = (tgt[k], 1.0 - keep[k]);
                let singing = target > 0.0 || d > 0.0;
                let mut fol = v.follow[k];
                // odd partials a little left, even a little right
                let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                let (gs, gc) = (FRAC_PI_4 * (1.0 + 0.6 * width * side)).sin_cos();
                let (gl, gr) = (gc * SQRT_2, gs * SQRT_2);
                for i in 0..len {
                    c1 += dc1;
                    r2 += dr2;
                    let mut x = h * (ex[i + 2] - ex[i]);
                    if bowing {
                        let nb = bre * bc - bim * bs;
                        bim = bre * bs + bim * bc;
                        bre = nb;
                        let bu0 = bamp * level[i] * bim;
                        x += hb * (bw[i + 2] - bw[i]) + bu0 - bu2;
                        bu2 = bu1;
                        bu1 = bu0;
                    }
                    let y = c1 * y1 - r2 * y2 + x;
                    y2 = y1;
                    y1 = y;
                    let mut out = y;
                    // the rotor runs even while silent, so its phase stays the note's
                    let nre = re * rc - im * rs;
                    im = re * rs + im * rc;
                    re = nre;
                    if singing {
                        d += (target - d) * chase;
                        out += d * im;
                    }
                    fol += (y.abs() - fol) * follow_a;
                    sum_l[i] += out * gl;
                    sum_r[i] += out * gr;
                }
                // the rotor's length drifts with rounding: put it back on the circle
                let g = 1.0 / (re * re + im * im).sqrt();
                v.re[k] = re * g;
                v.im[k] = im * g;
                let g = 1.0 / (bre * bre + bim * bim).sqrt();
                v.bre[k] = bre * g;
                v.bim[k] = bim * g;
                v.bu[k] = [bu1, bu2];
                v.y1[k] = if y1.abs() < 1e-20 { 0.0 } else { y1 };
                v.y2[k] = if y2.abs() < 1e-20 { 0.0 } else { y2 };
                v.drive[k] = if d < 1e-20 { 0.0 } else { d };
                v.follow[k] = fol;
            }
            // Buzz's one-sided bridge, the Tone low-pass, the level
            let gain = LEVEL * v.norm;
            let dc_r = 1.0 - TAU * 20.0 / sr;
            for i in 0..len {
                for (ch, x) in [sum_l[i], sum_r[i]].into_iter().enumerate() {
                    let y = x - buzz * soft_limit((x - BRIDGE).max(0.0));
                    let [x1, y1] = v.dc[ch];
                    let y = y - x1 + dc_r * y1;
                    v.dc[ch] = [x - buzz * soft_limit((x - BRIDGE).max(0.0)), if y.abs() < 1e-20 { 0.0 } else { y }];
                    v.tone[ch] += tone_a * (y - v.tone[ch]);
                    loud = loud.max(v.tone[ch].abs());
                    let o = ceiling(gain * v.tone[ch]);
                    if ch == 0 {
                        l[done + i] = o;
                    } else {
                        r[done + i] = o;
                    }
                }
            }
            done += len;
        }
        v.c1 = c1t;
        v.r2 = r2t;
        for t in &mut v.tone {
            if t.abs() < 1e-20 {
                *t = 0.0;
            }
        }
        v.age += n;
        let ringing = v.follow[..live].iter().any(|&f| f > SILENT) || v.drive[..live].iter().any(|&d| d > SILENT);
        v.quiet = v.age > (0.05 * sr) as usize && v.at >= v.len && v.bow <= 0.0 && !ringing && loud < SILENT;
        // what the others hear next chunk
        let p = &mut self.published[voice];
        p.count = count;
        for k in 0..PARTIALS {
            p.hz[k] = if k < count { partial_hz(f0, k, b) } else { 0.0 };
            p.amp[k] = if k < live { v.follow[k] * FRAC_PI_2 + FEED * v.drive[k] } else { 0.0 };
        }
        p.reach = mac(m::REACH);
        p.coupling = mac(m::COUPLING);
    }

    /// The held notes: [notes, partials, reach (cents), B], then for each note (`voice`
    /// first, then the others) its f0 and its partials' levels, 0..1 over the loudest.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        let count = v.count;
        let room = (SCOPE - 4) / (1 + count);
        let mut chosen = [0usize; SLOTS];
        let mut notes = 0;
        chosen[0] = voice;
        notes += 1;
        for u in 0..SLOTS {
            if notes >= room {
                break;
            }
            if u != voice && self.busy[u] && self.published[u].count > 0 {
                chosen[notes] = u;
                notes += 1;
            }
        }
        let top = chosen[..notes].iter().flat_map(|&u| self.published[u].amp.iter().take(count)).fold(1e-9f32, |m, &a| m.max(a));
        out[0] = notes as f32;
        out[1] = count as f32;
        out[2] = self.published[voice].reach;
        // B from the published tuning: f1 / f0 = 2 √(1 + 4B) / √(1 + B)
        let p = &self.published[voice];
        let ratio = if p.hz[0] > 0.0 { p.hz[1] / (2.0 * p.hz[0]) } else { 1.0 };
        out[3] = ((ratio * ratio - 1.0) / (4.0 - ratio * ratio)).max(0.0);
        let mut at = 4;
        for &u in &chosen[..notes] {
            let p = &self.published[u];
            out[at] = p.hz[0] / (1.0 + out[3]).sqrt();
            at += 1;
            for k in 0..count {
                out[at] = (p.amp[k] / top).clamp(0.0, 1.0);
                at += 1;
            }
        }
        at
    }
}
