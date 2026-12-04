//! The placeholder engine: a sine with a little added harmonic colour. It exists to
//! prove the engine API end to end; real instruments follow the same shape.

use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

pub static INFO: EngineInfo = EngineInfo {
    id: "sine",
    name: "Sine",
    blurb: "A pure sine, with a touch of 2nd and 3rd harmonic on Tone",
    macros: &[
        MacroSpec::new("tone", "Tone", (0.0, 1.0, 0.0), "%", MacroScale::Linear),
        MacroSpec::new("fine", "Fine", (-50.0, 50.0, 0.0), "ct", MacroScale::Linear),
    ],
};

#[derive(Default)]
pub struct Sine {
    /// Phase of each voice, in cycles (0..1).
    phase: Vec<f32>,
}

impl Instrument for Sine {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, _sample_rate: f32, _max_block: usize) {
        self.phase = vec![0.0; SLOTS];
    }

    fn start(&mut self, voice: usize, _ctx: &VoiceCtx) {
        self.phase[voice] = 0.0;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let tone = INFO.macros[0].map(ctx.macros[0]);
        let cents = INFO.macros[1].map(ctx.macros[1]);
        let hz = note_hz(ctx.note + cents / 100.0);
        let inc = hz / ctx.sample_rate;
        // keep the added harmonics below Nyquist
        let h2 = if 2.0 * hz < 0.45 * ctx.sample_rate { 0.3 * tone } else { 0.0 };
        let h3 = if 3.0 * hz < 0.45 * ctx.sample_rate { 0.15 * tone } else { 0.0 };
        let norm = 1.0 / (1.0 + h2 + h3);
        let mut ph = self.phase[voice];
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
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
