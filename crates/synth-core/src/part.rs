//! A part: one instrument engine on one MIDI channel, with the voice layer every
//! engine shares and its own level and pan.
//!
//! The voice layer: allocation and stealing, the sustain pedal, the amp envelope and
//! velocity curve, poly / mono / legato play, glide, pitch bend and the controllers
//! (tracked per MIDI channel, so MPE works), per-note expressions, and tuning.
//! Engines see the result through [`VoiceCtx`] and never implement any of it.
//!
//! Modulation (two envelopes, two LFOs and the matrix, see `modulation.rs`) is
//! evaluated per voice at control rate: the engine gets modulated macros and pitch,
//! and the part applies level, pan and envelope-time modulation per voice.

use crate::engine::{VoiceCtx, MACROS};
use crate::engines::{EngineBank, EngineKind};
use crate::envelope::{Adsr, Envelope};
use crate::event::{Ctl, Expr, Msg};
use crate::glide::Glide;
use crate::modulation::{self, Lfo, LfoMode, LfoState, Mods, Rng, Route, Source, ENVS, LFOS, ROUTES, SOURCES};
use crate::smoother::Smoother;
use crate::synth::Tuning;
use crate::voice::{Allocator, Key, KeyStack, SLOTS};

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
    pub mode: PlayMode,
    /// Glide time in seconds; [`GLIDE_OFF`] or less is off.
    pub glide: f32,
    pub glide_mode: GlideMode,
    pub vel_curve: VelCurve,
    /// MPE lower zone: channel 1 is the master, 2..16 carry one note each.
    pub mpe: bool,
    /// Semitones for a full pitch-bend throw on an MPE member channel.
    pub mpe_bend: f32,
    /// The keys this part plays, inclusive (the key pressed, before transpose).
    pub key_lo: u8,
    pub key_hi: u8,
    /// The MIDI velocities (1..=127) this part plays, inclusive.
    pub vel_lo: u8,
    pub vel_hi: u8,
    /// Semitones added to every note, at note-on.
    pub transpose: i32,
    /// Fades the part's output to silence; its voices keep playing (a desk mute).
    pub mute: bool,
    /// While any part is soloed, only soloed parts are heard.
    pub solo: bool,
    /// The modulation envelopes (Env 1, Env 2), per voice.
    pub mod_env: [Adsr; ENVS],
    pub lfo: [Lfo; LFOS],
    pub matrix: [Route; ROUTES],
    /// How much of the part goes to each master effect (by `fx` id), 0..1, after its
    /// level, pan and mute.
    pub sends: [f32; crate::fx::FX],
}

/// Glide times at or below this are off.
pub const GLIDE_OFF: f32 = 0.001;

/// How a part plays overlapping notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlayMode {
    #[default]
    Poly,
    /// One voice, last-note priority. A new note retriggers; releasing it returns to the
    /// still-held note without a new attack.
    Mono,
    /// One voice; overlapping notes never retrigger the envelope.
    Legato,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GlideMode {
    #[default]
    Always,
    /// Only while another key is held.
    Legato,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VelCurve {
    /// sqrt: light playing sounds louder.
    Soft,
    #[default]
    Linear,
    /// squared: needs a firm touch.
    Hard,
    /// Every note at full velocity, for loudness, engines and the Velocity source
    /// alike: organs and harpsichords (D38). Appended: the index is a stored value.
    Flat,
}

impl VelCurve {
    pub fn apply(self, v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        match self {
            VelCurve::Soft => v.sqrt(),
            VelCurve::Linear => v,
            VelCurve::Hard => v * v,
            VelCurve::Flat => 1.0,
        }
    }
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
            mode: PlayMode::Poly,
            glide: 0.0,
            glide_mode: GlideMode::Always,
            vel_curve: VelCurve::Linear,
            mpe: false,
            mpe_bend: 48.0,
            key_lo: 0,
            key_hi: 127,
            vel_lo: 1,
            vel_hi: 127,
            transpose: 0,
            mute: false,
            solo: false,
            mod_env: [Adsr { attack: 0.01, decay: 0.5, sustain: 0.0, release: 0.3 }; ENVS],
            lfo: [Lfo::default(); LFOS],
            matrix: [Route::default(); ROUTES],
            sends: [0.0; crate::fx::FX],
        }
    }
}

