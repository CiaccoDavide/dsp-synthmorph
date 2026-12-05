//! "Drawbar": a tonewheel organ. Nine sine partials per voice at the drawbar footages
//! (16′ to 1′), each a little off equal temperament as real tonewheels are, folded
//! back an octave above 6 kHz as the top wheels are. The partials run through a
//! [`crate::dsp::partials::Bank`]; on top of them come:
//!
//! - **percussion**, a decaying 2nd or 3rd harmonic, single-triggered: it fires only
//!   when no other key of the part is held (the engine counts keys through `start` and
//!   `release`, and a per-voice flag corrects the count when a held voice is stolen);
//! - **key click**, a few ms of filtered noise plus partials caught mid-turn;
//! - **scanner vibrato and chorus**, a per-voice delay line swept at 6.9 Hz;
//! - **leakage**, every wheel faintly present (−50 dB), and **drive**, an asymmetric
//!   soft clip with a DC blocker after it.
//!
//! No velocity: organ presets set the part's Flat velocity curve (D38).

use crate::dsp::partials::{Bank, MAX_PARTIALS};
use crate::engine::{EngineInfo, Instrument, MacroScale, MacroSpec, VoiceCtx};
use crate::note_hz;
use crate::voice::SLOTS;
use std::f32::consts::TAU;

const PERCS: &[&str] = &["Off", "2nd", "3rd"];
const DECAYS: &[&str] = &["Fast", "Slow"];
const VIBRATOS: &[&str] = &["Off", "V1", "V2", "V3", "C1", "C2", "C3"];

/// The drawbars' frequency ratios to the note, 16′ to 1′ (macro order).
pub const RATIOS: [f32; 9] = [0.5, 1.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];
/// Each wheel's tuning error in cents: tonewheel gear ratios are close to, never on,
/// equal temperament. The 8′ is the reference.
pub const CENTS: [f32; 9] = [0.0, -1.4, 0.0, 0.3, -1.1, 0.5, 1.6, -0.8, 0.7];
/// A partial above this folds down an octave (again, until it is below).
pub const FOLD_HZ: f32 = 6000.0;
/// One drawbar at 8: its sine's level.
const BAR: f32 = 0.28;
/// The percussion's level against a drawbar at 8.
const PERC: f32 = 1.0;
/// Leakage at full: every wheel at -50 dB of a drawbar at 8.
const LEAK: f32 = 0.003_162;
/// Percussion's time constants (Fast is -60 dB at 0.3 s, Slow at 1.1 s).
const PERC_TAU: [f32; 2] = [0.3 / 6.908, 1.1 / 6.908];
/// The key click's length, and its noise level at Click 1.
const CLICK_SECS: f32 = 0.004;
const CLICK_GAIN: f32 = 0.35;
/// The scanner's rate, and each setting's sweep (peak to peak) in seconds.
pub const VIB_HZ: f32 = 6.9;
pub const VIB_DEPTH: [f32; 3] = [0.0005, 0.001, 0.002];
/// The DC blocker's corner after the drive.
const DC_HZ: f32 = 3.0;

/// Macro slots, in `INFO.macros` order (stored by hosts: append only).
mod m {
    pub const PERC: usize = 9;
    pub const PERCDECAY: usize = 10;
    pub const CLICK: usize = 11;
    pub const VIBRATO: usize = 12;
    pub const DRIVE: usize = 13;
    pub const LEAKAGE: usize = 14;
}

const fn bar(id: &'static str, name: &'static str, default: f32, blurb: &'static str) -> MacroSpec {
    MacroSpec::new(id, name, (0.0, 8.0, default), "", MacroScale::Int).with_blurb(blurb)
}

pub static INFO: EngineInfo = EngineInfo {
    id: "organ",
    name: "Drawbar",
    blurb: "A tonewheel organ: nine drawbars, percussion, key click and scanner vibrato",
    macros: &[
        bar("db16", "16'", 8.0, "The sub-octave drawbar: an octave below the note"),
        bar("db513", "5⅓'", 8.0, "A fifth above the note, an octave down"),
        bar("db8", "8'", 8.0, "The note itself"),
        bar("db4", "4'", 0.0, "An octave above the note"),
        bar("db223", "2⅔'", 0.0, "An octave and a fifth above"),
        bar("db2", "2'", 0.0, "Two octaves above"),
        bar("db135", "1⅗'", 0.0, "Two octaves and a major third above"),
        bar("db113", "1⅓'", 0.0, "Two octaves and a fifth above"),
        bar("db1", "1'", 0.0, "Three octaves above"),
        MacroSpec::new("perc", "Perc", (0.0, 2.0, 0.0), "", MacroScale::Choice(PERCS))
            .with_blurb("A decaying 2nd or 3rd harmonic on the first key of a phrase (not while another key is held); lowers the drawbars 3 dB"),
        MacroSpec::new("percdecay", "Decay", (0.0, 1.0, 0.0), "", MacroScale::Choice(DECAYS)).with_blurb("How long the percussion rings: Fast (about 0.3 s) or Slow (about 1 s)"),
        MacroSpec::new("click", "Click", (0.0, 1.0, 0.4), "%", MacroScale::Linear).with_blurb("Key contact noise at each note start"),
        MacroSpec::new("vibrato", "Vibrato", (0.0, 6.0, 0.0), "", MacroScale::Choice(VIBRATOS))
            .with_blurb("Scanner vibrato (V1 to V3, deeper each) or chorus (C1 to C3, vibrato mixed with the dry sound)"),
        MacroSpec::new("drive", "Drive", (0.0, 1.0, 0.1), "%", MacroScale::Linear).with_blurb("Tube-like overdrive: warmth at first, then a growl"),
        MacroSpec::new("leakage", "Leakage", (0.0, 1.0, 0.3), "%", MacroScale::Linear).with_blurb("Crosstalk from the other tonewheels: a faint hum of every drawbar"),
    ],
};

