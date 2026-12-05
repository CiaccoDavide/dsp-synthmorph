//! The rack: [`PARTS`] parts summed, their sends through the master effects, then the
//! master level. Events are applied at their exact sample: each block is rendered in
//! pieces between event times.

use crate::event::{Event, Msg};
use crate::fx::{FxParams, FxRack, FX};
use crate::part::{Part, PartParams};
use crate::smoother::Smoother;
use crate::PARTS;

/// Everything the audio thread needs for one block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Linear gain after the parts are summed.
    pub master: f32,
    pub tuning: Tuning,
    /// Beats per minute, for tempo-synced LFOs (the host's, or the Tempo param).
    pub tempo: f32,
    pub parts: [PartParams; PARTS],
    /// The master effects (the parts' sends are in their `PartParams`).
    pub fx: FxParams,
}

/// Concert pitch and the scale hook, shared by every part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// The frequency of A4 (MIDI note 69), Hz.
    pub a4: f32,
    /// Per-key offset in semitones (note -> offset); all zero is twelve-tone equal temperament.
    pub scale: [f32; 128],
}

impl Default for Tuning {
    fn default() -> Self {
        Self { a4: 440.0, scale: [0.0; 128] }
    }
}

impl Tuning {
    /// Semitones to add to every note for this A4.
    pub fn offset(&self) -> f32 {
        12.0 * (self.a4.max(1.0) / 440.0).log2()
    }
}

impl Default for Settings {
    fn default() -> Self {
        let mut parts = [PartParams::default(); PARTS];
        parts[0].on = true;
        Self { master: 1.0, tuning: Tuning::default(), tempo: 120.0, parts, fx: FxParams::default() }
    }
}

pub struct Synth {
    parts: Vec<Part>,
    /// Each part's output in the last block, mono and before the master level.
    part_out: Vec<Vec<f32>>,
    /// Samples in the last block (`part_out` holds that many, up to `max_block`).
    last_len: usize,
    /// Samples of the current block rendered so far.
    rendered: usize,
    master: Smoother,
    fx: FxRack,
    /// One part's stereo output for the current piece, before it joins the mix.
    scratch: [Vec<f32>; 2],
    /// Each part's send to each effect, ramped.
    sends: Vec<[Smoother; FX]>,
    sample_rate: f32,
    first_block: bool,
}

impl Synth {
    /// Allocates everything. Call off the audio thread.
    pub fn new(sample_rate: f32, max_block: usize) -> Self {
        Self {
            parts: (0..PARTS).map(|_| Part::new(sample_rate, max_block.max(1))).collect(),
            part_out: (0..PARTS).map(|_| vec![0.0; max_block.max(1)]).collect(),
            last_len: 0,
            rendered: 0,
            master: Smoother::new(1.0, 0.01, sample_rate),
            fx: FxRack::new(sample_rate, max_block.max(1)),
            scratch: [vec![0.0; max_block.max(1)], vec![0.0; max_block.max(1)]],
            sends: vec![[Smoother::new(0.0, 0.01, sample_rate); FX]; PARTS],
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
        self.fx.reset();
        self.first_block = true;
    }

    pub fn active_voices(&self, part: usize) -> usize {
        self.parts[part].active_voices()
    }

    /// `part`'s live state for its Engine card (D54): see [`crate::Instrument::scope`].
    pub fn scope(&self, part: usize, out: &mut [f32; crate::SCOPE]) -> usize {
        self.parts[part].scope(out)
    }

    /// What `part` added to the last block, mono ((l + r) / 2) and before the master
    /// level. Covers the whole block when it was at most `max_block` long, else its start.
    pub fn part_output(&self, part: usize) -> &[f32] {
        &self.part_out[part][..self.last_len]
    }

    /// The keys held down on `part`, as a 128-bit mask (see [`Part::keys_down`]).
    pub fn keys_down(&self, part: usize) -> [u64; 2] {
        self.parts[part].keys_down()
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
        self.last_len = n.min(self.part_out[0].len());
        self.rendered = 0;
        if self.first_block {
            self.master.snap(s.master);
            for (sends, p) in self.sends.iter_mut().zip(&s.parts) {
                for (g, &v) in sends.iter_mut().zip(&p.sends) {
                    g.snap(v.clamp(0.0, 1.0));
                }
            }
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
            part.handle(msg, p, &s.tuning);
        }
    }

    /// Render a piece between events, in chunks the scratch buffers can hold.
    fn render(&mut self, l: &mut [f32], r: &mut [f32], s: &Settings) {
        let cap = self.scratch[0].len();
        let mut start = 0;
        while start < l.len() {
            let end = (start + cap).min(l.len());
            self.render_chunk(&mut l[start..end], &mut r[start..end], s);
            start = end;
        }
    }

    fn render_chunk(&mut self, l: &mut [f32], r: &mut [f32], s: &Settings) {
        let n = l.len();
        // solo is exclusive-additive: while any part is soloed, only soloed parts are heard
        let any_solo = s.parts.iter().any(|p| p.solo);
        // where this piece sits in the block (it is a sub-slice of the block's output)
        let at = self.rendered;
        let cap = self.part_out[0].len();
        self.fx.clear(n);
        for (k, (part, p)) in self.parts.iter_mut().zip(&s.parts).enumerate() {
            let (a, b) = (at.min(cap), (at + n).min(cap));
            // past max_block the part still plays, but its own output is not kept
            let mono = (b - a == n).then(|| &mut self.part_out[k][a..b]);
            let [sl, sr] = &mut self.scratch;
            let (sl, sr) = (&mut sl[..n], &mut sr[..n]);
            sl.fill(0.0);
            sr.fill(0.0);
            part.render(sl, sr, mono, p, &s.tuning, s.tempo, p.audible(any_solo));
            for i in 0..n {
                l[i] += sl[i];
                r[i] += sr[i];
            }
            // the sends, after the part's level, pan and mute
            for (unit, g) in self.sends[k].iter_mut().enumerate() {
                g.set_target(p.sends[unit].clamp(0.0, 1.0));
                if g.value() == 0.0 && !g.is_ramping() {
                    continue;
                }
                let (bl, br) = self.fx.bus(unit, n);
                for i in 0..n {
                    let v = g.tick();
                    bl[i] += v * sl[i];
                    br[i] += v * sr[i];
                }
            }
        }
        self.fx.process(l, r, &s.fx, s.tempo);
        self.rendered += n;
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            let g = self.master.tick();
            *a *= g;
            *b *= g;
        }
    }
}
