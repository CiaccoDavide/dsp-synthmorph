//! The master effects: chorus, delay and reverb, fed by each part's sends and run as
//! an ordered cascade (D31). Each effect hears the parts' sends to it plus the output
//! of every effect before it in [`FxOrder`]; every effect's output, times its level,
//! joins the mix. The dry signal never passes through them.
//!
//! Everything is allocated in `new`; `process` never allocates. An effect that is off,
//! or has heard nothing for longer than its tail, is skipped and outputs exact zeros.

pub mod chorus;
pub mod delay;
pub mod order;
pub mod reverb;

pub use chorus::ChorusParams;
pub use delay::DelayParams;
pub use order::FxOrder;
pub use reverb::ReverbParams;

use crate::smoother::Smoother;

/// Effects in the rack. Their ids (below) are stored by hosts (send params, order).
pub const FX: usize = 3;
pub const CHORUS: usize = 0;
pub const DELAY: usize = 1;
pub const REVERB: usize = 2;
/// Names, by id.
pub const NAMES: [&str; FX] = ["Chorus", "Delay", "Reverb"];

/// How fast an effect's level (and on/off) and the sends move: seconds.
const RAMP: f32 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FxParams {
    pub chorus: ChorusParams,
    pub delay: DelayParams,
    pub reverb: ReverbParams,
    pub order: FxOrder,
}

impl FxParams {
    pub fn on(&self, unit: usize) -> bool {
        [self.chorus.on, self.delay.on, self.reverb.on][unit]
    }

    /// The effect's output level, 0 when it is off.
    pub fn gain(&self, unit: usize) -> f32 {
        if !self.on(unit) {
            return 0.0;
        }
        [self.chorus.level, self.delay.level, self.reverb.level][unit].clamp(0.0, 1.0)
    }

    /// How long effect `unit` rings after its input stops, in seconds.
    pub fn tail(&self, unit: usize, tempo: f32) -> f32 {
        match unit {
            CHORUS => chorus::TAIL,
            DELAY => self.delay.tail(tempo),
            _ => self.reverb.tail(),
        }
    }
}

/// How long the rack rings after the parts stop: the tails of the effects that are on
/// and audible, added up (a later effect can ring on an earlier one's tail).
pub fn tail_seconds(p: &FxParams, tempo: f32) -> f32 {
    (0..FX).filter(|&u| p.gain(u) > 0.0).map(|u| p.tail(u, tempo)).sum()
}

pub struct FxRack {
    chorus: chorus::Chorus,
    delay: delay::Delay,
    reverb: reverb::Reverb,
    /// What the parts send to each effect, this piece, stereo.
    bus: [[Vec<f32>; 2]; FX],
    /// The effects' outputs so far this piece: what later effects hear.
    carry: [Vec<f32>; 2],
    out: [Vec<f32>; 2],
    gain: [Smoother; FX],
    /// Samples since each effect last heard anything.
    quiet: [usize; FX],
    /// Skipped (and cleared) until it hears something again.
    idle: [bool; FX],
    sample_rate: f32,
    first: bool,
}

impl FxRack {
    /// Allocates everything, for pieces of up to `max_block` samples. Off the audio thread.
    pub fn new(sample_rate: f32, max_block: usize) -> Self {
        let buf = || vec![0.0f32; max_block.max(1)];
        Self {
            chorus: chorus::Chorus::new(sample_rate),
            delay: delay::Delay::new(sample_rate),
            reverb: reverb::Reverb::new(sample_rate),
            bus: [[buf(), buf()], [buf(), buf()], [buf(), buf()]],
            carry: [buf(), buf()],
            out: [buf(), buf()],
            gain: [Smoother::new(0.0, RAMP, sample_rate); FX],
            quiet: [usize::MAX; FX],
            idle: [true; FX],
            sample_rate,
            first: true,
        }
    }

    pub fn max_block(&self) -> usize {
        self.carry[0].len()
    }

    /// Silence every effect. Does not allocate.
    pub fn reset(&mut self) {
        self.chorus.reset();
        self.delay.reset();
        self.reverb.reset();
        self.quiet = [usize::MAX; FX];
        self.idle = [true; FX];
        self.first = true;
    }