#[derive(Clone, Copy, Debug)]
struct Voice {
    bank: Bank,
    /// The percussion's level now (0..1, falling), and its time constant.
    perc: f32,
    perc_tau: f32,
    /// Click noise: samples left, the noise state and its filters.
    click_left: usize,
    seed: u32,
    hp: f32,
    lp: f32,
    /// The scanner's phase (0..1), and the delay line's write position.
    vib: f32,
    write: usize,
    /// The DC blocker's last input and output.
    dc_x: f32,
    dc_y: f32,
    /// The key is down (this voice counts in `Organ::held`).
    held: bool,
}

pub struct Organ {
    sample_rate: f32,
    voices: Vec<Voice>,
    /// Every voice's delay line, `delay_len` samples each, end to end.
    delay: Vec<f32>,
    delay_len: usize,
    /// Keys held on this part, for single-trigger percussion.
    held: usize,
}

impl Default for Organ {
    fn default() -> Self {
        Self { sample_rate: 48_000.0, voices: Vec::new(), delay: Vec::new(), delay_len: 0, held: 0 }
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

/// A drawbar setting (0..8) as a level: -3 dB a step down from 8, and 0 is off.
pub fn bar_level(step: f32) -> f32 {
    if step < 0.5 { 0.0 } else { 10f32.powf(-3.0 * (8.0 - step) / 20.0) }
}

/// The frequency a wheel sounds at for `note`: the ratio, the tuning error, then folded.
pub fn wheel_hz(note: f32, k: usize) -> f32 {
    let mut hz = note_hz(note) * RATIOS[k] * (CENTS[k] / 1200.0).exp2();
    while hz > FOLD_HZ {
        hz *= 0.5;
    }
    hz
}

/// An asymmetric soft clip: unity gain at 0, the negative side saturating sooner (even
/// harmonics, like a tube stage). |y| < 1.
fn asym(u: f32) -> f32 {
    if u >= 0.0 { u.tanh() } else { (1.6 * u).tanh() / 1.6 }
}

impl Organ {
    /// The partials' frequencies (rad/sample) and levels: nine wheels and the percussion.
    fn targets(&self, ctx: &VoiceCtx, perc: f32) -> ([f32; MAX_PARTIALS], [f32; MAX_PARTIALS]) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let sr = self.sample_rate;
        let mut w = [0.0; MAX_PARTIALS];
        let mut g = [0.0; MAX_PARTIALS];
        let perc_on = mac(m::PERC) as usize;
        // percussion on takes the drawbars down 3 dB, as on the original
        let drop = if perc_on > 0 { 0.708 } else { 1.0 };
        let leak = LEAK * mac(m::LEAKAGE);
        for k in 0..9 {
            w[k] = TAU * wheel_hz(ctx.note, k) / sr;
            g[k] = BAR * (bar_level(mac(k)) * drop + leak);
        }
        if perc_on > 0 {
            // the 4′ wheel for the 2nd, the 2⅔′ for the 3rd
            w[9] = w[if perc_on == 1 { 3 } else { 4 }];
            g[9] = BAR * PERC * perc;
        }
        (w, g)
    }
}

impl Instrument for Organ {
    fn info(&self) -> &'static EngineInfo {
        &INFO
    }

    fn reset(&mut self, sample_rate: f32, _max_block: usize) {
        self.sample_rate = sample_rate;
        self.held = 0;
        // the deepest sweep plus room for the interpolation
        self.delay_len = ((VIB_DEPTH[2] * sample_rate).ceil() as usize + 4).next_power_of_two();
        self.delay = vec![0.0; self.delay_len * SLOTS];
        let blank = Voice {
            bank: Bank::default(),
            perc: 0.0,
            perc_tau: PERC_TAU[0],
            click_left: 0,
            seed: 1,
            hp: 0.0,
            lp: 0.0,
            vib: 0.0,
            write: 0,
            dc_x: 0.0,
            dc_y: 0.0,
            held: false,
        };
        self.voices = vec![blank; SLOTS];
    }