impl PartParams {
    /// Does this part play `channel` (0..=15)? With MPE on it plays every channel (the
    /// lower zone spans all 16).
    pub fn listens(&self, channel: u8) -> bool {
        self.on && (self.mpe || self.channel == 0 || self.channel == channel + 1)
    }

    /// Does a note-on for `note` (the key pressed) at `velocity` (0..1) fall inside this
    /// part's key and velocity ranges? An inverted range holds nothing.
    pub fn in_range(&self, note: u8, velocity: f32) -> bool {
        let v7 = (velocity * 127.0).round().clamp(1.0, 127.0) as u8;
        (self.key_lo..=self.key_hi).contains(&note) && (self.vel_lo..=self.vel_hi).contains(&v7)
    }

    /// Is this part heard, given whether any part in the rack is soloed?
    pub fn audible(&self, any_solo: bool) -> bool {
        !self.mute && (!any_solo || self.solo)
    }

    fn mono(&self) -> bool {
        self.mode != PlayMode::Poly
    }
}

/// Voices read pitch, controllers and expressions at this rate (samples): glide and
/// smoothed controllers move in steps this small.
pub const CONTROL: usize = 32;

/// Controllers as last received on one MIDI channel.
#[derive(Clone, Copy, Debug, Default)]
struct Channel {
    /// -1..1.
    bend: f32,
    wheel: f32,
    pressure: f32,
    brightness: f32,
}

/// Per-note expressions received for a voice's note.
#[derive(Clone, Copy, Debug, Default)]
struct NoteExpr {
    /// Semitones.
    tuning: f32,
    pressure: f32,
    brightness: f32,
}

/// What a voice's controllers are heading to: pitch offset (semitones), wheel, pressure, brightness.
type Targets = [f32; 4];

pub struct Part {
    alloc: Allocator,
    env: [Envelope; SLOTS],
    /// The engine each voice started with: switching engine never cuts a ringing note.
    kind: [EngineKind; SLOTS],
    /// After the velocity curve.
    velocity: [f32; SLOTS],
    /// Each voice's velocity as played, before the curve (for engines with a threshold).
    played: [f32; SLOTS],
    /// The host's note id for each voice.
    id: [Option<i32>; SLOTS],
    /// Each voice's pitch before bend and concert tuning (glide and the scale table).
    glide: [Glide; SLOTS],
    expr: [NoteExpr; SLOTS],
    /// Smoothed per voice: pitch offset (bend + note tuning), wheel, pressure, brightness.
    smooth: [[Smoother; 4]; SLOTS],
    channels: [Channel; 16],
    /// Modulation per voice: the two envelopes, the two LFOs, a random value per note,
    /// and the gain (level x pan, left and right) reached at the end of the last piece.
    menv: [[Envelope; ENVS]; SLOTS],
    vlfo: [[LfoState; LFOS]; SLOTS],
    random: [f32; SLOTS],
    vgain: [[f32; 2]; SLOTS],
    /// The part's free-running LFOs (Global mode), and their value at each control
    /// piece of the current chunk.
    glfo: [LfoState; LFOS],
    glfo_at: [Vec<f32>; LFOS],
    rng: Rng,
    /// Keys down, for mono and legato.
    keys: KeyStack,
    /// The voice mono / legato play on.
    mono: Option<usize>,
    /// The pitch of the last note played (glide starts there).
    last_pitch: Option<f32>,
    bank: EngineBank,
    pedal: bool,
    /// The sustain pedal's depth, 0..1 (D95: `pedal` is it at 0.5 or more).
    pedal_depth: f32,
    /// The soft pedal (CC 67).
    soft: bool,
    level: Smoother,
    pan: Smoother,
    voice_l: Vec<f32>,
    voice_r: Vec<f32>,
    bus_l: Vec<f32>,
    bus_r: Vec<f32>,
    /// The voices of the engine with a shared stage (D94), summed apart, and that
    /// engine (kept while its stage still rings).
    post_l: Vec<f32>,
    post_r: Vec<f32>,
    post_kind: Option<EngineKind>,
    sample_rate: f32,
    max_block: usize,
    /// Loudest output sample since the last `take_peak`.
    peak: f32,
    /// Samples rendered since the last reset, for engines that time things across
    /// notes and silences (`VoiceCtx::clock`).
    clock: u64,
    first_block: bool,
    /// The voice started last (its state feeds the Engine card's live backdrop).
    newest: Option<usize>,
}

