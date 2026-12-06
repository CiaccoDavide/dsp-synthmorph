//! Ivory's body (D94): the soundboard every string of the piano shares, the mics that
//! listen to it, and the lid. It runs once per part on the strings' summed bridge
//! force, through `Instrument::post`.
//!
//! **The input** is the bridge force in two zones: left is where the bass bridge meets
//! the board, right the treble bridge (each voice splits its force by its key).
//!
//! **The soundboard** is a ribbed, orthotropic plate. Below about 1.5 kHz it is its
//! modes: the plate's `(m, n)` modes, `f ∝ √((m/a)⁴ + 2 c (m/a)² (n/b)² + e (n/b)⁴)`,
//! scaled so the first sits where a real board's does (about 50 Hz on the concert
//! grand), each decaying at `π η f` (loss factor η), driven by its shape at the two
//! bridge points and heard by its shape under each mic. Above, the modes are too dense
//! to matter one by one, so a small feedback delay network (8 lines, 3 to 13 ms) gives
//! the same short, dense ring. A direct path, high-passed (a board radiates little
//! below its first mode), carries the bridge force itself.
//!
//! **The mics** are points over the board, each with its own mix of the two bridges:
//! Player (on the bench: bass left, treble right), Close (inside the lid: wider and
//! brighter) and Audience (in the hall: mirrored, narrower, darker).
//!
//! **The lid** is a high shelf and its reflection: Closed is darker and quieter with no
//! reflection; Half and Open brighter, with a short reflection off the lid.
//!
//! **Soundboard** sets how much of the body you hear and how long it rings.

use std::f32::consts::PI;

/// Body modes at most, and the highest (Hz).
pub const MAX_BODY_MODES: usize = 160;
const BODY_TOP_HZ: f32 = 1500.0;
/// The FDN's line lengths at 48 kHz (prime, 3 to 13 ms).
const FDN_DELAYS: [usize; 8] = [149, 211, 263, 337, 397, 463, 541, 613];
/// The body's output gain: a full-velocity note peaks near −6 dBFS at the defaults.
const OUT_GAIN: f32 = 1.6;
/// The board's stiffness across the grain against along it, and the coupling term:
/// spruce is about twelve times softer across, the ribs give some of it back. (The
/// mode count hardly depends on them: a plate whose first mode is at 48 Hz has about
/// 45 modes below 1.5 kHz, a mode every 30 Hz, as measured boards have.)
const ACROSS: f32 = 0.06;
const CROSS: f32 = 0.2;
/// The plate's loss factor at Soundboard 0.5.
const LOSS: f32 = 0.04;

/// A piano's board: its size (m), its first mode (Hz) and where the two bridges meet it
/// (as shares of the size).
struct Board {
    a: f32,
    b: f32,
    first: f32,
    bass: (f32, f32),
    treble: (f32, f32),
}

const BOARDS: [Board; 3] = [
    Board { a: 2.0, b: 1.4, first: 48.0, bass: (0.22, 0.58), treble: (0.74, 0.3) },
    Board { a: 1.6, b: 1.3, first: 58.0, bass: (0.24, 0.55), treble: (0.72, 0.32) },
    Board { a: 1.4, b: 1.2, first: 72.0, bass: (0.28, 0.5), treble: (0.7, 0.36) },
];

/// A mic: the board points its two channels hear (each near the bridge on its side, so
/// it hears that bridge's notes best: the board answers most strongly near where it is
/// driven), and how much of each bridge's direct sound each channel gets,
/// `[[bass, treble] left, [bass, treble] right]`.
struct Mic {
    points: [(f32, f32); 2],
    direct: [[f32; 2]; 2],
    /// The share of the high band (the FDN) it hears.
    air: f32,
}

const MICS: [Mic; 3] = [
    Mic { points: [(0.27, 0.62), (0.69, 0.36)], direct: [[0.8, 0.35], [0.35, 0.8]], air: 1.0 },
    Mic { points: [(0.23, 0.56), (0.75, 0.31)], direct: [[1.0, 0.15], [0.15, 1.0]], air: 1.4 },
    Mic { points: [(0.66, 0.38), (0.3, 0.52)], direct: [[0.45, 0.7], [0.7, 0.45]], air: 0.7 },
];

/// The lid: high-shelf gain, overall gain and the reflection's gain.
const LIDS: [(f32, f32, f32); 3] = [(0.4, 0.75, 0.0), (0.7, 0.9, 0.2), (1.0, 1.0, 0.3)];