    /// Clear the send buses for a piece of `n` samples (at most `max_block`).
    pub fn clear(&mut self, n: usize) {
        for b in self.bus.iter_mut().flatten() {
            b[..n].fill(0.0);
        }
    }

    /// The send bus of effect `unit` for a piece of `n` samples: (left, right).
    pub fn bus(&mut self, unit: usize, n: usize) -> (&mut [f32], &mut [f32]) {
        let [l, r] = &mut self.bus[unit];
        (&mut l[..n], &mut r[..n])
    }

    /// Run the effects on the buses and add their outputs into `l` and `r` (same length,
    /// at most `max_block`).
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], p: &FxParams, tempo: f32) {
        let n = l.len().min(r.len()).min(self.max_block());
        if self.first {
            for u in 0..FX {
                self.gain[u].snap(p.gain(u));
            }
            self.first = false;
        }
        self.carry[0][..n].fill(0.0);
        self.carry[1][..n].fill(0.0);
        for unit in p.order.units() {
            let u = unit as usize;
            self.gain[u].set_target(p.gain(u));
            // what this effect hears: its sends plus what came before it
            let [bl, br] = &mut self.bus[u];
            let mut heard = false;
            for i in 0..n {
                bl[i] += self.carry[0][i];
                br[i] += self.carry[1][i];
                heard |= bl[i] != 0.0 || br[i] != 0.0;
            }
            let tail = (p.tail(u, tempo) * self.sample_rate) as usize + n;
            self.quiet[u] = if heard { 0 } else { self.quiet[u].saturating_add(n) };
            let silent_gain = self.gain[u].value() == 0.0 && !self.gain[u].is_ramping();
            if silent_gain || self.quiet[u] > tail {
                // off, or rung out: skip it, cleared once, so it starts clean
                if !self.idle[u] {
                    match u {
                        CHORUS => self.chorus.reset(),
                        DELAY => self.delay.reset(),
                        _ => self.reverb.reset(),
                    }
                    self.idle[u] = true;
                }
                if silent_gain {
                    self.quiet[u] = usize::MAX;
                }
                self.gain[u].advance(n as u32);
                continue;
            }
            self.idle[u] = false;
            let [ol, or] = &mut self.out;
            let (ol, or) = (&mut ol[..n], &mut or[..n]);
            match u {
                CHORUS => self.chorus.process(&bl[..n], &br[..n], ol, or, &p.chorus),
                DELAY => self.delay.process(&bl[..n], &br[..n], ol, or, &p.delay, tempo),
                _ => self.reverb.process(&bl[..n], &br[..n], ol, or, &p.reverb),
            }
            for i in 0..n {
                let g = self.gain[u].tick();
                let (a, b) = (ol[i] * g, or[i] * g);
                self.carry[0][i] += a;
                self.carry[1][i] += b;
                l[i] += a;
                r[i] += b;
            }
        }
    }
}

/// A delay line read at a fractional position (linear interpolation). The length is a
/// power of two, so wrapping is a mask.
#[derive(Clone, Debug, Default)]
pub(crate) struct Line {
    buf: Vec<f32>,
    pos: usize,
}

impl Line {
    /// A line that holds at least `samples` of history.
    pub fn new(samples: usize) -> Self {
        Self { buf: vec![0.0; (samples + 2).next_power_of_two()], pos: 0 }
    }

    pub fn clear(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    /// The sample written `delay` samples ago (fractional; at least 1).
    #[inline]
    pub fn read(&self, delay: f32) -> f32 {
        let mask = self.buf.len() - 1;
        let d = delay.clamp(1.0, mask as f32 - 1.0);
        let whole = d.floor();
        let frac = d - whole;
        let i = (self.pos + self.buf.len() - whole as usize) & mask;
        let j = (i + mask) & mask; // one further back
        self.buf[i] + (self.buf[j] - self.buf[i]) * frac
    }

    /// The sample written exactly `delay` samples ago.
    #[inline]
    pub fn read_int(&self, delay: usize) -> f32 {
        let mask = self.buf.len() - 1;
        self.buf[(self.pos + self.buf.len() - delay.clamp(1, mask)) & mask]
    }

    #[inline]
    pub fn write(&mut self, x: f32) {
        self.buf[self.pos] = crate::dsp::flush(x);
        self.pos = (self.pos + 1) & (self.buf.len() - 1);
    }
}
