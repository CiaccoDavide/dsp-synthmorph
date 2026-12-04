//! A part: one instrument engine on one MIDI channel, with the voice layer every
//! engine shares (allocation, stealing, sustain, amp envelope, velocity, pitch bend)
//! and its own level and pan.

use crate::engine::{VoiceCtx, MACROS};
use crate::engines::{EngineBank, EngineKind};
use crate::envelope::{Adsr, Envelope};
use crate::event::Msg;
use crate::smoother::Smoother;
use crate::voice::{Allocator, SLOTS};

/// Level and pan glide over this long, in seconds.
const SMOOTH_SECONDS: f32 = 0.01;

/// A part's settings for one block, already in engine units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartParams {
    pub on: bool,
    /// 0 = every channel (omni), 1..=16 = that channel.
    pub channel: u8,
    pub engine: EngineKind,
    /// Polyphony, 1..=MAX_VOICES.
    pub voices: usize,
    /// Linear gain.
    pub level: f32,
    /// -1 (left) .. 1 (right).
    pub pan: f32,
    pub amp: Adsr,
    /// Semitones for a full pitch-bend throw.
    pub bend_range: f32,
    /// Normalized 0..1; the engine maps them.
    pub macros: [f32; MACROS],
}

impl Default for PartParams {
    fn default() -> Self {
        Self {
            on: false,
            channel: 0,
            engine: EngineKind::Sine,
            voices: 16,
            level: 0.5,
            pan: 0.0,
            amp: Adsr::default(),
            bend_range: 2.0,
            macros: EngineKind::Sine.default_macros(),
        }
    }
}

impl PartParams {
    /// Does this part play `channel` (0..=15)?
    pub fn listens(&self, channel: u8) -> bool {
        self.on && (self.channel == 0 || self.channel == channel + 1)
    }
}

pub struct Part {
    alloc: Allocator,
    env: [Envelope; SLOTS],
    /// The engine each voice started with: switching engine never cuts a ringing note.
    kind: [EngineKind; SLOTS],
    note: [f32; SLOTS],
    velocity: [f32; SLOTS],
    bank: EngineBank,
    pedal: bool,
    /// Pitch bend, -1..1.
    bend: f32,
    level: Smoother,
    pan: Smoother,
    voice_l: Vec<f32>,
    voice_r: Vec<f32>,
    bus_l: Vec<f32>,
    bus_r: Vec<f32>,
    sample_rate: f32,
    max_block: usize,
    /// Loudest output sample since the last `take_peak`.
    peak: f32,
    first_block: bool,
}

impl Part {
    /// Allocates everything. Call off the audio thread.
    pub fn new(sample_rate: f32, max_block: usize) -> Self {
        Self {
            alloc: Allocator::default(),
            env: [Envelope::new(sample_rate); SLOTS],
            kind: [EngineKind::default(); SLOTS],
            note: [60.0; SLOTS],
            velocity: [0.0; SLOTS],
            bank: EngineBank::new(sample_rate, max_block),
            pedal: false,
            bend: 0.0,
            level: Smoother::new(0.0, SMOOTH_SECONDS, sample_rate),
            pan: Smoother::new(0.0, SMOOTH_SECONDS, sample_rate),
            voice_l: vec![0.0; max_block],
            voice_r: vec![0.0; max_block],
            bus_l: vec![0.0; max_block],
            bus_r: vec![0.0; max_block],
            sample_rate,
            max_block,
            peak: 0.0,
            first_block: true,
        }
    }

    /// Silence everything (transport stop, re-activation). Does not allocate.
    pub fn reset(&mut self) {
        self.alloc = Allocator::default();
        self.env = [Envelope::new(self.sample_rate); SLOTS];
        self.pedal = false;
        self.bend = 0.0;
        self.first_block = true;
    }

    pub fn active_voices(&self) -> usize {
        self.alloc.live_count()
    }

    /// The loudest sample since the last call, then reset (for meters).
    pub fn take_peak(&mut self) -> f32 {
        std::mem::take(&mut self.peak)
    }

