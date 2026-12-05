//! A bank of sine partials for additive engines: each partial is a recursive
//! oscillator (a sine/cosine pair rotated once per sample), with its left and right
//! amplitudes ramped across each render call. Silent partials cost nothing.
//!
//! Prism, Glyph and Drawbar use it; Spiral, Fern and Life are meant to reuse it. Fixed-size
//! arrays, no heap: a `Bank` lives in an engine's per-voice state.

/// Partials per bank.
pub const MAX_PARTIALS: usize = 64;
/// A partial whose amplitude stays under this (-96 dB) for a whole call is skipped.
pub const SILENT: f32 = 1.6e-5;

#[derive(Clone, Copy, Debug)]
pub struct Bank {
    s: [f32; MAX_PARTIALS],
    c: [f32; MAX_PARTIALS],
    /// The frequency each rotation is set for (rad/sample), and its cos and sin.
    w: [f32; MAX_PARTIALS],
    cw: [f32; MAX_PARTIALS],
    sw: [f32; MAX_PARTIALS],
    /// The amplitudes reached at the end of the last call.
    gl: [f32; MAX_PARTIALS],
    gr: [f32; MAX_PARTIALS],
}

impl Default for Bank {
    fn default() -> Self {
        Self {
            s: [0.0; MAX_PARTIALS],
            c: [1.0; MAX_PARTIALS],
            w: [0.0; MAX_PARTIALS],
            cw: [1.0; MAX_PARTIALS],
            sw: [0.0; MAX_PARTIALS],
            gl: [0.0; MAX_PARTIALS],
            gr: [0.0; MAX_PARTIALS],
        }
    }
}

impl Bank {
    /// Partial `i`'s amplitude reached at the end of the last call (left and right
    /// averaged): for the Engine card's live backdrop.
    pub fn amplitude(&self, i: usize) -> f32 {
        0.5 * (self.gl[i] + self.gr[i])
    }

    /// Every partial back to sine phase 0 (the sum starts at exactly 0), at these
    /// amplitudes with no ramp.
    pub fn start(&mut self, gl: &[f32; MAX_PARTIALS], gr: &[f32; MAX_PARTIALS]) {
        self.s = [0.0; MAX_PARTIALS];
        self.c = [1.0; MAX_PARTIALS];
        self.gl = *gl;
        self.gr = *gr;
    }

    /// The same, but partial k starts at sine phase `phase[k]` (radians): free-running
    /// oscillators caught mid-turn, as on a tonewheel organ.
    pub fn start_at(&mut self, phase: &[f32; MAX_PARTIALS], gl: &[f32; MAX_PARTIALS], gr: &[f32; MAX_PARTIALS]) {
        for (k, &p) in phase.iter().enumerate() {
            let (s, c) = p.sin_cos();
            self.s[k] = s;
            self.c[k] = c;
        }
        self.gl = *gl;
        self.gr = *gr;
    }

    /// Add `l.len()` samples into `l` and `r`. Partial k runs at `w[k]` rad/sample;
    /// a `w` of 0 or less keeps its last frequency (use it for a partial fading out
    /// past Nyquist). Its amplitudes ramp from the last call's to `gl[k]` / `gr[k]`.
    pub fn render(&mut self, w: &[f32; MAX_PARTIALS], gl: &[f32; MAX_PARTIALS], gr: &[f32; MAX_PARTIALS], l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let step = 1.0 / n as f32;
        for k in 0..MAX_PARTIALS {
            let (al, ar) = (self.gl[k], self.gr[k]);
            if al.abs().max(ar.abs()).max(gl[k].abs()).max(gr[k].abs()) < SILENT {
                self.gl[k] = gl[k];
                self.gr[k] = gr[k];
                continue;
            }
            if w[k] > 0.0 && w[k] != self.w[k] {
                self.w[k] = w[k];
                let (sw, cw) = w[k].sin_cos();
                self.cw[k] = cw;
                self.sw[k] = sw;
            }
            let (cw, sw) = (self.cw[k], self.sw[k]);
            let (dl, dr) = ((gl[k] - al) * step, (gr[k] - ar) * step);
            let (mut s, mut c, mut al, mut ar) = (self.s[k], self.c[k], al, ar);
            for (a, b) in l[..n].iter_mut().zip(r[..n].iter_mut()) {
                al += dl;
                ar += dr;
                *a += s * al;
                *b += s * ar;
                let s1 = s * cw + c * sw;
                c = c * cw - s * sw;
                s = s1;
            }
            // the rotation drifts off the unit circle by rounding: pull it back
            let g = 1.5 - 0.5 * (s * s + c * c);
            self.s[k] = s * g;
            self.c[k] = c * g;
            self.gl[k] = gl[k];
            self.gr[k] = gr[k];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_is_a_clean_sine_from_phase_zero() {
        let mut b = Bank::default();
        let mut g = [0.0; MAX_PARTIALS];
        g[0] = 1.0;
        b.start(&g, &g);
        let mut w = [0.0; MAX_PARTIALS];
        w[0] = 0.05;
        let (mut l, mut r) = (vec![0.0; 48_000], vec![0.0; 48_000]);
        for (cl, cr) in l.chunks_mut(32).zip(r.chunks_mut(32)) {
            b.render(&w, &g, &g, cl, cr);
        }
        for (i, x) in l.iter().enumerate() {
            assert!((x - (0.05 * i as f32).sin()).abs() < 2e-3, "sample {i}: {x}");
        }
    }
}