    fn start(&mut self, voice: usize, ctx: &VoiceCtx) {
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        if self.voices[voice].held {
            // the slot was taken from a key still down (stolen): it no longer counts
            self.held = self.held.saturating_sub(1);
        }
        // single trigger: only the first key of a phrase strikes the percussion
        let perc = if self.held == 0 { 1.0 } else { 0.0 };
        self.held += 1;
        let click = mac(m::CLICK);
        let (_, g) = self.targets(ctx, perc);
        let len = self.delay_len;
        self.delay[voice * len..(voice + 1) * len].fill(0.0);
        let v = &mut self.voices[voice];
        v.held = true;
        v.perc = perc;
        v.perc_tau = PERC_TAU[(mac(m::PERCDECAY) as usize).min(1)];
        // the wheels spin all the time: Click catches them mid-turn (a hash of the note
        // and slot), at 0 every partial starts from zero and the onset is clean
        v.seed = (0x9E37_79B9u32.wrapping_mul(voice as u32 + 1) ^ ctx.note.to_bits()).max(1);
        let mut phase = [0.0; MAX_PARTIALS];
        for p in phase.iter_mut().take(10) {
            *p = click * std::f32::consts::PI * noise(&mut v.seed);
        }
        v.bank.start_at(&phase, &g, &g);
        v.click_left = if click > 0.0 { (CLICK_SECS * self.sample_rate) as usize } else { 0 };
        v.hp = 0.0;
        v.lp = 0.0;
        v.vib = 0.0;
        v.write = 0;
        v.dc_x = 0.0;
        v.dc_y = 0.0;
    }

    fn release(&mut self, voice: usize) {
        let v = &mut self.voices[voice];
        if v.held {
            v.held = false;
            self.held = self.held.saturating_sub(1);
        }
    }

    fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]) {
        let sr = self.sample_rate;
        let mac = |i: usize| INFO.macros[i].map(ctx.macros[i]);
        let n = l.len().min(r.len());
        let secs = n as f32 / sr;
        // the percussion's level at the end of this call (the bank ramps to it)
        let perc = {
            let v = &mut self.voices[voice];
            v.perc *= (-secs / v.perc_tau).exp();
            if v.perc < 1e-6 {
                v.perc = 0.0;
            }
            v.perc
        };
        let (w, g) = self.targets(ctx, perc);
        let click = mac(m::CLICK) * CLICK_GAIN;
        let vib = mac(m::VIBRATO) as usize;
        let (depth, wet) = match vib {
            1..=3 => (VIB_DEPTH[vib - 1], 1.0),
            4..=6 => (VIB_DEPTH[vib - 4], 0.5),
            _ => (0.0, 0.0),
        };
        let drive = mac(m::DRIVE);
        let pre = 1.0 + 7.0 * drive;
        let len = self.delay_len;
        let mask = len - 1;
        let line = &mut self.delay[voice * len..(voice + 1) * len];
        let v = &mut self.voices[voice];
        l[..n].fill(0.0);
        r[..n].fill(0.0);
        v.bank.render(&w, &g, &g, &mut l[..n], &mut r[..n]);
        let click_len = (CLICK_SECS * sr).max(1.0);
        // the click's noise: differentiated (bright) then gently low-passed (~6 kHz)
        let lp_k = 1.0 - (-TAU * 6000.0 / sr).exp();
        let dc_r = 1.0 - TAU * DC_HZ / sr;
        let vib_step = VIB_HZ / sr;
        let half = 0.5 * depth * sr;
        for x in l[..n].iter_mut() {
            let mut s = *x;
            if v.click_left > 0 {
                let t = 1.0 - v.click_left as f32 / click_len;
                let env = (std::f32::consts::PI * t).sin();
                let white = noise(&mut v.seed);
                let bright = white - v.hp;
                v.hp = white;
                v.lp += (bright - v.lp) * lp_k;
                s += click * env * env * v.lp;
                v.click_left -= 1;
            }
            // the scanner: a delay swept from 0 to `depth` and back, read between samples
            line[v.write] = s;
            if wet > 0.0 {
                let d = half * (1.0 - (TAU * v.vib).cos());
                let pos = v.write as f32 - d + len as f32;
                let i = pos as usize;
                let f = pos - i as f32;
                let a = line[i & mask];
                let b = line[(i + 1) & mask];
                let delayed = a + (b - a) * f;
                s = s + (delayed - s) * wet;
            }
            v.vib += vib_step;
            if v.vib >= 1.0 {
                v.vib -= 1.0;
            }
            v.write = (v.write + 1) & mask;
            if drive > 0.0 {
                s = (1.0 - drive) * s + drive * asym(pre * s);
            }
            // the drive's asymmetry leaves DC: block it
            let y = s - v.dc_x + dc_r * v.dc_y;
            v.dc_x = s;
            v.dc_y = crate::dsp::flush(y);
            *x = y;
        }
        r[..n].copy_from_slice(&l[..n]);
    }
}