    pub fn handle(&mut self, msg: Msg, p: &PartParams) {
        match msg {
            Msg::NoteOn { channel, note, velocity } if p.listens(channel) => {
                if velocity <= 0.0 {
                    return self.handle(Msg::NoteOff { channel, note }, p);
                }
                let a = self.alloc.note_on(channel, note, p.voices);
                if let Some(v) = a.steal {
                    self.env[v].kill();
                }
                let v = a.slot;
                self.kind[v] = p.engine;
                self.note[v] = note as f32;
                self.velocity[v] = velocity.clamp(0.0, 1.0);
                self.env[v].gate_on();
                let ctx = VoiceCtx { note: self.pitch(v, p), velocity: self.velocity[v], macros: &p.macros, sample_rate: self.sample_rate };
                self.bank.get(p.engine).start(v, &ctx);
            }
            Msg::NoteOff { channel, note } => {
                for v in 0..SLOTS {
                    if self.alloc.note_off(v, channel, note, self.pedal) {
                        self.env[v].gate_off();
                        self.bank.get(self.kind[v]).release(v);
                    }
                }
            }
            Msg::Sustain { channel, on } if p.listens(channel) => {
                self.pedal = on;
                if !on {
                    for v in 0..SLOTS {
                        if self.alloc.pedal_up(v, channel) {
                            self.env[v].gate_off();
                            self.bank.get(self.kind[v]).release(v);
                        }
                    }
                }
            }
            Msg::PitchBend { channel, value } if p.listens(channel) => self.bend = value.clamp(-1.0, 1.0),
            Msg::AllNotesOff => {
                for v in 0..SLOTS {
                    if self.alloc.busy(v) {
                        self.alloc.retire(v);
                        self.env[v].kill();
                    }
                }
                self.pedal = false;
            }
            _ => {}
        }
    }

    fn pitch(&self, v: usize, p: &PartParams) -> f32 {
        self.note[v] + self.bend * p.bend_range
    }

    /// Add this part's sound into `out_l` / `out_r` (any length; split internally).
    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32], p: &PartParams) {
        if self.first_block {
            self.level.snap(p.level);
            self.pan.snap(p.pan);
            self.first_block = false;
        }
        self.level.set_target(p.level);
        self.pan.set_target(p.pan);
        let mut start = 0;
        while start < out_l.len() {
            let n = (out_l.len() - start).min(self.max_block);
            self.render_chunk(&mut out_l[start..start + n], &mut out_r[start..start + n], p);
            start += n;
        }
    }

    fn render_chunk(&mut self, out_l: &mut [f32], out_r: &mut [f32], p: &PartParams) {
        let n = out_l.len();
        let any = (0..SLOTS).any(|v| self.alloc.busy(v));
        if !any {
            // nothing sounds: let the smoothers settle without work
            self.level.snap(p.level);
            self.pan.snap(p.pan);
            return;
        }
        let bus_l = &mut self.bus_l[..n];
        let bus_r = &mut self.bus_r[..n];
        bus_l.fill(0.0);
        bus_r.fill(0.0);
        for v in 0..SLOTS {
            if !self.alloc.busy(v) {
                continue;
            }
            let ctx = VoiceCtx { note: self.note[v] + self.bend * p.bend_range, velocity: self.velocity[v], macros: &p.macros, sample_rate: self.sample_rate };
            let (vl, vr) = (&mut self.voice_l[..n], &mut self.voice_r[..n]);
            self.bank.get(self.kind[v]).render(v, &ctx, vl, vr);
            let env = &mut self.env[v];
            let gain = self.velocity[v];
            for i in 0..n {
                let e = env.next(&p.amp) * gain;
                bus_l[i] += vl[i] * e;
                bus_r[i] += vr[i] * e;
            }
            if env.is_idle() {
                self.alloc.finished(v);
            }
        }
        let mut peak = self.peak;
        for i in 0..n {
            let level = self.level.tick();
            let (gl, gr) = pan_gains(self.pan.tick());
            let (l, r) = (bus_l[i] * level * gl, bus_r[i] * level * gr);
            out_l[i] += l;
            out_r[i] += r;
            peak = peak.max(l.abs()).max(r.abs());
        }
        self.peak = peak;
    }
}

/// Equal-power pan, unity at the centre.
#[inline]
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
}
