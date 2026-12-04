//! A feedback delay network reverb: a pre-delay, four allpass diffusers, then eight
//! delay lines mixed through an orthogonal (Hadamard) matrix. Each line's gain is set
//! from its length so the whole network falls 60 dB in the Decay time (RT60); a
//! one-pole low-pass in each line darkens the tail without changing the bass's decay.

use super::Line;

const LINES: usize = 8;
/// Line lengths at 48 kHz for Size 1, before scaling: mutually prime.
const LENGTHS: [f32; LINES] = [1031.0, 1327.0, 1523.0, 1871.0, 2053.0, 2311.0, 2539.0, 2803.0];
/// Size 0 .. 1 scales the lengths by this range.
const SIZE_MIN: f32 = 0.35;
const SIZE_MAX: f32 = 1.25;
const DIFFUSERS: [f32; 4] = [142.0, 107.0, 379.0, 277.0];
const DIFFUSION: f32 = 0.6;
pub const MAX_PREDELAY: f32 = 0.2;
/// Output gain: keeps a full-level input's tail around full level.
const OUT: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbParams {
    pub on: bool,
    /// 0 small .. 1 large.
    pub size: f32,
    /// RT60, seconds.
    pub decay: f32,
    /// 0 bright .. 1 dark tail.
    pub damp: f32,
    /// Seconds before the reverb starts.
    pub predelay: f32,
    /// Output level, 0..1.
    pub level: f32,
}

impl Default for ReverbParams {
    fn default() -> Self {
        Self { on: true, size: 0.5, decay: 2.0, damp: 0.3, predelay: 0.01, level: 0.5 }
    }
}

impl ReverbParams {
    /// Until it is 60 dB down, plus its pre-delay and longest line.
    pub fn tail(&self) -> f32 {
        self.predelay.clamp(0.0, MAX_PREDELAY) + self.decay.clamp(0.1, 60.0) + LENGTHS[LINES - 1] * SIZE_MAX / 48_000.0
    }
}

pub struct Reverb {
    pre: Line,
    diffusers: [Line; 4],
    lines: [Line; LINES],
    lp: [f32; LINES],
    /// Line lengths and gains for the settings in `cached` (size scale, decay samples).
    len: [usize; LINES],
    gain: [f32; LINES],
    cached: (f32, f32),
    sample_rate: f32,
}

impl Reverb {
    pub fn new(sample_rate: f32) -> Self {
        let k = sample_rate / 48_000.0;
        Self {
            pre: Line::new((MAX_PREDELAY * sample_rate) as usize + 2),
            diffusers: DIFFUSERS.map(|d| Line::new((d * k) as usize + 2)),
            lines: LENGTHS.map(|d| Line::new((d * SIZE_MAX * k) as usize + 2)),
            lp: [0.0; LINES],
            len: [1; LINES],
            gain: [0.0; LINES],
            cached: (-1.0, -1.0),
            sample_rate,
        }
    }

    pub fn reset(&mut self) {
        self.pre.clear();
        for l in self.diffusers.iter_mut().chain(&mut self.lines) {
            l.clear();
        }
        self.lp = [0.0; LINES];
    }

    pub fn process(&mut self, in_l: &[f32], in_r: &[f32], out_l: &mut [f32], out_r: &mut [f32], p: &ReverbParams) {
        for i in 0..out_l.len() {
            (out_l[i], out_r[i]) = self.tick(in_l[i], in_r[i], p);
        }
    }

    /// One sample in, one stereo sample out (wet only).
    pub fn tick(&mut self, in_l: f32, in_r: f32, p: &ReverbParams) -> (f32, f32) {
        let k = self.sample_rate / 48_000.0;
        let scale = (SIZE_MIN + (SIZE_MAX - SIZE_MIN) * p.size.clamp(0.0, 1.0)) * k;
        let decay = p.decay.clamp(0.1, 60.0) * self.sample_rate;
        let a = 1.0 - 0.85 * p.damp.clamp(0.0, 1.0);

        // pre-delay (0 = straight through)
        self.pre.write(0.5 * (in_l + in_r));
        let pd = (p.predelay.clamp(0.0, MAX_PREDELAY) * self.sample_rate).round() as usize;
        let mut x = if pd == 0 { 0.5 * (in_l + in_r) } else { self.pre.read_int(pd) };
        // allpass diffusion: x -> y = -g x + d, write x + g y
        for (line, len) in self.diffusers.iter_mut().zip(DIFFUSERS) {
            let d = line.read_int((len * k) as usize);
            let y = -DIFFUSION * x + d;
            line.write(x + DIFFUSION * y);
            x = y;
        }
        // the lines' outputs, mixed through a Hadamard matrix (orthogonal: no gain)
        if self.cached != (scale, decay) {
            self.cached = (scale, decay);
            for ((len, gain), base) in self.len.iter_mut().zip(&mut self.gain).zip(LENGTHS) {
                *len = (base * scale).round().max(1.0) as usize;
                // 60 dB over `decay` samples, for a trip through a line of this length
                *gain = (10f32).powf(-3.0 * *len as f32 / decay);
            }
        }
        let v: [f32; LINES] = std::array::from_fn(|j| self.lines[j].read_int(self.len[j]));
        let (ol, or) = (v[0] - v[1] + v[2] - v[3] + v[4] - v[5] + v[6] - v[7], v[0] + v[1] - v[2] - v[3] + v[4] + v[5] - v[6] - v[7]);
        let mut h = v;
        let mut step = 1;
        while step < LINES {
            for b in (0..LINES).step_by(2 * step) {
                for j in b..b + step {
                    let (s, t) = (h[j], h[j + step]);
                    h[j] = s + t;
                    h[j + step] = s - t;
                }
            }
            step *= 2;
        }
        let norm = 1.0 / (LINES as f32).sqrt();
        for (j, ((line, lp), (h, gain))) in self.lines.iter_mut().zip(&mut self.lp).zip(h.iter().zip(&self.gain)).enumerate() {
            let y = h * norm * gain;
            *lp = crate::dsp::flush(*lp + a * (y - *lp));
            let sign = if j % 2 == 0 { 1.0 } else { -1.0 };
            line.write(*lp + sign * x);
        }
        (OUT * ol * norm, OUT * or * norm)
    }
}
