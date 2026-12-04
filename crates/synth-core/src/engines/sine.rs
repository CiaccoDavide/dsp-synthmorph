//! The placeholder engine: a sine with a little added harmonic colour. It exists to
//! prove the engine API end to end; real instruments follow the same shape.
//!
//! Expression reaches it through the part's modulation matrix (route the wheel,
//! pressure or brightness to Tone).

use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

pub static INFO: EngineInfo = EngineInfo {
    id: "sine",
    name: "Sine",
    blurb: "A pure sine, with a touch of 2nd and 3rd harmonic on Tone",
    macros: &[
        MacroSpec::new("tone", "Tone", (0.0, 1.0, 0.0), "%", MacroScale::Linear)
            .with_blurb("Adds 2nd and 3rd harmonics: from a pure sine to a soft organ. Route the wheel or pressure here in the Mod matrix"),
        MacroSpec::new("fine", "Fine", (-50.0, 50.0, 0.0), "ct", MacroScale::Linear).with_blurb("Fine tuning, in cents"),
    ],
};

#[derive(Default)]
pub struct Sine {
    /// Phase of each voice, in cycles (0..1).
    phase: Vec<f32>,
    /// Tone at the end of each voice's last render: the next one ramps from it, so
    /// Tone never steps between render calls.
    tone: Vec<f32>,
}

/// Tone, 0..1 (modulation is already in the macro).
fn tone(ctx: &VoiceCtx) -> f32 {
    INFO.macros[0].map(ctx.macros[0])
}

impl Instrument for Sine {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, _sample_rate: f32, _max_block: usize) {
        self.phase = vec![0.0; SLOTS];
        self.tone = vec![0.0; SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        self.phase[voice] = 0.0;
        self.tone[voice] = tone(ctx);
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let (from, to) = (self.tone[voice], tone(ctx));
        self.tone[voice] = to;
        let step = (to - from) / l.len().max(1) as f32;
        let cents = INFO.macros[1].map(ctx.macros[1]);
        let hz = note_hz(ctx.note + cents / 100.0);
        let inc = hz / ctx.sample_rate;
        // keep the added harmonics below Nyquist
        let k2 = if 2.0 * hz < 0.45 * ctx.sample_rate { 0.3 } else { 0.0 };
        let k3 = if 3.0 * hz < 0.45 * ctx.sample_rate { 0.15 } else { 0.0 };
        let mut ph = self.phase[voice];
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let tone = from + step * (i + 1) as f32;
            let (h2, h3) = (k2 * tone, k3 * tone);
            let norm = 1.0 / (1.0 + h2 + h3);
            let x = TAU * ph;
            let s = (x.sin() + h2 * (2.0 * x).sin() + h3 * (3.0 * x).sin()) * norm;
            *a = s;
            *b = s;
            ph += inc;
            ph -= ph.floor();
        }
        self.phase[voice] = ph;
    }
}