impl Part {
    /// Allocates everything. Call off the audio thread.
    pub fn new(sample_rate: f32, max_block: usize) -> Self {
        let sm = Smoother::new(0.0, SMOOTH_SECONDS, sample_rate);
        Self {
            alloc: Allocator::default(),
            env: [Envelope::new(sample_rate); SLOTS],
            kind: [EngineKind::default(); SLOTS],
            velocity: [0.0; SLOTS],
            played: [0.0; SLOTS],
            id: [None; SLOTS],
            glide: [Glide::jump(60.0); SLOTS],
            expr: [NoteExpr::default(); SLOTS],
            smooth: [[sm; 4]; SLOTS],
            channels: [Channel::default(); 16],
            menv: [[Envelope::new(sample_rate); ENVS]; SLOTS],
            vlfo: [[LfoState::default(); LFOS]; SLOTS],
            random: [0.0; SLOTS],
            vgain: [[1.0; 2]; SLOTS],
            glfo: [LfoState::default(); LFOS],
            glfo_at: [vec![0.0; max_block / CONTROL + 2], vec![0.0; max_block / CONTROL + 2]],
            rng: Rng::default(),
            keys: KeyStack::default(),
            mono: None,
            last_pitch: None,
            bank: EngineBank::new(sample_rate, max_block),
            pedal: false,
            pedal_depth: 0.0,
            soft: false,
            level: Smoother::new(0.0, SMOOTH_SECONDS, sample_rate),
            pan: Smoother::new(0.0, SMOOTH_SECONDS, sample_rate),
            voice_l: vec![0.0; max_block],
            voice_r: vec![0.0; max_block],
            bus_l: vec![0.0; max_block],
            bus_r: vec![0.0; max_block],
            post_l: vec![0.0; max_block],
            post_r: vec![0.0; max_block],
            post_kind: None,
            sample_rate,
            max_block,
            peak: 0.0,
            clock: 0,
            first_block: true,
            newest: None,
        }
    }

    /// Silence everything (transport stop, re-activation). Does not allocate.
    pub fn reset(&mut self) {
        self.alloc = Allocator::default();
        self.env = [Envelope::new(self.sample_rate); SLOTS];
        self.menv = [[Envelope::new(self.sample_rate); ENVS]; SLOTS];
        self.glfo = [LfoState::default(); LFOS];
        self.channels = [Channel::default(); 16];
        self.keys.clear();
        self.mono = None;
        self.last_pitch = None;
        self.pedal = false;
        self.first_block = true;
        self.clock = 0;
        self.newest = None;
    }

    pub fn active_voices(&self) -> usize {
        self.alloc.live_count()
    }

    /// The newest sounding voice's live state, from its engine (D54); 0 when no voice
    /// sounds. Allocation-free.
    pub fn scope(&self, out: &mut [f32; crate::engine::SCOPE]) -> usize {
        match self.newest {
            Some(v) if !self.env[v].is_idle() => self.bank.get_ref(self.kind[v]).scope(v, out),
            _ => 0,
        }
    }

    /// The keys held down on this part (the keys pressed, before transpose), as a
    /// 128-bit mask: bit `n % 64` of word `n / 64`. Keys outside the range never count;
    /// a note held only by the pedal does not either.
    pub fn keys_down(&self) -> [u64; 2] {
        let mut m = [0u64; 2];
        for k in self.keys.iter() {
            m[k.note as usize / 64] |= 1 << (k.note % 64);
        }
        m
    }

