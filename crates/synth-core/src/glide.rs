//! Glide (portamento): a voice's pitch slides from one note to the next in a fixed
//! time, along a straight line in note units (so it sounds even across the range).

/// One voice's slide, in MIDI note units.
#[derive(Clone, Copy, Debug, Default)]
pub struct Glide {
    from: f32,
    to: f32,
    /// Samples into the slide, and its length.
    pos: u32,
    len: u32,
}

impl Glide {
    /// Sit on `note`, not sliding.
    pub fn jump(note: f32) -> Self {
        Self { from: note, to: note, pos: 0, len: 0 }
    }

    /// Slide from `from` to `to` over `samples`.
    pub fn slide(from: f32, to: f32, samples: u32) -> Self {
        if samples == 0 {
            return Self::jump(to);
        }
        Self { from, to, pos: 0, len: samples }
    }

    /// The pitch now.
    #[inline]
    pub fn current(&self) -> f32 {
        if self.pos >= self.len {
            self.to
        } else {
            self.from + (self.to - self.from) * (self.pos as f32 / self.len as f32)
        }
    }

    /// Move `n` samples along.
    #[inline]
    pub fn advance(&mut self, n: u32) {
        self.pos = self.pos.saturating_add(n).min(self.len);
    }

    pub fn target(&self) -> f32 {
        self.to
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_is_linear_in_note_units_and_lands() {
        let mut g = Glide::slide(57.0, 69.0, 1000);
        g.advance(500);
        assert_eq!(g.current(), 63.0);
        g.advance(10_000);
        assert_eq!(g.current(), 69.0);
        assert_eq!(Glide::slide(1.0, 2.0, 0).current(), 2.0);
    }
}
