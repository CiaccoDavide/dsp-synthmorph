//! Click-free parameter changes: a linear ramp toward the latest target.

/// Ramps to a new target over a fixed time. Setting the same target again is free.
#[derive(Clone, Copy, Debug)]
pub struct Smoother {
    current: f32,
    target: f32,
    step: f32,
    left: u32,
    ramp: u32,
}

impl Smoother {
    /// Starts at `value`, ramping over `seconds` at `sample_rate`.
    pub fn new(value: f32, seconds: f32, sample_rate: f32) -> Self {
        Self { current: value, target: value, step: 0.0, left: 0, ramp: ((seconds * sample_rate) as u32).max(1) }
    }

    /// Jump straight to `value` (on reset, or the first block).
    pub fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
        self.left = 0;
    }

    pub fn set_target(&mut self, value: f32) {
        if value != self.target {
            self.target = value;
            self.left = self.ramp;
            self.step = (value - self.current) / self.ramp as f32;
        }
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.current = if self.left == 0 { self.target } else { self.current + self.step };
        }
        self.current
    }

    /// Skip `n` samples ahead (control-rate use) and return the value there.
    #[inline]
    pub fn advance(&mut self, n: u32) -> f32 {
        if self.left > n {
            self.left -= n;
            self.current += self.step * n as f32;
        } else if self.left > 0 {
            self.left = 0;
            self.current = self.target;
        }
        self.current
    }

    pub fn value(&self) -> f32 {
        self.current
    }

    pub fn is_ramping(&self) -> bool {
        self.left > 0
    }
}