    /// The loudest sample since the last call, then reset (for meters).
    pub fn take_peak(&mut self) -> f32 {
        std::mem::take(&mut self.peak)
    }

    pub fn handle(&mut self, msg: Msg, p: &PartParams, t: &Tuning) {
        // a NaN would stick in engine state (a phase never recovers), so drop it here
        let finite = match msg {
            Msg::NoteOn { velocity: x, .. } | Msg::NoteOff { velocity: x, .. } | Msg::Sustain { depth: x, .. } | Msg::PitchBend { value: x, .. } | Msg::Control { value: x, .. } | Msg::NoteExpr { value: x, .. } => x.is_finite(),
            _ => true,
        };
        if !finite {
            return;
        }
        match msg {
            Msg::NoteOn { channel, note, velocity, id } if p.listens(channel) => {
                if velocity <= 0.0 {
                    return self.handle(Msg::note_off(channel, note), p, t);
                }
                if !p.in_range(note, velocity) {
                    return;
                }
                let key = Key { channel, note: note.min(127), velocity, id };
                let others_held = self.keys.len() > usize::from(self.keys.contains(channel, key.note));
                self.keys.push(key);
                let glides = p.glide > GLIDE_OFF && (p.glide_mode == GlideMode::Always || others_held);
                match (p.mode, self.mono_voice()) {
                    (PlayMode::Legato, Some(v)) => self.transfer(v, key, glides, p, t),
                    (PlayMode::Poly, _) => {
                        self.start(key, p.voices, glides, p, t);
                    }
                    _ => {
                        let v = self.start(key, 1, glides, p, t);
                        self.mono = Some(v);
                    }
                }
            }
            Msg::NoteOff { channel, note, velocity } => {
                self.keys.remove(channel, note);
                if let Some(v) = self.mono_voice() {
                    let s = self.alloc.slot(v);
                    if p.mono() && s.held && s.channel == channel && s.note == note {
                        if let Some(back) = self.keys.last() {
                            // last-note priority: back to the newest key still down, no new attack
                            let glides = p.glide > GLIDE_OFF;
                            return self.transfer(v, back, glides, p, t);
                        }
                    }
                }
                for v in 0..SLOTS {
                    // D95: an engine that owns the pedal hears every key-up at once
                    let owns = self.bank.get(self.kind[v]).owns_pedal();
                    if self.alloc.note_off(v, channel, note, self.pedal && !owns) {
                        if owns {
                            self.bank.get(self.kind[v]).key_up(v, velocity.clamp(0.0, 1.0));
                        } else {
                            self.release_voice(v);
                        }
                    }
                }
            }
            Msg::Sustain { channel, depth } if p.listens(channel) => {
                let depth = depth.clamp(0.0, 1.0);
                let on = depth >= 0.5;
                self.pedal = on;
                self.pedal_depth = depth;
                self.bank.get(p.engine).pedal(depth);
                for v in 0..SLOTS {
                    if self.alloc.busy(v) && self.kind[v] != p.engine {
                        self.bank.get(self.kind[v]).pedal(depth);
                    }
                }
                if !on {
                    for v in 0..SLOTS {
                        if self.alloc.pedal_up(v, channel) {
                            self.release_voice(v);
                        }
                    }
                }
            }
            Msg::SoftPedal { channel, on } if p.listens(channel) => self.soft = on,
            Msg::PitchBend { channel, value } if p.listens(channel) => {
                self.channels[channel as usize & 15].bend = value.clamp(-1.0, 1.0);
            }
            Msg::Control { channel, ctl, value } if p.listens(channel) => {
                let c = &mut self.channels[channel as usize & 15];
                let value = value.clamp(0.0, 1.0);
                match ctl {
                    Ctl::ModWheel => c.wheel = value,
                    Ctl::Pressure => c.pressure = value,
                    Ctl::Brightness => c.brightness = value,
                }
            }
            Msg::NoteExpr { channel, note, id, expr, value } if p.listens(channel) => {
                let by_id = id.and_then(|id| (0..SLOTS).find(|&v| self.id[v] == Some(id) && self.alloc.slot(v).live && self.alloc.slot(v).held));
                let Some(v) = by_id.or_else(|| self.alloc.find(channel, note)) else { return };
                let e = &mut self.expr[v];
                match expr {
                    Expr::Tuning => e.tuning = value.clamp(-128.0, 128.0),
                    Expr::Pressure => e.pressure = value.clamp(0.0, 1.0),
                    Expr::Brightness => e.brightness = value.clamp(0.0, 1.0),
                }
            }
            Msg::AllNotesOff => {
                for v in 0..SLOTS {
                    if self.alloc.busy(v) {
                        self.alloc.retire(v);
                        self.env[v].kill();
                    }
                }
                self.keys.clear();
                self.mono = None;
                self.pedal = false;
                self.pedal_depth = 0.0;
                self.bank.get(p.engine).pedal(0.0);
                self.soft = false;
            }
            _ => {}
        }
    }

