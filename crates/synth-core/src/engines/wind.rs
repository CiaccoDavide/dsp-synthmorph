//! "Breath": blown waveguide instruments (flute, clarinet, pan pipe). Each voice blows
//! its own breath envelope (Blow-in, Blow-off, a tongued overshoot with velocity) with
//! turbulence (Air) and a chiff (Tongue) into a bore. The flute and the pan pipe drive
//! the bore with a jet (a delay and the cubic `x³ − x`), the pan pipe's bore stopped at
//! its far end; the clarinet drives a closed–open bore through a reed table. Overblow
//! shortens the jet, or opens the clarinet's register vent at a third of the bore, until
//! the note jumps up a register.
//!
//! The part brings the amp envelope, velocity, level, pan and pitch (D6). Expression
//! (pressure, the wheel, vibrato) reaches Breath and Overblow through the matrix (D26).

use crate::dsp::string::lowpass_delay;
use crate::dsp::{flush, soft_limit};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

/// The lowest note the bores are sized for; lower notes (bent down) stop at it.
const LOWEST_NOTE: f32 = 24.0;

/// The models.
const FLUTE: usize = 0;
const CLARINET: usize = 1;
const PAN: usize = 2;
pub const MODELS: &[&str] = &["Flute", "Clarinet", "Pan pipe"];

/// The jet's travel time against the period at Overblow 0: half a period drives the
/// fundamental. Overblow 1 makes it half a period of the next register (the octave for
/// the flute, the twelfth for the stopped pan pipe), which then takes over.
const JET_RATIO: f32 = 0.5;
/// The jet's gain (inverted: the jet blows in as the pipe's air swings out), and the
/// pipe's end reflection.
const JET_GAIN: f32 = -2.5;
const END_REFLECTION: f32 = 0.5;
/// Lip at 1 moves the jet this far off the edge (breathy, more even harmonics).
const LIP_OFFSET: f32 = 0.4;
/// The jet pulls the note sharp by about this many samples of loop (measured), given back
/// to the bore so the default breath plays in tune.
const JET_LAG: [f32; 3] = [0.7, 0.0, 1.0];
/// The stopped pipe's lag shrinks toward its top notes (samples per Hz).
const PAN_LAG_HZ: f32 = 1e-4;
/// How much of the jet's flow the flute's mouth radiates, against the pipe.
const MOUTH: f32 = 0.8;
/// The uneven split at the edge: the square term's size at Lip 0 (it grows with Lip).
const MOUTH_EVEN: f32 = 3.6;
/// The jet's flow saturates at the cubic's peak.
const JET_EDGE: f32 = 0.577_350_3;
/// The clarinet's reed: the table's offset, and its slope from soft (Lip 0) to stiff.
const REED_OFFSET: f32 = 0.7;
const REED_SOFT: f32 = -0.2;
const REED_STIFF: f32 = -0.44;
/// The register vent's leak at Overblow 1.
const VENT: f32 = 0.3;
const VENT_TOP_HZ: f32 = 840.0;
const VENT_FADE_HZ: f32 = 240.0;
/// Breath pressure at Breath 1, by model.
const PRESSURE: [f32; 3] = [1.0, 0.9, 1.0];
/// The reflection filter's pole from Bore 0 (dark) to 1 (bright).
const BORE_DARK: f32 = 0.75;
const BORE_BRIGHT: f32 = 0.15;
/// The bore's reflection gain.
const REFLECT: f32 = 0.95;
/// Air: turbulence against the breath. Tongue: a band-passed burst (s, centre Hz).
const AIR: f32 = 0.25;
const TONGUE_TIME: f32 = 0.015;
const TONGUE: f32 = 0.6;
const TONGUE_HZ: f32 = 2500.0;
/// The tongued overshoot: up to this much more breath, for this long (s).
const OVERSHOOT: f32 = 0.5;
const OVERSHOOT_TIME: f32 = 0.03;
/// Each model's output level.
const OUT: [f32; 3] = [1.3, 1.4, 1.3];
/// The DC blocker (Hz).
const DC_HZ: f32 = 20.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const MODEL: usize = 0;
    pub const BREATH: usize = 1;
    pub const BLOWIN: usize = 2;
    pub const BLOWOFF: usize = 3;
    pub const AIR: usize = 4;
    pub const TONGUE: usize = 5;
    pub const LIP: usize = 6;
    pub const OVERBLOW: usize = 7;
    pub const BORE: usize = 8;
}

