//! "Orbit": an oscillator that is a chaotic system. Each voice runs a strange attractor
//! (Rössler, Lorenz or a Chua double scroll), time-scaled so its orbit cycles at about
//! the note's frequency, and Order pulls it onto a clean orbit locked to the note.
//!
//! - **Integration:** the state (x, y, z) takes a midpoint (RK2) step per sample, more
//!   on high notes (at least 128 steps per cycle, up to 16 a sample, so the attractor
//!   runs at most at an eighth of the sample rate), with the step set
//!   from the note: `h = period × f0 × Speed / sample rate`, where `period` is the
//!   system's reference cycle in its own time ([`System::period`], checked by a test).
//! - **Chaos** sets each system's main parameter, from a simple orbit to full chaos:
//!   Rössler's c (2.5 to 9, through its period doublings), Lorenz's ρ (25 to 45: below
//!   about 24.7 it falls into a fixed point and goes silent) and the double scroll's α
//!   (8 to 10).
//! - **Order** is a forcing term on x, `k × (R cos φ − x)`, where φ is a phasor at the
//!   note's pitch (f0, not f0 × Speed: Speed changes the timbre and the note stays in
//!   tune) and R the attractor's own size at this Chaos. `k` is Order × each system's
//!   strength × its angular speed. Enough of it entrains the attractor: a periodic tone
//!   at exactly f0. None lets it run free.
//! - **Output** projects the state (X, Y, Z, X+Y or X+Z, each normalized by the
//!   attractor's size), then a 10 Hz DC blocker, Drive (`tanh`, normalized), another DC blocker at 2 Hz (saturation makes an offset of its own), a knee above 0.9, Tone (two one-poles)
//!   and the output gain.
//! - **Bounds:** the double scroll's diode has outer segments that pull back (the
//!   textbook three-segment one escapes when forced). A state that is not finite or
//!   leaves the system's box is put back on its start point and counted; a test checks
//!   the count stays at zero.
//! - **Note start:** the state starts on one of 8 points of the attractor (chosen by
//!   the slot), kicked by Kick × velocity in a direction seeded by the slot and key.

use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx, SCOPE};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

const SYSTEMS: &[&str] = &["Lorenz", "Rössler", "Double scroll"];
const OUTPUTS: &[&str] = &["X", "Y", "Z", "XY", "XZ"];
/// Points in the live backdrop's trail, spread over [`TRAIL_CYCLES`] note cycles.
const TRAIL: usize = 32;
const TRAIL_CYCLES: f32 = 4.0;
/// Start points per system.
const STARTS: usize = 8;
/// The fewest integration steps per cycle, and the most per sample.
const STEPS_PER_CYCLE: f32 = 128.0;
const MAX_SUB: usize = 16;
/// The output gain: Drive's output is normalized to at most 1, and the 2 Hz blocker
/// after it overshoots a saturated 30 Hz note by about 10 % ([`knee`] catches the rest).
const GAIN: f32 = 0.7;

/// The systems, in `SYSTEMS` order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum System {
    Lorenz,
    Rossler,
    Scroll,
}

impl System {
    pub const ALL: [System; 3] = [System::Lorenz, System::Rossler, System::Scroll];

    /// The reference cycle, in the system's own time: one cycle of the note. Rössler's
    /// is x's period at Chaos 0. The double scroll's is two turns (at Chaos 0 it turns
    /// round one scroll, so free-running it sounds an octave up; Order makes it swap
    /// scrolls every turn). Lorenz has no periodic orbit in its range: its cycle is the
    /// one Order locks most cleanly, about one and a half turns of a wing.
    pub fn period(self) -> f32 {
        match self {
            System::Lorenz => 1.135,
            System::Rossler => 5.77,
            System::Scroll => 4.5,
        }
    }

    /// Order's strength at 1, in units of the system's angular speed.
    fn strength(self) -> f32 {
        match self {
            System::Lorenz => 3.0,
            System::Rossler | System::Scroll => 1.0,
        }
    }

    /// The main parameter at this Chaos (0..1).
    pub fn parameter(self, chaos: f32) -> f32 {
        let c = chaos.clamp(0.0, 1.0);
        match self {
            System::Lorenz => 25.0 + 20.0 * c,
            System::Rossler => 2.5 + 6.5 * c,
            System::Scroll => 8.0 + 2.0 * c,
        }
    }