    /// The key (or pedal) let go of voice `v`: its envelopes release.
    fn release_voice(&mut self, v: usize) {
        self.env[v].gate_off();
        for e in &mut self.menv[v] {
            e.gate_off();
        }
        self.bank.get(self.kind[v]).release(v);
    }

    /// The voice mono / legato are playing on, while its note is still on (key or pedal).
    fn mono_voice(&self) -> Option<usize> {
        self.mono.filter(|&v| {
            let s = self.alloc.slot(v);
            s.live && (s.held || s.sustained)
        })
    }

    /// Where a new note's glide starts: the sounding mono voice, or the last note played.
    fn glide_from(&self) -> Option<f32> {
        self.mono.filter(|&v| self.alloc.busy(v)).map(|v| self.glide[v].current()).or(self.last_pitch)
    }

    /// The pitch a key sounds at on this part: transposed, then through the scale table.
    fn pitch_of(key: u8, p: &PartParams, t: &Tuning) -> f32 {
        let note = (key as i32 + p.transpose).clamp(0, 127) as usize;
        note as f32 + t.scale[note]
    }

    /// Start `key` on a fresh voice, with at most `limit` live voices. Returns the slot.
    fn start(&mut self, key: Key, limit: usize, glides: bool, p: &PartParams, t: &Tuning) -> usize {
        let pitch = Self::pitch_of(key.note, p, t);
        let from = self.glide_from().filter(|_| glides);
        let a = self.alloc.note_on(key.channel, key.note, limit);
        if let Some(v) = a.steal {
            self.env[v].kill();
        }
        let v = a.slot;
        self.newest = Some(v);
        self.kind[v] = p.engine;
        self.velocity[v] = p.vel_curve.apply(key.velocity);
        self.played[v] = key.velocity;
        self.id[v] = key.id;
        self.expr[v] = NoteExpr::default();
        self.glide[v] = match from {
            Some(f) => Glide::slide(f, pitch, self.glide_samples(p)),
            None => Glide::jump(pitch),
        };
        let targets = self.targets(v, p);
        for (s, x) in self.smooth[v].iter_mut().zip(targets) {
            s.snap(x);
        }
        self.last_pitch = Some(pitch);
        self.env[v].gate_on();
        // fresh modulation: envelopes from zero, voice LFOs from phase 0, a new random value
        self.random[v] = self.rng.bipolar();
        for k in 0..ENVS {
            self.menv[v][k] = Envelope::new(self.sample_rate);
            self.menv[v][k].gate_on();
        }
        for k in 0..LFOS {
            self.vlfo[v][k].restart(&mut self.rng);
        }
        let mods = self.mods(v, p, [self.glfo[0].value(p.lfo[0].shape), self.glfo[1].value(p.lfo[1].shape)]);
        self.vgain[v] = Self::voice_gain(&mods);
        let ctx = self.ctx(v, p, t, &mods);
        self.bank.get(p.engine).pedal(self.pedal_depth);
        self.bank.get(p.engine).start(v, &ctx);
        v
    }