pub static INFO: EngineInfo = EngineInfo {
    id: "wind",
    name: "Breath",
    blurb: "Physical-model wind: flute, clarinet and pan pipe that you blow, with breath noise and overblowing",
    macros: &[
        MacroSpec::new("model", "Model", (0.0, 2.0, 0.0), "", MacroScale::Choice(MODELS)).with_blurb("Which instrument is blown (from the next note)"),
        MacroSpec::new("breath", "Breath", (0.0, 1.0, 0.6), "%", MacroScale::Linear).with_blurb("How hard you blow: too little only gives air, a lot gets loud and bright. Route pressure here"),
        MacroSpec::new("blowin", "Blow-in", (0.005, 1.0, 0.04), "s", MacroScale::Log).with_blurb("How fast the breath rises when a note starts"),
        MacroSpec::new("blowoff", "Blow-off", (0.01, 1.0, 0.08), "s", MacroScale::Log).with_blurb("How fast the breath stops after key-up"),
        MacroSpec::new("air", "Air", (0.0, 1.0, 0.2), "%", MacroScale::Linear).with_blurb("Breath noise in the tone"),
        MacroSpec::new("tongue", "Tongue", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("The chiff at the start of each note; harder notes chiff more"),
        MacroSpec::new("lip", "Lip", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("Flute and pan pipe: focused to breathy. Clarinet: soft reed to stiff reed"),
        MacroSpec::new("overblow", "Overblow", (0.0, 1.0, 0.0), "%", MacroScale::Linear).with_blurb("Pushes toward the upper register, until the note jumps. Route the wheel here"),
        MacroSpec::new("bore", "Bore", (0.0, 1.0, 0.5), "%", MacroScale::Linear).with_blurb("The pipe's end: dark and soft to bright and open"),
    ],
};

/// A delay line read at a fractional delay (linear interpolation).
#[derive(Clone, Debug, Default)]
struct Line {
    buf: Vec<f32>,
    mask: usize,
    pos: usize,
}

impl Line {
    fn new(max: usize) -> Self {
        let cap = (max + 4).next_power_of_two();
        Self { buf: vec![0.0; cap], mask: cap - 1, pos: 0 }
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
    }

    /// The sample written `d` samples ago (d >= 1).
    #[inline]
    fn read(&self, d: f32) -> f32 {
        let d = d.clamp(1.0, (self.buf.len() - 3) as f32);
        let (di, df) = (d as usize, d - d.floor());
        let a = self.buf[(self.pos + self.buf.len() - di) & self.mask];
        let b = self.buf[(self.pos + self.buf.len() - di - 1) & self.mask];
        a + (b - a) * df
    }

    #[inline]
    fn write(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) & self.mask;
    }

    /// Add to the sample written `d` samples ago (whole samples).
    #[inline]
    fn add(&mut self, d: usize, x: f32) {
        let i = (self.pos + self.buf.len() - d.max(1)) & self.mask;
        self.buf[i] += x;
    }
}

/// The controls of one voice, ramped across each render call.
#[derive(Clone, Copy, Debug, Default)]
struct Ramp {
    /// The bore's and the jet's delays (samples).
    bore: f32,
    jet: f32,
    pole: f32,
    breath: f32,
    air: f32,
    lip: f32,
    vent: f32,
}

#[derive(Clone, Debug)]
struct Voice {
    bore: Line,
    jet: Line,
    model: usize,
    /// The breath envelope: its level 0..1 (of Breath), and whether it is falling.
    env: f32,
    released: bool,
    /// Samples since the note started (overshoot and tongue).
    age: u32,
    velocity: f32,
    tongue: f32,
    lp: f32,
    dc: (f32, f32),
    loop_dc: (f32, f32),
    tongue_bp: [f32; 2],
    last: Ramp,
    seed: u32,
}

pub struct Breath {
    sample_rate: f32,
    voices: Vec<Voice>,
}

impl Default for Breath {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new() }
    }
}

