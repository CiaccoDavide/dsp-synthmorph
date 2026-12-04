//! The amplitude envelope every voice shares: ADSR, plus a fast "kill" fade used
//! when a voice is stolen or the engine changes.

/// Time of the kill fade, in seconds: long enough not to click, short enough to free the voice.
pub const KILL_SECONDS: f32 = 0.003;
/// Below this level a releasing voice is finished (-100 dB).
pub const SILENT: f32 = 1e-5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    Kill,
}

/// ADSR settings, in seconds and 0..1 sustain level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adsr {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

impl Default for Adsr {
    fn default() -> Self {
        Self { attack: 0.005, decay: 0.3, sustain: 0.7, release: 0.3 }
    }
}

/// Linear attack; decay and release are exponential, reaching -60 dB of their
/// distance in the set time (so the times read like RT60s).
#[derive(Clone, Copy, Debug)]
pub struct Envelope {
    stage: Stage,
    level: f32,
    sample_rate: f32,
    kill_step: f32,
}

impl Envelope {
    pub fn new(sample_rate: f32) -> Self {
        Self { stage: Stage::Idle, level: 0.0, sample_rate, kill_step: 0.0 }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn level(&self) -> f32 {
        self.level
    }

    pub fn is_idle(&self) -> bool {
        self.stage == Stage::Idle
    }

    /// Start (or restart, from the current level: no click) the attack.
    pub fn gate_on(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn gate_off(&mut self) {
        if !matches!(self.stage, Stage::Idle | Stage::Kill) {
            self.stage = Stage::Release;
        }
    }

    /// Fade out over [`KILL_SECONDS`], then go idle.
    pub fn kill(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Kill;
            self.kill_step = self.level / (KILL_SECONDS * self.sample_rate).max(1.0);
        }
    }

    /// Move on `n` samples at once (control rate, for modulation envelopes). The same
    /// curves as [`Envelope::next`]; a stage boundary inside the step lands on its end.
    pub fn advance(&mut self, a: &Adsr, n: u32) -> f32 {
        let (n, sr) = (n as f32, self.sample_rate);
        let decay_by = |t: f32| (-6.907_755 * n / (t.max(1e-4) * sr)).exp();
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += n / (a.attack.max(1e-4) * sr);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let s = a.sustain.clamp(0.0, 1.0);
                self.level = s + (self.level - s) * decay_by(a.decay);
                if self.level - s < 1e-4 {
                    self.level = s;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.level += (a.sustain.clamp(0.0, 1.0) - self.level) * (1.0 - 0.999f32.powf(n)),
            Stage::Release => {
                self.level *= decay_by(a.release);
                if self.level < SILENT {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
            Stage::Kill => {
                self.level -= self.kill_step * n;
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }

    /// One sample of the envelope.
    #[inline]
    pub fn next(&mut self, a: &Adsr) -> f32 {
        let sr = self.sample_rate;
        // per-sample coefficient reaching -60 dB in `t` seconds
        let coef = |t: f32| (-6.907_755 / (t.max(1e-4) * sr)).exp();
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += 1.0 / (a.attack.max(1e-4) * sr);
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let s = a.sustain.clamp(0.0, 1.0);
                self.level = s + (self.level - s) * coef(a.decay);
                if self.level - s < 1e-4 {
                    self.level = s;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => {
                // follows the knob, gently
                self.level += (a.sustain.clamp(0.0, 1.0) - self.level) * 0.001;
            }
            Stage::Release => {
                self.level *= coef(a.release);
                if self.level < SILENT {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
            Stage::Kill => {
                self.level -= self.kill_step;
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}