    /// The modulation sources of voice `v`, given the global LFOs' values.
    fn sources(&self, v: usize, p: &PartParams, global: [f32; LFOS]) -> [f32; SOURCES] {
        let [_, wheel, pressure, brightness] = self.smooth[v].map(|s| s.value());
        let lfo = |k: usize| match p.lfo[k].mode {
            LfoMode::Voice => self.vlfo[v][k].value(p.lfo[k].shape),
            LfoMode::Global => global[k],
        };
        let mut x = [0.0; SOURCES];
        x[Source::Velocity.index()] = self.velocity[v];
        x[Source::Key.index()] = ((self.glide[v].target() - 60.0) / 60.0).clamp(-1.0, 1.0);
        x[Source::Wheel.index()] = wheel;
        x[Source::Pressure.index()] = pressure;
        x[Source::Brightness.index()] = brightness;
        x[Source::Lfo1.index()] = lfo(0);
        x[Source::Lfo2.index()] = lfo(1);
        x[Source::Env1.index()] = self.menv[v][0].level();
        x[Source::Env2.index()] = self.menv[v][1].level();
        x[Source::Random.index()] = self.random[v];
        x
    }

    fn mods(&self, v: usize, p: &PartParams, global: [f32; LFOS]) -> Mods {
        modulation::apply(&p.matrix, &self.sources(v, p, global))
    }

    /// A voice's left and right gain from its level and pan modulation.
    fn voice_gain(m: &Mods) -> [f32; 2] {
        let (l, r) = pan_gains(m.pan.clamp(-1.0, 1.0));
        [m.gain() * l, m.gain() * r]
    }

    /// Move voice `v` to `key` without a new attack (legato, or mono returning to a held key).
    fn transfer(&mut self, v: usize, key: Key, glides: bool, p: &PartParams, t: &Tuning) {
        let pitch = Self::pitch_of(key.note, p, t);
        let from = self.glide[v].current();
        self.alloc.retarget(v, key.channel, key.note);
        self.id[v] = key.id;
        self.expr[v] = NoteExpr::default();
        self.glide[v] = if glides { Glide::slide(from, pitch, self.glide_samples(p)) } else { Glide::jump(pitch) };
        self.last_pitch = Some(pitch);
    }

    fn glide_samples(&self, p: &PartParams) -> u32 {
        (p.glide.max(0.0) * self.sample_rate) as u32
    }

    /// Where voice `v`'s controllers are heading. With MPE, channel 1 is the zone master:
    /// it reaches every note, and member channels add their own (bend on the MPE range).
    fn targets(&self, v: usize, p: &PartParams) -> Targets {
        let c = self.alloc.slot(v).channel as usize & 15;
        let own = self.channels[c];
        let e = self.expr[v];
        let (bend, wheel, pressure, brightness) = if p.mpe && c != 0 {
            let m = self.channels[0];
            (m.bend * p.bend_range + own.bend * p.mpe_bend, m.wheel.max(own.wheel), m.pressure.max(own.pressure), m.brightness.max(own.brightness))
        } else {
            (own.bend * p.bend_range, own.wheel, own.pressure, own.brightness)
        };
        [bend + e.tuning, wheel, pressure.max(e.pressure), brightness.max(e.brightness)]
    }

    fn ctx(&self, v: usize, p: &PartParams, t: &Tuning, m: &Mods) -> VoiceCtx {
        let [pitch, mod_wheel, pressure, brightness] = self.smooth[v].map(|s| s.value());
        VoiceCtx {
            note: self.glide[v].current() + pitch + m.semitones() + t.offset(),
            key: (self.alloc.slot(v).note as i32 + p.transpose).clamp(0, 127) as u8,
            velocity: self.velocity[v],
            played_velocity: self.played[v],
            clock: self.clock,
            mod_wheel,
            pressure,
            brightness,
            macros: m.macros(&p.macros),
            sample_rate: self.sample_rate,
            sustain: self.pedal,
            soft: self.soft,
        }
    }