/// One piano model's modes: frequency, and the shape at each bridge and mic point.
struct Modes {
    count: usize,
    hz: Vec<f32>,
    drive: [Vec<f32>; 2],
    /// `[mic][channel][mode]`.
    pick: [[Vec<f32>; 2]; 3],
}

fn shape(m: usize, n: usize, (x, y): (f32, f32)) -> f32 {
    (m as f32 * PI * x).sin() * (n as f32 * PI * y).sin()
}

impl Modes {
    fn new(model: usize) -> Self {
        let board = &BOARDS[model];
        let raw = |m: usize, n: usize| {
            let (u, v) = (m as f32 / board.a, n as f32 / board.b);
            // along the grain the board is stiffer; the ribs stiffen it across
            (u.powi(4) + 2.0 * CROSS * u * u * v * v + ACROSS * v.powi(4)).sqrt()
        };
        let scale = board.first / raw(1, 1);
        let mut found = Vec::new();
        for m in 1..40 {
            for n in 1..40 {
                let f = scale * raw(m, n);
                if f < BODY_TOP_HZ {
                    found.push((f, m, n));
                }
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.truncate(MAX_BODY_MODES);
        let count = found.len();
        let v = || vec![0.0f32; MAX_BODY_MODES];
        let mut s = Self { count, hz: v(), drive: [v(), v()], pick: std::array::from_fn(|_| [v(), v()]) };
        for (i, &(f, m, n)) in found.iter().enumerate() {
            s.hz[i] = f;
            s.drive[0][i] = shape(m, n, board.bass);
            s.drive[1][i] = shape(m, n, board.treble);
            // a mode radiates better the higher it is (low ones cancel themselves)
            let radiate = f / (f + 150.0);
            for (k, mic) in MICS.iter().enumerate() {
                for c in 0..2 {
                    s.pick[k][c][i] = shape(m, n, mic.points[c]) * radiate;
                }
            }
        }
        s
    }
}

/// A one-pole filter's coefficient for corner `hz`.
fn pole(hz: f32, sr: f32) -> f32 {
    (-2.0 * PI * hz / sr).exp()
}

pub struct Body {
    sr: f32,
    models: Vec<Modes>,
    /// The modes' state (once per bridge: bass, then treble) and per-sample rotation for
    /// the current model and Soundboard.
    zr: Vec<f32>,
    zi: Vec<f32>,
    cr: Vec<f32>,
    ci: Vec<f32>,
    /// Each mode's input weight (`1 − r`, so each peaks at 1), and the norm that gives
    /// the whole bank unit gain on noise.
    input: Vec<f32>,
    norm: f32,
    model: usize,
    soundboard: f32,
    /// The FDN: lines, write position, per-line gain, and the input's high-pass.
    lines: Vec<Vec<f32>>,
    delays: [usize; 8],
    pos: usize,
    fdn_gain: [f32; 8],
    hp_in: f32,
    hp_state: [f32; 2],
    /// The direct path's high-pass state per channel and coefficient.
    direct_hp: [f32; 2],
    direct_x: [f32; 2],
    direct_pole: f32,
    /// The lid: shelf state per channel, its corner, and the reflection lines.
    shelf: [f32; 2],
    shelf_pole: f32,
    reflect: [Vec<f32>; 2],
    reflect_len: [usize; 2],
    reflect_pos: usize,
    /// The last mic, for a crossfade when it changes, and the last call's loudest output.
    mic: usize,
    level: f32,
}

impl Default for Body {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}

impl Body {
    pub fn new(sr: f32) -> Self {
        let scale = sr / 48_000.0;
        let delays = FDN_DELAYS.map(|d| ((d as f32 * scale) as usize).max(8));
        let reflect_len = [((0.0029 * sr) as usize).max(1), ((0.0037 * sr) as usize).max(1)];
        let v = || vec![0.0f32; MAX_BODY_MODES];
        let mut s = Self {
            sr,
            models: (0..3).map(Modes::new).collect(),
            zr: vec![0.0; 2 * MAX_BODY_MODES],
            zi: vec![0.0; 2 * MAX_BODY_MODES],
            cr: v(),
            ci: v(),
            input: v(),
            norm: 1.0,
            model: usize::MAX,
            soundboard: f32::NAN,
            lines: delays.iter().map(|&d| vec![0.0; d]).collect(),
            delays,
            pos: 0,
            fdn_gain: [0.0; 8],
            hp_in: pole(1200.0, sr),
            hp_state: [0.0; 2],
            direct_hp: [0.0; 2],
            direct_x: [0.0; 2],
            direct_pole: pole(45.0, sr),
            shelf: [0.0; 2],
            shelf_pole: pole(1500.0, sr),
            reflect: [vec![0.0; reflect_len[0]], vec![0.0; reflect_len[1]]],
            reflect_len,
            reflect_pos: 0,
            mic: 0,
            level: 0.0,
        };
        s.set(0, 0.5);
        s
    }

    /// The model's modes and the decays for Soundboard `sb`, keeping the state.
    fn set(&mut self, model: usize, sb: f32) {
        if model == self.model && sb == self.soundboard {
            return;
        }
        if model != self.model {
            self.zr.fill(0.0);
            self.zi.fill(0.0);
        }
        self.model = model;
        self.soundboard = sb;
        let modes = &self.models[model];
        // Soundboard lengthens the ring: the loss falls from 1.6× to 0.4× as it rises
        let eta = LOSS * (1.6 - 1.2 * sb);
        let mut energy = 0.0;
        for i in 0..modes.count {
            let f = modes.hz[i];
            let r = (-PI * eta * f / self.sr).exp();
            let w = 2.0 * PI * f / self.sr;
            self.cr[i] = r * w.cos();
            self.ci[i] = r * w.sin();
            self.input[i] = 1.0 - r;
            // a resonator with input 1 − r rings with energy (1 − r)² / (1 − r²) / 2
            let e = (1.0 - r) * (1.0 - r) / (1.0 - r * r) * 0.5;
            let d = 0.5 * (modes.drive[0][i].powi(2) + modes.drive[1][i].powi(2));
            let p = 0.5 * (modes.pick[0][0][i].powi(2) + modes.pick[0][1][i].powi(2));
            energy += e * d * p;
        }
        // unit gain on noise, Player mic, either bridge
        self.norm = 1.0 / energy.max(1e-12).sqrt() * 0.05;
        // the high band rings for 0.08 s at Soundboard 0, 0.3 s at 1
        let t60 = 0.08 + 0.22 * sb;
        for (g, &d) in self.fdn_gain.iter_mut().zip(&self.delays) {
            *g = (10.0f32).powf(-3.0 * d as f32 / (t60 * self.sr));
        }
    }

    /// For tests: the body modes' frequencies on piano `model`.
    pub fn mode_hz(&self, model: usize) -> &[f32] {
        let m = &self.models[model.min(2)];
        &m.hz[..m.count]
    }

    /// Whether the body still rings.
    pub fn ringing(&self) -> bool {
        self.level > 1e-6
    }

    /// One chunk: `l` and `r` hold the bass and treble bridge forces and get the mics'
    /// output, for piano `model`, `mic`, `lid` and Soundboard `sb` (0..1).
    pub fn process(&mut self, model: usize, mic: usize, lid: usize, sb: f32, l: &mut [f32], r: &mut [f32]) {
        self.set(model.min(2), sb.clamp(0.0, 1.0));
        let mic = mic.min(2);
        let old = self.mic;
        self.mic = mic;
        let n = self.models[self.model].count;
        let (shelf_gain, lid_gain, reflect_gain) = LIDS[lid.min(2)];
        // how much of the body you hear against the direct sound
        let body = 0.35 + 0.5 * sb;
        let len = l.len();
        let mut level = 0.0f32;
        for t in 0..len {
            let (bass, treble) = (l[t], r[t]);
            // the modes: driven at both bridges, heard at both mic points
            let modes = &self.models[self.model];
            let mut out = [0.0f32; 2];
            let mut out_old = [0.0f32; 2];
            // the board rings twice over, once for what each bridge put in, so that each
            // channel can hear more of the bridge on its side (as the mic's direct mix)
            let (wn, wo) = (&MICS[mic].direct, &MICS[old].direct);
            for side in 0..2 {
                let force = if side == 0 { bass } else { treble };
                let o = side * MAX_BODY_MODES;
                let mut heard = [0.0f32; 2];
                let mut heard_old = [0.0f32; 2];
                for i in 0..n {
                    let x = force * modes.drive[side][i] * self.input[i];
                    let a = self.zr[o + i] + x;
                    let b = self.zi[o + i];
                    let zi = a * self.ci[i] + b * self.cr[i];
                    self.zr[o + i] = a * self.cr[i] - b * self.ci[i];
                    self.zi[o + i] = zi;
                    heard[0] += zi * modes.pick[mic][0][i];
                    heard[1] += zi * modes.pick[mic][1][i];
                    if old != mic {
                        heard_old[0] += zi * modes.pick[old][0][i];
                        heard_old[1] += zi * modes.pick[old][1][i];
                    }
                }
                for c in 0..2 {
                    out[c] += heard[c] * wn[c][side];
                    out_old[c] += heard_old[c] * wo[c][side];
                }
            }
            if old != mic {
                // a new mic fades in over the chunk
                let k = (t + 1) as f32 / len as f32;
                out[0] = out_old[0] + (out[0] - out_old[0]) * k;
                out[1] = out_old[1] + (out[1] - out_old[1]) * k;
            }
            // the high band: each bridge's force, high-passed, into the lines on its side
            let mut hp = [0.0f32; 2];
            for (k, x) in [bass, treble].into_iter().enumerate() {
                hp[k] = x - self.hp_state[k];
                self.hp_state[k] = x + self.hp_in * (self.hp_state[k] - x);
            }
            let mut taps = [0.0f32; 8];
            for (k, tap) in taps.iter_mut().enumerate() {
                let d = self.delays[k];
                *tap = self.lines[k][(self.pos + d - 1) % d] * self.fdn_gain[k];
            }
            // a Hadamard mix of 8 (three butterflies), normalised
            let mut h = taps;
            let mut span = 1;
            while span < 8 {
                for i in (0..8).step_by(span * 2) {
                    for j in i..i + span {
                        let (a, b) = (h[j], h[j + span]);
                        h[j] = a + b;
                        h[j + span] = a - b;
                    }
                }
                span *= 2;
            }
            for (k, v) in h.iter().enumerate() {
                let d = self.delays[k];
                let sign = if k % 4 < 2 { 1.0 } else { -1.0 };
                self.lines[k][self.pos % d] = v * 0.353_553_4 + sign * hp[k % 2] * 0.35;
            }
            self.pos = (self.pos + 1) % (2 * 3 * 5 * 7 * 11 * 13 * 17 * 19);
            let air = MICS[mic].air * 0.5;
            let hi = [(taps[0] + taps[2] + taps[4] + taps[6]) * air, (taps[1] + taps[3] + taps[5] + taps[7]) * air];
            // the direct sound, high-passed
            let dm = &MICS[mic].direct;
            for (c, w) in dm.iter().enumerate() {
                let x = bass * w[0] + treble * w[1];
                // one-pole high-pass: y = p (y + x − x₋₁)
                self.direct_hp[c] = self.direct_pole * (self.direct_hp[c] + x - self.direct_x[c]);
                self.direct_x[c] = x;
            }
            for c in 0..2 {
                let y = self.direct_hp[c] * (1.0 - 0.5 * body) + (out[c] * self.norm + hi[c]) * body;
                // the lid: a high shelf (the low part passes, the high part scaled)
                self.shelf[c] = y + self.shelf_pole * (self.shelf[c] - y);
                let lo = self.shelf[c];
                let shelved = lo + (y - lo) * shelf_gain;
                // and its reflection
                let line = &mut self.reflect[c];
                let p = self.reflect_pos % self.reflect_len[c];
                let echo = line[p];
                line[p] = shelved;
                let v = (shelved + reflect_gain * echo) * lid_gain * OUT_GAIN;
                level = level.max(v.abs());
                if c == 0 {
                    l[t] = v;
                } else {
                    r[t] = v;
                }
            }
            self.reflect_pos = (self.reflect_pos + 1) % (self.reflect_len[0] * self.reflect_len[1]);
        }
        self.level = level;
        // flush the tiny values a dying body leaves
        for z in self.zr.iter_mut().chain(self.zi.iter_mut()) {
            if z.abs() < 1e-20 {
                *z = 0.0;
            }
        }
        for line in self.lines.iter_mut().chain(self.reflect.iter_mut()) {
            for z in line.iter_mut() {
                if z.abs() < 1e-20 {
                    *z = 0.0;
                }
            }
        }
        for z in self.direct_hp.iter_mut().chain(self.shelf.iter_mut()).chain(self.hp_state.iter_mut()) {
            if z.abs() < 1e-20 {
                *z = 0.0;
            }
        }
    }
}