/// xorshift32, uniform in -1..1.
fn noise(seed: &mut u32) -> f32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

impl Breath {
    fn ramp(&self, v: &Voice, ctx: &VoiceCtx) -> Ramp {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let hz = note_hz(ctx.note.max(LOWEST_NOTE)).min(0.2 * sr);
        let w = TAU * hz / sr;
        let period = sr / hz;
        let pole = BORE_DARK + (BORE_BRIGHT - BORE_DARK) * mac(m::BORE);
        let filter = lowpass_delay(pole, w);
        let overblow = mac(m::OVERBLOW);
        // each model's loop: the bore's delay less what its filter adds
        let (bore, jet) = match v.model {
            CLARINET => (0.5 * period - filter, 0.0),
            // a stopped pipe: half the length, one inversion, odd harmonics
            PAN => (0.5 * period - filter + JET_LAG[PAN] - PAN_LAG_HZ * hz, period * JET_RATIO / (1.0 + 2.0 * overblow)),
            _ => (period - filter + JET_LAG[FLUTE], period * JET_RATIO / (1.0 + overblow)),
        };
        // the clarinet's reed speaks in a narrow band of pressure: Breath walks it
        // on a square-root curve, so the whole knob is playable
        let breath = mac(m::BREATH);
        let breath = if v.model == CLARINET { breath.max(0.0).sqrt() } else { breath };
        Ramp {
            bore: bore.max(1.0),
            jet: jet.max(1.0),
            pole,
            breath: breath * PRESSURE[v.model],
            air: mac(m::AIR),
            lip: mac(m::LIP),
            // a short bore's twelfth is too damped to take over: the vent fades out up
            // there rather than choke the note
            vent: VENT * overblow * ((VENT_TOP_HZ - hz) / VENT_FADE_HZ).clamp(0.0, 1.0),
        }
    }
}