    /// The attractor's size at parameter `p`: x and y half-widths and z's centre and
    /// half-width, to normalize the output and to size Order's reference.
    fn size(self, p: f32) -> ([f32; 3], f32) {
        match self {
            System::Lorenz => {
                let s = (8.0 / 3.0 * (p - 1.0)).sqrt();
                ([2.0 * s, 2.8 * s, 0.7 * (p - 1.0)], p - 1.0)
            }
            System::Rossler => ([1.7 * p, 1.7 * p, 0.3 * p * p], 0.3 * p * p),
            System::Scroll => ([2.3, 0.45, 3.3], 0.0),
        }
    }

    /// Order's reference amplitude on x at parameter `p`: about the attractor's own
    /// half-width (forcing x much past it makes Rössler's z run away).
    fn reference(self, p: f32) -> f32 {
        match self {
            System::Lorenz => 2.0 * (8.0 / 3.0 * (p - 1.0)).sqrt(),
            System::Rossler => 1.7 * p,
            System::Scroll => 2.3,
        }
    }

    /// The box the state never leaves in normal use.
    fn bounds(self) -> [f32; 3] {
        match self {
            System::Lorenz => [100.0, 150.0, 200.0],
            System::Rossler => [80.0, 80.0, 400.0],
            System::Scroll => [10.0, 5.0, 20.0],
        }
    }

    /// The first state, before the attractor is run to find the start points.
    fn seed(self) -> [f32; 3] {
        match self {
            System::Lorenz => [1.0, 1.0, 20.0],
            System::Rossler => [1.0, 1.0, 0.0],
            System::Scroll => [0.7, 0.0, 0.0],
        }
    }
}

/// Leaves |x| under 0.9 alone and bends the rest under 1: the blocker after Drive can
/// still overshoot a saturated orbit slowed to a few hertz (Speed 0.25 on a low note).
#[inline]
fn knee(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.9 { x } else { x.signum() * (0.9 + 0.1 * ((a - 0.9) / 0.1).tanh()) }
}

/// The double scroll's diode: slope -8/7 inside ±1, -5/7 out to ±3, then +2.
fn diode(x: f32) -> f32 {
    const M0: f32 = -8.0 / 7.0;
    const M1: f32 = -5.0 / 7.0;
    const M2: f32 = 2.0;
    const E: f32 = 3.0;
    M2 * x + 0.5 * (M0 - M1) * ((x + 1.0).abs() - (x - 1.0).abs()) + 0.5 * (M1 - M2) * ((x + E).abs() - (x - E).abs())
}