    /// Add this part's sound into `out_l` / `out_r` (any length; split internally), and
    /// write what it added (mono, (l + r) / 2) into `mono` when given (same length).
    /// When not `audible` (muted, or another part is soloed) the output fades to silence
    /// but the voices keep playing, as on a mixing desk. `tempo` (BPM) drives synced LFOs.
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32], mut mono: Option<&mut [f32]>, p: &PartParams, t: &Tuning, tempo: f32, audible: bool) {
        let level = if audible { p.level } else { 0.0 };
        if self.first_block {
            self.level.snap(level);
            self.pan.snap(p.pan);
            self.first_block = false;
        }
        self.level.set_target(level);
        self.pan.set_target(p.pan);
        // an engine whose voices hear each other asks for short chunks (D79)
        let cap = self.max_block.min(self.bank.get(p.engine).max_chunk().max(CONTROL));
        let mut start = 0;
        while start < out_l.len() {
            let n = (out_l.len() - start).min(cap);
            self.render_chunk(&mut out_l[start..start + n], &mut out_r[start..start + n], mono.as_deref_mut().map(|m| &mut m[start..start + n]), p, t, tempo, level);
            start += n;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_chunk(&mut self, out_l: &mut [f32], out_r: &mut [f32], mut mono: Option<&mut [f32]>, p: &PartParams, t: &Tuning, tempo: f32, level: f32) {
        let n = out_l.len();
        // the global LFOs run whether or not anything plays: their value at each piece
        let lfo_inc: [f32; LFOS] = [0, 1].map(|k| p.lfo[k].hz(tempo) / self.sample_rate);
        for (k, &inc) in lfo_inc.iter().enumerate() {
            let mut i = 0;
            let mut piece = 0;
            while i < n {
                let m = (n - i).min(CONTROL);
                self.glfo_at[k][piece] = self.glfo[k].value(p.lfo[k].shape);
                self.glfo[k].advance(inc * m as f32, &mut self.rng);
                i += m;
                piece += 1;
            }
        }
        let busy: [bool; SLOTS] = std::array::from_fn(|v| self.alloc.busy(v));
        // D35: the part's engine, and every other kind still sounding, snapshot first
        self.bank.get(p.engine).begin_chunk(n, &busy);
        let mut called = 1u64 << (p.engine as usize);
        for v in 0..SLOTS {
            let k = self.kind[v];
            if busy[v] && called & (1u64 << (k as usize)) == 0 {
                called |= 1u64 << (k as usize);
                self.bank.get(k).begin_chunk(n, &busy);
            }
        }
        // D94: the engine whose shared stage runs this chunk: the part's, else one with
        // a voice still sounding, else the last one while its stage rings on
        let has_post = |bank: &mut EngineBank, k: EngineKind| bank.get(k).has_post();
        let mut post_kind = None;
        if has_post(&mut self.bank, p.engine) {
            post_kind = Some(p.engine);
        } else {
            for (&b, &k) in busy.iter().zip(&self.kind) {
                if b && has_post(&mut self.bank, k) {
                    post_kind = Some(k);
                    break;
                }
            }
        }
        if post_kind.is_none() {
            post_kind = self.post_kind.filter(|&k| self.bank.get(k).post_ringing());
        }
        let ringing = match post_kind {
            Some(k) => self.bank.get(k).post_ringing(),
            None => false,
        };
        self.post_kind = post_kind;
        let any = busy.iter().any(|&b| b);
        if !any && !ringing {
            if let Some(m) = mono {
                m.fill(0.0);
            }
            // nothing sounds: let the smoothers settle without work
            self.level.snap(level);
            self.pan.snap(p.pan);
            self.clock += n as u64;
            return;
        }
        self.bus_l[..n].fill(0.0);
        self.bus_r[..n].fill(0.0);
        if post_kind.is_some() {
            self.post_l[..n].fill(0.0);
            self.post_r[..n].fill(0.0);
        }
        for v in 0..SLOTS {
            if !self.alloc.busy(v) {
                continue;
            }
            // the engine renders at control rate: pitch and controllers move between pieces
            let targets = self.targets(v, p);
            for (s, x) in self.smooth[v].iter_mut().zip(targets) {
                s.set_target(x);
            }
            let mut i = 0;
            let mut piece = 0;
            while i < n {
                let m = (n - i).min(CONTROL);
                for s in &mut self.smooth[v] {
                    s.advance(m as u32);
                }
                self.glide[v].advance(m as u32);
                let mods = self.mods(v, p, [self.glfo_at[0][piece], self.glfo_at[1][piece]]);
                let mut ctx = self.ctx(v, p, t, &mods);
                ctx.clock = self.clock + i as u64;
                let (vl, vr) = (&mut self.voice_l[i..i + m], &mut self.voice_r[i..i + m]);
                self.bank.get(self.kind[v]).render(v, &ctx, vl, vr);
                // the amp envelope with modulated times, and the voice's gain ramped
                // across the piece (level and pan modulation never step)
                let amp = Adsr {
                    attack: p.amp.attack * Mods::time(mods.attack),
                    decay: p.amp.decay * Mods::time(mods.decay),
                    sustain: p.amp.sustain,
                    release: p.amp.release * Mods::time(mods.release),
                };
                let [gl0, gr0] = self.vgain[v];
                let [gl1, gr1] = Self::voice_gain(&mods);
                let (dl, dr) = ((gl1 - gl0) / m as f32, (gr1 - gr0) / m as f32);
                let gain = if self.bank.get(self.kind[v]).velocity_is_loudness() { self.velocity[v] } else { 1.0 };
                let env = &mut self.env[v];
                let (bus_l, bus_r) = if post_kind == Some(self.kind[v]) { (&mut self.post_l, &mut self.post_r) } else { (&mut self.bus_l, &mut self.bus_r) };
                for j in 0..m {
                    let e = env.next(&amp) * gain;
                    let k = (j + 1) as f32;
                    bus_l[i + j] += self.voice_l[i + j] * e * (gl0 + dl * k);
                    bus_r[i + j] += self.voice_r[i + j] * e * (gr0 + dr * k);
                }
                self.vgain[v] = [gl1, gr1];
                // the modulation sources move on for the next piece
                for (e, a) in self.menv[v].iter_mut().zip(&p.mod_env) {
                    e.advance(a, m as u32);
                }
                for (lfo, &inc) in self.vlfo[v].iter_mut().zip(&lfo_inc) {
                    lfo.advance(inc * m as f32, &mut self.rng);
                }
                i += m;
                piece += 1;
            }
            // the amp envelope is done, or the engine's own one-shot is (D34)
            if self.env[v].is_idle() || self.bank.get(self.kind[v]).finished(v) {
                self.alloc.finished(v);
            }
        }
        if let Some(k) = post_kind {
            let (pl, pr) = (&mut self.post_l[..n], &mut self.post_r[..n]);
            self.bank.get(k).post(&p.macros, pl, pr);
            for ((b, x), (c, y)) in self.bus_l[..n].iter_mut().zip(pl.iter()).zip(self.bus_r[..n].iter_mut().zip(pr.iter())) {
                *b += x;
                *c += y;
            }
        }
        let mut peak = self.peak;
        for i in 0..n {
            let level = self.level.tick();
            let (gl, gr) = pan_gains(self.pan.tick());
            let (l, r) = (self.bus_l[i] * level * gl, self.bus_r[i] * level * gr);
            out_l[i] += l;
            out_r[i] += r;
            if let Some(m) = mono.as_deref_mut() {
                m[i] = 0.5 * (l + r);
            }
            peak = peak.max(l.abs()).max(r.abs());
        }
        self.peak = peak;
        self.clock += n as u64;
    }
}

/// Equal-power pan, unity at the centre.
#[inline]
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
}