impl Instrument for Breath {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        let longest = (sample_rate / note_hz(LOWEST_NOTE)).ceil() as usize + 4;
        self.voices = (0..SLOTS)
            .map(|i| Voice {
                bore: Line::new(longest),
                jet: Line::new(longest / 2),
                model: FLUTE,
                env: 0.0,
                released: false,
                age: 0,
                velocity: 0.0,
                tongue: 0.0,
                lp: 0.0,
                dc: (0.0, 0.0),
                loop_dc: (0.0, 0.0),
                tongue_bp: [0.0; 2],
                last: Ramp::default(),
                seed: 0x5DEE_CE66u32.wrapping_mul(i as u32 + 1),
            })
            .collect();
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let model = (mac(m::MODEL).round().max(0.0) as usize).min(MODELS.len() - 1);
        {
            let v = &mut self.voices[voice];
            v.bore.clear();
            v.jet.clear();
            v.model = model;
            v.env = 0.0;
            v.released = false;
            v.age = 0;
            v.velocity = ctx.velocity;
            v.tongue = TONGUE * mac(m::TONGUE) * ctx.velocity;
            v.lp = 0.0;
            v.dc = (0.0, 0.0);
            v.loop_dc = (0.0, 0.0);
            v.tongue_bp = [0.0; 2];
        }
        let ramp = self.ramp(&self.voices[voice], ctx);
        self.voices[voice].last = ramp;
    }

    fn release(&mut self, voice: usize) {
        self.voices[voice].released = true;
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let to = self.ramp(&self.voices[voice], ctx);
        let rise = 1.0 / (mac(m::BLOWIN) * sr);
        let fall = 1.0 / (mac(m::BLOWOFF) * sr);
        let v = &mut self.voices[voice];
        let from = v.last;
        v.last = to;
        let model = v.model;
        let dc = (-TAU * DC_HZ / sr).exp();
        let over_n = OVERSHOOT_TIME * sr;
        let tongue_n = (TONGUE_TIME * sr) as u32;
        // the tongue's band-pass: two one-poles around TONGUE_HZ (a high-pass, a low-pass)
        let tc = (-TAU * TONGUE_HZ / sr).exp();
        let step = 1.0 / l.len().max(1) as f32;
        for (i, (a, b)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            let t = (i + 1) as f32 * step;
            let k = |x: f32, y: f32| x + (y - x) * t;
            // the breath envelope: a straight rise over Blow-in, a fall over Blow-off
            v.env = if v.released { (v.env - fall).max(0.0) } else { (v.env + rise).min(1.0) };
            let age = v.age as f32;
            let over = if age < over_n { 1.0 + OVERSHOOT * v.velocity * (1.0 - age / over_n) } else { 1.0 };
            let breath = k(from.breath, to.breath) * v.env * over;
            let mut p = breath * (1.0 + AIR * k(from.air, to.air) * noise(&mut v.seed));
            if v.age < tongue_n {
                let z = noise(&mut v.seed);
                v.tongue_bp[0] = (1.0 - tc) * z + tc * v.tongue_bp[0];
                let hp = z - v.tongue_bp[0];
                v.tongue_bp[1] = (1.0 - tc) * hp + tc * v.tongue_bp[1];
                let e = 1.0 - v.age as f32 / tongue_n as f32;
                p += v.tongue * e * v.tongue_bp[1] * 4.0;
            }
            v.age = v.age.saturating_add(1);
            let bore_d = k(from.bore, to.bore);
            let pole = k(from.pole, to.pole);
            let out = match model {
                CLARINET => {
                    // the reed: the bore's reflection against the breath through the table
                    let back = v.bore.read(bore_d);
                    v.lp = (1.0 - pole) * back + pole * v.lp;
                    let delta = -REFLECT * v.lp - p;
                    let slope = REED_SOFT + (REED_STIFF - REED_SOFT) * k(from.lip, to.lip);
                    let reed = (REED_OFFSET + slope * delta).clamp(-1.0, 1.0);
                    v.bore.write(p + delta * reed);
                    // the register vent at a third of the bore: a leak where the
                    // twelfth has a node, so the fundamental dies and the twelfth stays
                    let vent = k(from.vent, to.vent);
                    if vent > 0.0 {
                        // the line holds the round trip: a third of the way down the bore
                        // is 1/6 of it going down and 5/6 coming back (not yet inverted)
                        let (near, far) = ((bore_d / 6.0) as usize, (bore_d * 5.0 / 6.0) as usize);
                        let pressure = v.bore.read(near.max(1) as f32) - v.bore.read(far.max(1) as f32);
                        v.bore.add(near, -0.5 * vent * pressure);
                        v.bore.add(far, 0.5 * vent * pressure);
                    }
                    back
                }
                _ => {
                    // the jet: the pipe's air at the mouth, delayed by the jet's travel,
                    // off the edge by Lip, sets how much of the breath flows in
                    let back = v.bore.read(bore_d);
                    v.lp = (1.0 - pole) * back + pole * v.lp;
                    let raw = if model == PAN { -REFLECT * v.lp } else { REFLECT * v.lp };
                    // no DC round the loop
                    let temp = raw - v.loop_dc.0 + dc * v.loop_dc.1;
                    v.loop_dc = (raw, flush(temp));
                    let lip = k(from.lip, to.lip);
                    v.jet.write(JET_GAIN * temp + LIP_OFFSET * lip);
                    let x = v.jet.read(k(from.jet, to.jet)).clamp(-JET_EDGE, JET_EDGE);
                    let flow = p * (x - x * x * x);
                    v.bore.write(flow + END_REFLECTION * temp);
                    // the flute's mouth radiates the jet's flow too (rich in the 2nd
                    // harmonic, as the jet sits off the edge); the stopped pipe doesn't
                    if model == FLUTE {
                        // the edge splits the flow unevenly: a square term, sized to the breath
                        let even = MOUTH_EVEN * (0.3 + lip) * temp * temp / p.max(0.05);
                        back + MOUTH * (flow + even)
                    } else {
                        back
                    }
                }
            };
            // the bore's DC out, then the level
            let y = out - v.dc.0 + dc * v.dc.1;
            v.dc = (out, flush(y));
            let y = soft_limit(OUT[model] * y);
            *a = y;
            *b = y;
        }
        v.lp = flush(v.lp);
        v.tongue_bp = v.tongue_bp.map(flush);
    }
}
