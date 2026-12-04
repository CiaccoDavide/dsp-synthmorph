//! The rack: [`PARTS`] parts summed, then the master level. Events are applied at
//! their exact sample: each block is rendered in pieces between event times.

use crate::event::{Event, Msg};
use crate::part::{Part, PartParams};
use crate::smoother::Smoother;
use crate::PARTS;

/// Everything the audio thread needs for one block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Linear gain after the parts are summed.
    pub master: f32,
    pub parts: [PartParams; PARTS],
}

impl Default for Settings {
    fn default() -> Self {
        let mut parts = [PartParams::default(); PARTS];
        parts[0].on = true;
        Self { master: 1.0, parts }
    }
}

pub struct Synth {
    parts: Vec<Part>,
    master: Smoother,
    sample_rate: f32,
    first_block: bool,
}

impl Synth {
    /// Allocates everything. Call off the audio thread.
    pub fn new(sample_rate: f32, max_block: usize) -> Self {
        Self {
            parts: (0..PARTS).map(|_| Part::new(sample_rate, max_block.max(1))).collect(),
            master: Smoother::new(1.0, 0.01, sample_rate),
            sample_rate,
            first_block: true,
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Silence every voice. Does not allocate.
    pub fn reset(&mut self) {
        for p in &mut self.parts {
            p.reset();
        }
        self.first_block = true;
    }

    pub fn active_voices(&self, part: usize) -> usize {
        self.parts[part].active_voices()
    }

    /// Loudest output sample of `part` since the last call (for meters).
    pub fn take_peak(&mut self, part: usize) -> f32 {
        self.parts[part].take_peak()
    }

    /// Render `l.len()` samples into `l` and `r` (overwritten). `events` are sorted by
    /// time; an event at time t takes effect from sample t.
    pub fn process(&mut self, events: &[Event], l: &mut [f32], r: &mut [f32], s: &Settings) {
        let n = l.len().min(r.len());
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        if self.first_block {
            self.master.snap(s.master);
            self.first_block = false;
        }
        self.master.set_target(s.master);
        let mut start = 0usize;
        for e in events {
            let t = (e.time as usize).clamp(start, n);
            if t > start {
                self.render(&mut l[start..t], &mut r[start..t], s);
                start = t;
            }
            self.handle(e.msg, s);
        }
        if start < n {
            self.render(&mut l[start..n], &mut r[start..n], s);
        }
    }

    pub fn handle(&mut self, msg: Msg, s: &Settings) {
        for (part, p) in self.parts.iter_mut().zip(&s.parts) {
            part.handle(msg, p);
        }
    }

    fn render(&mut self, l: &mut [f32], r: &mut [f32], s: &Settings) {
        for (part, p) in self.parts.iter_mut().zip(&s.parts) {
            part.render(l, r, p);
        }
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            let g = self.master.tick();
            *a *= g;
            *b *= g;
        }
    }
}