/// The system's velocity at (x, y, z) with parameter `p`.
#[inline]
fn deriv(sys: System, x: f32, y: f32, z: f32, p: f32) -> (f32, f32, f32) {
    match sys {
        System::Lorenz => (10.0 * (y - x), x * (p - z) - y, x * y - 8.0 / 3.0 * z),
        System::Rossler => (-y - z, x + 0.2 * y, 0.2 + z * (x - p)),
        System::Scroll => (p * (y - x - diode(x)), x - y + z, -100.0 / 7.0 * y),
    }
}

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const SYSTEM: usize = 0;
    pub const CHAOS: usize = 1;
    pub const ORDER: usize = 2;
    pub const OUTPUT: usize = 3;
    pub const TONE: usize = 4;
    pub const DRIVE: usize = 5;
    pub const RATE: usize = 6;
    pub const KICK: usize = 7;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "orbit",
    name: "Orbit",
    blurb: "A chaotic attractor tamed to the note: from pure tones to living, unstable noise",
    macros: &[
        MacroSpec::new("system", "System", (0.0, 2.0, 1.0), "", MacroScale::Choice(SYSTEMS)).with_blurb("Which chaotic system runs"),
        MacroSpec::new("chaos", "Chaos", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("The system's main parameter: a simple orbit to full chaos"),
        MacroSpec::new("order", "Order", (0.0, 1.0, 0.7), "%", MacroScale::Linear).with_blurb("How hard the orbit is locked to the note: wild to stable"),
        MacroSpec::new("output", "Output", (0.0, 4.0, 0.0), "", MacroScale::Choice(OUTPUTS)).with_blurb("Which part of the orbit you hear: different waveforms"),
        MacroSpec::new("tone", "Tone", (200.0, 16_000.0, 6000.0), "Hz", MacroScale::Log).with_blurb("A low-pass on the output"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Soft saturation"),
        MacroSpec::new("rate", "Speed", (0.25, 4.0, 1.0), "×", MacroScale::Log).with_blurb("Runs the attractor faster or slower against the note: a different timbre, the same pitch"),
        MacroSpec::new("jitter", "Kick", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("How hard each note start pushes the state off its orbit"),
    ],
};

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    s: [f32; 3],
    /// The reference phasor (cos, sin) at the note's pitch.
    ref_c: f32,
    ref_s: f32,
    /// The DC blocker's last input and output, and the Tone low-passes.
    dc_x: [f32; 2],
    dc_y: [f32; 2],
    lp: [f32; 2],
    /// The start point it goes back to if it ever escapes.
    start: [f32; 3],
    system: usize,
    /// The last points seen, normalized (x and y; x and z for Lorenz, its butterfly), a ring.
    trail: [[f32; 2]; TRAIL],
    trail_at: usize,
    /// Samples until the next trail point.
    trail_wait: f32,
}

#[derive(Default)]
pub struct Orbit {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Points on each system's attractor (at the default Chaos), found in `reset`.
    starts: [[[f32; 3]; STARTS]; 3],
    /// How many times a state escaped and was put back (a test checks it stays 0).
    escapes: u32,
}

fn mac(ctx: &VoiceCtx, i: usize) -> f32 {
    INFO.macros[i].map(ctx.macros[i])
}

fn system(ctx: &VoiceCtx) -> System {
    System::ALL[(mac(ctx, m::SYSTEM).round() as usize).min(2)]
}

/// Run `sys` from its seed for `cycles` cycles, `steps` per cycle: for the start points
/// and for measuring the period.
fn settle(sys: System, chaos: f32, cycles: usize, steps: usize, mut each: impl FnMut([f32; 3])) {
    let p = sys.parameter(chaos);
    let h = sys.period() / steps as f32;
    let [mut x, mut y, mut z] = sys.seed();
    for _ in 0..cycles * steps {
        let (a, b, c) = deriv(sys, x, y, z, p);
        let (a, b, c) = deriv(sys, x + 0.5 * h * a, y + 0.5 * h * b, z + 0.5 * h * c, p);
        x += h * a;
        y += h * b;
        z += h * c;
        each([x, y, z]);
    }
}

/// The free-running system's x, sampled `steps` times per nominal cycle for `cycles`
/// cycles after a transient: for tests that measure its period.
#[doc(hidden)]
pub fn free_run(sys: System, chaos: f32, cycles: usize, steps: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(cycles * steps);
    let skip = 50 * steps;
    let mut i = 0;
    settle(sys, chaos, cycles + 50, steps, |s| {
        if i >= skip {
            out.push(s[0]);
        }
        i += 1;
    });
    out
}

impl Orbit {
    /// How many times a voice's state has escaped its box and been reset: for tests.
    #[doc(hidden)]
    pub fn escapes(&self) -> u32 {
        self.escapes
    }
}

impl Instrument for Orbit {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    /// The trail: the last 32 points' normalized pairs (see `trail`), oldest first.
    fn scope(&self, voice: usize, out: &mut [f32; SCOPE]) -> usize {
        let v = &self.voices[voice];
        for k in 0..TRAIL {
            let [x, y] = v.trail[(v.trail_at + k) % TRAIL];
            out[2 * k] = x;
            out[2 * k + 1] = y;
        }
        2 * TRAIL
    }


    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.voices = vec![Voice::default(); SLOTS];
        self.escapes = 0;
        // 8 points spread over one cycle, after 60 cycles to reach the attractor
        let steps = 64;
        for (k, sys) in System::ALL.into_iter().enumerate() {
            let mut i = 0;
            let starts = &mut self.starts[k];
            settle(sys, 0.3, 61, steps, |s| {
                let j = i as isize - 60 * steps as isize;
                if j >= 0 && (j as usize).is_multiple_of(steps / STARTS) && (j as usize) / (steps / STARTS) < STARTS {
                    starts[j as usize / (steps / STARTS)] = s;
                }
                i += 1;
            });
        }
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let sys = system(ctx);
        let k = sys as usize;
        let mut point = self.starts[k][voice % STARTS];
        // kick: a direction from the slot and key, scaled by Kick and velocity
        let mut rng = (voice as u32 + 1).wrapping_mul(0x9E37_79B9) ^ (ctx.key as u32 + 1).wrapping_mul(0x85EB_CA6B) | 1;
        let mut white = || {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            rng as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        let (size, _) = sys.size(sys.parameter(mac(ctx, m::CHAOS)));
        let kick = mac(ctx, m::KICK) * (0.3 + 0.7 * ctx.velocity.clamp(0.0, 1.0)) * 0.5;
        for (p, s) in point.iter_mut().zip(size) {
            *p += kick * s * white();
        }
        if sys == System::Rossler {
            // z is a spike that stays positive
            point[2] = point[2].max(0.0);
        }
        self.voices[voice] = Voice { s: point, ref_c: 1.0, ref_s: 0.0, start: self.starts[k][voice % STARTS], system: k, ..Voice::default() };
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let sys = system(ctx);
        let v = &mut self.voices[voice];
        if v.system != sys as usize {
            // System changed during the note: start again on the new attractor
            v.system = sys as usize;
            v.start = self.starts[v.system][voice % STARTS];
            v.s = v.start;
        }
        let p = sys.parameter(mac(ctx, m::CHAOS));
        let (size, z0) = sys.size(p);
        // the attractor never runs faster than its fewest steps a cycle allow (sr / 8)
        let top = sr * MAX_SUB as f32 / STEPS_PER_CYCLE;
        let f0 = note_hz(ctx.note).min(top);
        let fa = (f0 * mac(ctx, m::RATE)).min(top);
        let sub = ((STEPS_PER_CYCLE * fa / sr).ceil() as usize).clamp(1, MAX_SUB);
        let h = sys.period() * fa / sr / sub as f32;
        // Order: the forcing's strength in the system's time, toward R cos φ
        let k = mac(ctx, m::ORDER) * sys.strength() * TAU / sys.period();
        let reference = sys.reference(p);
        // the reference turns by `w` a sub-step; the midpoint is half of that ahead
        let w = TAU * f0 / sr / sub as f32;
        let (wc, ws) = (w.cos(), w.sin());
        let (hc, hs) = ((0.5 * w).cos(), (0.5 * w).sin());
        let output = mac(ctx, m::OUTPUT).round() as usize;
        let drive = 1.3 * (1.0 + 5.0 * mac(ctx, m::DRIVE));
        let drive_norm = 1.0 / drive.tanh();
        let dc = 1.0 - TAU * 10.0 / sr;
        // the second blocker is lower (2 Hz) so it hardly overshoots a saturated low note
        let dc2 = 1.0 - TAU * 2.0 / sr;
        let g = 1.0 - (-TAU * mac(ctx, m::TONE).min(0.45 * sr) / sr).exp();
        let bounds = sys.bounds();
        let [mut x, mut y, mut z] = v.s;
        let (mut rc, mut rs) = (v.ref_c, v.ref_s);
        let (mut dcx, mut dcy) = (v.dc_x, v.dc_y);
        let [mut l1, mut l2] = v.lp;
        let trail_step = sr * TRAIL_CYCLES / (f0 * TRAIL as f32);
        for (ol, or) in l[..n].iter_mut().zip(r[..n].iter_mut()) {
            for _ in 0..sub {
                let mid = rc * hc - rs * hs;
                let (a, b, c) = deriv(sys, x, y, z, p);
                let a = a + k * (reference * rc - x);
                let (xm, ym, zm) = (x + 0.5 * h * a, y + 0.5 * h * b, z + 0.5 * h * c);
                let (a, b, c) = deriv(sys, xm, ym, zm, p);
                let a = a + k * (reference * mid - xm);
                x += h * a;
                y += h * b;
                z += h * c;
                (rc, rs) = (rc * wc - rs * ws, rc * ws + rs * wc);
            }
            if !(x.is_finite() && y.is_finite() && z.is_finite()) || x.abs() > bounds[0] || y.abs() > bounds[1] || z.abs() > bounds[2] {
                [x, y, z] = v.start;
                self.escapes += 1;
            }
            let (nx, ny, nz) = (x / size[0], y / size[1], (z - z0) / size[2]);
            v.trail_wait -= 1.0;
            if v.trail_wait <= 0.0 {
                v.trail_wait += trail_step;
                v.trail[v.trail_at] = if sys == System::Lorenz { [nx, nz] } else { [nx, ny] };
                v.trail_at = (v.trail_at + 1) % TRAIL;
            }
            let s = match output {
                0 => nx,
                1 => ny,
                2 => nz,
                3 => 0.7 * (nx + ny),
                _ => 0.7 * (nx + nz),
            };
            // DC blocker, Drive, Tone
            // a DC blocker before Drive and one after: saturating a lopsided wave (such
            // as Lorenz's z) makes an offset of its own
            let a = s - dcx[0] + dc * dcy[0];
            dcx[0] = s;
            dcy[0] = a;
            let d = (drive * a).tanh() * drive_norm;
            let hp = d - dcx[1] + dc2 * dcy[1];
            dcx[1] = d;
            dcy[1] = hp;
            let d = knee(GAIN * hp);
            l1 += g * (d - l1);
            l2 += g * (l1 - l2);
            *ol = l2;
            *or = *ol;
        }
        // keep the phasor on the unit circle
        let norm = 1.0 / (rc * rc + rs * rs).sqrt();
        v.s = [x, y, z];
        v.ref_c = rc * norm;
        v.ref_s = rs * norm;
        v.dc_x = dcx;
        v.dc_y = dcy.map(crate::dsp::flush);
        v.lp = [crate::dsp::flush(l1), crate::dsp::flush(l2)];
    }
}
