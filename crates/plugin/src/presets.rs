//! Presets: factory sounds built into the binary, plus user presets saved as small
//! JSON files that anyone can read, edit or share.
//!
//! A preset stores every parameter by its stable id (`specs::Spec::id`), and each
//! part's macros by the **engine's own macro ids** (`"tone": 0.3`), so engines can
//! add macros without breaking files. A missing value falls back to the default,
//! unknown ids are ignored, values are clamped.
//!
//! A **part preset** (`"kind": "part"`) is one part's sound: every part parameter
//! but its placement in the rack (on, channel, ranges, mute, solo; see
//! [`Pp::is_placement`]), keyed by the id without its `p{n}_` prefix, plus its macros.
//! Loading one into a part keeps that part's placement (D16). User part presets live
//! in a `Parts` folder next to the multi presets.

use crate::specs::{self, specs, Gp, Pp, PP_COUNT, P};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use synth_core::{EngineKind, Settings, MACROS, PARTS};

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    /// Plain values in `specs()` order (macros normalized 0..1).
    pub values: Vec<f32>,
}

/// The on-disk format.
#[derive(Serialize, Deserialize)]
struct PresetFile {
    /// "multi" (the whole rack; also when missing, as in older files) or "part".
    #[serde(default)]
    kind: Option<String>,
    name: String,
    /// Every parameter but the macros, by id.
    #[serde(default)]
    params: BTreeMap<String, f32>,
    /// Per part (in order), its engine's macros by engine-local id, in engine units.
    #[serde(default)]
    macros: Vec<BTreeMap<String, f32>>,
}

impl Preset {
    /// Every parameter at its default: part 1 on, playing the default engine.
    pub fn init(name: &str) -> Self {
        Self { name: name.to_string(), values: specs().iter().map(|s| s.default).collect() }
    }

    pub fn with(mut self, p: P, v: f32) -> Self {
        let i = specs::index(p);
        let s = &specs()[i];
        self.values[i] = v.clamp(s.min, s.max);
        self
    }

    /// Set a part parameter.
    pub fn part(self, part: usize, pp: Pp, v: f32) -> Self {
        self.with(P::Part(part, pp), v)
    }

    /// Switch `part` to `engine`, with its macros at the engine's defaults.
    pub fn engine(mut self, part: usize, engine: EngineKind) -> Self {
        self = self.part(part, Pp::Engine, engine.index() as f32);
        for (m, v) in engine.default_macros().into_iter().enumerate() {
            self.values[specs::index(P::Macro(part, m))] = v;
        }
        self
    }

    /// Set one of `part`'s macros by its engine-local id, in engine units.
    /// Panics on an unknown id (factory presets are checked by the tests).
    pub fn macro_value(mut self, part: usize, id: &str, value: f32) -> Self {
        let engine = self.engine_of(part);
        let (m, spec) = engine.info().macros.iter().enumerate().find(|(_, s)| s.id == id).unwrap_or_else(|| panic!("engine {} has no macro '{id}'", engine.info().id));
        self.values[specs::index(P::Macro(part, m))] = spec.unmap(value);
        self
    }

    pub fn get(&self, p: P) -> f32 {
        self.values[specs::index(p)]
    }

    pub fn engine_of(&self, part: usize) -> EngineKind {
        specs::engine_of(&|i| self.values[i], part)
    }

    /// The engines of the parts that are on, each once, in part order (part 1's first).
    pub fn engines(&self) -> Vec<EngineKind> {
        let mut out: Vec<EngineKind> = Vec::new();
        for k in (0..PARTS).filter(|&k| self.get(P::Part(k, Pp::On)) >= 0.5) {
            let e = self.engine_of(k);
            if !out.contains(&e) {
                out.push(e);
            }
        }
        out
    }

    /// The engine a preset is listed under: its first part's that is on.
    pub fn main_engine(&self) -> EngineKind {
        self.engines().first().copied().unwrap_or(EngineKind::Sine)
    }

    /// The audio thread's settings for this sound.
    pub fn settings(&self) -> Settings {
        specs::settings(|i| self.values[i])
    }

    pub fn to_json(&self) -> String {
        let params = specs().iter().zip(&self.values).filter(|(s, _)| !matches!(s.p, P::Macro(..))).map(|(s, &v)| (s.id.to_string(), v)).collect();
        let macros = (0..PARTS)
            .map(|part| {
                let engine = self.engine_of(part);
                engine.info().macros.iter().enumerate().map(|(m, s)| (s.id.to_string(), s.map(self.get(P::Macro(part, m))))).collect()
            })
            .collect();
        serde_json::to_string_pretty(&PresetFile { kind: Some("multi".into()), name: self.name.clone(), params, macros }).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let f: PresetFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if f.kind.as_deref().is_some_and(|k| k != "multi") {
            return Err(format!("a {} preset, not a multi", f.kind.unwrap_or_default()));
        }
        let mut p = Preset::init(f.name.trim());
        if p.name.is_empty() {
            return Err("preset has no name".into());
        }
        for (i, s) in specs().iter().enumerate() {
            if let Some(&v) = f.params.get(s.id).filter(|v| v.is_finite()) {
                p.values[i] = v.clamp(s.min, s.max);
            }
        }
        for part in 0..PARTS {
            let engine = p.engine_of(part);
            p = p.engine(part, engine);
            let Some(saved) = f.macros.get(part) else { continue };
            for (m, s) in engine.info().macros.iter().enumerate() {
                if let Some(&v) = saved.get(s.id).filter(|v| v.is_finite()) {
                    p.values[specs::index(P::Macro(part, m))] = s.unmap(v);
                }
            }
        }
        Ok(p)
    }

    /// Whether two presets sound the same (names aside): within 0.1 % of each range.
    /// Params that are not part of a sound (the tempo) don't count.
    pub fn same_sound(&self, other: &Preset) -> bool {
        specs().iter().enumerate().zip(self.values.iter().zip(&other.values)).all(|((i, s), (a, b))| !is_sound(i) || (a - b).abs() <= (s.max - s.min) * 1e-3)
    }
}

/// Whether param `i` belongs to a sound. The tempo is the player's (or the host's):
/// loading a preset leaves it alone, and changing it doesn't modify the preset (D27).
/// It is still saved, so the live app's last session keeps its BPM.
pub fn is_sound(i: usize) -> bool {
    specs()[i].p != P::Global(specs::Gp::Tempo)
}

/// One part's sound (see the module docs): what "save part" writes and "load into
/// part N" reads.
#[derive(Clone, Debug, PartialEq)]
pub struct PartPreset {
    pub name: String,
    /// Plain values in [`Pp::ALL`] order (placement entries are unused), then the
    /// [`MACROS`] macros normalized 0..1.
    pub values: Vec<f32>,
}

/// The part file format.
#[derive(Serialize, Deserialize)]
struct PartFile {
    kind: String,
    name: String,
    #[serde(default)]
    params: BTreeMap<String, f32>,
    #[serde(default)]
    macros: BTreeMap<String, f32>,
}

impl PartPreset {
    /// Part `part`'s sound in `from`.
    pub fn capture(from: &Preset, part: usize, name: &str) -> Self {
        let mut values: Vec<f32> = Pp::ALL.iter().map(|&pp| from.get(P::Part(part, pp))).collect();
        values.extend((0..MACROS).map(|m| from.get(P::Macro(part, m))));
        Self { name: name.to_string(), values }
    }

    pub fn get(&self, pp: Pp) -> f32 {
        self.values[pp as usize]
    }

    pub fn engine(&self) -> EngineKind {
        EngineKind::from_index(self.get(Pp::Engine).round().max(0.0) as usize)
    }

    /// Put this sound on part `part` of `into`, keeping that part's placement.
    pub fn apply_to(&self, into: &mut Preset, part: usize) {
        for pp in Pp::ALL.into_iter().filter(|pp| !pp.is_placement()) {
            into.values[specs::index(P::Part(part, pp))] = self.get(pp);
        }
        for m in 0..MACROS {
            into.values[specs::index(P::Macro(part, m))] = self.values[PP_COUNT + m];
        }
    }

    pub fn to_json(&self) -> String {
        let params = Pp::ALL.iter().filter(|pp| !pp.is_placement()).map(|&pp| (pp.key().to_string(), self.get(pp))).collect();
        let macros = self.engine().info().macros.iter().enumerate().map(|(m, s)| (s.id.to_string(), s.map(self.values[PP_COUNT + m]))).collect();
        serde_json::to_string_pretty(&PartFile { kind: "part".into(), name: self.name.clone(), params, macros }).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let f: PartFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if f.kind != "part" {
            return Err(format!("a {} preset, not a part", f.kind));
        }
        let name = f.name.trim();
        if name.is_empty() {
            return Err("preset has no name".into());
        }
        // start from a default part, then take what the file has
        let mut p = PartPreset::capture(&Preset::init(name), 1, name);
        for pp in Pp::ALL.into_iter().filter(|pp| !pp.is_placement()) {
            let s = specs::spec(P::Part(0, pp));
            if let Some(&v) = f.params.get(pp.key()).filter(|v| v.is_finite()) {
                p.values[pp as usize] = v.clamp(s.min, s.max);
            }
        }
        let engine = p.engine();
        for (m, v) in engine.default_macros().into_iter().enumerate() {
            p.values[PP_COUNT + m] = v;
        }
        for (m, s) in engine.info().macros.iter().enumerate() {
            if let Some(&v) = f.macros.get(s.id).filter(|v| v.is_finite()) {
                p.values[PP_COUNT + m] = s.unmap(v);
            }
        }
        Ok(p)
    }
}

/// Factory part presets: the sound of every part that is on in each factory preset,
/// named after it (with the part number when it has several).
pub fn factory_parts() -> Vec<PartPreset> {
    let mut out = Vec::new();
    for p in factory() {
        let on: Vec<usize> = (0..PARTS).filter(|&k| p.get(P::Part(k, Pp::On)) >= 0.5).collect();
        for &k in &on {
            let name = if on.len() > 1 { format!("{} {}", p.name, k + 1) } else { p.name.clone() };
            out.push(PartPreset::capture(&p, k, &name));
        }
    }
    out
}

/// The built-in sounds, grouped by engine in the engine list's order (the menu, the
/// ‹ › arrows and the docs list them so). The first is the default ("Init").
pub fn factory() -> Vec<Preset> {
    let mut all = listed();
    let rank = |p: &Preset| EngineKind::ALL.iter().position(|&e| e == p.main_engine()).unwrap_or(usize::MAX);
    all.sort_by_key(rank); // stable: each engine's presets keep their order
    all
}

/// The built-in sounds as written below, before grouping.
fn listed() -> Vec<Preset> {
    use EngineKind::{Acid, Analog, Chorale, Clav, Drums, Epiano, Fm, Glyph, Harpsi, Hollow, Organ, Pluck, Orbit, Pd, Piano, Prism, Sine, Strings, Swarm, Vector, Bowed, Chip, Granular, Reed, Sitar, Undertow, Fern, Ratchet, Bounce, Life, Mesh, Sympathy, Squall, Rust, Huddle, Shard, Drip, Haze, Spiral, Helix, Bloom, Just, Cicada, Corona, Ivory, Walnut, Speech, Sync, Theremin, Vibes, Wavetable, West, Wind};
    vec![
        Preset::init("Init"),
        // a soft organ-like tone with a slow swell
        Preset::init("Soft Organ")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.6)
            .part(0, Pp::Attack, 0.08)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.6),
        // short and percussive
        Preset::init("Sine Pluck")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.3)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.35)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.25),
        // two parts layered on the same keys, one detuned and panned apart
        Preset::init("Wide Layer")
            .engine(0, Sine)
            .macro_value(0, "fine", -7.0)
            .part(0, Pp::Pan, -0.6)
            .part(0, Pp::Level, -9.0)
            .part(1, Pp::On, 1.0)
            .engine(1, Sine)
            .macro_value(1, "fine", 7.0)
            .macro_value(1, "tone", 0.4)
            .part(1, Pp::Pan, 0.6)
            .part(1, Pp::Attack, 0.03)
            .part(1, Pp::Level, -9.0),
        // one voice that slides into every note
        Preset::init("Glide Lead")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.5)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.08)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 0.85)
            .part(0, Pp::Release, 0.3),
        // a mono bass below C4 and soft keys from C4 up, on one channel
        Preset::init("Split Bass + Keys")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.7)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::KeyHi, 59.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.6)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -3.0)
            .part(1, Pp::On, 1.0)
            .engine(1, Sine)
            .macro_value(1, "tone", 0.3)
            .part(1, Pp::KeyLo, 60.0)
            .part(1, Pp::Attack, 0.02)
            .part(1, Pp::Sustain, 0.8)
            .part(1, Pp::Release, 0.5)
            .part(1, Pp::Level, -9.0),
        // a mono bass whose tone wobbles in time (LFO 1, 1/16 synced) and whose
        // pitch drops into each note (Env 1); harder notes are brighter
        Preset::init("Wobble Bass")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.1)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 2), 7.0) // 1/16
            .part(0, Pp::lfo(0, 3), 1.0) // Global: runs on across notes
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.06)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 1.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.8)
            .part(0, Pp::route(1, 0), 8.0) // Env 1
            .part(0, Pp::route(1, 1), 19.0) // -> Pitch
            .part(0, Pp::route(1, 2), 0.5)
            .part(0, Pp::route(2, 0), 1.0) // Velocity
            .part(0, Pp::route(2, 1), 1.0) // -> Tone
            .part(0, Pp::route(2, 2), 0.2),
        // Analog: a mono bass, saw over a square an octave down plus the sub, and a
        // filter that snaps shut after each note starts
        Preset::init("Analog Bass")
            .engine(0, Analog)
            .macro_value(0, "wave2", 1.0)
            .macro_value(0, "detune", -12.0)
            .macro_value(0, "mix", 0.4)
            .macro_value(0, "sub", 0.5)
            .macro_value(0, "cutoff", 180.0)
            .macro_value(0, "reso", 0.3)
            .macro_value(0, "env", 3.5)
            .macro_value(0, "keytrack", 0.3)
            .macro_value(0, "fdecay", 0.25)
            .macro_value(0, "fsustain", 0.1)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.8)
            .part(0, Pp::Release, 0.08),
        // two detuned saws, gliding, with a light vibrato from LFO 1
        Preset::init("Saw Lead")
            .engine(0, Analog)
            .macro_value(0, "detune", 0.12)
            .macro_value(0, "cutoff", 1_500.0)
            .macro_value(0, "reso", 0.35)
            .macro_value(0, "env", 2.0)
            .macro_value(0, "fdecay", 0.5)
            .macro_value(0, "fsustain", 0.5)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.04)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.01),
        // slow saws through a soft low-pass that opens with the swell and drifts
        Preset::init("Warm Pad")
            .engine(0, Analog)
            .macro_value(0, "detune", 0.15)
            .macro_value(0, "filter", 0.0)
            .macro_value(0, "cutoff", 900.0)
            .macro_value(0, "reso", 0.1)
            .macro_value(0, "env", 1.5)
            .macro_value(0, "fattack", 1.2)
            .macro_value(0, "fdecay", 2.0)
            .macro_value(0, "fsustain", 0.6)
            .macro_value(0, "frelease", 1.5)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::lfo(1, 1), 0.3)
            .part(0, Pp::lfo(1, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 7.0) // LFO 2
            .part(0, Pp::route(0, 1), 9.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.05)
            .part(0, Pp::route(1, 0), 2.0) // Key
            .part(0, Pp::route(1, 1), 18.0) // -> Pan
            .part(0, Pp::route(1, 2), 0.5),
        // brass: the filter swells open on each chord, harder notes brighter
        Preset::init("Synth Brass")
            .engine(0, Analog)
            .macro_value(0, "detune", 0.1)
            .macro_value(0, "cutoff", 600.0)
            .macro_value(0, "reso", 0.1)
            .macro_value(0, "env", 3.0)
            .macro_value(0, "fattack", 0.08)
            .macro_value(0, "fdecay", 0.6)
            .macro_value(0, "fsustain", 0.5)
            .macro_value(0, "frelease", 0.3)
            .part(0, Pp::Attack, 0.04)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 9.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.1),
        // a narrow square and a triangle an octave up, plucked by the filter
        Preset::init("Square Pluck")
            .engine(0, Analog)
            .macro_value(0, "wave1", 1.0)
            .macro_value(0, "wave2", 2.0)
            .macro_value(0, "pw", 0.35)
            .macro_value(0, "detune", 12.0)
            .macro_value(0, "mix", 0.3)
            .macro_value(0, "cutoff", 300.0)
            .macro_value(0, "reso", 0.4)
            .macro_value(0, "env", 5.0)
            .macro_value(0, "fattack", 0.001)
            .macro_value(0, "fdecay", 0.25)
            .macro_value(0, "fsustain", 0.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.6)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -9.0),
        // effects: the pluck through a dotted-eighth ping-pong delay that feeds a reverb
        Preset::init("Echo Pluck")
            .engine(0, Analog)
            .macro_value(0, "wave1", 1.0)
            .macro_value(0, "pw", 0.3)
            .macro_value(0, "mix", 0.0)
            .macro_value(0, "cutoff", 400.0)
            .macro_value(0, "reso", 0.3)
            .macro_value(0, "env", 4.5)
            .macro_value(0, "fattack", 0.001)
            .macro_value(0, "fdecay", 0.2)
            .macro_value(0, "fsustain", 0.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.4)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendDelay, 0.7)
            .part(0, Pp::SendReverb, 0.25)
            .with(P::Global(Gp::ChorusOn), 0.0)
            .with(P::Global(Gp::DelaySync), 15.0) // 1/8D
            .with(P::Global(Gp::DelayFeedback), 0.45)
            .with(P::Global(Gp::DelayDamp), 0.5)
            .with(P::Global(Gp::DelayPingpong), 1.0)
            .with(P::Global(Gp::DelayLevel), 0.6)
            .with(P::Global(Gp::ReverbSize), 0.6)
            .with(P::Global(Gp::ReverbDecay), 2.5)
            .with(P::Global(Gp::ReverbLevel), 0.5)
            .with(P::Global(Gp::FxOrder), 2.0), // Delay > Chorus > Reverb: the echoes ring in the room
        // slow detuned saws, widened by the chorus, in a long dark hall
        Preset::init("Space Pad")
            .engine(0, Analog)
            .macro_value(0, "detune", 0.1)
            .macro_value(0, "filter", 0.0)
            .macro_value(0, "cutoff", 1_200.0)
            .macro_value(0, "env", 1.0)
            .macro_value(0, "fattack", 1.5)
            .macro_value(0, "fdecay", 3.0)
            .macro_value(0, "fsustain", 0.7)
            .macro_value(0, "frelease", 2.0)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::SendChorus, 0.8)
            .part(0, Pp::SendReverb, 0.7)
            .with(P::Global(Gp::DelayOn), 0.0)
            .with(P::Global(Gp::ChorusRate), 0.3)
            .with(P::Global(Gp::ChorusDepth), 0.8)
            .with(P::Global(Gp::ChorusLevel), 0.7)
            .with(P::Global(Gp::ReverbSize), 1.0)
            .with(P::Global(Gp::ReverbDecay), 6.0)
            .with(P::Global(Gp::ReverbDamp), 0.6)
            .with(P::Global(Gp::ReverbPredelay), 0.04)
            .with(P::Global(Gp::ReverbLevel), 0.6),
        // Analog: two squares whose pulse width an LFO sweeps, chorused: a string machine
        Preset::init("PWM Strings")
            .engine(0, Analog)
            .macro_value(0, "wave1", 1.0)
            .macro_value(0, "wave2", 1.0)
            .macro_value(0, "pw", 0.4)
            .macro_value(0, "detune", 0.08)
            .macro_value(0, "filter", 0.0)
            .macro_value(0, "cutoff", 4_000.0)
            .macro_value(0, "reso", 0.05)
            .macro_value(0, "env", 0.5)
            .macro_value(0, "fattack", 0.3)
            .macro_value(0, "fdecay", 1.0)
            .macro_value(0, "fsustain", 0.7)
            .macro_value(0, "frelease", 1.0)
            .part(0, Pp::Attack, 0.35)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.9)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.8)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> PW
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::SendChorus, 0.6)
            .part(0, Pp::SendReverb, 0.35)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Analog: noise through a resonant band-pass that drifts and gusts
        Preset::init("Night Wind")
            .engine(0, Analog)
            .macro_value(0, "wave1", 2.0)
            .macro_value(0, "wave2", 2.0)
            .macro_value(0, "noise", 1.0)
            .macro_value(0, "filter", 1.0) // BP
            .macro_value(0, "cutoff", 1_200.0)
            .macro_value(0, "reso", 0.7)
            .macro_value(0, "env", 0.0)
            .macro_value(0, "keytrack", 0.4)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.15)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::lfo(1, 0), 1.0) // Triangle
            .part(0, Pp::lfo(1, 1), 0.4)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 9.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 17.0) // -> Level: gusts
            .part(0, Pp::route(1, 2), 0.4)
            .part(0, Pp::SendReverb, 0.4)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Analog: a screaming filter that snaps shut while the pitch falls an octave
        Preset::init("Laser Zap")
            .engine(0, Analog)
            .macro_value(0, "mix", 0.0)
            .macro_value(0, "filter", 3.0) // LP 24
            .macro_value(0, "cutoff", 200.0)
            .macro_value(0, "reso", 0.9)
            .macro_value(0, "env", 7.0)
            .macro_value(0, "fattack", 0.001)
            .macro_value(0, "fdecay", 0.12)
            .macro_value(0, "fsustain", 0.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.15)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 1.0)
            .part(0, Pp::SendDelay, 0.3),
        // Analog: short, bright saw chords that close at once, for off-beat stabs
        Preset::init("Chord Stab")
            .engine(0, Analog)
            .macro_value(0, "detune", 0.1)
            .macro_value(0, "filter", 3.0) // LP 24
            .macro_value(0, "cutoff", 700.0)
            .macro_value(0, "reso", 0.35)
            .macro_value(0, "env", 3.5)
            .macro_value(0, "fattack", 0.001)
            .macro_value(0, "fdecay", 0.18)
            .macro_value(0, "fsustain", 0.1)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 9.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.15)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Analog: a noise burst over a falling triangle: a snare-like snap on every key
        Preset::init("Noise Snap")
            .engine(0, Analog)
            .macro_value(0, "wave1", 2.0)
            .macro_value(0, "wave2", 2.0)
            .macro_value(0, "detune", 7.0)
            .macro_value(0, "noise", 0.9)
            .macro_value(0, "filter", 2.0) // HP
            .macro_value(0, "cutoff", 300.0)
            .macro_value(0, "reso", 0.2)
            .macro_value(0, "env", 0.0)
            .macro_value(0, "keytrack", 1.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.18)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.04)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch: the snap
            .part(0, Pp::route(0, 2), 0.4)
            .part(0, Pp::SendReverb, 0.2)
            .with(P::Global(Gp::DelayOn), 0.0),
        // soft sine keys, chorused, in a small room
        Preset::init("Chorus Keys")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.45)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.3)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::SendChorus, 1.0)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelayOn), 0.0)
            .with(P::Global(Gp::ChorusRate), 0.8)
            .with(P::Global(Gp::ChorusDepth), 0.6)
            .with(P::Global(Gp::ChorusLevel), 0.8)
            .with(P::Global(Gp::ReverbSize), 0.25)
            .with(P::Global(Gp::ReverbDecay), 0.9)
            .with(P::Global(Gp::ReverbLevel), 0.4),
        // Sine: a mono boom whose pitch falls an octave into each note
        Preset::init("Sub Drop")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.15)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.15)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch: starts an octave up
            .part(0, Pp::route(0, 2), 1.0),
        // Sine: a pure whistle an octave up, sliding between notes, with vibrato
        Preset::init("Sine Whistle")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.05)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.06)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.012)
            .part(0, Pp::SendReverb, 0.35)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Sine: decaying keys with a tremolo in eighths
        Preset::init("Tremolo Keys")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.35)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 2.0)
            .part(0, Pp::Sustain, 0.25)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 2), 6.0) // 1/8
            .part(0, Pp::lfo(0, 3), 1.0) // Global: every note pulses together
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 17.0) // -> Level
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::route(1, 0), 1.0) // Velocity
            .part(0, Pp::route(1, 1), 1.0) // -> Tone
            .part(0, Pp::route(1, 2), 0.3)
            .part(0, Pp::SendReverb, 0.25)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Sine: tiny, high plinks that echo, like a wind-up box
        Preset::init("Tin Lullaby")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.2)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Attack, 0.006)
            .part(0, Pp::Decay, 0.7)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendDelay, 0.35)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelaySync), 15.0) // 1/8D
            .with(P::Global(Gp::DelayFeedback), 0.35)
            .with(P::Global(Gp::DelayPingpong), 1.0),
        // Sine: random pitches in sixteenths, chopped by a fast LFO: a talking computer
        Preset::init("Robot Chatter")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.6)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::lfo(0, 0), 4.0) // S&H
            .part(0, Pp::lfo(0, 2), 7.0) // 1/16
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::lfo(1, 0), 0.0) // Sine
            .part(0, Pp::lfo(1, 1), 3.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch: up to 7 semitones either way
            .part(0, Pp::route(0, 2), 0.6)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 17.0) // -> Level: gaps between the words
            .part(0, Pp::route(1, 2), 0.7)
            .part(0, Pp::SendDelay, 0.2),
        // a split with a layer: a mono Analog bass below C4; above it a chorused saw pad
        // and a sine bell an octave up, both on every key, in a room
        // Opal (FM): the 1980s electric piano, a 1:1 body pair and a 14:1 tine pair
        Preset::init("Glass EP")
            .engine(0, Fm)
            .macro_value(0, "algo", 4.0) // 5: two pairs
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 1.0)
            .macro_value(0, "ratio3", 1.0)
            .macro_value(0, "ratio4", 16.0) // 14x: the tine
            .macro_value(0, "level2", 0.22)
            .macro_value(0, "level3", 0.55)
            .macro_value(0, "level4", 0.3)
            .macro_value(0, "fine2", 3.0)
            .macro_value(0, "fine3", -4.0)
            .macro_value(0, "mdecay", 0.9)
            .macro_value(0, "msustain", 0.08)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 3.0)
            .part(0, Pp::Sustain, 0.3)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 8.0) // -> Level 4: harder notes ring the tine
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::route(1, 0), 1.0) // Velocity
            .part(0, Pp::route(1, 1), 6.0) // -> Level 2
            .part(0, Pp::route(1, 2), 0.2)
            .part(0, Pp::SendChorus, 0.3),
        // Opal: an inharmonic 1 : 3.5 bell whose upper partial fades first
        Preset::init("Tubular Bell")
            .engine(0, Fm)
            .macro_value(0, "algo", 4.0)
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 6.0) // 3.5x
            .macro_value(0, "ratio3", 7.0) // 4x
            .macro_value(0, "ratio4", 2.0) // 1.41x
            .macro_value(0, "level2", 0.32)
            .macro_value(0, "level3", 0.5)
            .macro_value(0, "level4", 0.25)
            .macro_value(0, "mdecay", 4.0)
            .macro_value(0, "msustain", 0.0)
            .macro_value(0, "cdecay", 1.5)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 6.0)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Opal: a bright pluck that drops to a round low end
        Preset::init("FM Slap Bass")
            .engine(0, Fm)
            .macro_value(0, "algo", 2.0) // 3: (2 + (4 > 3)) > 1
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 1.0)
            .macro_value(0, "ratio3", 5.0) // 3x
            .macro_value(0, "ratio4", 10.0) // 7x
            .macro_value(0, "level2", 0.45)
            .macro_value(0, "level3", 0.25)
            .macro_value(0, "level4", 0.2)
            .macro_value(0, "feedback", 0.2)
            .macro_value(0, "mdecay", 0.15)
            .macro_value(0, "msustain", 0.12)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.6)
            .part(0, Pp::Sustain, 0.5)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 6.0) // -> Level 2: harder slaps are brighter
            .part(0, Pp::route(0, 2), 0.3),
        // Opal: a 1 : 4 mallet with a very short modulator decay
        Preset::init("Marimba")
            .engine(0, Fm)
            .macro_value(0, "algo", 4.0)
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 7.0) // 4x
            .macro_value(0, "ratio3", 7.0) // 4x, heard briefly
            .macro_value(0, "level2", 0.3)
            .macro_value(0, "level3", 0.2)
            .macro_value(0, "level4", 0.0)
            .macro_value(0, "mdecay", 0.08)
            .macro_value(0, "msustain", 0.0)
            .macro_value(0, "cdecay", 0.15)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.9)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0),
        // Opal: four detuned sines side by side, slow and wide
        Preset::init("Crystal Pad")
            .engine(0, Fm)
            .macro_value(0, "algo", 7.0) // 8: all carriers
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 3.0) // 2x
            .macro_value(0, "ratio3", 5.0) // 3x
            .macro_value(0, "ratio4", 7.0) // 4x
            .macro_value(0, "level2", 0.4)
            .macro_value(0, "level3", 0.22)
            .macro_value(0, "level4", 0.15)
            .macro_value(0, "feedback", 0.15)
            .macro_value(0, "fine2", 6.0)
            .macro_value(0, "fine3", -5.0)
            .macro_value(0, "fine4", 4.0)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Decay, 1.0)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -13.0)
            .part(0, Pp::SendChorus, 0.5)
            .part(0, Pp::SendReverb, 0.4)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Opal: op 4 fixed at 1128 Hz over three carriers: a metallic clang on every key
        Preset::init("Metal Clang")
            .engine(0, Fm)
            .macro_value(0, "algo", 5.0) // 6: 4 > (1 + 2 + 3)
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 2.0) // 1.41x
            .macro_value(0, "ratio3", 4.0) // 2.82x
            .macro_value(0, "ratio4", 4.0) // fixed: 2.82 x 400 Hz
            .macro_value(0, "fixed", 1.0)
            .macro_value(0, "level2", 0.4)
            .macro_value(0, "level3", 0.3)
            .macro_value(0, "level4", 0.45)
            .macro_value(0, "feedback", 0.3)
            .macro_value(0, "mdecay", 0.4)
            .macro_value(0, "msustain", 0.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -8.0),
        // Opal: a 1:1 stack with feedback whose brightness swells in with each chord: horns
        Preset::init("Opal Horns")
            .engine(0, Fm)
            .macro_value(0, "algo", 0.0) // 1: 4 > 3 > 2 > 1
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 1.0)
            .macro_value(0, "ratio3", 1.0)
            .macro_value(0, "ratio4", 1.0)
            .macro_value(0, "level2", 0.15)
            .macro_value(0, "level3", 0.2)
            .macro_value(0, "level4", 0.2)
            .macro_value(0, "feedback", 0.1)
            .macro_value(0, "fine2", 4.0)
            .macro_value(0, "mdecay", 1.0)
            .macro_value(0, "msustain", 0.6)
            .part(0, Pp::Attack, 0.06)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::env(0, 0), 0.15)
            .part(0, Pp::env(0, 1), 0.4)
            .part(0, Pp::env(0, 2), 0.7)
            .part(0, Pp::lfo(0, 1), 5.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 6.0) // -> Level 2: the swell
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::route(1, 0), 1.0) // Velocity
            .part(0, Pp::route(1, 1), 6.0) // -> Level 2: harder chords are brassier
            .part(0, Pp::route(1, 2), 0.2)
            .part(0, Pp::route(2, 0), 6.0) // LFO 1
            .part(0, Pp::route(2, 1), 19.0) // -> Pitch: a light vibrato
            .part(0, Pp::route(2, 2), 0.004)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Opal: a 1 : 3.5 pair that dies in a quarter second: a hollow wooden block
        Preset::init("Teak Block")
            .engine(0, Fm)
            .macro_value(0, "algo", 4.0) // 5: two pairs
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 6.0) // 3.5x
            .macro_value(0, "level2", 0.5)
            .macro_value(0, "level3", 0.0)
            .macro_value(0, "level4", 0.0)
            .macro_value(0, "mdecay", 0.03)
            .macro_value(0, "msustain", 0.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.2)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Opal: a 1:1 stack, op 4 feeding back into a buzz, an octave down: a gliding lead
        Preset::init("Feedback Lead")
            .engine(0, Fm)
            .macro_value(0, "algo", 0.0) // 1: 4 > 3 > 2 > 1
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 1.0)
            .macro_value(0, "ratio3", 1.0)
            .macro_value(0, "ratio4", 1.0)
            .macro_value(0, "level2", 0.3)
            .macro_value(0, "level3", 0.3)
            .macro_value(0, "level4", 0.15)
            .macro_value(0, "feedback", 0.2)
            .macro_value(0, "mdecay", 2.0)
            .macro_value(0, "msustain", 0.6)
            .part(0, Pp::Transpose, -12.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.01)
            .part(0, Pp::route(1, 0), 3.0) // Wheel
            .part(0, Pp::route(1, 1), 9.0) // -> Feedback: more buzz
            .part(0, Pp::route(1, 2), 0.4)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.2),
        // Opal: small, bright bells an octave up, a 1 : 4 pair over a quiet 2x partial
        Preset::init("Opal Celesta")
            .engine(0, Fm)
            .macro_value(0, "algo", 4.0) // 5: two pairs
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 7.0) // 4x
            .macro_value(0, "ratio3", 3.0) // 2x
            .macro_value(0, "ratio4", 1.0)
            .macro_value(0, "level2", 0.25)
            .macro_value(0, "level3", 0.3)
            .macro_value(0, "level4", 0.15)
            .macro_value(0, "mdecay", 0.6)
            .macro_value(0, "msustain", 0.0)
            .macro_value(0, "cdecay", 0.8)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 2.0)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Opal: full feedback at 16x tears the stack into noise that comes and goes: a radio between stations
        Preset::init("Dial Static")
            .engine(0, Fm)
            .macro_value(0, "algo", 0.0) // 1: 4 > 3 > 2 > 1
            .macro_value(0, "ratio1", 1.0)
            .macro_value(0, "ratio2", 1.0)
            .macro_value(0, "ratio3", 3.0) // 2x
            .macro_value(0, "ratio4", 17.0) // 16x
            .macro_value(0, "level2", 0.5)
            .macro_value(0, "level3", 0.6)
            .macro_value(0, "level4", 0.8)
            .macro_value(0, "feedback", 1.0)
            .macro_value(0, "mdecay", 3.0)
            .macro_value(0, "msustain", 1.0)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::lfo(0, 0), 4.0) // S&H
            .part(0, Pp::lfo(0, 1), 6.0)
            .part(0, Pp::lfo(1, 0), 0.0) // Sine
            .part(0, Pp::lfo(1, 1), 0.2)
            .part(0, Pp::lfo(1, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 8.0) // -> Level 4
            .part(0, Pp::route(0, 2), 0.4)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 6.0) // -> Level 2: the tuning drifts
            .part(0, Pp::route(1, 2), 0.3)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Strand: a soft pulse plucked over the middle, through the body: classical guitar
        Preset::init("Nylon")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.85)
            .macro_value(0, "position", 0.28)
            .macro_value(0, "hardness", 0.4)
            .macro_value(0, "damping", 0.5)
            .macro_value(0, "sustain", 3.0)
            .macro_value(0, "release", 0.12)
            .macro_value(0, "body", 0.6)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.2),
        // Strand: a noisy pick near the bridge that rings: an acoustic steel string
        Preset::init("Steel Pick")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.0)
            .macro_value(0, "position", 0.1)
            .macro_value(0, "hardness", 0.75)
            .macro_value(0, "damping", 0.25)
            .macro_value(0, "sustain", 6.0)
            .macro_value(0, "release", 0.15)
            .macro_value(0, "body", 0.4)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.2)
            .part(0, Pp::SendReverb, 0.2),
        // Strand: the softest pick, long and round, left to ring after key-up
        Preset::init("Harp")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.95)
            .macro_value(0, "position", 0.4)
            .macro_value(0, "hardness", 0.3)
            .macro_value(0, "damping", 0.35)
            .macro_value(0, "sustain", 8.0)
            .macro_value(0, "release", 1.0)
            .macro_value(0, "body", 0.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.4),
        // Strand: a bright, doubled course plucked near the bridge
        Preset::init("Koto")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.2)
            .macro_value(0, "position", 0.08)
            .macro_value(0, "hardness", 0.8)
            .macro_value(0, "damping", 0.3)
            .macro_value(0, "sustain", 2.0)
            .macro_value(0, "release", 0.2)
            .macro_value(0, "stiffness", 0.1)
            .macro_value(0, "body", 0.2)
            .macro_value(0, "detune", 6.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.25),
        // Strand: short, dark and mono: a picked, palm-muted bass
        Preset::init("Muted Bass")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.5)
            .macro_value(0, "position", 0.2)
            .macro_value(0, "hardness", 0.12)
            .macro_value(0, "damping", 0.85)
            .macro_value(0, "sustain", 0.6)
            .macro_value(0, "release", 0.05)
            .macro_value(0, "body", 0.3)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -4.0),
        // Strand: a stiff, metallic tine with no body
        Preset::init("Kalimba")
            .engine(0, Pluck)
            .macro_value(0, "pick", 1.0)
            .macro_value(0, "position", 0.2)
            .macro_value(0, "hardness", 0.5)
            .macro_value(0, "damping", 0.5)
            .macro_value(0, "sustain", 1.2)
            .macro_value(0, "release", 0.4)
            .macro_value(0, "stiffness", 0.85)
            .macro_value(0, "body", 0.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // Strand: a bright, doubled steel course, chorused: a twelve-string guitar
        Preset::init("Twelve String")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.1)
            .macro_value(0, "position", 0.12)
            .macro_value(0, "hardness", 0.7)
            .macro_value(0, "damping", 0.3)
            .macro_value(0, "sustain", 5.0)
            .macro_value(0, "release", 0.2)
            .macro_value(0, "body", 0.35)
            .macro_value(0, "detune", 8.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.25)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Strand: short, round plucks through a big body, in a hall: plucked strings
        Preset::init("Pizz Strings")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.6)
            .macro_value(0, "position", 0.25)
            .macro_value(0, "hardness", 0.35)
            .macro_value(0, "damping", 0.7)
            .macro_value(0, "sustain", 0.35)
            .macro_value(0, "release", 0.05)
            .macro_value(0, "body", 0.7)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.35)
            .with(P::Global(Gp::DelayOn), 0.0)
            .with(P::Global(Gp::ReverbSize), 0.7),
        // Strand: a soft finger over the middle of the string, a deep body: an upright bass
        Preset::init("Gut Bass")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.9)
            .macro_value(0, "position", 0.3)
            .macro_value(0, "hardness", 0.2)
            .macro_value(0, "damping", 0.65)
            .macro_value(0, "sustain", 2.0)
            .macro_value(0, "release", 0.1)
            .macro_value(0, "body", 0.8)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -4.0),
        // Strand: hard, bright hammers on doubled strings that ring on: a dulcimer
        Preset::init("Bright Dulcimer")
            .engine(0, Pluck)
            .macro_value(0, "pick", 0.3)
            .macro_value(0, "position", 0.07)
            .macro_value(0, "hardness", 0.9)
            .macro_value(0, "damping", 0.15)
            .macro_value(0, "sustain", 7.0)
            .macro_value(0, "release", 0.6)
            .macro_value(0, "stiffness", 0.15)
            .macro_value(0, "body", 0.25)
            .macro_value(0, "detune", 4.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Strand: soft, slightly stiff drops an octave up, scattered in a ping-pong echo
        Preset::init("Morning Dew")
            .engine(0, Pluck)
            .macro_value(0, "pick", 1.0)
            .macro_value(0, "position", 0.45)
            .macro_value(0, "hardness", 0.4)
            .macro_value(0, "damping", 0.6)
            .macro_value(0, "sustain", 1.0)
            .macro_value(0, "release", 0.3)
            .macro_value(0, "stiffness", 0.35)
            .macro_value(0, "body", 0.0)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::route(0, 0), 10.0) // Random
            .part(0, Pp::route(0, 1), 18.0) // -> Pan: each drop somewhere else
            .part(0, Pp::route(0, 2), 0.6)
            .part(0, Pp::SendDelay, 0.5)
            .part(0, Pp::SendReverb, 0.4)
            .with(P::Global(Gp::DelaySync), 15.0) // 1/8D
            .with(P::Global(Gp::DelayFeedback), 0.5)
            .with(P::Global(Gp::DelayPingpong), 1.0),
        // Prism: odd partials only through a fixed formant: clarinet-like
        Preset::init("Hollow Reed")
            .engine(0, Prism)
            .macro_value(0, "partials", 32.0)
            .macro_value(0, "oddeven", -1.0)
            .macro_value(0, "tilt", 1.4)
            .macro_value(0, "formant", 1500.0)
            .macro_value(0, "formantq", 0.6)
            .macro_value(0, "drift", 2.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.04)
            .part(0, Pp::Attack, 0.04)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 2.0) // -> Tilt: harder notes are brighter
            .part(0, Pp::route(0, 2), -0.12)
            .part(0, Pp::SendReverb, 0.25),
        // Prism: stretched partials whose top closes as each bell rings
        Preset::init("Glass Bells")
            .engine(0, Prism)
            .macro_value(0, "partials", 24.0)
            .macro_value(0, "tilt", 0.8)
            .macro_value(0, "stretch", 0.04)
            .macro_value(0, "brightdecay", 1.5)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 2.5)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35),
        // Prism: a slow LFO slides the comb's notches through a bright pad
        Preset::init("Comb Sweep")
            .engine(0, Prism)
            .macro_value(0, "partials", 48.0)
            .macro_value(0, "tilt", 0.6)
            .macro_value(0, "combdepth", 0.95)
            .macro_value(0, "combdens", 1.2)
            .macro_value(0, "combshift", 0.5)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Decay, 1.0)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -13.0)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.2) // Hz
            .part(0, Pp::lfo(0, 3), 1.0) // Global: every note sweeps together
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 7.0) // -> Comb shift
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::SendReverb, 0.3),
        // Prism: 64 wandering partials, odd and even spread apart, slow and wide
        Preset::init("Shimmer Pad")
            .engine(0, Prism)
            .macro_value(0, "partials", 64.0)
            .macro_value(0, "tilt", 1.3)
            .macro_value(0, "drift", 12.0)
            .macro_value(0, "driftrate", 0.4)
            .macro_value(0, "spread", 0.6)
            .part(0, Pp::Attack, 1.2)
            .part(0, Pp::Decay, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -13.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.5)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Prism: a bright spectrum whose top closes in 300 ms: a pluck
        Preset::init("Spectral Pluck")
            .engine(0, Prism)
            .macro_value(0, "partials", 40.0)
            .macro_value(0, "tilt", 0.6)
            .macro_value(0, "brightdecay", 0.3)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.8)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.2),
        // Prism: mostly even partials through a high formant, in a big room: an octave pipe stop
        Preset::init("Even Pipes")
            .engine(0, Prism)
            .macro_value(0, "partials", 32.0)
            .macro_value(0, "tilt", 1.6)
            .macro_value(0, "oddeven", 0.7)
            .macro_value(0, "formant", 2_500.0)
            .macro_value(0, "formantq", 0.3)
            .macro_value(0, "drift", 1.0)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.45)
            .with(P::Global(Gp::DelayOn), 0.0)
            .with(P::Global(Gp::ReverbSize), 0.8)
            .with(P::Global(Gp::ReverbDecay), 3.5),
        // Prism: squeezed partials that wander and close slowly: a long gong
        Preset::init("Bronze Gong")
            .engine(0, Prism)
            .macro_value(0, "partials", 48.0)
            .macro_value(0, "tilt", 1.0)
            .macro_value(0, "stretch", -0.07)
            .macro_value(0, "brightdecay", 3.0)
            .macro_value(0, "drift", 4.0)
            .macro_value(0, "driftrate", 0.3)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 8.0)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 4.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.4)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Prism: an LFO in eighths moves the formant through a bright spectrum: a wah lead
        Preset::init("Formant Wah")
            .engine(0, Prism)
            .macro_value(0, "partials", 48.0)
            .macro_value(0, "tilt", 0.5)
            .macro_value(0, "formant", 900.0)
            .macro_value(0, "formantq", 1.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 2), 6.0) // 1/8
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 8.0) // -> Formant
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::SendDelay, 0.15),
        // Prism: every partial at once, the top closing fast: a mono buzz bass
        Preset::init("Buzzsaw Bass")
            .engine(0, Prism)
            .macro_value(0, "partials", 64.0)
            .macro_value(0, "tilt", 0.4)
            .macro_value(0, "brightdecay", 0.25)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 2.0) // -> Tilt: harder notes are brighter
            .part(0, Pp::route(0, 2), -0.1),
        // Prism: dark partials drifting far apart, odd left and even right, a comb crawling through them
        Preset::init("Partial Drift")
            .engine(0, Prism)
            .macro_value(0, "partials", 64.0)
            .macro_value(0, "tilt", 1.4)
            .macro_value(0, "drift", 30.0)
            .macro_value(0, "driftrate", 0.15)
            .macro_value(0, "spread", 1.0)
            .macro_value(0, "combdepth", 0.8)
            .macro_value(0, "combdens", 0.7)
            .part(0, Pp::Attack, 2.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.07)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 7.0) // -> Comb shift
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::SendReverb, 0.5)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Glyph: spells SYNTHMORPH across the spectrogram, a letter a note
        Preset::init("Spell Synthmorph")
            .engine(0, Glyph)
            .macro_value(0, "mode", 1.0) // Spell
            .macro_value(0, "word", 0.0) // SYNTHMORPH
            .macro_value(0, "speed", 27.0) // a 12-column letter in 0.45 s
            .macro_value(0, "rowstep", 1.5)
            .macro_value(0, "smear", 0.006)
            .macro_value(0, "tilt", 0.2)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.15),
        // Glyph: a heart drawn again and again while the key is held
        Preset::init("Heartbeat")
            .engine(0, Glyph)
            .macro_value(0, "glyph", 36.0) // Heart
            .macro_value(0, "loop", 1.0)
            .macro_value(0, "speed", 24.0)
            .macro_value(0, "rowstep", 1.0)
            .macro_value(0, "smear", 0.012)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.25),
        // Glyph: every key in the octave draws a different shape, quickly
        Preset::init("Star Arp")
            .engine(0, Glyph)
            .macro_value(0, "mode", 2.0) // Key
            .macro_value(0, "glyph", 36.0) // from the heart on
            .macro_value(0, "speed", 140.0)
            .macro_value(0, "rowstep", 0.8)
            .macro_value(0, "smear", 0.003)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.25),
        // Glyph: a fast, shimmering checkerboard: glittery rain
        Preset::init("Pixel Rain")
            .engine(0, Glyph)
            .macro_value(0, "glyph", 42.0) // Checker
            .macro_value(0, "loop", 1.0)
            .macro_value(0, "speed", 120.0)
            .macro_value(0, "rowstep", 2.0)
            .macro_value(0, "smear", 0.004)
            .macro_value(0, "shimmer", 15.0)
            .macro_value(0, "tilt", 0.5)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.4),
        // Glyph: spells LOVE, a letter a note, softly blurred and chorused
        Preset::init("Love Letter")
            .engine(0, Glyph)
            .macro_value(0, "mode", 1.0) // Spell
            .macro_value(0, "word", 15.0) // LOVE
            .macro_value(0, "speed", 22.0)
            .macro_value(0, "rowstep", 1.2)
            .macro_value(0, "smear", 0.01)
            .macro_value(0, "tilt", 0.3)
            .macro_value(0, "shimmer", 6.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Glyph: a crescent moon drawn slowly, tall and blurred, again and again in a long hall
        Preset::init("Moon Rise")
            .engine(0, Glyph)
            .macro_value(0, "glyph", 45.0) // Moon
            .macro_value(0, "loop", 1.0)
            .macro_value(0, "speed", 8.0)
            .macro_value(0, "rowstep", 2.0)
            .macro_value(0, "smear", 0.04)
            .macro_value(0, "tilt", 0.6)
            .macro_value(0, "shimmer", 10.0)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.6)
            .with(P::Global(Gp::DelayOn), 0.0)
            .with(P::Global(Gp::ReverbSize), 0.9)
            .with(P::Global(Gp::ReverbDecay), 5.0),
        // Glyph: Key mode from 0: every key in the octave writes its own digit
        Preset::init("Digit Keys")
            .engine(0, Glyph)
            .macro_value(0, "mode", 2.0) // Key
            .macro_value(0, "glyph", 26.0) // from 0 on
            .macro_value(0, "speed", 30.0)
            .macro_value(0, "rowstep", 1.5)
            .macro_value(0, "smear", 0.004)
            .macro_value(0, "tilt", 0.2)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -7.0),
        // Glyph: a spiral drawn over and over, low and quick, into a dotted echo
        Preset::init("Spiral Loop")
            .engine(0, Glyph)
            .macro_value(0, "glyph", 39.0) // Spiral
            .macro_value(0, "loop", 1.0)
            .macro_value(0, "speed", 30.0)
            .macro_value(0, "rowstep", 1.2)
            .macro_value(0, "smear", 0.006)
            .macro_value(0, "shimmer", 3.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendDelay, 0.35)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelaySync), 14.0), // 1/4D
        // Glyph: a slope read at full speed with the rows packed tight: a buzzing mono bass
        Preset::init("Drawn Bass")
            .engine(0, Glyph)
            .macro_value(0, "glyph", 49.0) // Slope
            .macro_value(0, "loop", 1.0)
            .macro_value(0, "speed", 200.0)
            .macro_value(0, "rowstep", 0.5)
            .macro_value(0, "smear", 0.001)
            .macro_value(0, "tilt", 0.5)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -6.0),
        // Drawbar: 888 000 000 with chorus and a little drive, the classic jazz and gospel sound
        Preset::init("Full Organ")
            .engine(0, Organ)
            .macro_value(0, "vibrato", 6.0) // C3
            .macro_value(0, "drive", 0.25)
            .part(0, Pp::VelCurve, 3.0) // Flat
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.03)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.2),
        // Drawbar: 888 000 000 with fast 3rd percussion, for staccato comping
        Preset::init("Jazz Perc")
            .engine(0, Organ)
            .macro_value(0, "perc", 2.0) // 3rd
            .macro_value(0, "percdecay", 0.0) // Fast
            .macro_value(0, "vibrato", 1.0) // V1
            .macro_value(0, "click", 0.5)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.03)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.15),
        // Drawbar: every drawbar out, driven hard, with chorus
        Preset::init("Rock Organ")
            .engine(0, Organ)
            .macro_value(0, "db4", 8.0)
            .macro_value(0, "db223", 8.0)
            .macro_value(0, "db2", 8.0)
            .macro_value(0, "db135", 8.0)
            .macro_value(0, "db113", 8.0)
            .macro_value(0, "db1", 8.0)
            .macro_value(0, "vibrato", 6.0) // C3
            .macro_value(0, "drive", 0.7)
            .macro_value(0, "click", 0.6)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.04)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.2),
        // Drawbar: the 8′ alone with vibrato and no click: soft and pure
        Preset::init("Flute")
            .engine(0, Organ)
            .macro_value(0, "db16", 0.0)
            .macro_value(0, "db513", 0.0)
            .macro_value(0, "click", 0.0)
            .macro_value(0, "vibrato", 2.0) // V2
            .macro_value(0, "drive", 0.0)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -1.0)
            .part(0, Pp::SendReverb, 0.3),
        // Drawbar: 838 000 000 in Mono, a left-hand bass line
        Preset::init("Gospel Bass")
            .engine(0, Organ)
            .macro_value(0, "db513", 3.0)
            .macro_value(0, "click", 0.6)
            .macro_value(0, "drive", 0.2)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.004)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.03)
            .part(0, Pp::Level, -3.0),
        // Drawbar: 608 605 003 with no drive, in a long, high hall: a chapel's stops
        Preset::init("Chapel Stops")
            .engine(0, Organ)
            .macro_value(0, "db16", 6.0)
            .macro_value(0, "db513", 0.0)
            .macro_value(0, "db4", 6.0)
            .macro_value(0, "db2", 5.0)
            .macro_value(0, "db1", 3.0)
            .macro_value(0, "click", 0.1)
            .macro_value(0, "drive", 0.0)
            .macro_value(0, "leakage", 0.4)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.04)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.7)
            .with(P::Global(Gp::DelayOn), 0.0)
            .with(P::Global(Gp::ReverbSize), 1.0)
            .with(P::Global(Gp::ReverbDecay), 6.0)
            .with(P::Global(Gp::ReverbPredelay), 0.03),
        // Drawbar: 008 400 000 with slow 2nd percussion and a gentle chorus: ballad comping
        Preset::init("Ballad Perc")
            .engine(0, Organ)
            .macro_value(0, "db16", 0.0)
            .macro_value(0, "db513", 0.0)
            .macro_value(0, "db4", 4.0)
            .macro_value(0, "perc", 1.0) // 2nd
            .macro_value(0, "percdecay", 1.0) // Slow
            .macro_value(0, "click", 0.2)
            .macro_value(0, "vibrato", 4.0) // C1
            .macro_value(0, "drive", 0.05)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.05)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Drawbar: 008 804 000, clicky and a little driven, cut short: off-beat bubble chords
        Preset::init("Bubble Organ")
            .engine(0, Organ)
            .macro_value(0, "db16", 0.0)
            .macro_value(0, "db513", 0.0)
            .macro_value(0, "db4", 8.0)
            .macro_value(0, "db2", 4.0)
            .macro_value(0, "click", 0.7)
            .macro_value(0, "drive", 0.3)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.02)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.15)
            .with(P::Global(Gp::DelayOn), 0.0),
        // Drawbar: 000 408 006, only the high bars, with deep vibrato: a piping whistle
        Preset::init("Pipe Whistle")
            .engine(0, Organ)
            .macro_value(0, "db16", 0.0)
            .macro_value(0, "db513", 0.0)
            .macro_value(0, "db8", 0.0)
            .macro_value(0, "db4", 4.0)
            .macro_value(0, "db2", 8.0)
            .macro_value(0, "db1", 6.0)
            .macro_value(0, "click", 0.3)
            .macro_value(0, "vibrato", 3.0) // V3
            .macro_value(0, "drive", 0.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.25),
        // Drawbar: 888 640 000 with chorus; the mod wheel drives it from warm to a growl
        Preset::init("Growl Swell")
            .engine(0, Organ)
            .macro_value(0, "db4", 6.0)
            .macro_value(0, "db223", 4.0)
            .macro_value(0, "vibrato", 6.0) // C3
            .macro_value(0, "drive", 0.15)
            .macro_value(0, "click", 0.5)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.04)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 14.0) // -> Drive
            .part(0, Pp::route(0, 2), 0.8)
            .part(0, Pp::SendReverb, 0.2),
        // Squelch: the classic acid line: saw, high resonance, accents that squeal, slides
        Preset::init("Acid Line")
            .engine(0, Acid)
            .macro_value(0, "cutoff", 300.0)
            .macro_value(0, "reso", 0.85)
            .macro_value(0, "envmod", 0.5)
            .macro_value(0, "decay", 0.35)
            .macro_value(0, "accent", 0.7)
            .macro_value(0, "drive", 0.3)
            .part(0, Pp::Mode, 2.0) // Legato: overlapping notes slide
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::GlideMode, 1.0) // Legato
            .part(0, Pp::VelCurve, 3.0) // Flat: the accent does the dynamics
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.02)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.15),
        // Squelch: the square, lower resonance: rounder and darker
        Preset::init("Square Acid")
            .engine(0, Acid)
            .macro_value(0, "wave", 1.0)
            .macro_value(0, "cutoff", 250.0)
            .macro_value(0, "reso", 0.55)
            .macro_value(0, "envmod", 0.45)
            .macro_value(0, "decay", 0.5)
            .macro_value(0, "accent", 0.5)
            .macro_value(0, "drive", 0.25)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.02)
            .part(0, Pp::Level, -7.0),
        // Squelch: low resonance and a short decay, no accents: a plain, tight bass
        Preset::init("Rubber Bass")
            .engine(0, Acid)
            .macro_value(0, "cutoff", 200.0)
            .macro_value(0, "reso", 0.2)
            .macro_value(0, "envmod", 0.4)
            .macro_value(0, "decay", 0.15)
            .macro_value(0, "accent", 0.0)
            .macro_value(0, "drive", 0.2)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.03)
            .part(0, Pp::Level, -6.0),
        // Squelch: full resonance and drive, strong accents: lead territory
        Preset::init("Acid Scream")
            .engine(0, Acid)
            .macro_value(0, "cutoff", 500.0)
            .macro_value(0, "reso", 1.0)
            .macro_value(0, "envmod", 0.7)
            .macro_value(0, "decay", 0.5)
            .macro_value(0, "accent", 1.0)
            .macro_value(0, "drive", 1.0)
            .macro_value(0, "keytrack", 0.5)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.03)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendDelay, 0.25),
        // Squelch: a bar-long LFO pulls a resonant filter open and shut over held notes
        Preset::init("Filter Tide")
            .engine(0, Acid)
            .macro_value(0, "cutoff", 150.0)
            .macro_value(0, "reso", 0.8)
            .macro_value(0, "envmod", 0.2)
            .macro_value(0, "decay", 1.0)
            .macro_value(0, "accent", 0.0)
            .macro_value(0, "drive", 0.4)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -13.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 2), 3.0) // 1 bar
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.45)
            .part(0, Pp::SendDelay, 0.3),
        // Squelch: the square, dark and driven, a short blip of filter: a deep mono bass
        Preset::init("Sub Square")
            .engine(0, Acid)
            .macro_value(0, "wave", 1.0)
            .macro_value(0, "cutoff", 120.0)
            .macro_value(0, "reso", 0.1)
            .macro_value(0, "envmod", 0.25)
            .macro_value(0, "decay", 0.3)
            .macro_value(0, "accent", 0.3)
            .macro_value(0, "drive", 0.5)
            .macro_value(0, "keytrack", 0.5)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // Squelch: played as chords, each note its own resonant blip, into a ping-pong echo
        Preset::init("Acid Rain")
            .engine(0, Acid)
            .macro_value(0, "cutoff", 600.0)
            .macro_value(0, "reso", 0.75)
            .macro_value(0, "envmod", 0.6)
            .macro_value(0, "decay", 0.18)
            .macro_value(0, "accent", 0.5)
            .macro_value(0, "drive", 0.2)
            .macro_value(0, "keytrack", 0.6)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.05)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendDelay, 0.4)
            .part(0, Pp::SendReverb, 0.2)
            .with(P::Global(Gp::DelaySync), 15.0) // 1/8D
            .with(P::Global(Gp::DelayFeedback), 0.5)
            .with(P::Global(Gp::DelayPingpong), 1.0),
        // Squelch: high resonance, full keytracking and vibrato: a chirping, sliding lead
        Preset::init("Chirp Lead")
            .engine(0, Acid)
            .macro_value(0, "cutoff", 900.0)
            .macro_value(0, "reso", 0.85)
            .macro_value(0, "envmod", 0.4)
            .macro_value(0, "decay", 0.25)
            .macro_value(0, "accent", 0.8)
            .macro_value(0, "drive", 0.3)
            .macro_value(0, "keytrack", 1.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.008)
            .part(0, Pp::SendDelay, 0.25),
        // Squelch: the filter slammed open and shut in 60 ms, ringing: zaps and ticks for drum patterns
        Preset::init("Zap Kit")
            .engine(0, Acid)
            .macro_value(0, "cutoff", 80.0)
            .macro_value(0, "reso", 0.95)
            .macro_value(0, "envmod", 1.0)
            .macro_value(0, "decay", 0.06)
            .macro_value(0, "accent", 1.0)
            .macro_value(0, "drive", 0.7)
            .macro_value(0, "keytrack", 0.8)
            .part(0, Pp::VelCurve, 3.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.2)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.05)
            .part(0, Pp::Level, -10.0),
        // Chorale: a female choir on "a", a small section on every note
        Preset::init("Aah Choir")
            .engine(0, Chorale)
            .macro_value(0, "voice", 1.0)
            .macro_value(0, "ensemble", 0.6)
            .macro_value(0, "vibrato", 20.0)
            .part(0, Pp::Attack, 0.35)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.45),
        // Chorale: a soft, dark male choir on "oo"
        Preset::init("Ooh Pad")
            .engine(0, Chorale)
            .macro_value(0, "voice", 0.0)
            .macro_value(0, "vowel", 5.0) // oo
            .macro_value(0, "ensemble", 0.8)
            .macro_value(0, "tension", 0.2)
            .macro_value(0, "breath", 0.25)
            .macro_value(0, "vibrato", 15.0)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.5),
        // Chorale: a male voice saying "u-a" on every note of a bass line
        Preset::init("Talking Bass")
            .engine(0, Chorale)
            .macro_value(0, "voice", 0.0)
            .macro_value(0, "word", 3.0) // u-a
            .macro_value(0, "wordtime", 0.12)
            .macro_value(0, "tension", 0.75)
            .macro_value(0, "vibrato", 0.0)
            .macro_value(0, "breath", 0.05)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -4.0),
        // Chorale: a female lead singing "a-i", the vibrato coming in late
        Preset::init("Soprano Lead")
            .engine(0, Chorale)
            .macro_value(0, "voice", 1.0)
            .macro_value(0, "word", 6.0) // a-i
            .macro_value(0, "wordtime", 0.5)
            .macro_value(0, "vibrato", 40.0)
            .macro_value(0, "vibdelay", 0.3)
            .macro_value(0, "tension", 0.6)
            .part(0, Pp::Attack, 0.04)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3)
            .part(0, Pp::SendDelay, 0.15),
        // Chorale: a child's voice running through every vowel, no vibrato or wobble
        Preset::init("Robot Speech")
            .engine(0, Chorale)
            .macro_value(0, "voice", 2.0)
            .macro_value(0, "word", 4.0) // i-e-a-o-u
            .macro_value(0, "wordtime", 0.1)
            .macro_value(0, "vibrato", 0.0)
            .macro_value(0, "jitter", 0.0)
            .macro_value(0, "tension", 0.8)
            .macro_value(0, "breath", 0.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.05)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2),
        // Chorale: a big, dark male section on "o", swelling in slowly; a slow LFO leans the vowel toward "u"
        Preset::init("Monk Drone")
            .engine(0, Chorale)
            .macro_value(0, "voice", 0.0)
            .macro_value(0, "vowel", 3.0) // o
            .macro_value(0, "size", 1.2)
            .macro_value(0, "tension", 0.35)
            .macro_value(0, "breath", 0.2)
            .macro_value(0, "vibrato", 10.0)
            .macro_value(0, "ensemble", 1.0)
            .macro_value(0, "jitter", 0.5)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::lfo(0, 1), 0.08)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Vowel
            .part(0, Pp::route(0, 2), 0.08)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.5),
        // Chorale: a children's choir singing "mm-a" on every chord, the vibrato coming in late
        Preset::init("Small Voices")
            .engine(0, Chorale)
            .macro_value(0, "voice", 2.0)
            .macro_value(0, "word", 5.0) // mm-a
            .macro_value(0, "wordtime", 0.18)
            .macro_value(0, "tension", 0.4)
            .macro_value(0, "vibrato", 15.0)
            .macro_value(0, "vibdelay", 0.6)
            .macro_value(0, "ensemble", 0.7)
            .part(0, Pp::Attack, 0.08)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.45),
        // Chorale: a pressed female "mm", cut short like a plucked string; harder notes push harder
        Preset::init("Hum Pluck")
            .engine(0, Chorale)
            .macro_value(0, "voice", 1.0)
            .macro_value(0, "vowel", 6.0) // mm
            .macro_value(0, "tension", 0.7)
            .macro_value(0, "breath", 0.05)
            .macro_value(0, "vibrato", 0.0)
            .macro_value(0, "ensemble", 0.3)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 6.0) // -> Tension
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.4)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.3),
        // Chorale: all breath and no push, a wide section whispering "a" to "e" on a slow LFO
        Preset::init("Whisper Pad")
            .engine(0, Chorale)
            .macro_value(0, "voice", 1.0)
            .macro_value(0, "vowel", 0.5)
            .macro_value(0, "tension", 0.0)
            .macro_value(0, "breath", 1.0)
            .macro_value(0, "vibrato", 0.0)
            .macro_value(0, "ensemble", 1.0)
            .macro_value(0, "jitter", 0.6)
            .part(0, Pp::lfo(0, 1), 0.12)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Vowel
            .part(0, Pp::route(0, 2), 0.08)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.5),
        // Chorale: a pressed male voice saying "oo-a" fast on every note: a vocal wah, mono with a short glide
        Preset::init("Wah Voice")
            .engine(0, Chorale)
            .macro_value(0, "voice", 0.0)
            .macro_value(0, "word", 7.0) // oo-a
            .macro_value(0, "wordtime", 0.07)
            .macro_value(0, "tension", 0.9)
            .macro_value(0, "breath", 0.05)
            .macro_value(0, "vibrato", 30.0)
            .macro_value(0, "vibrate", 6.0)
            .macro_value(0, "vibdelay", 0.25)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.04)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.15),
        // Tine: a tine piano with some bark and the stereo tremolo (LFO 1, Global, to Pan)
        Preset::init("Suitcase")
            .engine(0, Epiano)
            .macro_value(0, "bark", 0.45)
            .macro_value(0, "bell", 0.4)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::lfo(0, 1), 4.5)
            .part(0, Pp::lfo(0, 3), 1.0) // Global: one tremolo for the whole part
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 18.0) // -> Pan
            .part(0, Pp::route(0, 2), 0.6)
            .part(0, Pp::SendReverb, 0.2),
        // Tine: lots of bell and little bark, the glassy ballad sound
        Preset::init("Bell Keys")
            .engine(0, Epiano)
            .macro_value(0, "bell", 0.9)
            .macro_value(0, "bark", 0.1)
            .macro_value(0, "hardness", 0.7)
            .macro_value(0, "pickup", 0.1)
            .macro_value(0, "detune", 3.0)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.35),
        // Tine: hard hammers and a lot of bark: soft chords stay round, hard ones growl
        Preset::init("Barking Tines")
            .engine(0, Epiano)
            .macro_value(0, "hardness", 0.85)
            .macro_value(0, "bark", 0.9)
            .macro_value(0, "pickup", 0.35)
            .macro_value(0, "bell", 0.5)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.15),
        // Tine: the reed model, a little drive, and the amp tremolo (LFO 1, Global, to Level)
        Preset::init("Reed Piano")
            .engine(0, Epiano)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "bark", 0.35)
            .macro_value(0, "pickup", 0.3)
            .macro_value(0, "release", 0.08)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 17.0) // -> Level
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::SendReverb, 0.15),
        // Tine: the reed model, soft hammers and a dark Tone, for mellow comping
        Preset::init("Soft Reed")
            .engine(0, Epiano)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "hardness", 0.15)
            .macro_value(0, "bark", 0.1)
            .macro_value(0, "tone", 1800.0)
            .macro_value(0, "release", 0.15)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.25),
        // Tine: low tines with a lot of bark and little bell, mono and dark: a keyboard bass
        Preset::init("Tine Bass")
            .engine(0, Epiano)
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "bell", 0.15)
            .macro_value(0, "bark", 0.6)
            .macro_value(0, "pickup", 0.5)
            .macro_value(0, "decay", 0.7)
            .macro_value(0, "release", 0.05)
            .macro_value(0, "tone", 2500.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // Tine: two octaves up, all bell and hard hammers, a slow damper so the notes ring on
        Preset::init("Music Box")
            .engine(0, Epiano)
            .macro_value(0, "hardness", 1.0)
            .macro_value(0, "bell", 1.0)
            .macro_value(0, "bark", 0.0)
            .macro_value(0, "pickup", 0.0)
            .macro_value(0, "decay", 0.5)
            .macro_value(0, "release", 0.6)
            .macro_value(0, "detune", 6.0)
            .macro_value(0, "tone", 12_000.0)
            .part(0, Pp::Transpose, 24.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.4),
        // Tine: the reed model barking, a quick damper, and Env 1 snapping its Tone open on every note
        Preset::init("Wah Reed")
            .engine(0, Epiano)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "hardness", 0.8)
            .macro_value(0, "bark", 0.8)
            .macro_value(0, "pickup", 0.6)
            .macro_value(0, "release", 0.03)
            .macro_value(0, "tone", 1200.0)
            .part(0, Pp::env(0, 0), 0.002)
            .part(0, Pp::env(0, 1), 0.2)
            .part(0, Pp::env(0, 2), 0.2)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 9.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::SendReverb, 0.1),
        // Tine: wide beating, a long ring and a slight vibrato, through chorus, delay and reverb
        Preset::init("Dream Tines")
            .engine(0, Epiano)
            .macro_value(0, "hardness", 0.4)
            .macro_value(0, "bell", 0.7)
            .macro_value(0, "bark", 0.1)
            .macro_value(0, "detune", 9.0)
            .macro_value(0, "decay", 2.5)
            .macro_value(0, "release", 0.4)
            .macro_value(0, "tone", 7000.0)
            .part(0, Pp::lfo(0, 1), 0.3)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.004)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendChorus, 0.5)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.5),
        // Tine: soft hammers, a centred pickup and a dark Tone: hollow, round and quiet
        Preset::init("Round Keys")
            .engine(0, Epiano)
            .macro_value(0, "hardness", 0.2)
            .macro_value(0, "bell", 0.15)
            .macro_value(0, "bark", 0.05)
            .macro_value(0, "pickup", 0.0)
            .macro_value(0, "decay", 1.5)
            .macro_value(0, "tone", 2200.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.15),
        // Kit: the part's amp envelope is only a gate (sustain 1, a long release); every
        // drum ends on its own and frees its voice (D34)
        Preset::init("Boom Kit")
            .engine(0, Drums)
            .macro_value(0, "kicktune", 45.0)
            .macro_value(0, "kickdecay", 1.2)
            .macro_value(0, "kickpunch", 0.35)
            .macro_value(0, "kickdrive", 0.3)
            .macro_value(0, "snaretune", 170.0)
            .macro_value(0, "snappy", 0.45)
            .macro_value(0, "snaredecay", 0.25)
            .macro_value(0, "chdecay", 0.07)
            .macro_value(0, "ohdecay", 0.7)
            .macro_value(0, "hattone", 0.9)
            .macro_value(0, "tone", 0.4)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.08),
        // Kit: a short, punchy kick, bright hats and a clap
        Preset::init("House Kit")
            .engine(0, Drums)
            .macro_value(0, "kicktune", 55.0)
            .macro_value(0, "kickdecay", 0.35)
            .macro_value(0, "kickpunch", 0.8)
            .macro_value(0, "kickdrive", 0.5)
            .macro_value(0, "snappy", 0.7)
            .macro_value(0, "chdecay", 0.04)
            .macro_value(0, "ohdecay", 0.35)
            .macro_value(0, "hattone", 1.2)
            .macro_value(0, "clapdecay", 0.3)
            .macro_value(0, "tone", 0.65)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.1),
        // Kit: a tight snare, tight hats and higher toms, for electro funk
        Preset::init("Electro Kit")
            .engine(0, Drums)
            .macro_value(0, "kickdecay", 0.6)
            .macro_value(0, "kickpunch", 0.6)
            .macro_value(0, "snaretune", 220.0)
            .macro_value(0, "snappy", 0.8)
            .macro_value(0, "snaredecay", 0.12)
            .macro_value(0, "tomtune", 1.25)
            .macro_value(0, "tomdecay", 0.3)
            .macro_value(0, "chdecay", 0.03)
            .macro_value(0, "tone", 0.55)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.08),
        // Kit: only the kick (the part plays C1 alone), long and tuned low: an 808 sub
        // whose notes come from the pitch wheel (a 12-semitone bend range)
        Preset::init("Sub Kick")
            .engine(0, Drums)
            .macro_value(0, "kicktune", 40.0)
            .macro_value(0, "kickdecay", 2.5)
            .macro_value(0, "kickpunch", 0.25)
            .macro_value(0, "kickdrive", 0.4)
            .part(0, Pp::KeyLo, 36.0)
            .part(0, Pp::KeyHi, 36.0)
            .part(0, Pp::BendRange, 12.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -5.0),
        // Kit: a dark kit, every drum short and the kick driven: lo-fi, as if from an old record
        Preset::init("Dusty Kit")
            .engine(0, Drums)
            .macro_value(0, "kicktune", 52.0)
            .macro_value(0, "kickdecay", 0.4)
            .macro_value(0, "kickpunch", 0.3)
            .macro_value(0, "kickdrive", 0.7)
            .macro_value(0, "snaretune", 190.0)
            .macro_value(0, "snappy", 0.4)
            .macro_value(0, "snaredecay", 0.18)
            .macro_value(0, "chdecay", 0.04)
            .macro_value(0, "ohdecay", 0.3)
            .macro_value(0, "hattone", 0.8)
            .macro_value(0, "clapdecay", 0.2)
            .macro_value(0, "tone", 0.12)
            .macro_value(0, "velamt", 0.2)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -4.0),
        // Kit: every drum as short as it goes, bright, and very touch-sensitive
        Preset::init("Dry Kit")
            .engine(0, Drums)
            .macro_value(0, "kicktune", 60.0)
            .macro_value(0, "kickdecay", 0.15)
            .macro_value(0, "kickpunch", 0.7)
            .macro_value(0, "snaretune", 240.0)
            .macro_value(0, "snappy", 0.8)
            .macro_value(0, "snaredecay", 0.07)
            .macro_value(0, "tomdecay", 0.12)
            .macro_value(0, "chdecay", 0.012)
            .macro_value(0, "ohdecay", 0.12)
            .macro_value(0, "cymdecay", 0.4)
            .macro_value(0, "clapdecay", 0.06)
            .macro_value(0, "tone", 0.7)
            .macro_value(0, "velamt", 0.8)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -4.0),
        // Kit: a low kick, a long snare, deep toms and a long cymbal, in a big reverb
        Preset::init("Hall Kit")
            .engine(0, Drums)
            .macro_value(0, "kicktune", 42.0)
            .macro_value(0, "kickdecay", 0.9)
            .macro_value(0, "kickpunch", 0.4)
            .macro_value(0, "snaretune", 150.0)
            .macro_value(0, "snappy", 0.5)
            .macro_value(0, "snaredecay", 0.6)
            .macro_value(0, "tomtune", 0.7)
            .macro_value(0, "tomdecay", 1.2)
            .macro_value(0, "ohdecay", 1.2)
            .macro_value(0, "cymdecay", 4.5)
            .macro_value(0, "clapdecay", 0.6)
            .macro_value(0, "tone", 0.45)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.55),
        // Kit: everything driven and bright, low clanging hats and high toms, a little delay: industrial
        Preset::init("Clank Kit")
            .engine(0, Drums)
            .macro_value(0, "kicktune", 65.0)
            .macro_value(0, "kickdecay", 0.3)
            .macro_value(0, "kickpunch", 1.0)
            .macro_value(0, "kickdrive", 1.0)
            .macro_value(0, "snaretune", 320.0)
            .macro_value(0, "snappy", 1.0)
            .macro_value(0, "snaredecay", 0.3)
            .macro_value(0, "tomtune", 1.6)
            .macro_value(0, "hattone", 0.55)
            .macro_value(0, "chdecay", 0.08)
            .macro_value(0, "ohdecay", 0.6)
            .macro_value(0, "cymdecay", 2.5)
            .macro_value(0, "tone", 1.0)
            .macro_value(0, "velamt", 0.3)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.15),
        // Kit: a high, short kick, a ringing snare with few wires and toms tuned high: hand percussion
        Preset::init("Timbale Kit")
            .engine(0, Drums)
            .macro_value(0, "kicktune", 90.0)
            .macro_value(0, "kickdecay", 0.12)
            .macro_value(0, "kickpunch", 0.2)
            .macro_value(0, "kickdrive", 0.0)
            .macro_value(0, "snaretune", 380.0)
            .macro_value(0, "snappy", 0.1)
            .macro_value(0, "snaredecay", 0.35)
            .macro_value(0, "tomtune", 1.9)
            .macro_value(0, "tomdecay", 0.5)
            .macro_value(0, "hattone", 1.6)
            .macro_value(0, "chdecay", 0.02)
            .macro_value(0, "ohdecay", 0.2)
            .macro_value(0, "cymdecay", 0.8)
            .macro_value(0, "clapdecay", 0.12)
            .macro_value(0, "tone", 0.6)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.2),
        // Hollow: a small wooden bar, struck with a soft mallet
        Preset::init("Wood Marimba")
            .engine(0, Hollow)
            .macro_value(0, "material", 0.0)
            .macro_value(0, "size", 0.3)
            .macro_value(0, "hardness", 0.35)
            .macro_value(0, "position", 0.25)
            .macro_value(0, "damp", 0.6)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.2),
        // Hollow: a big glass bowl struck in its centre, ringing long
        Preset::init("Glass Bowl")
            .engine(0, Hollow)
            .macro_value(0, "material", 0.5)
            .macro_value(0, "size", 0.9)
            .macro_value(0, "decay", 2.5)
            .macro_value(0, "position", 0.5)
            .macro_value(0, "hardness", 0.4)
            .macro_value(0, "damp", 0.3)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 6.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.35),
        // Hollow: a bowed metal plate whose material drifts (LFO 1, slow, to Material)
        Preset::init("Bowed Metal")
            .engine(0, Hollow)
            .macro_value(0, "exciter", 1.0)
            .macro_value(0, "material", 0.7)
            .macro_value(0, "pressure", 0.75)
            .macro_value(0, "size", 0.7)
            .macro_value(0, "damp", 0.4)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::lfo(0, 1), 0.07)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Material
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::SendReverb, 0.4),
        // Hollow: a blown steel tube, metallic and airy
        Preset::init("Steel Flute")
            .engine(0, Hollow)
            .macro_value(0, "exciter", 2.0)
            .macro_value(0, "material", 0.8)
            .macro_value(0, "breath", 0.4)
            .macro_value(0, "damp", 0.7)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // Hollow: a big gong, its modes pushed far from harmonic
        Preset::init("Gong Hit")
            .engine(0, Hollow)
            .macro_value(0, "material", 1.0)
            .macro_value(0, "inharm", 0.8)
            .macro_value(0, "size", 0.95)
            .macro_value(0, "decay", 3.0)
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "position", 0.15)
            .macro_value(0, "damp", 0.2)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 6.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // Hollow: small, bright bars between wood and glass, struck near the end with a hard mallet
        Preset::init("Thumb Piano")
            .engine(0, Hollow)
            .macro_value(0, "material", 0.4)
            .macro_value(0, "size", 0.15)
            .macro_value(0, "hardness", 0.75)
            .macro_value(0, "position", 0.1)
            .macro_value(0, "decay", 0.7)
            .macro_value(0, "damp", 0.3)
            .macro_value(0, "inharm", 0.15)
            .macro_value(0, "modes", 8.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.15)
            .part(0, Pp::SendReverb, 0.15),
        // Hollow: a glass bowed lightly, its bow pressure breathing on a slow LFO
        Preset::init("Singing Glass")
            .engine(0, Hollow)
            .macro_value(0, "exciter", 1.0)
            .macro_value(0, "material", 0.5)
            .macro_value(0, "size", 0.4)
            .macro_value(0, "pressure", 0.35)
            .macro_value(0, "position", 0.4)
            .macro_value(0, "decay", 2.0)
            .macro_value(0, "damp", 0.5)
            .part(0, Pp::lfo(0, 1), 0.2)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 6.0) // -> Bow pressure
            .part(0, Pp::route(0, 2), 0.15)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.5),
        // Hollow: a blown wooden tube with a lot of air, legato with a short glide
        Preset::init("Wood Pipe")
            .engine(0, Hollow)
            .macro_value(0, "exciter", 2.0)
            .macro_value(0, "material", 0.05)
            .macro_value(0, "size", 0.4)
            .macro_value(0, "breath", 0.6)
            .macro_value(0, "damp", 0.8)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.06)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // Hollow: big metal bells, a little inharmonic, two octaves up, struck hard and ringing long
        Preset::init("Tower Bells")
            .engine(0, Hollow)
            .macro_value(0, "material", 0.9)
            .macro_value(0, "size", 0.6)
            .macro_value(0, "hardness", 0.85)
            .macro_value(0, "position", 0.2)
            .macro_value(0, "decay", 2.5)
            .macro_value(0, "damp", 0.15)
            .macro_value(0, "inharm", 0.25)
            .part(0, Pp::Transpose, 24.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 6.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.4),
        // Hollow: a big wooden slit drum struck in its centre: short, round and low; harder notes hit with a harder mallet
        Preset::init("Log Drum")
            .engine(0, Hollow)
            .macro_value(0, "material", 0.0)
            .macro_value(0, "size", 0.85)
            .macro_value(0, "hardness", 0.25)
            .macro_value(0, "position", 0.5)
            .macro_value(0, "decay", 0.6)
            .macro_value(0, "damp", 0.6)
            .macro_value(0, "modes", 6.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 4.0) // -> Hardness
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -7.0),
        // Swarm: a wide cloud of saws folding onto each chord; harder notes scatter wider
        Preset::init("Murmuration")
            .engine(0, Swarm)
            .macro_value(0, "birds", 12.0)
            .macro_value(0, "scatter", 500.0)
            .macro_value(0, "gravity", 0.5)
            .macro_value(0, "cohesion", 0.6)
            .macro_value(0, "energy", 0.15)
            .macro_value(0, "speed", 800.0)
            .macro_value(0, "width", 0.9)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 3.0) // -> Scatter
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.25),
        // Swarm: a few agitated birds buzzing round the note
        Preset::init("Hive Lead")
            .engine(0, Swarm)
            .macro_value(0, "birds", 6.0)
            .macro_value(0, "scatter", 40.0)
            .macro_value(0, "gravity", 0.8)
            .macro_value(0, "cohesion", 0.8)
            .macro_value(0, "separation", 0.4)
            .macro_value(0, "alignment", 0.7)
            .macro_value(0, "energy", 0.85)
            .macro_value(0, "speed", 800.0)
            .macro_value(0, "width", 0.5)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.2),
        // Swarm: triangles held close together, a smooth ensemble
        Preset::init("Calm Choir")
            .engine(0, Swarm)
            .macro_value(0, "shape", 1.0)
            .macro_value(0, "birds", 10.0)
            .macro_value(0, "scatter", 150.0)
            .macro_value(0, "cohesion", 0.9)
            .macro_value(0, "separation", 0.35)
            .macro_value(0, "energy", 0.05)
            .macro_value(0, "width", 0.8)
            .macro_value(0, "tone", 4000.0)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // Swarm: twelve restless sines swelling in slowly
        Preset::init("Starling Drone")
            .engine(0, Swarm)
            .macro_value(0, "shape", 2.0)
            .macro_value(0, "birds", 12.0)
            .macro_value(0, "scatter", 500.0)
            .macro_value(0, "gravity", 0.4)
            .macro_value(0, "cohesion", 0.5)
            .macro_value(0, "energy", 0.4)
            .macro_value(0, "speed", 150.0)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 3.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 4.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // Swarm: a dark pad whose chords burst into a cloud when you let go
        Preset::init("Dispersal Pad")
            .engine(0, Swarm)
            .macro_value(0, "birds", 10.0)
            .macro_value(0, "scatter", 80.0)
            .macro_value(0, "cohesion", 0.7)
            .macro_value(0, "energy", 0.15)
            .macro_value(0, "speed", 400.0)
            .macro_value(0, "tone", 3000.0)
            .macro_value(0, "disperse", 0.8)
            .part(0, Pp::Attack, 0.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35),
        // Swarm: four saws held tight on the note, mono, Env 1 opening the Tone on each note
        Preset::init("Flock Bass")
            .engine(0, Swarm)
            .macro_value(0, "birds", 4.0)
            .macro_value(0, "scatter", 25.0)
            .macro_value(0, "gravity", 1.0)
            .macro_value(0, "cohesion", 1.0)
            .macro_value(0, "separation", 0.15)
            .macro_value(0, "energy", 0.1)
            .macro_value(0, "speed", 300.0)
            .macro_value(0, "width", 0.4)
            .macro_value(0, "tone", 1500.0)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.15)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 11.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // Swarm: triangles scattered half an octave around the note, swooping home fast as it fades
        Preset::init("Homing Pluck")
            .engine(0, Swarm)
            .macro_value(0, "shape", 1.0)
            .macro_value(0, "birds", 8.0)
            .macro_value(0, "scatter", 600.0)
            .macro_value(0, "gravity", 1.0)
            .macro_value(0, "cohesion", 1.0)
            .macro_value(0, "separation", 0.1)
            .macro_value(0, "energy", 0.05)
            .macro_value(0, "speed", 2000.0)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 7000.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.5)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.25),
        // Swarm: six sines two octaves up, each note swooping in from far off and scattering
        // again on key-up, LFO 1 (a fast saw on Pitch) making them chirp: birdsong
        Preset::init("Dawn Chorus")
            .engine(0, Swarm)
            .macro_value(0, "shape", 2.0)
            .macro_value(0, "birds", 6.0)
            .macro_value(0, "scatter", 1200.0)
            .macro_value(0, "gravity", 0.8)
            .macro_value(0, "cohesion", 0.2)
            .macro_value(0, "separation", 1.0)
            .macro_value(0, "alignment", 0.0)
            .macro_value(0, "energy", 1.0)
            .macro_value(0, "speed", 2000.0)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 12_000.0)
            .macro_value(0, "disperse", 1.0)
            .part(0, Pp::lfo(0, 0), 2.0) // Saw: a rising chirp each cycle
            .part(0, Pp::lfo(0, 1), 7.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::Transpose, 24.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.4)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.5),
        // Swarm: saws swirling together close to the note, wide in stereo: a moving string section
        Preset::init("Flutter Strings")
            .engine(0, Swarm)
            .macro_value(0, "birds", 8.0)
            .macro_value(0, "scatter", 60.0)
            .macro_value(0, "gravity", 0.7)
            .macro_value(0, "cohesion", 0.7)
            .macro_value(0, "separation", 0.5)
            .macro_value(0, "alignment", 0.9)
            .macro_value(0, "energy", 0.4)
            .macro_value(0, "speed", 300.0)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Attack, 0.12)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.2)
            .part(0, Pp::SendReverb, 0.3),
        // Swarm: a calm, dark cloud that a slow Env 1 whips into a bright, frantic swarm as the note holds
        Preset::init("Locust Rise")
            .engine(0, Swarm)
            .macro_value(0, "birds", 12.0)
            .macro_value(0, "scatter", 1200.0)
            .macro_value(0, "gravity", 0.2)
            .macro_value(0, "cohesion", 0.3)
            .macro_value(0, "energy", 0.0)
            .macro_value(0, "speed", 100.0)
            .macro_value(0, "tone", 1000.0)
            .part(0, Pp::env(0, 0), 5.0)
            .part(0, Pp::env(0, 1), 1.0)
            .part(0, Pp::env(0, 2), 1.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 8.0) // -> Energy
            .part(0, Pp::route(0, 2), 1.0)
            .part(0, Pp::route(1, 0), 8.0) // Env 1
            .part(0, Pp::route(1, 1), 11.0) // -> Tone
            .part(0, Pp::route(1, 2), 0.6)
            .part(0, Pp::route(2, 0), 8.0) // Env 1
            .part(0, Pp::route(2, 1), 9.0) // -> Speed max
            .part(0, Pp::route(2, 2), 0.5)
            .part(0, Pp::Attack, 2.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.4),
        // Orbit: Rössler, a little chaos held on a short lead: a gritty, alive bass
        Preset::init("Strange Bass")
            .engine(0, Orbit)
            .macro_value(0, "system", 1.0)
            .macro_value(0, "chaos", 0.4)
            .macro_value(0, "order", 0.8)
            .macro_value(0, "drive", 0.35)
            .macro_value(0, "tone", 2500.0)
            .macro_value(0, "jitter", 0.4)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -4.0),
        // Orbit: Lorenz, half tamed and driven: an unstable, vocal lead
        Preset::init("Butterfly Lead")
            .engine(0, Orbit)
            .macro_value(0, "system", 0.0)
            .macro_value(0, "chaos", 0.4)
            .macro_value(0, "order", 0.5)
            .macro_value(0, "drive", 0.5)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2),
        // Orbit: the double scroll barely held, its Chaos drifting on a slow LFO
        Preset::init("Circuit Drone")
            .engine(0, Orbit)
            .macro_value(0, "system", 2.0)
            .macro_value(0, "chaos", 0.5)
            .macro_value(0, "order", 0.25)
            .macro_value(0, "tone", 3000.0)
            .part(0, Pp::lfo(0, 1), 0.1)
            .part(0, Pp::lfo(0, 3), 1.0) // Global: runs on across notes
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Chaos
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 4.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // Orbit: Rössler loosely held; Env 1 raises Chaos as a note holds, so it splits
        // into sub-harmonics
        Preset::init("Period Doubling")
            .engine(0, Orbit)
            .macro_value(0, "system", 1.0)
            .macro_value(0, "chaos", 0.0)
            .macro_value(0, "order", 0.3)
            .macro_value(0, "tone", 4000.0)
            .part(0, Pp::env(0, 0), 1.2)
            .part(0, Pp::env(0, 1), 1.0)
            .part(0, Pp::env(0, 2), 1.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 2.0) // -> Chaos
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.2),
        // Orbit: Lorenz held close to the note but kicked hard at each start: a pluck with a chaotic attack
        Preset::init("Spark Pluck")
            .engine(0, Orbit)
            .macro_value(0, "system", 0.0)
            .macro_value(0, "chaos", 0.45)
            .macro_value(0, "order", 0.75)
            .macro_value(0, "output", 3.0) // XY
            .macro_value(0, "tone", 6000.0)
            .macro_value(0, "drive", 0.3)
            .macro_value(0, "jitter", 1.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.3),
        // Orbit: the double scroll locked to the note and driven, legato with slides; Env 1 and Velocity open the Tone
        Preset::init("Scroll Bass")
            .engine(0, Orbit)
            .macro_value(0, "system", 2.0)
            .macro_value(0, "chaos", 0.3)
            .macro_value(0, "order", 0.9)
            .macro_value(0, "output", 1.0) // Y
            .macro_value(0, "drive", 0.7)
            .macro_value(0, "tone", 1200.0)
            .part(0, Pp::env(0, 0), 0.002)
            .part(0, Pp::env(0, 1), 0.15)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 5.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.4)
            .part(0, Pp::route(1, 0), 1.0) // Velocity
            .part(0, Pp::route(1, 1), 5.0) // -> Tone
            .part(0, Pp::route(1, 2), 0.2)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // Orbit: Lorenz with a lot of chaos and a dark Tone; a slow LFO loosens and tightens its hold
        Preset::init("Storm Pad")
            .engine(0, Orbit)
            .macro_value(0, "system", 0.0)
            .macro_value(0, "chaos", 0.7)
            .macro_value(0, "order", 0.55)
            .macro_value(0, "output", 4.0) // XZ
            .macro_value(0, "tone", 2000.0)
            .macro_value(0, "drive", 0.2)
            .part(0, Pp::lfo(0, 1), 0.07)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> Order
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.45),
        // Orbit: Rössler in full chaos, free of the note, run fast and driven, cut very short: noisy blips
        Preset::init("Static Hits")
            .engine(0, Orbit)
            .macro_value(0, "system", 1.0)
            .macro_value(0, "chaos", 1.0)
            .macro_value(0, "order", 0.0)
            .macro_value(0, "rate", 4.0)
            .macro_value(0, "drive", 1.0)
            .macro_value(0, "tone", 9000.0)
            .macro_value(0, "jitter", 1.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.12)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -6.0),
        // Orbit: Rössler fully locked and clean, run fast; harder notes raise Chaos and break the tone up
        Preset::init("Tame Keys")
            .engine(0, Orbit)
            .macro_value(0, "system", 1.0)
            .macro_value(0, "chaos", 0.0)
            .macro_value(0, "order", 1.0)
            .macro_value(0, "output", 4.0) // XZ
            .macro_value(0, "rate", 2.0)
            .macro_value(0, "tone", 4000.0)
            .macro_value(0, "drive", 0.1)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 2.0) // -> Chaos
            .part(0, Pp::route(0, 2), 0.6)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Decay, 1.5)
            .part(0, Pp::Sustain, 0.3)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.2),
        // Velvet: violin and cello through the full ensemble: the classic string machine
        Preset::init("Velvet Ensemble")
            .engine(0, Strings)
            .macro_value(0, "violin", 0.8)
            .macro_value(0, "viola", 0.0)
            .macro_value(0, "cello", 0.6)
            .macro_value(0, "ensemble", 0.8)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.3),
        // Velvet: viola and cello behind a dark Tone, swelling in and dying away slowly
        Preset::init("Slow Swell")
            .engine(0, Strings)
            .macro_value(0, "violin", 0.0)
            .macro_value(0, "viola", 0.7)
            .macro_value(0, "cello", 0.8)
            .macro_value(0, "tone", 2500.0)
            .macro_value(0, "ensemble", 0.8)
            .macro_value(0, "speed", 0.8)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.4),
        // Velvet: violin and viola, Body up and Tone open, a quicker bow
        Preset::init("Bright Section")
            .engine(0, Strings)
            .macro_value(0, "violin", 1.0)
            .macro_value(0, "viola", 0.6)
            .macro_value(0, "cello", 0.0)
            .macro_value(0, "tone", 12_000.0)
            .macro_value(0, "body", 0.7)
            .macro_value(0, "ensemble", 0.7)
            .macro_value(0, "velbright", 0.4)
            .part(0, Pp::Attack, 0.08)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.25),
        // Velvet: the cello register alone, dark and round, mono with a short glide (up an
        // octave, so the 16′ register plays the bass line where it was written)
        Preset::init("Cello Bass")
            .engine(0, Strings)
            .macro_value(0, "violin", 0.0)
            .macro_value(0, "viola", 0.0)
            .macro_value(0, "cello", 1.0)
            .macro_value(0, "tone", 1500.0)
            .macro_value(0, "ensemble", 0.3)
            .part(0, Pp::Transpose, 12.0) // the 16′ register sounds an octave down: back to bass
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -3.0),
        // Velvet: the viola alone, narrow, with a soloist's vibrato from LFO 1
        Preset::init("Solo Viola")
            .engine(0, Strings)
            .macro_value(0, "violin", 0.0)
            .macro_value(0, "viola", 1.0)
            .macro_value(0, "cello", 0.0)
            .macro_value(0, "ensemble", 0.5)
            .macro_value(0, "width", 0.3)
            .macro_value(0, "pw", 0.3)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::Attack, 0.12)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::lfo(0, 1), 5.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.0083) // ±10 cents
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.3),
        // Velvet: the viola register up front, a deep fast ensemble and LFO 1 sweeping the pulse width
        Preset::init("Shimmer Strings")
            .engine(0, Strings)
            .macro_value(0, "violin", 0.3)
            .macro_value(0, "viola", 1.0)
            .macro_value(0, "cello", 0.4)
            .macro_value(0, "ensemble", 1.0)
            .macro_value(0, "speed", 1.4)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "pw", 0.3)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.4)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 10.0) // -> Viola PW
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.8)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.4),
        // Velvet: violin and cello, quick attack and decay, brighter on harder notes: short section hits
        Preset::init("String Stabs")
            .engine(0, Strings)
            .macro_value(0, "violin", 1.0)
            .macro_value(0, "viola", 0.3)
            .macro_value(0, "cello", 0.7)
            .macro_value(0, "tone", 9000.0)
            .macro_value(0, "body", 0.5)
            .macro_value(0, "ensemble", 0.5)
            .macro_value(0, "velbright", 0.6)
            .part(0, Pp::Attack, 0.004)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.15)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.15),
        // Velvet: all three registers with the ensemble off: the bare machine, flat and organ-like
        Preset::init("Static Strings")
            .engine(0, Strings)
            .macro_value(0, "violin", 0.7)
            .macro_value(0, "viola", 0.5)
            .macro_value(0, "cello", 0.5)
            .macro_value(0, "tone", 5000.0)
            .macro_value(0, "body", 0.2)
            .macro_value(0, "ensemble", 0.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -10.0),
        // Velvet: viola and violin through a strong Body, plucked short, harder notes brighter
        Preset::init("Pizzicato")
            .engine(0, Strings)
            .macro_value(0, "violin", 0.6)
            .macro_value(0, "viola", 0.8)
            .macro_value(0, "cello", 0.3)
            .macro_value(0, "tone", 4000.0)
            .macro_value(0, "body", 0.9)
            .macro_value(0, "ensemble", 0.4)
            .macro_value(0, "velbright", 0.5)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.2)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.35),
        // Velvet: violin and cello, a slow ensemble, and LFO 1 opening and closing the Tone like a tide
        Preset::init("Tidal Strings")
            .engine(0, Strings)
            .macro_value(0, "violin", 0.8)
            .macro_value(0, "viola", 0.2)
            .macro_value(0, "cello", 0.9)
            .macro_value(0, "tone", 1200.0)
            .macro_value(0, "ensemble", 0.9)
            .macro_value(0, "speed", 0.5)
            .part(0, Pp::lfo(0, 1), 0.15)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 4.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.4)
            .part(0, Pp::Attack, 2.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.45),
        // Scan: Classic swept from sine toward saw by a slow Env 1, Osc 2 a little ahead
        Preset::init("Scan Pad")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 0.0)
            .macro_value(0, "position", 0.1)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "detune", 7.0)
            .macro_value(0, "offset", 0.2)
            .macro_value(0, "cutoff", 6000.0)
            .macro_value(0, "velcut", 0.2)
            .part(0, Pp::env(0, 0), 2.0)
            .part(0, Pp::env(0, 1), 1.0)
            .part(0, Pp::env(0, 2), 1.0)
            .part(0, Pp::env(0, 3), 3.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.75)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.35),
        // Scan: the Formant bank thrown through its vowels by a fast Env 1; Env 2 opens
        // the filter on each note
        Preset::init("Vowel Bass")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 3.0)
            .macro_value(0, "position", 0.0)
            .macro_value(0, "sub", 0.4)
            .macro_value(0, "cutoff", 400.0)
            .macro_value(0, "reso", 0.3)
            .macro_value(0, "keytrack", 0.3)
            .part(0, Pp::env(0, 0), 0.002)
            .part(0, Pp::env(0, 1), 0.3)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::env(1, 0), 0.002)
            .part(0, Pp::env(1, 1), 0.25)
            .part(0, Pp::env(1, 2), 0.1)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.9)
            .part(0, Pp::route(1, 0), 9.0) // Env 2
            .part(0, Pp::route(1, 1), 8.0) // -> Cutoff
            .part(0, Pp::route(1, 2), 0.35)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -4.0),
        // Scan: the Harmonic bank in Step mode, harder notes picking brighter waves
        Preset::init("Digital Bells")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 4.0)
            .macro_value(0, "frames", 1.0)
            .macro_value(0, "position", 0.15)
            .macro_value(0, "cutoff", 14_000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.8)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.25),
        // Scan: the Sync bank swept by a slow LFO, Osc 2 detuned, mono with glide
        Preset::init("Sync Lead")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 2.0)
            .macro_value(0, "position", 0.4)
            .macro_value(0, "mix", 0.4)
            .macro_value(0, "detune", 12.0)
            .macro_value(0, "cutoff", 7000.0)
            .macro_value(0, "reso", 0.15)
            .part(0, Pp::lfo(0, 1), 0.3)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.2),
        // Scan: the Fold bank breathing on a very slow, free-running LFO
        Preset::init("Fold Sweep")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 5.0)
            .macro_value(0, "position", 0.45)
            .macro_value(0, "mix", 0.3)
            .macro_value(0, "offset", -0.15)
            .macro_value(0, "cutoff", 5000.0)
            .part(0, Pp::lfo(0, 1), 0.1)
            .part(0, Pp::lfo(0, 3), 1.0) // Global: runs on across notes
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.45)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // Scan: the Fold bank with a sub, mono, an eighth-note LFO sweeping Position and Cutoff: a growling wobble
        Preset::init("Fold Growl")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 5.0)
            .macro_value(0, "position", 0.2)
            .macro_value(0, "sub", 0.6)
            .macro_value(0, "cutoff", 900.0)
            .macro_value(0, "reso", 0.4)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 2), 6.0) // 1/8
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::route(1, 0), 6.0) // LFO 1
            .part(0, Pp::route(1, 1), 8.0) // -> Cutoff
            .part(0, Pp::route(1, 2), 0.2)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -5.0),
        // Scan: the Pulse bank in Step mode, a random sixteenth-note LFO picking a new wave each step
        Preset::init("Stepped Pulse")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 1.0)
            .macro_value(0, "frames", 1.0)
            .macro_value(0, "position", 0.5)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "detune", 12.0)
            .macro_value(0, "offset", 0.25)
            .macro_value(0, "cutoff", 5000.0)
            .macro_value(0, "reso", 0.3)
            .part(0, Pp::lfo(0, 0), 4.0) // Sample & hold
            .part(0, Pp::lfo(0, 2), 7.0) // 1/16
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.45)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.3)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.3),
        // Scan: the Formant bank against the Harmonic one on Osc 2, both drifting on two slow LFOs
        Preset::init("Vowel Mist")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 3.0)
            .macro_value(0, "bank2", 5.0) // Harmonic
            .macro_value(0, "position", 0.3)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "detune", 10.0)
            .macro_value(0, "offset", 0.3)
            .macro_value(0, "cutoff", 4000.0)
            .part(0, Pp::lfo(0, 1), 0.15)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::lfo(1, 1), 0.09)
            .part(0, Pp::lfo(1, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 6.0) // -> Offset
            .part(0, Pp::route(1, 2), 0.2)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.45),
        // Scan: the Harmonic bank held still with a sub, a quick gate, and a fast LFO swirling the pan
        Preset::init("Table Organ")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 4.0)
            .macro_value(0, "position", 0.6)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "detune", 3.0)
            .macro_value(0, "offset", 0.1)
            .macro_value(0, "sub", 0.4)
            .macro_value(0, "cutoff", 12_000.0)
            .macro_value(0, "velcut", 0.0)
            .part(0, Pp::lfo(0, 1), 6.5)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 18.0) // -> Pan
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendChorus, 0.4),
        // Scan: the Sync bank swept by Env 1 on every note, Env 2 opening the filter; harder notes are brighter
        Preset::init("Sync Brass")
            .engine(0, Wavetable)
            .macro_value(0, "bank", 2.0)
            .macro_value(0, "position", 0.0)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "detune", 8.0)
            .macro_value(0, "cutoff", 2000.0)
            .macro_value(0, "velcut", 0.6)
            .part(0, Pp::env(0, 0), 0.08)
            .part(0, Pp::env(0, 1), 0.6)
            .part(0, Pp::env(0, 2), 0.4)
            .part(0, Pp::env(1, 0), 0.05)
            .part(0, Pp::env(1, 1), 0.4)
            .part(0, Pp::env(1, 2), 0.5)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.6)
            .part(0, Pp::route(1, 0), 9.0) // Env 2
            .part(0, Pp::route(1, 1), 8.0) // -> Cutoff
            .part(0, Pp::route(1, 2), 0.25)
            .part(0, Pp::Attack, 0.03)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.25),
        // Kink: phase distortion. Waves: 0 Saw, 1 Square, 2 Pulse, 3 Double, 4 Saw-pulse,
        // 5..7 Reso 1..3; an alternate wave is that index + 1 (0 = None).
        Preset::init("Kink Bass")
            .engine(0, Pd)
            .macro_value(0, "wave1", 0.0)
            .macro_value(0, "dcw1", 0.9)
            .macro_value(0, "ddecay", 0.25)
            .macro_value(0, "dsustain", 0.1)
            .macro_value(0, "drelease", 0.1)
            .macro_value(0, "dcwkey", 0.0)
            .macro_value(0, "veldcw", 0.4)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 0.8)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -5.0),
        Preset::init("Phase Brass")
            .engine(0, Pd)
            .macro_value(0, "wave1", 0.0)
            .macro_value(0, "wave2", 0.0)
            .macro_value(0, "dcw1", 0.85)
            .macro_value(0, "dcw2", 0.75)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "detune", 8.0)
            .macro_value(0, "dattack", 0.08)
            .macro_value(0, "ddecay", 0.4)
            .macro_value(0, "dsustain", 0.7)
            .macro_value(0, "drelease", 0.25)
            .part(0, Pp::Attack, 0.03)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.25),
        Preset::init("Reso Sweep")
            .engine(0, Pd)
            .macro_value(0, "wave1", 6.0)
            .macro_value(0, "dcw1", 0.8)
            .macro_value(0, "dattack", 1.5)
            .macro_value(0, "ddecay", 2.0)
            .macro_value(0, "dsustain", 0.6)
            .macro_value(0, "drelease", 1.5)
            .macro_value(0, "veldcw", 0.2)
            .part(0, Pp::Attack, 0.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::SendReverb, 0.35),
        Preset::init("Alternate Keys")
            .engine(0, Pd)
            .macro_value(0, "wave1", 1.0)
            .macro_value(0, "wave1b", 4.0) // Double on odd cycles
            .macro_value(0, "dcw1", 0.7)
            .macro_value(0, "ddecay", 0.18)
            .macro_value(0, "dsustain", 0.25)
            .macro_value(0, "drelease", 0.2)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.6)
            .part(0, Pp::Sustain, 0.5)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.2),
        Preset::init("Ring Bell")
            .engine(0, Pd)
            .macro_value(0, "wave1", 7.0)
            .macro_value(0, "wave2", 0.0)
            .macro_value(0, "dcw1", 0.6)
            .macro_value(0, "dcw2", 0.5)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "interval", 3.0) // +1 oct
            .macro_value(0, "ring", 0.8)
            .macro_value(0, "ddecay", 1.0)
            .macro_value(0, "dsustain", 0.0)
            .macro_value(0, "drelease", 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 2.5)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // A saw-pulse lead whose bend swells in after each note starts, with a light vibrato
        Preset::init("Bent Lead")
            .engine(0, Pd)
            .macro_value(0, "wave1", 4.0) // Saw-pulse
            .macro_value(0, "wave2", 0.0)
            .macro_value(0, "dcw1", 0.75)
            .macro_value(0, "dcw2", 0.6)
            .macro_value(0, "mix", 0.35)
            .macro_value(0, "detune", 6.0)
            .macro_value(0, "dattack", 0.25)
            .macro_value(0, "ddecay", 0.8)
            .macro_value(0, "dsustain", 0.65)
            .macro_value(0, "drelease", 0.2)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.01) // ±12 cents
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.2),
        // A resonant wave bent hard and let go at once: a hollow, ringing pluck
        Preset::init("Reso Pluck")
            .engine(0, Pd)
            .macro_value(0, "wave1", 7.0) // Reso 3
            .macro_value(0, "dcw1", 0.9)
            .macro_value(0, "ddecay", 0.2)
            .macro_value(0, "dsustain", 0.0)
            .macro_value(0, "drelease", 0.1)
            .macro_value(0, "veldcw", 0.7)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.5)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.2),
        // Two saws a little apart, the bend opening slowly and breathing with LFO 2
        Preset::init("Phase Strings")
            .engine(0, Pd)
            .macro_value(0, "wave1", 0.0)
            .macro_value(0, "wave2", 0.0)
            .macro_value(0, "dcw1", 0.5)
            .macro_value(0, "dcw2", 0.45)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "interval", 1.0) // at the note
            .macro_value(0, "detune", 14.0)
            .macro_value(0, "dattack", 1.2)
            .macro_value(0, "ddecay", 3.0)
            .macro_value(0, "dsustain", 0.5)
            .macro_value(0, "drelease", 1.5)
            .macro_value(0, "veldcw", 0.2)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.8)
            .part(0, Pp::lfo(1, 1), 0.3)
            .part(0, Pp::route(0, 0), 7.0) // LFO 2
            .part(0, Pp::route(0, 1), 3.0) // -> DCW 1
            .part(0, Pp::route(0, 2), 0.1)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.5)
            .part(0, Pp::SendReverb, 0.4),
        // Two nearly-sine lines an octave and a fifth apart, with a short click of bend
        Preset::init("Phase Organ")
            .engine(0, Pd)
            .macro_value(0, "wave1", 1.0)
            .macro_value(0, "wave2", 1.0)
            .macro_value(0, "dcw1", 0.2)
            .macro_value(0, "dcw2", 0.1)
            .macro_value(0, "mix", 0.4)
            .macro_value(0, "interval", 4.0) // +1 oct 5th
            .macro_value(0, "dattack", 0.001)
            .macro_value(0, "ddecay", 0.08)
            .macro_value(0, "dsustain", 0.1)
            .macro_value(0, "drelease", 0.05)
            .macro_value(0, "dcwkey", 0.5)
            .macro_value(0, "veldcw", 0.0)
            .part(0, Pp::VelCurve, 3.0) // Flat: an organ has no dynamics
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.15),
        // Two resonant lines a fifth apart, ring-modulated, bent and blended by slow LFOs
        Preset::init("Ring Drone")
            .engine(0, Pd)
            .macro_value(0, "wave1", 5.0) // Reso 1
            .macro_value(0, "wave2", 3.0) // Double
            .macro_value(0, "dcw1", 0.5)
            .macro_value(0, "dcw2", 0.5)
            .macro_value(0, "mix", 0.5)
            .macro_value(0, "interval", 2.0) // +5th
            .macro_value(0, "ring", 0.5)
            .macro_value(0, "dattack", 2.0)
            .macro_value(0, "ddecay", 3.0)
            .macro_value(0, "dsustain", 0.5)
            .macro_value(0, "drelease", 2.0)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::lfo(0, 1), 0.15)
            .part(0, Pp::lfo(1, 0), 1.0) // Triangle
            .part(0, Pp::lfo(1, 1), 0.23)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> DCW 1
            .part(0, Pp::route(0, 2), 0.4)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 10.0) // -> Ring
            .part(0, Pp::route(1, 2), 0.4)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.5),
        // Compass: vector synthesis. Waves: 0 Off, 1 Sine, 2 Triangle, 3 Saw, 4 Square,
        // 5 Pulse, 6 Organ, 7 Reed, 8..10 Vowel A/E/O, 11 Bright, 12 Noise. Paths: 0 Hold,
        // 1 Circle, 2 Eight, 3 Diamond, 4 N to S, 5 W to E, 6 Wander. Loop: Once, Loop, Bounce.
        Preset::init("Compass Pad")
            .engine(0, Vector)
            .macro_value(0, "north", 3.0)
            .macro_value(0, "east", 8.0)
            .macro_value(0, "south", 6.0)
            .macro_value(0, "west", 11.0)
            .macro_value(0, "interval", 12.0)
            .macro_value(0, "detune", 6.0)
            .macro_value(0, "path", 1.0)
            .macro_value(0, "pathtime", 8.0)
            .macro_value(0, "size", 0.85)
            .macro_value(0, "loop", 1.0)
            .macro_value(0, "cutoff", 6_000.0)
            .part(0, Pp::Attack, 1.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.4),
        Preset::init("Vowel Drift")
            .engine(0, Vector)
            .macro_value(0, "north", 8.0)
            .macro_value(0, "east", 9.0)
            .macro_value(0, "south", 10.0)
            .macro_value(0, "west", 7.0)
            .macro_value(0, "interval", 0.0)
            .macro_value(0, "detune", 8.0)
            .macro_value(0, "path", 2.0)
            .macro_value(0, "pathtime", 3.0)
            .macro_value(0, "loop", 2.0)
            .macro_value(0, "cutoff", 5_000.0)
            .part(0, Pp::Attack, 0.25)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.35),
        Preset::init("Sweep Bass")
            .engine(0, Vector)
            .macro_value(0, "north", 3.0)
            .macro_value(0, "east", 1.0)
            .macro_value(0, "south", 1.0)
            .macro_value(0, "west", 0.0)
            .macro_value(0, "interval", -12.0)
            .macro_value(0, "detune", 0.0)
            .macro_value(0, "path", 4.0)
            .macro_value(0, "pathtime", 0.15)
            .macro_value(0, "loop", 0.0)
            .macro_value(0, "cutoff", 4_000.0)
            .macro_value(0, "velcut", 0.4)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 0.85)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -5.0),
        Preset::init("Spinning Glass")
            .engine(0, Vector)
            .macro_value(0, "north", 11.0)
            .macro_value(0, "east", 1.0)
            .macro_value(0, "south", 2.0)
            .macro_value(0, "west", 6.0)
            .macro_value(0, "interval", 12.0)
            .macro_value(0, "detune", 4.0)
            .macro_value(0, "path", 3.0)
            .macro_value(0, "pathtime", 0.5)
            .macro_value(0, "loop", 1.0)
            .macro_value(0, "cutoff", 12_000.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.4)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35),
        Preset::init("Wander Keys")
            .engine(0, Vector)
            .macro_value(0, "north", 4.0)
            .macro_value(0, "east", 6.0)
            .macro_value(0, "south", 7.0)
            .macro_value(0, "west", 10.0)
            .macro_value(0, "interval", 0.0)
            .macro_value(0, "detune", 5.0)
            .macro_value(0, "path", 6.0)
            .macro_value(0, "pathtime", 2.0)
            .macro_value(0, "cutoff", 4_500.0)
            .macro_value(0, "velcut", 0.4)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::lfo(0, 1), 5.2)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.0083) // ±10 cents
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.25),
        // Reed, saw, square and a bright edge: Env 1 starts each note on the reed, LFO 1 sways it
        Preset::init("Compass Lead")
            .engine(0, Vector)
            .macro_value(0, "north", 7.0)
            .macro_value(0, "east", 3.0)
            .macro_value(0, "south", 4.0)
            .macro_value(0, "west", 11.0)
            .macro_value(0, "interval", 0.0)
            .macro_value(0, "detune", 7.0)
            .macro_value(0, "path", 0.0)
            .macro_value(0, "cutoff", 5_000.0)
            .macro_value(0, "reso", 0.25)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.6)
            .part(0, Pp::env(0, 2), 0.2)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.4)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 8.0) // -> Y
            .part(0, Pp::route(0, 2), 0.7)
            .part(0, Pp::route(1, 0), 6.0) // LFO 1
            .part(0, Pp::route(1, 1), 7.0) // -> X
            .part(0, Pp::route(1, 2), 0.4)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.2),
        // Noise, two vowels and a sine on a slow random road through a resonant filter
        Preset::init("Dust Storm")
            .engine(0, Vector)
            .macro_value(0, "north", 12.0)
            .macro_value(0, "east", 9.0)
            .macro_value(0, "south", 1.0)
            .macro_value(0, "west", 10.0)
            .macro_value(0, "interval", 12.0)
            .macro_value(0, "detune", 12.0)
            .macro_value(0, "path", 6.0)
            .macro_value(0, "pathtime", 3.0)
            .macro_value(0, "cutoff", 3_000.0)
            .macro_value(0, "reso", 0.6)
            .macro_value(0, "velcut", 0.0)
            .part(0, Pp::Attack, 2.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::lfo(0, 1), 0.1)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 13.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.6),
        // Saw, square, pulse and organ circled fast on a diamond under a squelchy filter
        Preset::init("Diamond Bass")
            .engine(0, Vector)
            .macro_value(0, "north", 3.0)
            .macro_value(0, "east", 4.0)
            .macro_value(0, "south", 5.0)
            .macro_value(0, "west", 6.0)
            .macro_value(0, "interval", -12.0)
            .macro_value(0, "detune", 3.0)
            .macro_value(0, "path", 3.0)
            .macro_value(0, "pathtime", 0.4)
            .macro_value(0, "size", 0.8)
            .macro_value(0, "loop", 1.0)
            .macro_value(0, "cutoff", 900.0)
            .macro_value(0, "reso", 0.45)
            .macro_value(0, "velcut", 0.7)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.04)
            .part(0, Pp::GlideMode, 1.0) // only slides glide
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.2)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 13.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::Level, -6.0),
        // Organ, sine and triangle rocked from West to East and back
        Preset::init("Tilt Organ")
            .engine(0, Vector)
            .macro_value(0, "north", 6.0)
            .macro_value(0, "east", 6.0)
            .macro_value(0, "south", 1.0)
            .macro_value(0, "west", 2.0)
            .macro_value(0, "interval", 12.0)
            .macro_value(0, "detune", 2.0)
            .macro_value(0, "path", 5.0)
            .macro_value(0, "pathtime", 1.5)
            .macro_value(0, "size", 0.6)
            .macro_value(0, "loop", 2.0)
            .macro_value(0, "cutoff", 8_000.0)
            .macro_value(0, "velcut", 0.0)
            .part(0, Pp::VelCurve, 3.0) // Flat: an organ has no dynamics
            .part(0, Pp::Attack, 0.004)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -13.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.15),
        // A bright edge falling to saw once per note, the filter swelling with Env 1
        Preset::init("Compass Brass")
            .engine(0, Vector)
            .macro_value(0, "north", 11.0)
            .macro_value(0, "east", 7.0)
            .macro_value(0, "south", 3.0)
            .macro_value(0, "west", 4.0)
            .macro_value(0, "interval", 0.0)
            .macro_value(0, "detune", 9.0)
            .macro_value(0, "path", 4.0)
            .macro_value(0, "pathtime", 1.0)
            .macro_value(0, "loop", 0.0)
            .macro_value(0, "cutoff", 1_500.0)
            .macro_value(0, "reso", 0.15)
            .macro_value(0, "velcut", 0.6)
            .part(0, Pp::Attack, 0.04)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::env(0, 0), 0.08)
            .part(0, Pp::env(0, 1), 0.6)
            .part(0, Pp::env(0, 2), 0.4)
            .part(0, Pp::env(0, 3), 0.3)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 13.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.3),
        // Hammer: an acoustic piano. Piano 0 Grand, 1 Upright. The amp envelope holds at
        // full and releases over 3 s: the engine's dampers end the notes.
        Preset::init("Concert Grand")
            .engine(0, Piano)
            .macro_value(0, "resonance", 0.4)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.3),
        Preset::init("Bright Grand")
            .engine(0, Piano)
            .macro_value(0, "hardness", 0.75)
            .macro_value(0, "tone", 16_000.0)
            .macro_value(0, "board", 0.6)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.25),
        Preset::init("Upright")
            .engine(0, Piano)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "hardness", 0.45)
            .macro_value(0, "tone", 6_000.0)
            .macro_value(0, "decay", 0.7)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.2),
        Preset::init("Felt Piano")
            .engine(0, Piano)
            .macro_value(0, "hardness", 0.1)
            .macro_value(0, "velbright", 0.3)
            .macro_value(0, "tone", 2_500.0)
            .macro_value(0, "resonance", 0.6)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.35),
        Preset::init("Honky Keys")
            .engine(0, Piano)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "unison", 14.0)
            .macro_value(0, "stretch", 0.3)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.15),
        // A soft grand far back in a big room, its open strings and echoes ringing on
        Preset::init("Mist Piano")
            .engine(0, Piano)
            .macro_value(0, "hardness", 0.3)
            .macro_value(0, "velbright", 0.5)
            .macro_value(0, "decay", 2.5)
            .macro_value(0, "release", 0.4)
            .macro_value(0, "board", 0.4)
            .macro_value(0, "resonance", 0.7)
            .macro_value(0, "tone", 4_000.0)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.15)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.7),
        // An upright with hard hammers, stiff, slightly sour strings and short notes
        Preset::init("Tack Piano")
            .engine(0, Piano)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "hardness", 1.0)
            .macro_value(0, "velbright", 0.4)
            .macro_value(0, "stiffness", 1.4)
            .macro_value(0, "unison", 6.0)
            .macro_value(0, "decay", 0.5)
            .macro_value(0, "release", 0.05)
            .macro_value(0, "board", 0.8)
            .macro_value(0, "tone", 14_000.0)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.1),
        // The stiffest strings, struck hard an octave up: piano notes that ring like bells
        Preset::init("Wire Bells")
            .engine(0, Piano)
            .macro_value(0, "hardness", 0.85)
            .macro_value(0, "stiffness", 2.0)
            .macro_value(0, "unison", 3.0)
            .macro_value(0, "decay", 2.5)
            .macro_value(0, "release", 0.3)
            .macro_value(0, "board", 0.2)
            .macro_value(0, "resonance", 0.6)
            .macro_value(0, "stretch", 1.0)
            .macro_value(0, "tone", 12_000.0)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::SendDelay, 0.35)
            .part(0, Pp::SendReverb, 0.4),
        // A grand with a slow amp attack that hides the hammer: chords that swell in
        Preset::init("Rising Keys")
            .engine(0, Piano)
            .macro_value(0, "hardness", 0.4)
            .macro_value(0, "decay", 3.0)
            .macro_value(0, "release", 1.0)
            .macro_value(0, "board", 0.2)
            .macro_value(0, "tone", 5_000.0)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.7)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.6),
        // The grand's low strings, damped fast, with a strong body: a bass line
        Preset::init("Grand Bass")
            .engine(0, Piano)
            .macro_value(0, "hardness", 0.55)
            .macro_value(0, "velbright", 0.8)
            .macro_value(0, "decay", 1.5)
            .macro_value(0, "release", 0.04)
            .macro_value(0, "board", 0.7)
            .macro_value(0, "resonance", 0.1)
            .macro_value(0, "tone", 5_000.0)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.1),
        Preset::init("Funk Clav")
            .engine(0, Clav)
            .macro_value(0, "mute", 0.15)
            .macro_value(0, "thump", 0.6)
            .part(0, Pp::Voices, 10.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::route(0, 0), 4.0) // Pressure
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch: pressing harder bends it sharp
            .part(0, Pp::route(0, 2), 0.0125)
            .part(0, Pp::SendReverb, 0.1),
        Preset::init("Auto Wah Clav")
            .engine(0, Clav)
            .macro_value(0, "pickup", 1.0)
            .macro_value(0, "tone", 3.0)
            .macro_value(0, "wah", 0.1)
            .macro_value(0, "wahamt", 0.8)
            .part(0, Pp::Voices, 10.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::env(0, 0), 0.002)
            .part(0, Pp::env(0, 1), 0.25)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 9.0) // -> Wah: an auto-wah on every note
            .part(0, Pp::route(0, 2), 0.7)
            .part(0, Pp::route(1, 0), 3.0) // Wheel
            .part(0, Pp::route(1, 1), 9.0) // -> Wah: the pedal
            .part(0, Pp::route(1, 2), 0.6)
            .part(0, Pp::SendReverb, 0.1),
        Preset::init("Muted Snap")
            .engine(0, Clav)
            .macro_value(0, "pickup", 1.0)
            .macro_value(0, "tone", 0.0)
            .macro_value(0, "mute", 0.7)
            .macro_value(0, "thump", 0.3)
            .part(0, Pp::Voices, 10.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.15)
            .part(0, Pp::SendReverb, 0.15),
        Preset::init("Clav Bass")
            .engine(0, Clav)
            .macro_value(0, "pickup", 1.0)
            .macro_value(0, "tone", 1.0)
            .macro_value(0, "sustain", 1.5)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -6.0),
        Preset::init("Thin Clav")
            .engine(0, Clav)
            .macro_value(0, "pickup", 3.0)
            .macro_value(0, "tone", 3.0)
            .macro_value(0, "drive", 0.4)
            .part(0, Pp::Voices, 10.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendChorus, 0.2)
            .part(0, Pp::SendReverb, 0.15),
        // The lower pickup driven, one note at a time, with LFO 1 rocking the wah
        Preset::init("Wah Lead")
            .engine(0, Clav)
            .macro_value(0, "pickup", 1.0)
            .macro_value(0, "tone", 2.0)
            .macro_value(0, "mute", 0.0)
            .macro_value(0, "sustain", 4.0)
            .macro_value(0, "drive", 0.6)
            .macro_value(0, "wah", 0.5)
            .macro_value(0, "wahamt", 1.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.02)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 4.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 9.0) // -> Wah
            .part(0, Pp::route(0, 2), 0.45)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.15),
        // Both pickups, bright, struck hard and pushed all the way into the amp
        Preset::init("Fuzz Snap")
            .engine(0, Clav)
            .macro_value(0, "pickup", 2.0)
            .macro_value(0, "tone", 3.0)
            .macro_value(0, "mute", 0.1)
            .macro_value(0, "hardness", 0.8)
            .macro_value(0, "thump", 0.4)
            .macro_value(0, "drive", 1.0)
            .part(0, Pp::Voices, 10.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendDelay, 0.15)
            .part(0, Pp::SendReverb, 0.15),
        // Soft tone, no felt and a long ring: a dark, harp-like keyboard
        Preset::init("Open Ring")
            .engine(0, Clav)
            .macro_value(0, "pickup", 1.0)
            .macro_value(0, "tone", 0.0)
            .macro_value(0, "mute", 0.0)
            .macro_value(0, "sustain", 8.0)
            .macro_value(0, "hardness", 0.3)
            .macro_value(0, "thump", 0.1)
            .macro_value(0, "release", 0.3)
            .macro_value(0, "drive", 0.0)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.45),
        // Fully muted, struck hard with a loud key-up knock: a dry percussive tick
        Preset::init("Felt Tap")
            .engine(0, Clav)
            .macro_value(0, "tone", 1.0)
            .macro_value(0, "mute", 1.0)
            .macro_value(0, "sustain", 0.3)
            .macro_value(0, "hardness", 1.0)
            .macro_value(0, "thump", 1.0)
            .macro_value(0, "release", 0.01)
            .part(0, Pp::Voices, 10.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.35)
            .part(0, Pp::SendReverb, 0.1),
        // The hollow pickups with a random wah step on every sixteenth (LFO 1, S&H)
        Preset::init("Step Wah")
            .engine(0, Clav)
            .macro_value(0, "pickup", 3.0)
            .macro_value(0, "tone", 2.0)
            .macro_value(0, "mute", 0.3)
            .macro_value(0, "drive", 0.3)
            .macro_value(0, "wah", 0.5)
            .macro_value(0, "wahamt", 0.9)
            .part(0, Pp::Voices, 10.0)
            .part(0, Pp::Attack, 0.0005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::lfo(0, 0), 4.0) // S&H
            .part(0, Pp::lfo(0, 1), 6.67) // sixteenths at 100 BPM
            .part(0, Pp::lfo(0, 3), 1.0) // Global: one wah for every note
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 9.0) // -> Wah
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.1),
        Preset::init("Concert Harpsichord")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 4.0)
            .macro_value(0, "board", 0.6)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 24.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.25),
        Preset::init("Single Eight")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 0.0)
            .macro_value(0, "thump", 0.5)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 24.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.2),
        Preset::init("Lute Stop")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 0.0)
            .macro_value(0, "lute", 0.8)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 24.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.2),
        Preset::init("Buff Pizzicato")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 1.0)
            .macro_value(0, "buff", 0.9)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.15),
        Preset::init("Sixties Pop")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 3.0)
            .macro_value(0, "quill", 0.85)
            .macro_value(0, "spread", 6.0)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 24.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.2),
        // The 4' alone, played an octave down: a small, thin, bright little instrument
        Preset::init("Little Spinet")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 2.0)
            .macro_value(0, "quill", 0.5)
            .macro_value(0, "sustain", 3.0)
            .macro_value(0, "thump", 0.6)
            .macro_value(0, "board", 0.3)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 24.0)
            .part(0, Pp::Transpose, -12.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.2),
        // All three registers far apart, ringing long, chorused and echoed
        Preset::init("Wide Shimmer")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 4.0)
            .macro_value(0, "four", 0.8)
            .macro_value(0, "spread", 10.0)
            .macro_value(0, "quill", 0.75)
            .macro_value(0, "sustain", 20.0)
            .macro_value(0, "damper", 0.4)
            .macro_value(0, "board", 0.7)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 24.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.6)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.5),
        // Both 8' choirs nearly in tune, a soft quill and a big case: a bass line
        Preset::init("Continuo Bass")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 1.0)
            .macro_value(0, "spread", 1.0)
            .macro_value(0, "quill", 0.3)
            .macro_value(0, "sustain", 12.0)
            .macro_value(0, "thump", 0.3)
            .macro_value(0, "board", 0.8)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.15),
        // A hard quill, half buffed, with all the scratch and knock: a percussive rhythm sound
        Preset::init("Quill Scratch")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 0.0)
            .macro_value(0, "quill", 1.0)
            .macro_value(0, "pnoise", 1.0)
            .macro_value(0, "lute", 0.5)
            .macro_value(0, "buff", 0.5)
            .macro_value(0, "sustain", 1.0)
            .macro_value(0, "damper", 0.02)
            .macro_value(0, "thump", 1.0)
            .part(0, Pp::VelCurve, 3.0) // Flat: a harpsichord has no dynamics
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.1),
        // Leather plectra that answer the touch: soft notes dark, hard ones bright
        Preset::init("Soft Leather")
            .engine(0, Harpsi)
            .macro_value(0, "registers", 1.0)
            .macro_value(0, "spread", 1.5)
            .macro_value(0, "quill", 0.1)
            .macro_value(0, "damping", 0.6)
            .macro_value(0, "stagger", 6.0)
            .macro_value(0, "board", 0.8)
            .macro_value(0, "touch", 1.0)
            .part(0, Pp::VelCurve, 1.0) // Linear: this one has dynamics
            .part(0, Pp::Voices, 24.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.3),
        Preset::init("Ballad Vibes")
            .engine(0, Vibes)
            .macro_value(0, "mallet", 0.25)
            .macro_value(0, "tube", 0.8)
            .macro_value(0, "motor", 4.5)
            .macro_value(0, "depth", 0.5)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.25),
        Preset::init("Dry Vibes")
            .engine(0, Vibes)
            .macro_value(0, "mallet", 0.6)
            .macro_value(0, "motor", 0.0)
            .macro_value(0, "damper", 0.08)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.15),
        Preset::init("Slow Motor")
            .engine(0, Vibes)
            .macro_value(0, "mallet", 0.3)
            .macro_value(0, "tube", 0.8)
            .macro_value(0, "motor", 1.5)
            .macro_value(0, "depth", 0.8)
            .macro_value(0, "mspread", 0.6)
            .macro_value(0, "ring", 12.0)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.35),
        Preset::init("Glockenspiel")
            .engine(0, Vibes)
            .macro_value(0, "bar", 1.0)
            .macro_value(0, "mallet", 0.85)
            .macro_value(0, "click", 0.4)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::Transpose, 12.0) // glockenspiel parts sound an octave up
            .part(0, Pp::SendReverb, 0.2),
        Preset::init("Celesta Box")
            .engine(0, Vibes)
            .macro_value(0, "bar", 1.0)
            .macro_value(0, "mallet", 0.2)
            .macro_value(0, "overtones", 0.2)
            .macro_value(0, "ring", 1.5)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::SendReverb, 0.2),
        // Soft mallets under a slow amp attack and a long ring: vibes that bloom like a pad
        Preset::init("Halo Bars")
            .engine(0, Vibes)
            .macro_value(0, "mallet", 0.15)
            .macro_value(0, "click", 0.0)
            .macro_value(0, "ring", 15.0)
            .macro_value(0, "tube", 1.0)
            .macro_value(0, "motor", 3.0)
            .macro_value(0, "depth", 0.4)
            .macro_value(0, "mspread", 0.5)
            .macro_value(0, "damper", 1.5)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.9)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.6),
        // Hard mallets on the centre of the bars, little tube: hollow, knocking tones
        Preset::init("Hollow Bars")
            .engine(0, Vibes)
            .macro_value(0, "mallet", 0.8)
            .macro_value(0, "position", 1.0)
            .macro_value(0, "click", 0.5)
            .macro_value(0, "overtones", 0.8)
            .macro_value(0, "ring", 3.0)
            .macro_value(0, "tube", 0.2)
            .macro_value(0, "motor", 0.0)
            .macro_value(0, "damper", 0.1)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.2),
        // The motor at full speed and full depth, every note in step: a fast, pulsing tremolo
        Preset::init("Fast Tremolo")
            .engine(0, Vibes)
            .macro_value(0, "mallet", 0.5)
            .macro_value(0, "tube", 0.7)
            .macro_value(0, "motor", 9.0)
            .macro_value(0, "depth", 1.0)
            .macro_value(0, "mspread", 0.0)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.25),
        // Low bars with soft mallets, the tubes up and a short ring: a round mallet bass
        Preset::init("Low Bars")
            .engine(0, Vibes)
            .macro_value(0, "mallet", 0.3)
            .macro_value(0, "overtones", 0.3)
            .macro_value(0, "ring", 1.0)
            .macro_value(0, "tube", 1.0)
            .macro_value(0, "motor", 0.0)
            .macro_value(0, "damper", 0.06)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.1),
        // Steel bars struck hard, each note thrown to a random place and echoed
        Preset::init("Ice Drops")
            .engine(0, Vibes)
            .macro_value(0, "bar", 1.0)
            .macro_value(0, "mallet", 1.0)
            .macro_value(0, "click", 0.6)
            .macro_value(0, "overtones", 0.7)
            .macro_value(0, "ring", 4.0)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::route(0, 0), 10.0) // Random
            .part(0, Pp::route(0, 1), 18.0) // -> Pan
            .part(0, Pp::route(0, 2), 0.8)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendDelay, 0.5)
            .part(0, Pp::SendReverb, 0.5),
        // Breath: blown waveguide flute, clarinet and pan pipe. The part's release
        // outlasts Blow-off, so the breath, not the amp, ends each note.
        Preset::init("Concert Flute")
            .engine(0, Wind)
            .macro_value(0, "breath", 0.65)
            .macro_value(0, "air", 0.15)
            .macro_value(0, "tongue", 0.35)
            .macro_value(0, "lip", 0.4)
            .macro_value(0, "bore", 0.55)
            .part(0, Pp::Mode, 2.0) // Legato: slurred notes are not tongued again
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::GlideMode, 1.0) // only slurs glide
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::lfo(0, 1), 5.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Breath: a breath vibrato
            .part(0, Pp::route(0, 2), 0.06)
            .part(0, Pp::route(1, 0), 4.0) // Pressure
            .part(0, Pp::route(1, 1), 2.0) // -> Breath
            .part(0, Pp::route(1, 2), 0.3)
            .part(0, Pp::SendReverb, 0.3),
        Preset::init("Low Clarinet")
            .engine(0, Wind)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "breath", 0.7)
            .macro_value(0, "blowin", 0.015)
            .macro_value(0, "air", 0.1)
            .macro_value(0, "lip", 0.4)
            .macro_value(0, "bore", 0.4)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::GlideMode, 1.0) // only slurs glide
            .part(0, Pp::Transpose, -12.0) // down in the woody low register
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::route(0, 0), 4.0) // Pressure
            .part(0, Pp::route(0, 1), 2.0) // -> Breath
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::SendReverb, 0.25),
        Preset::init("Pan Pipes")
            .engine(0, Wind)
            .macro_value(0, "model", 2.0)
            .macro_value(0, "air", 0.45)
            .macro_value(0, "tongue", 0.6)
            .macro_value(0, "lip", 0.6)
            .macro_value(0, "bore", 0.6)
            .part(0, Pp::Mode, 1.0) // Mono: every note is blown anew
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.4),
        Preset::init("Shakuhachi Air")
            .engine(0, Wind)
            .macro_value(0, "breath", 0.55)
            .macro_value(0, "blowin", 0.15)
            .macro_value(0, "blowoff", 0.2)
            .macro_value(0, "air", 0.7)
            .macro_value(0, "tongue", 0.1)
            .macro_value(0, "lip", 0.8)
            .macro_value(0, "bore", 0.3)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::GlideMode, 1.0) // only slurs glide
            .part(0, Pp::Transpose, -12.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.35)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::lfo(0, 1), 4.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Breath
            .part(0, Pp::route(0, 2), 0.08)
            .part(0, Pp::route(1, 0), 3.0) // Wheel
            .part(0, Pp::route(1, 1), 8.0) // -> Overblow: push up the wheel to jump the octave
            .part(0, Pp::route(1, 2), 1.0)
            .part(0, Pp::SendReverb, 0.45),
        Preset::init("Breath Pad")
            .engine(0, Wind)
            .macro_value(0, "breath", 0.55)
            .macro_value(0, "blowin", 0.6)
            .macro_value(0, "blowoff", 0.6)
            .macro_value(0, "air", 0.3)
            .macro_value(0, "tongue", 0.0)
            .macro_value(0, "bore", 0.35)
            .part(0, Pp::Voices, 8.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.6)
            .part(0, Pp::SendReverb, 0.4),
        // A flute blown hard and breathy, with vibrato; aftertouch pushes it to overblow
        Preset::init("Jazz Flute")
            .engine(0, Wind)
            .macro_value(0, "breath", 0.75)
            .macro_value(0, "air", 0.45)
            .macro_value(0, "tongue", 0.6)
            .macro_value(0, "lip", 0.6)
            .macro_value(0, "bore", 0.65)
            .part(0, Pp::Mode, 1.0) // Mono: every note tongued
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.006)
            .part(0, Pp::route(1, 0), 4.0) // Pressure
            .part(0, Pp::route(1, 1), 8.0) // -> Overblow
            .part(0, Pp::route(1, 2), 0.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.25),
        // Clarinets in chords, blown in softly and a little apart: a woodwind section
        Preset::init("Clarinet Choir")
            .engine(0, Wind)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "breath", 0.68)
            .macro_value(0, "blowin", 0.3)
            .macro_value(0, "blowoff", 0.3)
            .macro_value(0, "air", 0.1)
            .macro_value(0, "tongue", 0.1)
            .macro_value(0, "lip", 0.3)
            .macro_value(0, "bore", 0.35)
            .part(0, Pp::Voices, 8.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.4),
        // A low clarinet with a stiff reed and a dark bore, tongued hard: a woody bass
        Preset::init("Woody Bass")
            .engine(0, Wind)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "breath", 0.75)
            .macro_value(0, "blowin", 0.01)
            .macro_value(0, "blowoff", 0.04)
            .macro_value(0, "air", 0.05)
            .macro_value(0, "tongue", 0.6)
            .macro_value(0, "lip", 0.7)
            .macro_value(0, "bore", 0.15)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -5.0),
        // Pan pipes tongued as hard as they go, short and echoed: puffs of pitched air
        Preset::init("Chiff Pipes")
            .engine(0, Wind)
            .macro_value(0, "model", 2.0)
            .macro_value(0, "breath", 0.7)
            .macro_value(0, "blowin", 0.005)
            .macro_value(0, "blowoff", 0.02)
            .macro_value(0, "air", 0.3)
            .macro_value(0, "tongue", 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendDelay, 0.4)
            .part(0, Pp::SendReverb, 0.3),
        // A pipe blown too softly, so the tone comes and goes in the air with slow LFOs
        Preset::init("Bottle Blow")
            .engine(0, Wind)
            .macro_value(0, "model", 2.0)
            .macro_value(0, "breath", 0.35)
            .macro_value(0, "blowin", 0.5)
            .macro_value(0, "blowoff", 0.5)
            .macro_value(0, "air", 0.8)
            .macro_value(0, "tongue", 0.0)
            .macro_value(0, "lip", 0.8)
            .macro_value(0, "bore", 0.2)
            .part(0, Pp::Voices, 4.0)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::lfo(0, 1), 0.2)
            .part(0, Pp::lfo(1, 1), 0.13)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Breath
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 8.0) // -> Overblow
            .part(0, Pp::route(1, 2), 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.7),
        // Bow: a bowed waveguide string. The part's release outlasts Lift + Ring, so the
        // string's own ring ends each note.
        Preset::init("Solo Violin")
            .engine(0, Bowed)
            .macro_value(0, "position", 0.1)
            .macro_value(0, "ring", 1.0)
            .part(0, Pp::Mode, 2.0) // Legato: a finger change under the same bow
            .part(0, Pp::Glide, 0.02)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.3)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.0125) // ±15 cents
            .part(0, Pp::route(1, 0), 4.0) // Pressure
            .part(0, Pp::route(1, 1), 2.0) // -> Pressure: dig in
            .part(0, Pp::route(1, 2), 0.3)
            .part(0, Pp::SendReverb, 0.3),
        Preset::init("Cello")
            .engine(0, Bowed)
            .macro_value(0, "body", 2.0)
            .macro_value(0, "bright", 0.35)
            .macro_value(0, "bowin", 0.15)
            .macro_value(0, "ring", 1.2)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::lfo(0, 1), 5.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.01)
            .part(0, Pp::route(1, 0), 3.0) // Wheel
            .part(0, Pp::route(1, 1), 4.0) // -> Speed: swells
            .part(0, Pp::route(1, 2), 0.4)
            .part(0, Pp::SendReverb, 0.3),
        Preset::init("Pizz Bass")
            .engine(0, Bowed)
            .macro_value(0, "body", 3.0)
            .macro_value(0, "bowin", 0.01)
            .macro_value(0, "lift", 0.01)
            .macro_value(0, "bite", 1.0)
            .macro_value(0, "speed", 0.8)
            .macro_value(0, "ring", 1.5)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.6)
            .part(0, Pp::Level, -3.0),
        Preset::init("Ponticello")
            .engine(0, Bowed)
            .macro_value(0, "position", 0.03)
            .macro_value(0, "pressure", 0.8)
            .macro_value(0, "ring", 1.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.02)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.3)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.3),
        Preset::init("Muted Violin")
            .engine(0, Bowed)
            .macro_value(0, "body", 1.0) // the mute weighs the bridge down: a lower, darker body
            .macro_value(0, "bodymix", 1.0)
            .macro_value(0, "bright", 0.0)
            .macro_value(0, "pressure", 0.3)
            .macro_value(0, "position", 0.18)
            .macro_value(0, "sympathy", 0.0)
            .macro_value(0, "ring", 0.8)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.02)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.01)
            .part(0, Pp::SendReverb, 0.25),
        Preset::init("String Quartet")
            .engine(0, Bowed)
            .macro_value(0, "body", 1.0)
            .macro_value(0, "bowin", 0.4)
            .macro_value(0, "lift", 0.5)
            .macro_value(0, "rosin", 0.3)
            .macro_value(0, "ring", 1.0)
            .part(0, Pp::Voices, 8.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.6)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.35),
        // string tremolo: LFO 1 shakes the bow speed and the level ten times a second,
        // viola bodies in chords
        Preset::init("Tremolo Bows")
            .engine(0, Bowed)
            .macro_value(0, "body", 1.0) // Viola
            .macro_value(0, "speed", 0.5)
            .macro_value(0, "bowin", 0.05)
            .macro_value(0, "lift", 0.2)
            .macro_value(0, "rosin", 0.35)
            .macro_value(0, "ring", 0.8)
            .part(0, Pp::Voices, 8.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 10.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 4.0) // -> Speed
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::route(1, 0), 6.0) // LFO 1
            .part(0, Pp::route(1, 1), 17.0) // -> Level
            .part(0, Pp::route(1, 2), 0.4)
            .part(0, Pp::SendReverb, 0.35),
        // a bowed double bass line: the bass body, a quick bow-in with a bite, mono
        Preset::init("Arco Bass")
            .engine(0, Bowed)
            .macro_value(0, "body", 3.0) // Bass
            .macro_value(0, "pressure", 0.6)
            .macro_value(0, "position", 0.14)
            .macro_value(0, "bowin", 0.04)
            .macro_value(0, "lift", 0.1)
            .macro_value(0, "bite", 0.6)
            .macro_value(0, "bright", 0.3)
            .macro_value(0, "ring", 1.2)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.4)
            .part(0, Pp::Level, 3.0)
            .part(0, Pp::SendReverb, 0.15),
        // flautando: a light, slow bow over the fingerboard, airy and soft; the wheel
        // swells the bow speed
        Preset::init("Flautando")
            .engine(0, Bowed)
            .macro_value(0, "body", 1.0) // Viola
            .macro_value(0, "pressure", 0.15)
            .macro_value(0, "position", 0.3)
            .macro_value(0, "speed", 0.35)
            .macro_value(0, "bowin", 0.6)
            .macro_value(0, "lift", 0.6)
            .macro_value(0, "bright", 0.2)
            .macro_value(0, "bodymix", 0.5)
            .macro_value(0, "rosin", 0.45)
            .macro_value(0, "ring", 1.0)
            .part(0, Pp::Voices, 8.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.8)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 4.0) // -> Speed
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::SendChorus, 0.2)
            .part(0, Pp::SendReverb, 0.45),
        // col legno: the bow tapped on the string near the bridge, a dry knock with a
        // short ring
        Preset::init("Col Legno")
            .engine(0, Bowed)
            .macro_value(0, "pressure", 0.9)
            .macro_value(0, "position", 0.05)
            .macro_value(0, "speed", 0.9)
            .macro_value(0, "bowin", 0.01)
            .macro_value(0, "lift", 0.01)
            .macro_value(0, "bite", 1.0)
            .macro_value(0, "rosin", 0.6)
            .macro_value(0, "bright", 0.7)
            .macro_value(0, "ring", 0.3)
            .part(0, Pp::Voices, 8.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.15)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, 2.0)
            .part(0, Pp::SendReverb, 0.25),
        // a scraping drone: a heavy, rosiny bow at the bridge whose position LFO 1
        // wanders and whose speed LFO 2 swells, with the open strings ringing along
        Preset::init("Grit Drone")
            .engine(0, Bowed)
            .macro_value(0, "body", 2.0) // Cello
            .macro_value(0, "pressure", 1.0)
            .macro_value(0, "position", 0.04)
            .macro_value(0, "speed", 0.7)
            .macro_value(0, "bowin", 0.8)
            .macro_value(0, "rosin", 1.0)
            .macro_value(0, "bright", 0.8)
            .macro_value(0, "sympathy", 1.0)
            .macro_value(0, "ring", 2.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.4)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> Position
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::lfo(1, 1), 0.15)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 4.0) // -> Speed
            .part(0, Pp::route(1, 2), 0.3)
            .part(0, Pp::SendReverb, 0.4),
        // a pinged west-coast percussion voice: each hit opens the gate as far as it is
        // struck, a little fold, the modulator a fifth above
        Preset::init("Bongo Ping")
            .engine(0, West)
            .macro_value(0, "ratio", 3.0) // 1.5
            .macro_value(0, "fm", 0.25)
            .macro_value(0, "fold", 0.4)
            .macro_value(0, "decay", 0.25)
            .macro_value(0, "strike", 0.9)
            .macro_value(0, "velstrike", 0.8)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.15)
            .part(0, Pp::SendReverb, 0.2),
        // a held, folded mono bass: the gate stays open while the key is down, tilted
        // folds for even harmonics, the modulator an octave below
        Preset::init("Folded Bass")
            .engine(0, West)
            .macro_value(0, "ratio", 1.0) // 0.5
            .macro_value(0, "fm", 0.1)
            .macro_value(0, "fold", 0.6)
            .macro_value(0, "symmetry", 0.3)
            .macro_value(0, "ping", 1.0) // Hold
            .macro_value(0, "decay", 0.15)
            .macro_value(0, "strike", 0.75)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -3.0),
        // an inharmonic clang: the modulator at 7× and a little sharp, deep FM, a long
        // ping
        Preset::init("Clang Bell")
            .engine(0, West)
            .macro_value(0, "ratio", 8.0) // 7
            .macro_value(0, "modfine", 30.0)
            .macro_value(0, "fm", 0.6)
            .macro_value(0, "fold", 0.2)
            .macro_value(0, "decay", 2.0)
            .macro_value(0, "strike", 0.9)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 4.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35),
        // a legato lead that growls: the modulator, a little sharp, churns the fold, and
        // LFO 1 sweeps it
        Preset::init("Growl Lead")
            .engine(0, West)
            .macro_value(0, "ratio", 4.0) // 2
            .macro_value(0, "modfine", 4.0)
            .macro_value(0, "fm", 0.1)
            .macro_value(0, "fold", 0.45)
            .macro_value(0, "modfold", 0.7)
            .macro_value(0, "ping", 1.0) // Hold
            .macro_value(0, "decay", 0.3)
            .macro_value(0, "strike", 0.85)
            .macro_value(0, "reso", 0.3)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::lfo(0, 1), 0.7)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 7.0) // -> Fold
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::SendDelay, 0.2),
        // a slow, beating drone: the modulator an octave down and a few cents off, a
        // soft fold, the gate held open, a slow swell and a long reverb
        Preset::init("Wood Drone")
            .engine(0, West)
            .macro_value(0, "ratio", 1.0) // 0.5
            .macro_value(0, "modfine", 7.0)
            .macro_value(0, "fm", 0.15)
            .macro_value(0, "shape", 0.3)
            .macro_value(0, "fold", 0.5)
            .macro_value(0, "ping", 1.0) // Hold
            .macro_value(0, "decay", 1.5)
            .macro_value(0, "strike", 0.7)
            .macro_value(0, "velstrike", 0.3)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::SendReverb, 0.45),
        // a soft triangle pluck: the gate closes only the tone, the part's envelope the
        // level, the modulator an octave up
        Preset::init("Vactrol Pluck")
            .engine(0, West)
            .macro_value(0, "ratio", 4.0) // 2
            .macro_value(0, "fm", 0.15)
            .macro_value(0, "shape", 1.0)
            .macro_value(0, "fold", 0.35)
            .macro_value(0, "symmetry", 0.2)
            .macro_value(0, "lpgmode", 1.0) // Filter
            .macro_value(0, "decay", 0.4)
            .macro_value(0, "strike", 0.8)
            .macro_value(0, "velstrike", 0.5)
            .macro_value(0, "reso", 0.4)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.6)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.2),
        // a slow pad: the gate held open, a beating modulator in unison, folds that
        // LFO 1 breathes in and out, through the chorus
        Preset::init("Folded Pad")
            .engine(0, West)
            .macro_value(0, "ratio", 2.0) // 1
            .macro_value(0, "modfine", 6.0)
            .macro_value(0, "fm", 0.05)
            .macro_value(0, "shape", 0.5)
            .macro_value(0, "fold", 0.35)
            .macro_value(0, "modfold", 0.2)
            .macro_value(0, "ping", 1.0) // Hold
            .macro_value(0, "decay", 1.0)
            .macro_value(0, "strike", 0.6)
            .macro_value(0, "velstrike", 0.2)
            .part(0, Pp::Attack, 1.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::lfo(0, 1), 0.12)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 7.0) // -> Fold
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::SendChorus, 0.5)
            .part(0, Pp::SendReverb, 0.4),
        // a pinged mono bass: every note strikes the gate as hard as it is played, the
        // folds tilted, the modulator an octave down
        Preset::init("Ping Bass")
            .engine(0, West)
            .macro_value(0, "ratio", 1.0) // 0.5
            .macro_value(0, "fm", 0.3)
            .macro_value(0, "fold", 0.5)
            .macro_value(0, "symmetry", 0.4)
            .macro_value(0, "decay", 0.35)
            .macro_value(0, "strike", 0.95)
            .macro_value(0, "velstrike", 0.8)
            .macro_value(0, "reso", 0.2)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -3.0),
        // a tinny metal drum: the modulator at 7×, flat, deep FM and AM, a resonant gate
        // that snaps shut
        Preset::init("Tin Drum")
            .engine(0, West)
            .macro_value(0, "ratio", 8.0) // 7
            .macro_value(0, "modfine", -40.0)
            .macro_value(0, "fm", 0.8)
            .macro_value(0, "am", 0.3)
            .macro_value(0, "fold", 0.6)
            .macro_value(0, "decay", 0.08)
            .macro_value(0, "strike", 1.0)
            .macro_value(0, "velstrike", 0.9)
            .macro_value(0, "reso", 0.6)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.2),
        // a restless texture: a square modulator two octaves down pulses and folds the
        // tone, LFO 1 jumps its tuning every sixteenth, LFO 2 slowly moves the fold
        Preset::init("Static Garden")
            .engine(0, West)
            .macro_value(0, "ratio", 0.0) // 0.25
            .macro_value(0, "modshape", 3.0) // Square
            .macro_value(0, "fm", 0.2)
            .macro_value(0, "am", 0.6)
            .macro_value(0, "fold", 0.5)
            .macro_value(0, "modfold", 0.8)
            .macro_value(0, "ping", 1.0) // Hold
            .macro_value(0, "strike", 0.7)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::lfo(0, 0), 4.0) // S&H
            .part(0, Pp::lfo(0, 2), 7.0) // 1/16
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Mod fine
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::lfo(1, 1), 0.2)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 7.0) // -> Fold
            .part(0, Pp::route(1, 2), 0.3)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.5),
        // the classic sync lead: the peak tears down from a fifth-plus-octaves above on
        // the first note of each phrase, legato with glide, a touch of drive
        Preset::init("Hard Sync Lead")
            .engine(0, Sync)
            .macro_value(0, "sync", 7.0)
            .macro_value(0, "sweep", 30.0)
            .macro_value(0, "sdecay", 0.5)
            .macro_value(0, "tone", 7000.0)
            .macro_value(0, "drive", 0.25)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.004)
            .part(0, Pp::SendDelay, 0.2),
        // a biting mono bass: every note rips down an octave and a half, a sub square
        // underneath
        Preset::init("Rip Bass")
            .engine(0, Sync)
            .macro_value(0, "sync", 12.0)
            .macro_value(0, "sweep", 24.0)
            .macro_value(0, "sdecay", 0.15)
            .macro_value(0, "velsweep", 0.5)
            .macro_value(0, "sub", 0.5)
            .macro_value(0, "tone", 4000.0)
            .macro_value(0, "reso", 0.2)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -3.0),
        // a pulse whose peak dips at the start of each note and climbs back into it
        Preset::init("Rising Sync")
            .engine(0, Sync)
            .macro_value(0, "wave", 1.0) // Pulse
            .macro_value(0, "width", 0.35)
            .macro_value(0, "sync", 24.0)
            .macro_value(0, "sweep", -24.0)
            .macro_value(0, "sattack", 0.12)
            .macro_value(0, "sdecay", 1.2)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.2),
        // brassy poly stabs: a short rip, the master mixed in for body
        Preset::init("Brass Stab")
            .engine(0, Sync)
            .macro_value(0, "sync", 5.0)
            .macro_value(0, "sweep", 18.0)
            .macro_value(0, "sdecay", 0.25)
            .macro_value(0, "master", 0.4)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 0.8)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.25),
        // a metallic bell: a triangle synced a twelfth up, ring-modulated by the master
        Preset::init("Ring Mod Bell")
            .engine(0, Sync)
            .macro_value(0, "wave", 2.0) // Triangle
            .macro_value(0, "sync", 19.0)
            .macro_value(0, "sweep", 0.0)
            .macro_value(0, "ring", 0.8)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35),
        // a slow pad that tears open: the sweep rises over two seconds and falls back
        // over three, LFO 1 drifts the sync, the master underneath
        Preset::init("Slow Tear")
            .engine(0, Sync)
            .macro_value(0, "sync", 7.0)
            .macro_value(0, "sweep", 24.0)
            .macro_value(0, "sattack", 2.0)
            .macro_value(0, "sdecay", 3.0)
            .macro_value(0, "velsweep", 0.0)
            .macro_value(0, "master", 0.3)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::lfo(0, 1), 0.2)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> Sync
            .part(0, Pp::route(0, 2), 0.08)
            .part(0, Pp::SendChorus, 0.5)
            .part(0, Pp::SendReverb, 0.4),
        // a zapping pluck: a narrow pulse ripped down three octaves in 80 ms
        Preset::init("Zap Pluck")
            .engine(0, Sync)
            .macro_value(0, "wave", 1.0) // Pulse
            .macro_value(0, "width", 0.2)
            .macro_value(0, "sync", 19.0)
            .macro_value(0, "sweep", 36.0)
            .macro_value(0, "sdecay", 0.08)
            .macro_value(0, "velsweep", 0.6)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.3),
        // biting keys: a soft touch is round, a hard one rips; the master and a little
        // sub for body
        Preset::init("Bite Keys")
            .engine(0, Sync)
            .macro_value(0, "sync", 5.0)
            .macro_value(0, "sweep", 14.0)
            .macro_value(0, "sdecay", 0.3)
            .macro_value(0, "velsweep", 1.0)
            .macro_value(0, "master", 0.6)
            .macro_value(0, "sub", 0.2)
            .macro_value(0, "tone", 4500.0)
            .macro_value(0, "reso", 0.15)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Decay, 1.5)
            .part(0, Pp::Sustain, 0.4)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -13.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.2),
        // a held note whose sync jumps to a new place every sixteenth (LFO 1, S&H):
        // a stepped, chattering timbre over a steady pitch
        Preset::init("Random Rip")
            .engine(0, Sync)
            .macro_value(0, "sync", 14.0)
            .macro_value(0, "sweep", 0.0)
            .macro_value(0, "tone", 6000.0)
            .macro_value(0, "reso", 0.4)
            .macro_value(0, "drive", 0.3)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::lfo(0, 0), 4.0) // S&H
            .part(0, Pp::lfo(0, 2), 7.0) // 1/16
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> Sync
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::SendDelay, 0.3),
        // a driven pulse lead with a sub, legato; LFO 1 is the vibrato, LFO 2 slowly
        // walks the sync
        Preset::init("Torn Lead")
            .engine(0, Sync)
            .macro_value(0, "wave", 1.0) // Pulse
            .macro_value(0, "width", 0.4)
            .macro_value(0, "sync", 10.0)
            .macro_value(0, "sweep", 14.0)
            .macro_value(0, "sdecay", 0.6)
            .macro_value(0, "sub", 0.3)
            .macro_value(0, "tone", 3500.0)
            .macro_value(0, "reso", 0.5)
            .macro_value(0, "drive", 0.7)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Glide, 0.08)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::lfo(0, 1), 5.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.004)
            .part(0, Pp::lfo(1, 1), 0.4)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 3.0) // -> Sync
            .part(0, Pp::route(1, 2), 0.12)
            .part(0, Pp::SendDelay, 0.2),
        // a shimmering cloud of long glass grains, lightly sprayed and detuned, wide
        Preset::init("Glass Cloud")
            .engine(0, Granular)
            .macro_value(0, "source", 4.0) // Glass
            .macro_value(0, "position", 0.4)
            .macro_value(0, "size", 0.3)
            .macro_value(0, "density", 60.0)
            .macro_value(0, "spray", 0.05)
            .macro_value(0, "jitter", 10.0)
            .macro_value(0, "spread", 1.0)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.4),
        // the choir source scanned slowly, LFO 1 walking the vowels too
        Preset::init("Choir Drift")
            .engine(0, Granular)
            .macro_value(0, "source", 1.0) // Choir
            .macro_value(0, "position", 0.2)
            .macro_value(0, "scan", 0.05)
            .macro_value(0, "size", 0.2)
            .macro_value(0, "density", 40.0)
            .macro_value(0, "spray", 0.03)
            .macro_value(0, "spread", 0.8)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::lfo(0, 1), 0.15)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::SendReverb, 0.45),
        // sparse, glittering bell grains: short and percussive, sprayed, some an octave off
        Preset::init("Bell Dust")
            .engine(0, Granular)
            .macro_value(0, "source", 2.0) // Bells
            .macro_value(0, "position", 0.1)
            .macro_value(0, "size", 0.08)
            .macro_value(0, "density", 15.0)
            .macro_value(0, "scatter", 0.6)
            .macro_value(0, "spray", 0.6)
            .macro_value(0, "octaves", 0.3)
            .macro_value(0, "window", 3.0) // Perc
            .macro_value(0, "spread", 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.35),
        // Env 1 carries each chord's grains from Morph's sine towards its saw
        Preset::init("Morph Pad")
            .engine(0, Granular)
            .macro_value(0, "source", 0.0) // Morph
            .macro_value(0, "position", 0.05)
            .macro_value(0, "size", 0.15)
            .macro_value(0, "density", 40.0)
            .macro_value(0, "spray", 0.02)
            .macro_value(0, "spread", 0.7)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::env(0, 0), 1.2)
            .part(0, Pp::env(0, 1), 0.5)
            .part(0, Pp::env(0, 2), 1.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.8)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.3),
        // a granular breath: tiny, dense, irregular grains of air, half of them backwards
        Preset::init("Air Texture")
            .engine(0, Granular)
            .macro_value(0, "source", 6.0) // Air
            .macro_value(0, "position", 0.5)
            .macro_value(0, "scan", 0.1)
            .macro_value(0, "size", 0.03)
            .macro_value(0, "density", 120.0)
            .macro_value(0, "scatter", 1.0)
            .macro_value(0, "spray", 0.3)
            .macro_value(0, "reverse", 0.5)
            .macro_value(0, "spread", 1.0)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // Synchronous grains of the choir: a buzzy singing voice whose vowels LFO 1 walks
        Preset::init("Formant Voice")
            .engine(0, Granular)
            .macro_value(0, "mode", 1.0) // Synchronous
            .macro_value(0, "source", 1.0) // Choir
            .macro_value(0, "position", 0.1)
            .macro_value(0, "size", 0.008)
            .macro_value(0, "spray", 0.0)
            .macro_value(0, "spread", 0.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::lfo(0, 1), 0.2)
            .part(0, Pp::lfo(0, 3), 1.0) // Global: the vowels walk on across notes
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Position
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::lfo(1, 1), 5.0)
            .part(0, Pp::route(1, 0), 7.0) // LFO 2
            .part(0, Pp::route(1, 1), 19.0) // -> Pitch
            .part(0, Pp::route(1, 2), 0.003)
            .part(0, Pp::SendReverb, 0.3),
        // Synchronous grains of the pulse source as a mono bass; Env 1 kicks the
        // formant up at the start of each note
        Preset::init("Grain Bass")
            .engine(0, Granular)
            .macro_value(0, "mode", 1.0) // Synchronous
            .macro_value(0, "source", 7.0) // Pulse
            .macro_value(0, "position", 0.3)
            .macro_value(0, "size", 0.01)
            .macro_value(0, "formant", -5.0)
            .macro_value(0, "spray", 0.0)
            .macro_value(0, "spread", 0.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.25)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 14.0) // -> Formant
            .part(0, Pp::route(0, 2), 0.3),
        // an organ remade from dense, smooth grains, a little sprayed and detuned: worn
        // and warm
        Preset::init("Dusty Organ")
            .engine(0, Granular)
            .macro_value(0, "source", 5.0) // Organ
            .macro_value(0, "position", 0.5)
            .macro_value(0, "size", 0.1)
            .macro_value(0, "density", 60.0)
            .macro_value(0, "scatter", 0.1)
            .macro_value(0, "spray", 0.03)
            .macro_value(0, "jitter", 4.0)
            .macro_value(0, "window", 1.0) // Gauss
            .macro_value(0, "spread", 0.6)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.2),
        // long swelling string grains, some backwards, scanning slowly: a frozen chord
        Preset::init("Frozen Strings")
            .engine(0, Granular)
            .macro_value(0, "source", 3.0) // Strings
            .macro_value(0, "position", 0.6)
            .macro_value(0, "scan", 0.02)
            .macro_value(0, "size", 0.25)
            .macro_value(0, "density", 30.0)
            .macro_value(0, "spray", 0.15)
            .macro_value(0, "reverse", 0.4)
            .macro_value(0, "window", 4.0) // Swell
            .macro_value(0, "spread", 1.0)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.5),
        // few, long, flat-topped choir grains in strict time, half of them backwards: a
        // stuttering tape loop
        Preset::init("Tape Stutter")
            .engine(0, Granular)
            .macro_value(0, "source", 1.0) // Choir
            .macro_value(0, "position", 0.4)
            .macro_value(0, "size", 0.06)
            .macro_value(0, "density", 8.0)
            .macro_value(0, "scatter", 0.0)
            .macro_value(0, "spray", 0.0)
            .macro_value(0, "reverse", 0.5)
            .macro_value(0, "window", 2.0) // Flat
            .macro_value(0, "spread", 0.8)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendDelay, 0.25),
        // a shimmering halo: organ grains sprayed wide, detuned, most of them an octave
        // up or down
        Preset::init("Octave Halo")
            .engine(0, Granular)
            .macro_value(0, "source", 5.0) // Organ
            .macro_value(0, "position", 0.8)
            .macro_value(0, "size", 0.2)
            .macro_value(0, "density", 80.0)
            .macro_value(0, "spray", 0.4)
            .macro_value(0, "jitter", 25.0)
            .macro_value(0, "octaves", 0.7)
            .macro_value(0, "window", 1.0) // Gauss
            .macro_value(0, "spread", 1.0)
            .part(0, Pp::Attack, 2.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.6),
        // the classic chip lead: a 25 % pulse doubled 8 cents up, with a light vibrato
        Preset::init("Square Lead")
            .engine(0, Chip)
            .macro_value(0, "duty", 1.0) // 25 %
            .macro_value(0, "detune", 8.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.01) // ±12 cents
            .part(0, Pp::SendDelay, 0.2),
        // the stepped 4-bit triangle, crushed to 4 bits
        Preset::init("Triangle Bass")
            .engine(0, Chip)
            .macro_value(0, "wave", 1.0) // Triangle
            .macro_value(0, "bits", 4.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.05)
            .part(0, Pp::Level, -5.0),
        // one key plays a major chord as a 50 Hz arpeggio on a thin 12.5 % pulse
        Preset::init("Tracker Chord")
            .engine(0, Chip)
            .macro_value(0, "duty", 0.0) // 12.5 %
            .macro_value(0, "arp", 3.0) // Major
            .macro_value(0, "arprate", 50.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.6)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendDelay, 0.15),
        // a synced saw torn open by Env 1 at the start of every note
        Preset::init("Sync Sweep")
            .engine(0, Chip)
            .macro_value(0, "wave", 2.0) // Saw
            .macro_value(0, "sync", 1.0)
            .macro_value(0, "modpitch", 0.0)
            .macro_value(0, "bits", 10.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::env(0, 0), 0.0)
            .part(0, Pp::env(0, 1), 0.5)
            .part(0, Pp::env(0, 2), 0.15)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 6.0) // -> Mod pitch
            .part(0, Pp::route(0, 2), 0.45)
            .part(0, Pp::SendDelay, 0.2),
        // a coin or a laser: a square that drops two octaves into each note, at 11 kHz
        Preset::init("Laser Coin")
            .engine(0, Chip)
            .macro_value(0, "duty", 2.0) // 50 %
            .macro_value(0, "sweep", 24.0)
            .macro_value(0, "sweeptime", 0.08)
            .macro_value(0, "rate", 11_000.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -10.0),
        // a chip drum kit from the noise, split at the closed hat's key: Long hiss below
        // for the kick, snare and clap, the Short metallic loop from it up for the hats
        // and cymbal, every hit dropping into its pitch
        Preset::init("Noise Kit")
            .engine(0, Chip)
            .macro_value(0, "wave", 3.0) // Noise
            .macro_value(0, "sweep", 24.0)
            .macro_value(0, "sweeptime", 0.06)
            .part(0, Pp::KeyHi, 41.0)
            .part(0, Pp::Transpose, 24.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.15)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -7.0)
            .part(1, Pp::On, 1.0)
            .engine(1, Chip)
            .macro_value(1, "wave", 3.0)
            .macro_value(1, "noisemode", 1.0) // Short
            .macro_value(1, "sweep", 12.0)
            .macro_value(1, "sweeptime", 0.03)
            .part(1, Pp::KeyLo, 42.0)
            .part(1, Pp::Transpose, 24.0)
            .part(1, Pp::Attack, 0.0)
            .part(1, Pp::Decay, 0.1)
            .part(1, Pp::Sustain, 0.0)
            .part(1, Pp::Release, 0.15)
            .part(1, Pp::Level, -12.0)
            .part(1, Pp::Pan, 0.2),
        // clangy chip bells: a square ring-modulated a twelfth up, ringing out
        Preset::init("Bit Bells")
            .engine(0, Chip)
            .macro_value(0, "duty", 2.0) // 50 %
            .macro_value(0, "ring", 1.0) // On
            .macro_value(0, "modpitch", 19.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.8)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.3),
        // a chip pad: a free pulse whose width LFO 1 sweeps, doubled 12 cents up, slow in
        Preset::init("Pulse Pad")
            .engine(0, Chip)
            .macro_value(0, "duty", 4.0) // Free
            .macro_value(0, "width", 0.5)
            .macro_value(0, "detune", 12.0)
            .macro_value(0, "bits", 12.0)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.3)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 14.0) // -> Width
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::SendChorus, 0.5)
            .part(0, Pp::SendReverb, 0.35),
        // a crunchy saw bass at 6 bits and 16 kHz, each note dropping a fifth into
        // pitch; slides glide
        Preset::init("Bit Bass")
            .engine(0, Chip)
            .macro_value(0, "wave", 2.0) // Saw
            .macro_value(0, "sweep", 7.0)
            .macro_value(0, "sweeptime", 0.03)
            .macro_value(0, "bits", 6.0)
            .macro_value(0, "rate", 16_000.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.4)
            .part(0, Pp::Sustain, 0.6)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::Level, -7.0),
        // chip toms: the stepped triangle dropping an octave and a half into each hit
        Preset::init("Zap Toms")
            .engine(0, Chip)
            .macro_value(0, "wave", 1.0) // Triangle
            .macro_value(0, "sweep", 19.0)
            .macro_value(0, "sweeptime", 0.12)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.15),
        // a power-up: a 25 % pulse that rises two octaves into each note while it
        // flips between the note and its octave
        Preset::init("Power Up")
            .engine(0, Chip)
            .macro_value(0, "duty", 1.0) // 25 %
            .macro_value(0, "sweep", -24.0)
            .macro_value(0, "sweeptime", 0.4)
            .macro_value(0, "arp", 1.0) // Octave
            .macro_value(0, "arprate", 30.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.6)
            .part(0, Pp::Sustain, 0.2)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.2),
        // "one, two, three, four": Cycle counts on each note, sung along the tune
        Preset::init("Count In")
            .engine(0, Speech)
            .macro_value(0, "mode", 1.0) // Cycle
            .macro_value(0, "word", 2.0) // One
            .macro_value(0, "count", 4.0)
            .macro_value(0, "intonation", 0.7)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // a flat robot "hello" on every note: an impulse buzz, monotone, on 6 bits
        Preset::init("Robot Hello")
            .engine(0, Speech)
            .macro_value(0, "word", 6.0) // Hello
            .macro_value(0, "source", 1.0) // Pulse
            .macro_value(0, "intonation", 0.0)
            .macro_value(0, "crunch", 6.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.2),
        // a looping "ooh" on a saw buzz with breath, swelling in: a choir of robots
        Preset::init("Ooh Machine")
            .engine(0, Speech)
            .macro_value(0, "word", 1.0) // Ooh
            .macro_value(0, "end", 2.0) // Loop
            .macro_value(0, "source", 2.0) // Saw
            .macro_value(0, "hiss", 0.2)
            .macro_value(0, "rate", 12_000.0)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.35),
        // every key of the octave speaks its own word, short and dry at 8 kHz
        Preset::init("Speak Keys")
            .engine(0, Speech)
            .macro_value(0, "mode", 2.0) // Key
            .macro_value(0, "speed", 1.4)
            .macro_value(0, "end", 1.0) // Silence
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0),
        // "morph" slowed to a crawl and scrubbed back and forth by LFO 1
        Preset::init("Morph Scrub")
            .engine(0, Speech)
            .macro_value(0, "word", 9.0) // Morph
            .macro_value(0, "speed", 0.25)
            .macro_value(0, "start", 0.1)
            .macro_value(0, "end", 2.0) // Loop
            .macro_value(0, "hiss", 0.03)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::lfo(0, 1), 0.2)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 5.0) // -> Start
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::SendReverb, 0.2),
        // a giant saying "no" on every note: big, dark formants on a saw buzz, mono
        Preset::init("Big Voice")
            .engine(0, Speech)
            .macro_value(0, "word", 8.0) // No
            .macro_value(0, "source", 2.0) // Saw
            .macro_value(0, "size", 0.75)
            .macro_value(0, "intonation", 0.2)
            .macro_value(0, "hiss", 0.05)
            .macro_value(0, "rate", 12_000.0)
            .macro_value(0, "crunch", 12.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // "yeah" as a legato lead, a little quick, on a crunchy impulse buzz with vibrato
        Preset::init("Yeah Lead")
            .engine(0, Speech)
            .macro_value(0, "word", 12.0) // Yeah
            .macro_value(0, "source", 1.0) // Pulse
            .macro_value(0, "speed", 1.2)
            .macro_value(0, "intonation", 0.3)
            .macro_value(0, "crunch", 8.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::GlideMode, 1.0)
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.006)
            .part(0, Pp::SendDelay, 0.25),
        // a whispered "ah" looping in chords: all breath, a small bright voice, clean
        Preset::init("Hush Choir")
            .engine(0, Speech)
            .macro_value(0, "word", 0.0) // Ah
            .macro_value(0, "end", 2.0) // Loop
            .macro_value(0, "hiss", 1.0)
            .macro_value(0, "size", 1.15)
            .macro_value(0, "rate", 16_000.0)
            .macro_value(0, "crunch", 16.0)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.5),
        // a word for every key, spoken fast and cut short at 6 kHz and 6 bits: a
        // talking drum kit
        Preset::init("Beat Talk")
            .engine(0, Speech)
            .macro_value(0, "mode", 2.0) // Key
            .macro_value(0, "speed", 2.5)
            .macro_value(0, "end", 1.0) // Silence
            .macro_value(0, "source", 1.0) // Pulse
            .macro_value(0, "intonation", 0.0)
            .macro_value(0, "rate", 6000.0)
            .macro_value(0, "crunch", 6.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.05)
            .part(0, Pp::Level, -5.0),
        // "go, stop" in turn on each note, slow and sung with a big contour, echoing
        Preset::init("Go Stop")
            .engine(0, Speech)
            .macro_value(0, "mode", 1.0) // Cycle
            .macro_value(0, "word", 10.0) // Go
            .macro_value(0, "count", 2.0)
            .macro_value(0, "speed", 0.8)
            .macro_value(0, "source", 2.0) // Saw
            .macro_value(0, "size", 0.85)
            .macro_value(0, "intonation", 1.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.3),
        // the theremin: a hand that swoops and overshoots each leap, a vibrato that
        // grows in after half a second; the wheel widens it
        Preset::init("Theremin")
            .engine(0, Theremin)
            .macro_value(0, "hand", 0.5)
            .macro_value(0, "vibrato", 40.0)
            .macro_value(0, "vibdelay", 0.5)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.08)
            .part(0, Pp::VelCurve, 0.0) // Soft
            .part(0, Pp::Attack, 0.08)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 9.0) // -> Vibrato
            .part(0, Pp::route(0, 2), 0.4)
            .part(0, Pp::SendReverb, 0.25),
        // the 1950s flying saucer: a thick, warm theremin with a wide, fast vibrato
        // through dripping springs
        Preset::init("Space Signal")
            .engine(0, Theremin)
            .macro_value(0, "warmth", 0.6)
            .macro_value(0, "hand", 0.6)
            .macro_value(0, "scoop", 60.0)
            .macro_value(0, "vibrato", 120.0)
            .macro_value(0, "vibrate", 7.0)
            .macro_value(0, "vibdelay", 0.2)
            .macro_value(0, "diffuser", 1.0) // Springs
            .macro_value(0, "diffmix", 0.4)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.15)
            .part(0, Pp::VelCurve, 0.0)
            .part(0, Pp::Attack, 0.1)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.3),
        // the ondes' sine with its octave stop, into a palm of strings that ring along
        Preset::init("Ondes Palm")
            .engine(0, Theremin)
            .macro_value(0, "wave", 1.0) // Sine
            .macro_value(0, "octave", 0.2)
            .macro_value(0, "hand", 0.2)
            .macro_value(0, "scoop", 20.0)
            .macro_value(0, "vibrato", 25.0)
            .macro_value(0, "vibdelay", 0.3)
            .macro_value(0, "diffuser", 3.0) // Palm
            .macro_value(0, "diffmix", 0.5)
            .part(0, Pp::VelCurve, 0.0)
            .part(0, Pp::Attack, 0.03)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.2),
        // the hollow stop through a metal gong that rings on at its own pitches
        Preset::init("Gong Ondes")
            .engine(0, Theremin)
            .macro_value(0, "wave", 2.0) // Hollow
            .macro_value(0, "hand", 0.2)
            .macro_value(0, "scoop", 20.0)
            .macro_value(0, "vibrato", 30.0)
            .macro_value(0, "diffuser", 2.0) // Gong
            .macro_value(0, "diffmix", 0.6)
            .part(0, Pp::VelCurve, 0.0)
            .part(0, Pp::Attack, 0.03)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.15),
        // the nasal stop, thin and reedy, with a body at 1.4 kHz; pressing harder swells it
        Preset::init("Nasal Ondes")
            .engine(0, Theremin)
            .macro_value(0, "wave", 4.0) // Nasal
            .macro_value(0, "formant", 1400.0)
            .macro_value(0, "formantamt", 0.5)
            .macro_value(0, "hand", 0.25)
            .macro_value(0, "scoop", 25.0)
            .macro_value(0, "vibrato", 30.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::VelCurve, 0.0)
            .part(0, Pp::Attack, 0.04)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::route(0, 0), 4.0) // Pressure
            .part(0, Pp::route(0, 1), 17.0) // -> Level
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::SendReverb, 0.2),
        // the bowed stop as a mono bass: an exact hand, no vibrato, warm, a low body
        Preset::init("Hum Bass")
            .engine(0, Theremin)
            .macro_value(0, "wave", 3.0) // Bowed
            .macro_value(0, "warmth", 0.7)
            .macro_value(0, "air", 0.0)
            .macro_value(0, "formant", 500.0)
            .macro_value(0, "formantamt", 0.5)
            .macro_value(0, "hand", 0.0)
            .macro_value(0, "scoop", 10.0)
            .macro_value(0, "vibrato", 0.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -3.0),
        // airy sine chords with the octave stop, each note scooping up, through the
        // springs and the chorus
        Preset::init("Ghost Pad")
            .engine(0, Theremin)
            .macro_value(0, "wave", 1.0) // Sine
            .macro_value(0, "warmth", 0.2)
            .macro_value(0, "octave", 0.5)
            .macro_value(0, "air", 0.25)
            .macro_value(0, "hand", 0.1)
            .macro_value(0, "scoop", 50.0)
            .macro_value(0, "vibrato", 20.0)
            .macro_value(0, "vibdelay", 1.0)
            .macro_value(0, "diffuser", 1.0) // Springs
            .macro_value(0, "diffmix", 0.5)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.5),
        // a breathy whistle an octave up, a loose hand that swoops far into each note, a
        // slow vibrato, in a long room
        Preset::init("Night Whistle")
            .engine(0, Theremin)
            .macro_value(0, "air", 0.3)
            .macro_value(0, "hand", 0.9)
            .macro_value(0, "scoop", 120.0)
            .macro_value(0, "vibrato", 60.0)
            .macro_value(0, "vibrate", 4.0)
            .macro_value(0, "vibdelay", 0.2)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.25)
            .part(0, Pp::VelCurve, 0.0)
            .part(0, Pp::Attack, 0.15)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.5),
        // the bowed stop plucked short into the springs, which ring on after it
        Preset::init("Spring Pluck")
            .engine(0, Theremin)
            .macro_value(0, "wave", 3.0) // Bowed
            .macro_value(0, "warmth", 0.4)
            .macro_value(0, "hand", 0.0)
            .macro_value(0, "scoop", 0.0)
            .macro_value(0, "vibrato", 0.0)
            .macro_value(0, "diffuser", 1.0) // Springs
            .macro_value(0, "diffmix", 0.6)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.4)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, 0.0),
        // a bowed saw blade: a pure, wavering sine that slides between notes and wobbles
        // early and wide
        Preset::init("Singing Saw")
            .engine(0, Theremin)
            .macro_value(0, "wave", 1.0) // Sine
            .macro_value(0, "warmth", 0.1)
            .macro_value(0, "air", 0.1)
            .macro_value(0, "formant", 2000.0)
            .macro_value(0, "formantamt", 0.2)
            .macro_value(0, "hand", 0.5)
            .macro_value(0, "scoop", 40.0)
            .macro_value(0, "vibrato", 45.0)
            .macro_value(0, "vibrate", 5.5)
            .macro_value(0, "vibdelay", 0.15)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.12)
            .part(0, Pp::VelCurve, 0.0)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // the sitar: Yaman on C#, a buzzing bridge and a ringing taraf; Legato with a
        // glide and a Bend range of 5 for meend
        Preset::init("Sitar")
            .engine(0, Sitar)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.12)
            .part(0, Pp::BendRange, 5.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 4.0)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.2),
        // the 1960s pop sitar: all buzz, struck hard near the bridge, short
        Preset::init("Bright Jawari")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 1.0)
            .macro_value(0, "pluck", 1.0)
            .macro_value(0, "position", 0.04)
            .macro_value(0, "sustain", 2.0)
            .macro_value(0, "mute", 0.3)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::BendRange, 5.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.15)
            .part(0, Pp::SendReverb, 0.15),
        // a soft buzz into a loud, long taraf on A: the sympathetic strings hum on
        Preset::init("Taraf Drone")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 0.3)
            .macro_value(0, "sa", 9.0) // A
            .macro_value(0, "raga", 0.0) // Bilawal
            .macro_value(0, "taraf", 1.0)
            .macro_value(0, "tarafdecay", 12.0)
            .macro_value(0, "chikari", 0.5)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 6.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // Bhairavi on D, plucked in arpeggios, each note muted short
        Preset::init("Raga Arp")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 0.5)
            .macro_value(0, "sa", 2.0) // D
            .macro_value(0, "raga", 5.0) // Bhairavi
            .macro_value(0, "mute", 0.15)
            .macro_value(0, "taraf", 0.5)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.2),
        // the bass sitar: lower, rounder and longer, with a big gourd
        Preset::init("Dark Surbahar")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 0.4)
            .macro_value(0, "pluck", 0.4)
            .macro_value(0, "position", 0.12)
            .macro_value(0, "damping", 0.6)
            .macro_value(0, "sustain", 12.0)
            .macro_value(0, "body", 0.8)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::BendRange, 5.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.15),
        // plucked chords that swell in instead of striking, a soft buzz and a loud,
        // long taraf, in a wide room
        Preset::init("Bloom Strings")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 0.3)
            .macro_value(0, "pluck", 0.5)
            .macro_value(0, "sustain", 15.0)
            .macro_value(0, "taraf", 0.9)
            .macro_value(0, "tarafdecay", 10.0)
            .macro_value(0, "chikari", 0.0)
            .macro_value(0, "body", 0.6)
            .part(0, Pp::Attack, 0.25)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.5),
        // no buzz, no taraf: a bright, dry wire plucked near the bridge and muted fast
        Preset::init("Dry Wire")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 0.0)
            .macro_value(0, "pluck", 0.9)
            .macro_value(0, "position", 0.05)
            .macro_value(0, "damping", 0.8)
            .macro_value(0, "sustain", 1.0)
            .macro_value(0, "mute", 0.08)
            .macro_value(0, "taraf", 0.0)
            .macro_value(0, "chikari", 0.0)
            .macro_value(0, "body", 0.2)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0),
        // a buzzing slide lead in Asavari on A: legato with a long glide, the taraf
        // answering
        Preset::init("Slide Sitar")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 0.8)
            .macro_value(0, "pluck", 0.8)
            .macro_value(0, "sustain", 8.0)
            .macro_value(0, "sa", 9.0) // A
            .macro_value(0, "raga", 4.0) // Asavari
            .macro_value(0, "taraf", 0.6)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.15)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.15),
        // rhythm strokes: the drone strings loud on every note, each muted quickly
        Preset::init("Chikari Strum")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 0.7)
            .macro_value(0, "pluck", 1.0)
            .macro_value(0, "sustain", 3.0)
            .macro_value(0, "mute", 0.08)
            .macro_value(0, "taraf", 0.3)
            .macro_value(0, "chikari", 1.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.15),
        // Marwa on C: the sympathetic strings ring loud and long on its sharp fourth and
        // flat second, through the delay and a long reverb
        Preset::init("Marwa Dusk")
            .engine(0, Sitar)
            .macro_value(0, "jawari", 0.5)
            .macro_value(0, "damping", 0.5)
            .macro_value(0, "sustain", 10.0)
            .macro_value(0, "sa", 0.0) // C
            .macro_value(0, "raga", 9.0) // Marwa
            .macro_value(0, "taraf", 1.0)
            .macro_value(0, "tarafdecay", 15.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 5.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.5),
        // Bellows: a Paris musette accordion, three middle reeds beating at 6 Hz, the mod
        // wheel on the bellows
        Preset::init("Paris Musette")
            .engine(0, Reed)
            .macro_value(0, "register", 4.0)
            .macro_value(0, "musette", 6.0)
            .macro_value(0, "pressure", 0.1)
            .macro_value(0, "bright", 0.55)
            .macro_value(0, "air", 0.1)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 4.0) // -> Pressure
            .part(0, Pp::route(0, 2), 0.9)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.2),
        // a hand-pumped harmonium: soft reeds an octave apart in a wooden box, slow to
        // speak, the bellows turning every 2.5 s
        Preset::init("Harmonium")
            .engine(0, Reed)
            .macro_value(0, "kind", 2.0)
            .macro_value(0, "register", 7.0)
            .macro_value(0, "pressure", 0.65)
            .macro_value(0, "bright", 0.35)
            .macro_value(0, "speak", 0.06)
            .macro_value(0, "chamber", 0.6)
            .macro_value(0, "air", 0.2)
            .macro_value(0, "wear", 0.3)
            .macro_value(0, "reversal", 2.5)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.25),
        // a blues harp: Legato, the breath (velocity and pressure) on the bellows, hard
        // notes bending on the draw holes, breathy and sagging
        Preset::init("Blues Harp")
            .engine(0, Reed)
            .macro_value(0, "kind", 1.0)
            .macro_value(0, "register", 0.0)
            .macro_value(0, "pressure", 0.45)
            .macro_value(0, "bright", 0.6)
            .macro_value(0, "air", 0.3)
            .macro_value(0, "chamber", 0.7)
            .macro_value(0, "sag", 1.0)
            .macro_value(0, "speak", 0.02)
            .macro_value(0, "holebend", 0.5)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 4.0) // -> Pressure
            .part(0, Pp::route(0, 2), 0.55)
            .part(0, Pp::route(1, 0), 4.0) // Pressure
            .part(0, Pp::route(1, 1), 4.0) // -> Pressure
            .part(0, Pp::route(1, 2), 0.5)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::BendRange, 2.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.15),
        // dry tango reeds: an octave down and at pitch, no musette, quick to speak, a deep
        // chamber
        Preset::init("Tango Reeds")
            .engine(0, Reed)
            .macro_value(0, "register", 7.0)
            .macro_value(0, "musette", 0.0)
            .macro_value(0, "pressure", 0.8)
            .macro_value(0, "bright", 0.7)
            .macro_value(0, "speak", 0.01)
            .macro_value(0, "chamber", 0.7)
            .macro_value(0, "air", 0.1)
            .macro_value(0, "width", 0.3)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.12),
        // a reed bass: the low reed at pitch with the middle reed an octave up, Mono
        Preset::init("Reed Bass")
            .engine(0, Reed)
            .macro_value(0, "register", 7.0)
            .macro_value(0, "musette", 0.0)
            .macro_value(0, "pressure", 0.75)
            .macro_value(0, "bright", 0.45)
            .macro_value(0, "speak", 0.015)
            .macro_value(0, "chamber", 0.8)
            .macro_value(0, "width", 0.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.05)
            .part(0, Pp::Level, -5.0),
        // a musette waltz: the left hand on Stradella buttons below key 72, the right hand
        // on three beating reeds above, the bellows turning every two bars at 160 BPM
        Preset::init("Musette Waltz")
            .engine(0, Reed)
            .macro_value(0, "buttons", 1.0)
            .macro_value(0, "musette", 4.0)
            .macro_value(0, "pressure", 0.6)
            .macro_value(0, "bright", 0.45)
            .macro_value(0, "reversal", 2.25)
            .part(0, Pp::KeyHi, 71.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::Level, -14.0)
            .part(1, Pp::On, 1.0)
            .engine(1, Reed)
            .macro_value(1, "register", 4.0)
            .macro_value(1, "musette", 6.0)
            .macro_value(1, "pressure", 0.75)
            .macro_value(1, "bright", 0.55)
            .macro_value(1, "width", 0.6)
            .macro_value(1, "reversal", 2.25)
            .part(1, Pp::KeyLo, 72.0)
            .part(1, Pp::Attack, 0.008)
            .part(1, Pp::Sustain, 1.0)
            .part(1, Pp::Release, 0.1)
            .part(1, Pp::Level, -10.0)
            .part(1, Pp::SendReverb, 0.2),
        // a drone box: harmonium reeds an octave apart, pumped by hand about every three
        // seconds, worn and breathy
        Preset::init("Drone Box")
            .engine(0, Reed)
            .macro_value(0, "kind", 2.0)
            .macro_value(0, "register", 6.0)
            .macro_value(0, "pressure", 0.5)
            .macro_value(0, "bright", 0.3)
            .macro_value(0, "speak", 0.15)
            .macro_value(0, "chamber", 0.8)
            .macro_value(0, "air", 0.35)
            .macro_value(0, "wear", 0.4)
            .macro_value(0, "width", 0.7)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.3)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 4.0) // -> Pressure
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.35),
        // every reed on (Master), a slow musette and a soft bellows shake: a wide reed pad
        Preset::init("Grand Bellows")
            .engine(0, Reed)
            .macro_value(0, "register", 9.0)
            .macro_value(0, "musette", 3.0)
            .macro_value(0, "pressure", 0.55)
            .macro_value(0, "bright", 0.4)
            .macro_value(0, "speak", 0.08)
            .macro_value(0, "chamber", 0.6)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 4.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 4.0) // -> Pressure
            .part(0, Pp::route(0, 2), 0.08)
            .part(0, Pp::Attack, 0.25)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::SendChorus, 0.2)
            .part(0, Pp::SendReverb, 0.35),
        // the high reed alone, played an octave down: a thin, whistling mono lead
        Preset::init("Piccolo Reed")
            .engine(0, Reed)
            .macro_value(0, "register", 2.0)
            .macro_value(0, "musette", 0.0)
            .macro_value(0, "pressure", 0.7)
            .macro_value(0, "bright", 0.6)
            .macro_value(0, "speak", 0.01)
            .macro_value(0, "air", 0.2)
            .macro_value(0, "chamber", 0.3)
            .macro_value(0, "width", 0.0)
            .part(0, Pp::lfo(0, 1), 5.5)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.012)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.04)
            .part(0, Pp::Transpose, -12.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.2),
        // a harmonica played as chords, the hands opening and closing over it
        Preset::init("Cupped Hands")
            .engine(0, Reed)
            .macro_value(0, "kind", 1.0)
            .macro_value(0, "register", 0.0)
            .macro_value(0, "pressure", 0.5)
            .macro_value(0, "bright", 0.5)
            .macro_value(0, "air", 0.4)
            .macro_value(0, "chamber", 0.9)
            .macro_value(0, "holebend", 0.0)
            .macro_value(0, "speak", 0.02)
            .part(0, Pp::lfo(0, 1), 5.0)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 17.0) // -> Level
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::route(1, 0), 1.0) // Velocity
            .part(0, Pp::route(1, 1), 4.0) // -> Pressure
            .part(0, Pp::route(1, 2), 0.3)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.2),
        // a street accordion: middle and high reeds, old and sagging, bright and quick for
        // short, punchy chords
        Preset::init("Busker")
            .engine(0, Reed)
            .macro_value(0, "register", 5.0)
            .macro_value(0, "musette", 2.0)
            .macro_value(0, "pressure", 0.75)
            .macro_value(0, "bright", 0.75)
            .macro_value(0, "speak", 0.005)
            .macro_value(0, "wear", 0.6)
            .macro_value(0, "sag", 0.6)
            .macro_value(0, "chamber", 0.3)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 4.0) // -> Pressure
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.04)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.1),
        // Undertow: a shoreline, long waves singing the note, each a little different
        Preset::init("Shoreline")
            .engine(0, Undertow)
            .macro_value(0, "period", 7.0)
            .macro_value(0, "pitch", 0.9)
            .macro_value(0, "variance", 0.4)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.45),
        // a chord where each note breaks on its own: short waves, a major triad in each
        Preset::init("Night Swell")
            .engine(0, Undertow)
            .macro_value(0, "period", 3.0)
            .macro_value(0, "voicing", 3.0)
            .macro_value(0, "stagger", 1.0)
            .macro_value(0, "pitch", 0.85)
            .macro_value(0, "crest", 5000.0)
            .macro_value(0, "foam", 0.3)
            .part(0, Pp::Attack, 0.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -14.0)
            .part(0, Pp::SendReverb, 0.4),
        // an airy lead: each note starts at the crest of a short, steep wave and sprays
        Preset::init("Spray Lead")
            .engine(0, Undertow)
            .macro_value(0, "period", 0.8)
            .macro_value(0, "start", 0.67)
            .macro_value(0, "steep", 0.8)
            .macro_value(0, "foam", 0.7)
            .macro_value(0, "pitch", 0.95)
            .macro_value(0, "variance", 0.2)
            .macro_value(0, "calm", 0.25)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.3),
        // a breaker bass: each note hits at the crest of a short wave, root and octave
        Preset::init("Breaker Bass")
            .engine(0, Undertow)
            .macro_value(0, "period", 0.6)
            .macro_value(0, "start", 0.55)
            .macro_value(0, "voicing", 1.0)
            .macro_value(0, "pitch", 0.95)
            .macro_value(0, "calm", 0.0)
            .macro_value(0, "crest", 3000.0)
            .macro_value(0, "foam", 0.2)
            .macro_value(0, "variance", 0.0)
            .macro_value(0, "width", 0.3)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -4.0),
        // a tide pool: tiny, uneven waves on root and fifth, spread wide
        Preset::init("Tide Pool")
            .engine(0, Undertow)
            .macro_value(0, "period", 0.5)
            .macro_value(0, "voicing", 2.0)
            .macro_value(0, "variance", 0.8)
            .macro_value(0, "start", 0.4)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "foam", 0.5)
            .macro_value(0, "pitch", 0.9)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.3),
        // spray off the top of a breaking wave, almost no pitch: short splashes to play as
        // percussion
        Preset::init("Spindrift")
            .engine(0, Undertow)
            .macro_value(0, "period", 0.5)
            .macro_value(0, "start", 0.6)
            .macro_value(0, "steep", 0.9)
            .macro_value(0, "pitch", 0.3)
            .macro_value(0, "foam", 1.0)
            .macro_value(0, "crest", 12_000.0)
            .macro_value(0, "backwash", 0.2)
            .macro_value(0, "calm", 0.0)
            .macro_value(0, "variance", 0.5)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2),
        // gentle, steady waves ringing root and octave, never quite calm: an organ of surf
        Preset::init("Surf Organ")
            .engine(0, Undertow)
            .macro_value(0, "period", 1.5)
            .macro_value(0, "steep", 0.2)
            .macro_value(0, "variance", 0.1)
            .macro_value(0, "pitch", 1.0)
            .macro_value(0, "voicing", 1.0)
            .macro_value(0, "crest", 3000.0)
            .macro_value(0, "swell", 800.0)
            .macro_value(0, "foam", 0.05)
            .macro_value(0, "backwash", 0.1)
            .macro_value(0, "drag", 5.0)
            .macro_value(0, "calm", 0.92)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.3),
        // a storm: steep, uneven breakers crashing in a roar of foam, the backwash dragging
        // the pitch far down
        Preset::init("Storm Surge")
            .engine(0, Undertow)
            .macro_value(0, "period", 2.5)
            .macro_value(0, "start", 0.3)
            .macro_value(0, "steep", 1.0)
            .macro_value(0, "variance", 0.8)
            .macro_value(0, "pitch", 0.5)
            .macro_value(0, "crest", 14_000.0)
            .macro_value(0, "swell", 200.0)
            .macro_value(0, "foam", 1.0)
            .macro_value(0, "backwash", 0.9)
            .macro_value(0, "drag", 80.0)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.5),
        // each note starts in the backwash, its pitch sinking a semitone as the water pulls
        // back: a sliding mono lead
        Preset::init("Riptide")
            .engine(0, Undertow)
            .macro_value(0, "period", 1.2)
            .macro_value(0, "start", 0.75)
            .macro_value(0, "pitch", 0.95)
            .macro_value(0, "backwash", 1.0)
            .macro_value(0, "drag", 100.0)
            .macro_value(0, "calm", 0.3)
            .macro_value(0, "foam", 0.1)
            .macro_value(0, "variance", 0.1)
            .macro_value(0, "width", 0.4)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // a deep current: long, dark, slow waves on root and fifth, each note rolling in on
        // its own
        Preset::init("Deep Current")
            .engine(0, Undertow)
            .macro_value(0, "period", 9.0)
            .macro_value(0, "variance", 0.5)
            .macro_value(0, "stagger", 0.8)
            .macro_value(0, "pitch", 1.0)
            .macro_value(0, "voicing", 2.0)
            .macro_value(0, "crest", 1200.0)
            .macro_value(0, "swell", 150.0)
            .macro_value(0, "foam", 0.0)
            .macro_value(0, "backwash", 0.3)
            .macro_value(0, "calm", 0.85)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // Fern: an Arch frond whose detail grows in over 3 s as the note holds
        Preset::init("Fiddlehead")
            .engine(0, Fern)
            .macro_value(0, "depth", 6.0)
            .macro_value(0, "rough", 0.55)
            .macro_value(0, "unfurl", 3.0)
            .macro_value(0, "width", 0.5)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // a Leaf drawn from four copies of a zigzag: a bright, reedy organ
        Preset::init("Koch Organ")
            .engine(0, Fern)
            .macro_value(0, "mode", 1.0)
            .macro_value(0, "seed", 2.0)
            .macro_value(0, "branches", 4.0)
            .macro_value(0, "rough", 0.45)
            .macro_value(0, "depth", 6.0)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.2),
        // octave fronds sliding up for ever: a slow saw on Zoom
        Preset::init("Endless Frond")
            .engine(0, Fern)
            .macro_value(0, "depth", 7.0)
            .macro_value(0, "rough", 0.6)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::lfo(0, 0), 2.0) // Saw
            .part(0, Pp::lfo(0, 1), 0.05)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 8.0) // -> Zoom
            .part(0, Pp::route(0, 2), 0.5)
            .macro_value(0, "zoom", 0.5) // the saw swings Zoom from 0 to 1
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // a rough, buzzing Leaf lead: Roughness high, Twist full, Mono with glide
        Preset::init("Bramble Lead")
            .engine(0, Fern)
            .macro_value(0, "mode", 1.0)
            .macro_value(0, "rough", 0.85)
            .macro_value(0, "twist", 1.0)
            .macro_value(0, "depth", 6.0)
            .macro_value(0, "tone", 7000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 4.0) // -> Roughness
            .part(0, Pp::route(0, 2), 0.15)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2),
        // inharmonic bells: copies 2.76 apart, five deep, a short decay
        Preset::init("Ratio Bells")
            .engine(0, Fern)
            .macro_value(0, "ratio", 2.76)
            .macro_value(0, "depth", 5.0)
            .macro_value(0, "rough", 0.5)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.3),
        // a ramp's harmonics copied an octave apart, four deep, the top softened: a full,
        // buzzy mono bass
        Preset::init("Frond Bass")
            .engine(0, Fern)
            .macro_value(0, "seed", 1.0)
            .macro_value(0, "depth", 4.0)
            .macro_value(0, "rough", 0.35)
            .macro_value(0, "tone", 2000.0)
            .macro_value(0, "width", 0.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -6.0),
        // a Leaf of steps on two branches, decaying: soft, woody electric keys
        Preset::init("Stair Keys")
            .engine(0, Fern)
            .macro_value(0, "mode", 1.0)
            .macro_value(0, "seed", 3.0)
            .macro_value(0, "branches", 2.0)
            .macro_value(0, "depth", 4.0)
            .macro_value(0, "rough", 0.35)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 4.0) // -> Roughness
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.25)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.2),
        // fronds a twelfth apart, half twisted, the twist drifting: a soft, hollow pad
        Preset::init("Moss Pad")
            .engine(0, Fern)
            .macro_value(0, "ratio", 3.0)
            .macro_value(0, "depth", 5.0)
            .macro_value(0, "rough", 0.45)
            .macro_value(0, "twist", 0.5)
            .macro_value(0, "unfurl", 1.5)
            .macro_value(0, "tone", 5000.0)
            .macro_value(0, "width", 0.8)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.15)
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 7.0) // -> Twist
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.4),
        // a zigzag Leaf whose roughness snaps shut after the attack: a bright, clicky pluck
        Preset::init("Spore Pluck")
            .engine(0, Fern)
            .macro_value(0, "mode", 1.0)
            .macro_value(0, "seed", 2.0)
            .macro_value(0, "branches", 3.0)
            .macro_value(0, "depth", 5.0)
            .macro_value(0, "rough", 0.3)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.2)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 4.0) // -> Roughness
            .part(0, Pp::route(0, 2), 0.45)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Decay, 0.6)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.25),
        // fronds packed 1.25 apart, eight deep and rough, slowly zooming: a dense, glinting
        // cluster
        Preset::init("Thicket")
            .engine(0, Fern)
            .macro_value(0, "ratio", 1.25)
            .macro_value(0, "depth", 8.0)
            .macro_value(0, "rough", 0.8)
            .macro_value(0, "twist", 0.3)
            .macro_value(0, "unfurl", 4.0)
            .macro_value(0, "zoom", 0.3)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::lfo(0, 1), 0.3)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 8.0) // -> Zoom
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.4),
        // Ratchet: every note of a chord ticks at its own rate, a five-in-eight accent
        Preset::init("Clockwork")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 5.0)
            .macro_value(0, "rests", 0.75)
            .macro_value(0, "ring", 0.03)
            .macro_value(0, "gpitch", 12.0)
            .macro_value(0, "width", 0.5)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.15),
        // a held fifth as three against two, ringing pings, never quite locked (Snap 0)
        Preset::init("Phase Drift")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 5.0)
            .macro_value(0, "steps", 1.0)
            .macro_value(0, "ring", 0.4)
            .macro_value(0, "gpitch", 12.0)
            .macro_value(0, "tone", 5000.0)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.35),
        // each note starts as a rhythm and speeds up into a tone: Env 1 pulls Divide to 0
        Preset::init("Rhythm to Tone")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 6.0)
            .macro_value(0, "steps", 1.0)
            .macro_value(0, "ring", 0.05)
            .macro_value(0, "tone", 6000.0)
            .macro_value(0, "width", 0.2)
            .part(0, Pp::env(0, 0), 0.5)
            .part(0, Pp::env(0, 1), 1.0)
            .part(0, Pp::env(0, 2), 1.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 1.0) // -> Divide
            .part(0, Pp::route(0, 2), -0.6)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.15),
        // ticks at the note's own pitch, three accents in eight chirps: a sub-harmonic growl
        Preset::init("Gear Bass")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 0.0)
            .macro_value(0, "hits", 3.0)
            .macro_value(0, "rests", 0.5)
            .macro_value(0, "grain", 2.0)
            .macro_value(0, "ring", 0.02)
            .macro_value(0, "tone", 2500.0)
            .macro_value(0, "width", 0.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -6.0),
        // noise ticks, seven in sixteen with a swing, each stream from its own note-on
        Preset::init("Tick Arp")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 5.0)
            .macro_value(0, "lock", 0.0)
            .macro_value(0, "steps", 16.0)
            .macro_value(0, "hits", 7.0)
            .macro_value(0, "rests", 0.5)
            .macro_value(0, "swing", 0.2)
            .macro_value(0, "grain", 1.0)
            .macro_value(0, "ring", 0.08)
            .macro_value(0, "width", 0.7)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.25),
        // noise ticks three octaves below the note, fading: every low hit becomes a roll
        Preset::init("Ratchet Roll")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 2.0)
            .macro_value(0, "steps", 4.0)
            .macro_value(0, "hits", 1.0)
            .macro_value(0, "rests", 0.15)
            .macro_value(0, "humanize", 0.2)
            .macro_value(0, "grain", 1.0)
            .macro_value(0, "ring", 0.08)
            .macro_value(0, "tone", 7000.0)
            .macro_value(0, "width", 0.5)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 2.0)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.25),
        // short beeps an octave up, five accents in eight: a mono lead that taps out code
        Preset::init("Telegraph")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 6.0)
            .macro_value(0, "steps", 8.0)
            .macro_value(0, "hits", 5.0)
            .macro_value(0, "rests", 0.85)
            .macro_value(0, "gpitch", 12.0)
            .macro_value(0, "ring", 0.04)
            .macro_value(0, "tone", 7000.0)
            .macro_value(0, "width", 0.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.3),
        // ringing pings at random times around each note of a chord: a glittering pad
        Preset::init("Hailstones")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 5.0)
            .macro_value(0, "lock", 0.0)
            .macro_value(0, "rests", 0.4)
            .macro_value(0, "humanize", 1.0)
            .macro_value(0, "gpitch", 12.0)
            .macro_value(0, "ring", 0.3)
            .macro_value(0, "tone", 9000.0)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // long bell pings two octaves up, three in seven, locked to pure ratios: a slow,
        // clockwork music box
        Preset::init("Escapement")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 6.0)
            .macro_value(0, "snap", 1.0)
            .macro_value(0, "steps", 7.0)
            .macro_value(0, "hits", 3.0)
            .macro_value(0, "rests", 0.6)
            .macro_value(0, "gpitch", 24.0)
            .macro_value(0, "ring", 0.5)
            .macro_value(0, "tone", 9000.0)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // clicks two octaves below the note, two accents in three: a buzzing, stuttering
        // mono bass
        Preset::init("Zipper Bass")
            .engine(0, Ratchet)
            .macro_value(0, "divide", 2.0)
            .macro_value(0, "lock", 0.0)
            .macro_value(0, "steps", 3.0)
            .macro_value(0, "hits", 2.0)
            .macro_value(0, "rests", 0.4)
            .macro_value(0, "ring", 0.03)
            .macro_value(0, "tone", 1500.0)
            .macro_value(0, "width", 0.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Glide, 0.04)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.06)
            .part(0, Pp::Level, -6.0),
        // Bounce: a ping-pong ball on a wooden block for every note, harder notes higher
        Preset::init("Ping Pong")
            .engine(0, Bounce)
            .macro_value(0, "height", 0.15)
            .macro_value(0, "bounce", 0.8)
            .macro_value(0, "hardness", 0.7)
            .macro_value(0, "ring", 0.15)
            .macro_value(0, "roll", 0.2)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 1.0) // -> Height
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.15),
        // three marbles on a glass plate, dropped from slightly different heights
        Preset::init("Marble Drop")
            .engine(0, Bounce)
            .macro_value(0, "surface", 1.0)
            .macro_value(0, "balls", 3.0)
            .macro_value(0, "scatter", 0.4)
            .macro_value(0, "height", 0.5)
            .macro_value(0, "ring", 1.2)
            .macro_value(0, "hardness", 0.8)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.3),
        // eight balls scattered over a metal plate: a shower of pings over each chord
        Preset::init("Steel Rain")
            .engine(0, Bounce)
            .macro_value(0, "surface", 2.0)
            .macro_value(0, "balls", 8.0)
            .macro_value(0, "scatter", 0.8)
            .macro_value(0, "height", 0.3)
            .macro_value(0, "ring", 1.5)
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "width", 0.9)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.3),
        // a stick rebounding off a drum skin, caught when the key lifts
        Preset::init("Tom Rebound")
            .engine(0, Bounce)
            .macro_value(0, "surface", 3.0)
            .macro_value(0, "gravity", 40.0)
            .macro_value(0, "bounce", 0.6)
            .macro_value(0, "height", 0.5)
            .macro_value(0, "ring", 0.3)
            .macro_value(0, "hardness", 0.4)
            .macro_value(0, "catch", 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -4.0),
        // a superball on glass: high, lively bounces that take seconds to settle
        Preset::init("Superball")
            .engine(0, Bounce)
            .macro_value(0, "surface", 1.0)
            .macro_value(0, "bounce", 0.92)
            .macro_value(0, "gravity", 30.0)
            .macro_value(0, "ring", 0.8)
            .macro_value(0, "hardness", 0.9)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.15),
        // a handful of coins spilled on a metal tray, each a different bounce
        Preset::init("Loose Change")
            .engine(0, Bounce)
            .macro_value(0, "surface", 2.0)
            .macro_value(0, "balls", 5.0)
            .macro_value(0, "scatter", 0.9)
            .macro_value(0, "height", 0.12)
            .macro_value(0, "bounce", 0.6)
            .macro_value(0, "ring", 0.5)
            .macro_value(0, "hardness", 1.0)
            .macro_value(0, "roll", 0.5)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 14_000.0)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.15),
        // fingers on a drum skin, two at a time, with a quick grace bounce: hand drums
        Preset::init("Hand Patter")
            .engine(0, Bounce)
            .macro_value(0, "surface", 3.0)
            .macro_value(0, "balls", 2.0)
            .macro_value(0, "scatter", 0.5)
            .macro_value(0, "height", 0.1)
            .macro_value(0, "bounce", 0.45)
            .macro_value(0, "gravity", 30.0)
            .macro_value(0, "ring", 0.25)
            .macro_value(0, "hardness", 0.35)
            .macro_value(0, "roll", 0.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 8.0) // -> Hardness
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.15),
        // a bead dropped on glass from a hair's height: one strike and a grace, ringing long
        Preset::init("Icicle Keys")
            .engine(0, Bounce)
            .macro_value(0, "surface", 1.0)
            .macro_value(0, "height", 0.05)
            .macro_value(0, "bounce", 0.3)
            .macro_value(0, "ring", 2.5)
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "roll", 0.0)
            .macro_value(0, "catch", 1.0)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35),
        // two balls on a wooden floor in moon gravity: slow, floating bounces over seconds
        Preset::init("Moon Bounce")
            .engine(0, Bounce)
            .macro_value(0, "gravity", 1.6)
            .macro_value(0, "height", 2.0)
            .macro_value(0, "bounce", 0.85)
            .macro_value(0, "balls", 2.0)
            .macro_value(0, "scatter", 0.4)
            .macro_value(0, "ring", 0.8)
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "width", 0.8)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.3),
        // six kernels on a hot wooden pan in heavy gravity: a crackle of short pops
        Preset::init("Popcorn")
            .engine(0, Bounce)
            .macro_value(0, "balls", 6.0)
            .macro_value(0, "scatter", 1.0)
            .macro_value(0, "gravity", 100.0)
            .macro_value(0, "height", 0.08)
            .macro_value(0, "bounce", 0.5)
            .macro_value(0, "ring", 0.08)
            .macro_value(0, "hardness", 0.9)
            .macro_value(0, "roll", 0.2)
            .macro_value(0, "tone", 8000.0)
            .macro_value(0, "width", 0.8)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Transpose, 12.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -6.0),
        // Life: Rule 90 from one cell on a ladder of whole tones draws a Sierpinski triangle
        Preset::init("Sierpinski")
            .engine(0, Life)
            .macro_value(0, "rule", 90.0)
            .macro_value(0, "rate", 4.0)
            .macro_value(0, "edges", 1.0) // Walls
            .macro_value(0, "spacing", 2.0)
            .macro_value(0, "tilt", 0.4)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.2),
        // Rule 30's chaos on the harmonics, seeded by each key: an organ that never repeats
        Preset::init("Rule 30 Organ")
            .engine(0, Life)
            .macro_value(0, "rule", 30.0)
            .macro_value(0, "seed", 1.0) // Key
            .macro_value(0, "layout", 0.0) // Harmonic
            .macro_value(0, "rate", 3.0)
            .macro_value(0, "trail", 0.3)
            .macro_value(0, "fade", 0.03)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.25),
        // Rule 184's traffic: cars of partials sliding up a ladder of whole tones
        Preset::init("Traffic")
            .engine(0, Life)
            .macro_value(0, "rule", 184.0)
            .macro_value(0, "seed", 2.0) // Random
            .macro_value(0, "spacing", 2.0)
            .macro_value(0, "rate", 12.0)
            .macro_value(0, "width", 0.7)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2),
        // Rule 110 on sixteen odd harmonics: a hollow bass whose top crawls with gliders
        Preset::init("Glider Bass")
            .engine(0, Life)
            .macro_value(0, "rule", 110.0)
            .macro_value(0, "seed", 1.0) // Key
            .macro_value(0, "layout", 1.0) // Odd
            .macro_value(0, "cells", 16.0)
            .macro_value(0, "rate", 8.0)
            .macro_value(0, "tilt", 0.9)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // Rule 22 with mutations, fast, every dead cell trailing for 2 s: a granular cloud
        Preset::init("Mutant Haze")
            .engine(0, Life)
            .macro_value(0, "rule", 22.0)
            .macro_value(0, "mutation", 0.3)
            .macro_value(0, "trail", 2.0)
            .macro_value(0, "rate", 20.0)
            .macro_value(0, "width", 0.8)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // Rule 150 from one cell on a ladder of fifths, every cell ringing on: bells that
        // grow as they fade
        Preset::init("Cell Bells")
            .engine(0, Life)
            .macro_value(0, "rule", 150.0)
            .macro_value(0, "layout", 2.0) // Ladder
            .macro_value(0, "spacing", 7.0)
            .macro_value(0, "cells", 12.0)
            .macro_value(0, "rate", 3.0)
            .macro_value(0, "fade", 0.002)
            .macro_value(0, "trail", 1.2)
            .macro_value(0, "tilt", 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 2.5)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35),
        // Rule 54 on twelve harmonics, seeded by the key: a mono lead whose colour flickers
        Preset::init("Rule 54 Lead")
            .engine(0, Life)
            .macro_value(0, "rule", 54.0)
            .macro_value(0, "seed", 1.0) // Key
            .macro_value(0, "layout", 0.0) // Harmonic
            .macro_value(0, "cells", 12.0)
            .macro_value(0, "rate", 9.0)
            .macro_value(0, "fade", 0.005)
            .macro_value(0, "trail", 0.08)
            .macro_value(0, "tilt", 1.2)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Glide, 0.04)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2),
        // Rule 45 on a ladder of quarter tones, slow and blurred: a cluster pad that shifts
        Preset::init("Cluster Cells")
            .engine(0, Life)
            .macro_value(0, "rule", 45.0)
            .macro_value(0, "seed", 2.0) // Random
            .macro_value(0, "spacing", 0.5)
            .macro_value(0, "cells", 24.0)
            .macro_value(0, "rate", 1.5)
            .macro_value(0, "fade", 0.3)
            .macro_value(0, "trail", 1.5)
            .macro_value(0, "tilt", 0.8)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.35),
        // Rule 90 on odd harmonics, a generation every sixteenth at 120 BPM, crisp: blips
        Preset::init("Blip Grid")
            .engine(0, Life)
            .macro_value(0, "rule", 90.0)
            .macro_value(0, "seed", 1.0) // Key
            .macro_value(0, "layout", 1.0) // Odd
            .macro_value(0, "cells", 16.0)
            .macro_value(0, "rate", 8.0)
            .macro_value(0, "fade", 0.001)
            .macro_value(0, "trail", 0.03)
            .macro_value(0, "tilt", 0.6)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.3),
        // Rule 30 scattered over 32 semitones, forty generations a second with mutations:
        // a storm of sparks on every hit
        Preset::init("Bit Storm")
            .engine(0, Life)
            .macro_value(0, "rule", 30.0)
            .macro_value(0, "seed", 2.0) // Random
            .macro_value(0, "spacing", 1.0)
            .macro_value(0, "rate", 40.0)
            .macro_value(0, "mutation", 0.5)
            .macro_value(0, "fade", 0.001)
            .macro_value(0, "trail", 0.01)
            .macro_value(0, "tilt", 0.3)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 1.2)
            .part(0, Pp::Sustain, 0.2)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.25),
        // Mesh: a small taut skin struck near the rim, starting sharp and settling like a tom
        Preset::init("Tight Drum")
            .engine(0, Mesh)
            .macro_value(0, "size", 8.0)
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "hit", 0.7)
            .macro_value(0, "decay", 0.5)
            .macro_value(0, "damphi", 0.7)
            .macro_value(0, "pdrop", 0.8)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 4.0) // -> Hardness
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.12),
        // a rubbed skin whose listening point the mod wheel moves: a bass that talks
        Preset::init("Talking Skin")
            .engine(0, Mesh)
            .macro_value(0, "excite", 1.0) // Rub
            .macro_value(0, "size", 6.0)
            .macro_value(0, "shape", 1.0) // Oblong
            .macro_value(0, "hardness", 0.4)
            .macro_value(0, "decay", 0.8)
            .macro_value(0, "damphi", 0.5)
            .macro_value(0, "listen", 0.2)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 6.0) // -> Listen point
            .part(0, Pp::route(0, 2), 0.7)
            .part(0, Pp::route(1, 0), 6.0) // Lfo 1
            .part(0, Pp::route(1, 1), 6.0) // -> Listen point
            .part(0, Pp::route(1, 2), 0.15)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -4.0),
        // a stiff, warped steel sheet hit hard: clangy, inharmonic, long
        Preset::init("Sheet Metal")
            .engine(0, Mesh)
            .macro_value(0, "size", 11.0)
            .macro_value(0, "shape", 2.0) // Long
            .macro_value(0, "stiff", 0.7)
            .macro_value(0, "warp", 0.6)
            .macro_value(0, "hardness", 0.9)
            .macro_value(0, "hit", 0.9)
            .macro_value(0, "decay", 4.0)
            .macro_value(0, "damphi", 0.15)
            .macro_value(0, "pdrop", 0.0)
            .macro_value(0, "width", 0.9)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.25),
        // a glass plate bowed with a soft cloth: a shimmering, glassy drone
        Preset::init("Glass Plate")
            .engine(0, Mesh)
            .macro_value(0, "excite", 1.0) // Rub
            .macro_value(0, "size", 10.0)
            .macro_value(0, "stiff", 0.5)
            .macro_value(0, "warp", -0.5)
            .macro_value(0, "hardness", 0.2)
            .macro_value(0, "decay", 3.0)
            .macro_value(0, "damphi", 0.3)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.4),
        // a soft mallet on a small plate: a marimba-like chord instrument
        Preset::init("Mallet Mesh")
            .engine(0, Mesh)
            .macro_value(0, "size", 6.0)
            .macro_value(0, "shape", 1.0) // Oblong
            .macro_value(0, "stiff", 0.3)
            .macro_value(0, "hardness", 0.3)
            .macro_value(0, "hit", 0.3)
            .macro_value(0, "decay", 1.2)
            .macro_value(0, "damphi", 0.6)
            .macro_value(0, "pdrop", 0.1)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.2),
        // a stiff, warped steel plate struck with a rubber stick: a ringing, tuned drum
        Preset::init("Oil Drum")
            .engine(0, Mesh)
            .macro_value(0, "size", 9.0)
            .macro_value(0, "stiff", 0.5)
            .macro_value(0, "warp", 0.5)
            .macro_value(0, "hardness", 0.55)
            .macro_value(0, "hit", 0.3)
            .macro_value(0, "listen", 0.6)
            .macro_value(0, "decay", 1.2)
            .macro_value(0, "damphi", 0.35)
            .macro_value(0, "pdrop", 0.05)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.2),
        // oblong skins under the drum keys, harder hits brighter: a kit of hand-tuned drums
        Preset::init("Skin Kit")
            .engine(0, Mesh)
            .macro_value(0, "size", 7.0)
            .macro_value(0, "shape", 1.0) // Oblong
            .macro_value(0, "hardness", 0.5)
            .macro_value(0, "hit", 0.6)
            .macro_value(0, "decay", 0.35)
            .macro_value(0, "damphi", 0.6)
            .macro_value(0, "pdrop", 0.6)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 4.0) // -> Hardness
            .part(0, Pp::route(0, 2), 0.4)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.1),
        // a long steel strip rubbed hard near its end, the listening point wandering: a
        // grinding, singing metal drone
        Preset::init("Brushed Steel")
            .engine(0, Mesh)
            .macro_value(0, "excite", 1.0) // Rub
            .macro_value(0, "size", 12.0)
            .macro_value(0, "shape", 2.0) // Long
            .macro_value(0, "stiff", 0.85)
            .macro_value(0, "warp", 0.7)
            .macro_value(0, "hardness", 0.75)
            .macro_value(0, "hit", 0.8)
            .macro_value(0, "listen", 0.5)
            .macro_value(0, "decay", 5.0)
            .macro_value(0, "damphi", 0.1)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::lfo(0, 1), 0.2)
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 6.0) // -> Listen point
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.4),
        // the smallest plate struck hard in the centre, its highs dying at once: wood blocks
        Preset::init("Block Tones")
            .engine(0, Mesh)
            .macro_value(0, "size", 4.0)
            .macro_value(0, "stiff", 0.2)
            .macro_value(0, "hardness", 0.85)
            .macro_value(0, "hit", 0.15)
            .macro_value(0, "decay", 0.25)
            .macro_value(0, "damphi", 0.85)
            .macro_value(0, "pdrop", 0.1)
            .macro_value(0, "width", 0.3)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 5.0) // -> Hit point
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.15),
        // a slack oblong skin thumped in the middle, dropping in pitch: a mono funk bass
        Preset::init("Thump Bass")
            .engine(0, Mesh)
            .macro_value(0, "size", 5.0)
            .macro_value(0, "shape", 1.0) // Oblong
            .macro_value(0, "hardness", 0.5)
            .macro_value(0, "hit", 0.5)
            .macro_value(0, "decay", 0.6)
            .macro_value(0, "damphi", 0.75)
            .macro_value(0, "pdrop", 0.7)
            .macro_value(0, "width", 0.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 4.0) // -> Hardness
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -4.0),
        // Sympathy: plucked strings whose shared harmonics bloom as the chord holds
        Preset::init("Open Strings")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 0.0) // Pluck
            .macro_value(0, "decay", 6.0)
            .macro_value(0, "coupling", 0.7)
            .macro_value(0, "reach", 10.0)
            .macro_value(0, "damper", 1.5)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.2),
        // a bowed drone through a buzzing bridge, swelling as its notes feed each other
        Preset::init("Tanpura")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 2.0) // Bow
            .macro_value(0, "decay", 6.0)
            .macro_value(0, "buzz", 0.6)
            .macro_value(0, "reach", 25.0)
            .macro_value(0, "coupling", 0.7)
            .macro_value(0, "damper", 2.0)
            .macro_value(0, "width", 0.8)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.3),
        // a felt piano with the pedal held: struck, stiff strings ringing each other
        Preset::init("Pedal Down")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 1.0) // Strike
            .macro_value(0, "hardness", 0.35)
            .macro_value(0, "stretch", 0.3)
            .macro_value(0, "coupling", 0.5)
            .macro_value(0, "decay", 5.0)
            .macro_value(0, "damper", 2.5)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.25),
        // wide reach and full coupling: clusters rasp and beat
        Preset::init("Rub")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 0.0) // Pluck
            .macro_value(0, "decay", 8.0)
            .macro_value(0, "coupling", 1.0)
            .macro_value(0, "reach", 60.0)
            .macro_value(0, "buzz", 0.3)
            .macro_value(0, "damper", 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.15),
        // a clean, stiff struck bass with eight partials (Mono, so nothing couples)
        Preset::init("Steel Bass")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 1.0) // Strike
            .macro_value(0, "partials", 8.0)
            .macro_value(0, "decay", 2.0)
            .macro_value(0, "stretch", 0.4)
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "damper", 0.15)
            .macro_value(0, "buzz", 0.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // a bowed pad: held chords ring each other harder as the wheel goes up
        Preset::init("Halo Strings")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 2.0) // Bow
            .macro_value(0, "hardness", 0.3)
            .macro_value(0, "decay", 4.0)
            .macro_value(0, "damping", 0.5)
            .macro_value(0, "coupling", 0.3)
            .macro_value(0, "reach", 20.0)
            .macro_value(0, "buzz", 0.0)
            .macro_value(0, "damper", 1.2)
            .macro_value(0, "tone", 6000.0)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 7.0) // -> Coupling
            .part(0, Pp::route(0, 2), 0.6)
            .part(0, Pp::route(1, 0), 3.0) // Wheel
            .part(0, Pp::route(1, 1), 17.0) // -> Level
            .part(0, Pp::route(1, 2), 0.5)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.2)
            .part(0, Pp::SendReverb, 0.4),
        // hard-struck, very stiff strings: iron chimes that ring on under the pedal
        Preset::init("Iron Chimes")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 1.0) // Strike
            .macro_value(0, "hardness", 0.8)
            .macro_value(0, "partials", 10.0)
            .macro_value(0, "decay", 8.0)
            .macro_value(0, "damping", 0.15)
            .macro_value(0, "stretch", 0.9)
            .macro_value(0, "coupling", 0.6)
            .macro_value(0, "reach", 30.0)
            .macro_value(0, "buzz", 0.0)
            .macro_value(0, "damper", 3.0)
            .macro_value(0, "tone", 12000.0)
            .macro_value(0, "width", 0.8)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.3),
        // a bright, short pluck that snaps off at key-up; harder notes are brighter
        Preset::init("Snap Wire")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 0.0) // Pluck
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "partials", 12.0)
            .macro_value(0, "decay", 1.0)
            .macro_value(0, "damping", 0.7)
            .macro_value(0, "stretch", 0.2)
            .macro_value(0, "coupling", 0.3)
            .macro_value(0, "buzz", 0.2)
            .macro_value(0, "damper", 0.08)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 2.0) // -> Hardness
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.1),
        // a bowed solo string with a little buzz and a gentle vibrato, legato
        Preset::init("Rosin")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 2.0) // Bow
            .macro_value(0, "hardness", 0.6)
            .macro_value(0, "partials", 14.0)
            .macro_value(0, "decay", 3.0)
            .macro_value(0, "damping", 0.4)
            .macro_value(0, "stretch", 0.05)
            .macro_value(0, "coupling", 0.0)
            .macro_value(0, "buzz", 0.25)
            .macro_value(0, "damper", 0.4)
            .macro_value(0, "tone", 5000.0)
            .macro_value(0, "width", 0.3)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 5.5) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch: vibrato
            .part(0, Pp::route(0, 2), 0.012)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.12)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // full buzz on a ringing pluck: every note rasps and its neighbours answer; bend 5
        Preset::init("Bridge Buzz")
            .engine(0, Sympathy)
            .macro_value(0, "exciter", 0.0) // Pluck
            .macro_value(0, "hardness", 0.7)
            .macro_value(0, "decay", 7.0)
            .macro_value(0, "damping", 0.35)
            .macro_value(0, "stretch", 0.0)
            .macro_value(0, "coupling", 0.9)
            .macro_value(0, "reach", 40.0)
            .macro_value(0, "buzz", 1.0)
            .macro_value(0, "damper", 1.5)
            .macro_value(0, "tone", 8000.0)
            .part(0, Pp::BendRange, 5.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.25),
        // Squall: rain and wind balanced, a slow swell into a warm, wet pad
        Preset::init("Monsoon")
            .engine(0, Squall)
            .macro_value(0, "intensity", 0.7)
            .macro_value(0, "rain", 0.6)
            .macro_value(0, "wind", 0.6)
            .macro_value(0, "thunder", 0.2)
            .macro_value(0, "ring", 0.05)
            .macro_value(0, "howl", 0.7)
            .macro_value(0, "tone", 7000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 1.0) // -> Intensity
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // wind only, sharp and restless: a ghostly whistling lead
        Preset::init("Howl")
            .engine(0, Squall)
            .macro_value(0, "rain", 0.0)
            .macro_value(0, "wind", 1.0)
            .macro_value(0, "thunder", 0.0)
            .macro_value(0, "howl", 0.9)
            .macro_value(0, "gust", 0.7)
            .macro_value(0, "gust_rate", 0.8)
            .macro_value(0, "bend", 60.0)
            .macro_value(0, "intensity", 0.6)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 9.0) // -> Gust
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Attack, 0.15)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.3),
        // rain only, a quick patter on three harmonics: plucky and pitched
        Preset::init("Tin Roof")
            .engine(0, Squall)
            .macro_value(0, "rain", 1.0)
            .macro_value(0, "wind", 0.0)
            .macro_value(0, "thunder", 0.0)
            .macro_value(0, "ring", 0.06)
            .macro_value(0, "harmonics", 3.0)
            .macro_value(0, "drops", 120.0)
            .macro_value(0, "intensity", 0.8)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.15),
        // thunder rolling under a soft wind: a distant, rolling drone
        Preset::init("Far Front")
            .engine(0, Squall)
            .macro_value(0, "rain", 0.15)
            .macro_value(0, "wind", 0.35)
            .macro_value(0, "thunder", 0.8)
            .macro_value(0, "rumble", 0.3)
            .macro_value(0, "intensity", 0.8)
            .macro_value(0, "tone", 1500.0)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.35),
        // thunder and wind on the fundamental: a growling bass that breathes
        Preset::init("Gale Bass")
            .engine(0, Squall)
            .macro_value(0, "rain", 0.3)
            .macro_value(0, "wind", 0.8)
            .macro_value(0, "thunder", 0.7)
            .macro_value(0, "harmonics", 1.0)
            .macro_value(0, "howl", 0.85)
            .macro_value(0, "gust", 0.4)
            .macro_value(0, "gust_rate", 1.5)
            .macro_value(0, "intensity", 0.7)
            .macro_value(0, "tone", 3000.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -2.0),
        // short, dense, high drops: a burst of hail on each step; harder notes hail harder
        Preset::init("Hail Shower")
            .engine(0, Squall)
            .macro_value(0, "intensity", 0.5)
            .macro_value(0, "rain", 1.0)
            .macro_value(0, "wind", 0.0)
            .macro_value(0, "thunder", 0.0)
            .macro_value(0, "drops", 400.0)
            .macro_value(0, "ring", 0.004)
            .macro_value(0, "harmonics", 16.0)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 14000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 1.0) // -> Intensity
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.2),
        // slow, long-ringing drops on the first two harmonics: soft, dripping keys
        Preset::init("Drizzle")
            .engine(0, Squall)
            .macro_value(0, "intensity", 0.6)
            .macro_value(0, "rain", 1.0)
            .macro_value(0, "wind", 0.1)
            .macro_value(0, "thunder", 0.0)
            .macro_value(0, "drops", 30.0)
            .macro_value(0, "ring", 0.2)
            .macro_value(0, "harmonics", 2.0)
            .macro_value(0, "howl", 0.9)
            .macro_value(0, "gust", 0.2)
            .macro_value(0, "width", 0.8)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 1.5)
            .part(0, Pp::Sustain, 0.4)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.15)
            .part(0, Pp::SendReverb, 0.35),
        // wind and a faint rumble, whistling hard and bending wide in quick gusts, swept side to side
        Preset::init("Twister")
            .engine(0, Squall)
            .macro_value(0, "intensity", 0.8)
            .macro_value(0, "rain", 0.0)
            .macro_value(0, "wind", 1.0)
            .macro_value(0, "thunder", 0.1)
            .macro_value(0, "howl", 1.0)
            .macro_value(0, "gust", 0.9)
            .macro_value(0, "gust_rate", 3.0)
            .macro_value(0, "bend", 200.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.3) // Hz
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 18.0) // -> Pan
            .part(0, Pp::route(0, 2), 0.6)
            .part(0, Pp::Attack, 0.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.4),
        // rain on a quiet storm; play hard and the thunder strikes at once
        Preset::init("Thunderclap")
            .engine(0, Squall)
            .macro_value(0, "intensity", 0.4)
            .macro_value(0, "rain", 0.5)
            .macro_value(0, "wind", 0.25)
            .macro_value(0, "thunder", 1.0)
            .macro_value(0, "rumble", 0.05)
            .macro_value(0, "drops", 80.0)
            .macro_value(0, "ring", 0.03)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 1.0) // -> Intensity
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.3),
        // a light shower that the wheel builds into a full storm
        Preset::init("Rising Storm")
            .engine(0, Squall)
            .macro_value(0, "intensity", 0.15)
            .macro_value(0, "rain", 0.7)
            .macro_value(0, "wind", 0.7)
            .macro_value(0, "thunder", 0.4)
            .macro_value(0, "drops", 100.0)
            .macro_value(0, "ring", 0.05)
            .macro_value(0, "harmonics", 8.0)
            .macro_value(0, "howl", 0.75)
            .macro_value(0, "gust", 0.6)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 1.0) // -> Intensity
            .part(0, Pp::route(0, 2), 0.85)
            .part(0, Pp::route(1, 0), 3.0) // Wheel
            .part(0, Pp::route(1, 1), 14.0) // -> Tone
            .part(0, Pp::route(1, 2), 0.3)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // a saw on a worn cassette: keys that warm and wobble as they hold
        Preset::init("Old Cassette")
            .engine(0, Rust)
            .macro_value(0, "shape", 2.0)
            .macro_value(0, "life", 8.0)
            .macro_value(0, "fresh", 0.3)
            .macro_value(0, "wow", 0.5)
            .macro_value(0, "flutter", 0.4)
            .macro_value(0, "hiss", 0.3)
            .macro_value(0, "tone", 7000.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.2),
        // a triangle that sags as it holds and dies with a tape stop
        Preset::init("Melting Lead")
            .engine(0, Rust)
            .macro_value(0, "shape", 1.0)
            .macro_value(0, "life", 3.0)
            .macro_value(0, "fresh", 0.1)
            .macro_value(0, "wow", 0.8)
            .macro_value(0, "flutter", 0.5)
            .macro_value(0, "drive", 0.6)
            .macro_value(0, "stop", 0.6)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.2),
        // a square pushed into the tape: a saturated bass that settles young
        Preset::init("Dub Plate")
            .engine(0, Rust)
            .macro_value(0, "shape", 3.0)
            .macro_value(0, "drive", 0.8)
            .macro_value(0, "fresh", 0.6)
            .macro_value(0, "life", 4.0)
            .macro_value(0, "width", 0.0)
            .macro_value(0, "tone", 3000.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -3.0),
        // a saw left to rot: a drone that ends in ruins
        Preset::init("Burial")
            .engine(0, Rust)
            .macro_value(0, "shape", 2.0)
            .macro_value(0, "life", 3.0)
            .macro_value(0, "fresh", 0.0)
            .macro_value(0, "dull", 0.9)
            .macro_value(0, "drive", 0.7)
            .macro_value(0, "dropouts", 0.8)
            .macro_value(0, "print", 0.6)
            .macro_value(0, "hiss", 0.9)
            .macro_value(0, "wow", 0.7)
            .macro_value(0, "flutter", 0.6)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // sine bells on a tape that crumbles under every note
        Preset::init("Tape Bells")
            .engine(0, Rust)
            .macro_value(0, "shape", 0.0)
            .macro_value(0, "life", 1.5)
            .macro_value(0, "fresh", 0.0)
            .macro_value(0, "dropouts", 0.8)
            .macro_value(0, "print", 0.5)
            .macro_value(0, "drive", 0.5)
            .part(0, Pp::Voices, 16.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.8)
            .part(0, Pp::Sustain, 0.3)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.25),
        // saw chords on a stretched tape, dulled soft: a slow, seasick wow over a pad
        Preset::init("Warped Pad")
            .engine(0, Rust)
            .macro_value(0, "shape", 2.0) // Saw
            .macro_value(0, "life", 4.0)
            .macro_value(0, "fresh", 0.3)
            .macro_value(0, "dull", 0.8)
            .macro_value(0, "drive", 0.3)
            .macro_value(0, "dropouts", 0.0)
            .macro_value(0, "print", 0.3)
            .macro_value(0, "hiss", 0.15)
            .macro_value(0, "wow", 1.0)
            .macro_value(0, "flutter", 0.2)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.8)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.4),
        // a saw on a tape that wears out in half a second: each note dulls as it plucks
        Preset::init("Reel Pluck")
            .engine(0, Rust)
            .macro_value(0, "shape", 2.0) // Saw
            .macro_value(0, "life", 0.5)
            .macro_value(0, "fresh", 0.0)
            .macro_value(0, "dull", 1.0)
            .macro_value(0, "drive", 0.5)
            .macro_value(0, "dropouts", 0.1)
            .macro_value(0, "print", 0.0)
            .macro_value(0, "hiss", 0.1)
            .macro_value(0, "wow", 0.2)
            .macro_value(0, "flutter", 0.3)
            .macro_value(0, "width", 0.2)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.15),
        // a sine bass that saturates into a growl within a second; harder notes drive harder
        Preset::init("Worn Sub")
            .engine(0, Rust)
            .macro_value(0, "shape", 0.0) // Sine
            .macro_value(0, "life", 0.5)
            .macro_value(0, "fresh", 0.3)
            .macro_value(0, "dull", 0.0)
            .macro_value(0, "drive", 0.8)
            .macro_value(0, "dropouts", 0.0)
            .macro_value(0, "print", 0.0)
            .macro_value(0, "hiss", 0.05)
            .macro_value(0, "wow", 0.1)
            .macro_value(0, "flutter", 0.1)
            .macro_value(0, "width", 0.0)
            .macro_value(0, "tone", 4000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 5.0) // -> Drive
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -3.0),
        // a square hit whose tape grinds to a halt each time a key is let go
        Preset::init("Power Cut")
            .engine(0, Rust)
            .macro_value(0, "shape", 3.0) // Square
            .macro_value(0, "life", 6.0)
            .macro_value(0, "fresh", 0.2)
            .macro_value(0, "drive", 0.6)
            .macro_value(0, "wow", 0.3)
            .macro_value(0, "width", 0.5)
            .macro_value(0, "stop", 1.4)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.2),
        // a square organ on a cheap tape deck: fast flutter, kept young by Fresh
        Preset::init("Thrift Organ")
            .engine(0, Rust)
            .macro_value(0, "shape", 3.0) // Square
            .macro_value(0, "life", 1.0)
            .macro_value(0, "fresh", 0.6)
            .macro_value(0, "dull", 0.3)
            .macro_value(0, "drive", 0.2)
            .macro_value(0, "dropouts", 0.0)
            .macro_value(0, "print", 0.1)
            .macro_value(0, "hiss", 0.2)
            .macro_value(0, "wow", 0.3)
            .macro_value(0, "flutter", 0.9)
            .macro_value(0, "width", 0.6)
            .macro_value(0, "tone", 7000.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::SendChorus, 0.3),
        // eight saws that gather into one in about a third of a second; harder notes start wider
        Preset::init("Gathering")
            .engine(0, Huddle)
            .macro_value(0, "shape", 2.0)
            .macro_value(0, "count", 8.0)
            .macro_value(0, "spread", 300.0)
            .macro_value(0, "sync", 0.8)
            .macro_value(0, "swell", 0.8)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 3.0) // -> Spread
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.25),
        // sixteen sines an octave apart each way, flashing together, then gathering
        Preset::init("Fireflies")
            .engine(0, Huddle)
            .macro_value(0, "shape", 0.0)
            .macro_value(0, "count", 16.0)
            .macro_value(0, "spread", 1200.0)
            .macro_value(0, "sync", 0.6)
            .macro_value(0, "start", 1.0)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.45),
        // six saws that never lock: a beating, breathing cluster
        Preset::init("Restless")
            .engine(0, Huddle)
            .macro_value(0, "shape", 2.0)
            .macro_value(0, "count", 6.0)
            .macro_value(0, "spread", 120.0)
            .macro_value(0, "sync", 0.35)
            .macro_value(0, "noise", 0.3)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Attack, 0.1)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendChorus, 0.2),
        // five pulses that snap together in 80 ms, and drift apart on release
        Preset::init("Snap Lead")
            .engine(0, Huddle)
            .macro_value(0, "shape", 3.0)
            .macro_value(0, "count", 5.0)
            .macro_value(0, "spread", 200.0)
            .macro_value(0, "sync", 0.95)
            .macro_value(0, "let_go", 0.5)
            .macro_value(0, "width", 0.4)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.04)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.2),
        // four saws: a wide, detuned attack that tightens into one bass note
        Preset::init("Huddle Bass")
            .engine(0, Huddle)
            .macro_value(0, "shape", 2.0)
            .macro_value(0, "count", 4.0)
            .macro_value(0, "spread", 60.0)
            .macro_value(0, "sync", 0.9)
            .macro_value(0, "width", 0.3)
            .macro_value(0, "tone", 2500.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -3.0),
        // twelve triangles close together that take seconds to agree: a pad that settles
        Preset::init("Slow Accord")
            .engine(0, Huddle)
            .macro_value(0, "shape", 1.0) // Triangle
            .macro_value(0, "count", 12.0)
            .macro_value(0, "spread", 50.0)
            .macro_value(0, "sync", 0.6)
            .macro_value(0, "jitter", 0.5)
            .macro_value(0, "noise", 0.1)
            .macro_value(0, "swell", 1.0)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 7000.0)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.4),
        // three sines in step that lock at once: a short pluck with a bright first beat
        Preset::init("Quick Lock")
            .engine(0, Huddle)
            .macro_value(0, "shape", 0.0) // Sine
            .macro_value(0, "count", 3.0)
            .macro_value(0, "spread", 80.0)
            .macro_value(0, "sync", 1.0)
            .macro_value(0, "start", 1.0) // Together
            .macro_value(0, "swell", 0.3)
            .macro_value(0, "width", 0.5)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.25),
        // saws that lock on each short step and fly apart as it rings out
        Preset::init("Scatter")
            .engine(0, Huddle)
            .macro_value(0, "shape", 2.0) // Saw
            .macro_value(0, "count", 8.0)
            .macro_value(0, "spread", 400.0)
            .macro_value(0, "sync", 1.0)
            .macro_value(0, "noise", 0.2)
            .macro_value(0, "let_go", 1.0)
            .macro_value(0, "swell", 0.5)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.3),
        // six pulses whose pull rises and falls (LFO 1 on Sync): they lock, break, lock again
        Preset::init("Push Pull")
            .engine(0, Huddle)
            .macro_value(0, "shape", 3.0) // Pulse
            .macro_value(0, "count", 6.0)
            .macro_value(0, "spread", 150.0)
            .macro_value(0, "sync", 0.7)
            .macro_value(0, "noise", 0.3)
            .macro_value(0, "swell", 0.8)
            .macro_value(0, "width", 0.8)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.25) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 4.0) // -> Sync
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendChorus, 0.2),
        // sixteen saws in a tight crowd with a brassy bite on each chord
        Preset::init("Crowd Brass")
            .engine(0, Huddle)
            .macro_value(0, "shape", 2.0) // Saw
            .macro_value(0, "count", 16.0)
            .macro_value(0, "spread", 30.0)
            .macro_value(0, "sync", 0.8)
            .macro_value(0, "jitter", 0.2)
            .macro_value(0, "noise", 0.05)
            .macro_value(0, "swell", 0.7)
            .macro_value(0, "width", 0.7)
            .macro_value(0, "tone", 3500.0)
            .part(0, Pp::env(0, 0), 0.04)
            .part(0, Pp::env(0, 1), 0.3)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 11.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.03)
            .part(0, Pp::Sustain, 0.9)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -11.0),
        // a folded sine cut into 15 ms shards that stutter and run backwards: a skittering arp
        Preset::init("Glass Shatter")
            .engine(0, Shard)
            .macro_value(0, "wave", 2.0)
            .macro_value(0, "morph", 0.8)
            .macro_value(0, "slice", 15.0)
            .macro_value(0, "repeat", 0.1)
            .macro_value(0, "reverse", 0.3)
            .macro_value(0, "skip", 0.1)
            .macro_value(0, "stutter", 0.5)
            .macro_value(0, "gap", 0.0)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.5)
            .part(0, Pp::Sustain, 0.4)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.2),
        // a saw-square lead that repeats and reverses its shards, at 10 bits
        Preset::init("Broken Lead")
            .engine(0, Shard)
            .macro_value(0, "wave", 0.0)
            .macro_value(0, "morph", 0.7)
            .macro_value(0, "slice", 60.0)
            .macro_value(0, "repeat", 0.3)
            .macro_value(0, "reverse", 0.2)
            .macro_value(0, "skip", 0.05)
            .macro_value(0, "stutter", 0.1)
            .macro_value(0, "gap", 0.0)
            .macro_value(0, "bits", 10.0)
            .macro_value(0, "tone", 7000.0)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2),
        // pulses at 6 bits and 8 kHz, the crush locked to each note: crunchy chords in tune
        Preset::init("Chip Choir")
            .engine(0, Shard)
            .macro_value(0, "wave", 1.0)
            .macro_value(0, "morph", 0.5)
            .macro_value(0, "slice", 50.0)
            .macro_value(0, "repeat", 0.05)
            .macro_value(0, "reverse", 0.05)
            .macro_value(0, "skip", 0.05)
            .macro_value(0, "stutter", 0.05)
            .macro_value(0, "gap", 0.0)
            .macro_value(0, "bits", 6.0)
            .macro_value(0, "rate", 8000.0)
            .macro_value(0, "rate_lock", 0.0)
            .macro_value(0, "width", 0.5)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.2)
            .part(0, Pp::SendReverb, 0.2),
        // a synced saw that skips shards and drops out: a bass that trips over itself
        Preset::init("Skip Bass")
            .engine(0, Shard)
            .macro_value(0, "wave", 3.0)
            .macro_value(0, "morph", 0.6)
            .macro_value(0, "slice", 50.0)
            .macro_value(0, "repeat", 0.0)
            .macro_value(0, "reverse", 0.0)
            .macro_value(0, "skip", 0.4)
            .macro_value(0, "stutter", 0.0)
            .macro_value(0, "gap", 0.2)
            .macro_value(0, "edge", 1.0)
            .macro_value(0, "width", 0.0)
            .macro_value(0, "tone", 3000.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -4.0),
        // a 2-second folded buffer, every glitch at 0.2, each side its own: data falling
        Preset::init("Data Rain")
            .engine(0, Shard)
            .macro_value(0, "wave", 2.0)
            .macro_value(0, "morph", 1.0)
            .macro_value(0, "length", 2000.0)
            .macro_value(0, "slice", 30.0)
            .macro_value(0, "repeat", 0.2)
            .macro_value(0, "reverse", 0.2)
            .macro_value(0, "skip", 0.2)
            .macro_value(0, "stutter", 0.2)
            .macro_value(0, "gap", 0.2)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.45)
            .part(0, Pp::SendDelay, 0.2),
        // tiny pulse shards, stuttered, gapped and crushed: a glitch kit on the drum keys
        Preset::init("Glitch Drums")
            .engine(0, Shard)
            .macro_value(0, "wave", 1.0) // Pulse
            .macro_value(0, "morph", 1.0)
            .macro_value(0, "length", 50.0)
            .macro_value(0, "slice", 4.0)
            .macro_value(0, "repeat", 0.3)
            .macro_value(0, "reverse", 0.3)
            .macro_value(0, "skip", 0.2)
            .macro_value(0, "stutter", 0.6)
            .macro_value(0, "gap", 0.3)
            .macro_value(0, "edge", 0.0)
            .macro_value(0, "bits", 6.0)
            .macro_value(0, "rate", 6000.0)
            .macro_value(0, "rate_lock", 1.0) // Free
            .macro_value(0, "width", 0.8)
            .macro_value(0, "tone", 10000.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.12)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -6.0),
        // long, smooth folded shards that often run backwards: a pad on rewind
        Preset::init("Rewind Pad")
            .engine(0, Shard)
            .macro_value(0, "wave", 2.0) // Fold
            .macro_value(0, "morph", 0.3)
            .macro_value(0, "length", 2000.0)
            .macro_value(0, "slice", 200.0)
            .macro_value(0, "repeat", 0.1)
            .macro_value(0, "reverse", 0.6)
            .macro_value(0, "skip", 0.0)
            .macro_value(0, "stutter", 0.0)
            .macro_value(0, "gap", 0.0)
            .macro_value(0, "edge", 5.0)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendChorus, 0.25)
            .part(0, Pp::SendReverb, 0.4),
        // a synced lead that stutters more the longer a note is held (Env 1 on Stutter)
        Preset::init("Stutter Lead")
            .engine(0, Shard)
            .macro_value(0, "wave", 3.0) // Sync
            .macro_value(0, "morph", 0.5)
            .macro_value(0, "slice", 6.0)
            .macro_value(0, "repeat", 0.1)
            .macro_value(0, "reverse", 0.0)
            .macro_value(0, "skip", 0.0)
            .macro_value(0, "stutter", 0.1)
            .macro_value(0, "gap", 0.0)
            .macro_value(0, "edge", 0.3)
            .macro_value(0, "bits", 12.0)
            .macro_value(0, "tone", 8000.0)
            .part(0, Pp::env(0, 0), 2.0)
            .part(0, Pp::env(0, 1), 1.0)
            .part(0, Pp::env(0, 2), 1.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 8.0) // -> Stutter
            .part(0, Pp::route(0, 2), 0.7)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.2),
        // a clean saw-square at 4 bits, the crush locked to each key: gritty keys in tune
        Preset::init("Crunch Keys")
            .engine(0, Shard)
            .macro_value(0, "wave", 0.0) // Saw-Square
            .macro_value(0, "morph", 0.2)
            .macro_value(0, "slice", 100.0)
            .macro_value(0, "repeat", 0.0)
            .macro_value(0, "reverse", 0.0)
            .macro_value(0, "skip", 0.0)
            .macro_value(0, "stutter", 0.0)
            .macro_value(0, "gap", 0.0)
            .macro_value(0, "bits", 4.0)
            .macro_value(0, "rate", 3000.0)
            .macro_value(0, "rate_lock", 0.0) // Key
            .macro_value(0, "width", 0.2)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.4)
            .part(0, Pp::Sustain, 0.5)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -12.0),
        // long pulse shards that skip and black out, their timbre jumping at random
        Preset::init("Dead Pixel")
            .engine(0, Shard)
            .macro_value(0, "wave", 1.0) // Pulse
            .macro_value(0, "morph", 0.8)
            .macro_value(0, "length", 2000.0)
            .macro_value(0, "slice", 250.0)
            .macro_value(0, "repeat", 0.2)
            .macro_value(0, "reverse", 0.2)
            .macro_value(0, "skip", 0.4)
            .macro_value(0, "stutter", 0.3)
            .macro_value(0, "gap", 0.4)
            .macro_value(0, "edge", 1.0)
            .macro_value(0, "bits", 8.0)
            .macro_value(0, "rate", 12000.0)
            .macro_value(0, "rate_lock", 1.0) // Free
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::lfo(0, 0), 4.0) // S&H
            .part(0, Pp::lfo(0, 1), 4.0) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 2.0) // -> Morph
            .part(0, Pp::route(0, 2), 0.4)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.35)
            .part(0, Pp::SendReverb, 0.2),
        // one tuned drip at a time, falling into a deep pool in a cave
        Preset::init("Cave Drip")
            .engine(0, Drip)
            .macro_value(0, "rate", 1.5)
            .macro_value(0, "regular", 0.8)
            .macro_value(0, "spread", 0.0)
            .macro_value(0, "chirp", 0.6)
            .macro_value(0, "damp", 0.7)
            .macro_value(0, "pool", 0.6)
            .macro_value(0, "splash", 0.15)
            .macro_value(0, "width", 0.4)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.45),
        // a babbling stream of drops on the chord's notes and fifths
        Preset::init("Brook")
            .engine(0, Drip)
            .macro_value(0, "rate", 120.0)
            .macro_value(0, "regular", 0.0)
            .macro_value(0, "spread", 400.0)
            .macro_value(0, "pitches", 3.0)
            .macro_value(0, "chirp", 0.4)
            .macro_value(0, "damp", 0.4)
            .macro_value(0, "pool", 0.25)
            .macro_value(0, "splash", 0.1)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.2),
        // one liquid plink a note, rising into pitch
        Preset::init("Plink Keys")
            .engine(0, Drip)
            .macro_value(0, "rate", 0.5)
            .macro_value(0, "regular", 1.0)
            .macro_value(0, "pitches", 1.0)
            .macro_value(0, "chirp", 0.7)
            .macro_value(0, "damp", 0.6)
            .macro_value(0, "pool", 0.35)
            .macro_value(0, "splash", 0.2)
            .macro_value(0, "width", 0.3)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.2),
        // a gurgling, round bass over a deep pool
        Preset::init("Bubble Bass")
            .engine(0, Drip)
            .macro_value(0, "rate", 30.0)
            .macro_value(0, "regular", 0.3)
            .macro_value(0, "spread", 80.0)
            .macro_value(0, "chirp", 0.4)
            .macro_value(0, "pool", 0.9)
            .macro_value(0, "splash", 0.0)
            .macro_value(0, "width", 0.2)
            .macro_value(0, "tone", 2500.0)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -2.0),
        // a rolling boil on the chord's harmonics
        Preset::init("Kettle")
            .engine(0, Drip)
            .macro_value(0, "rate", 300.0)
            .macro_value(0, "regular", 0.0)
            .macro_value(0, "spread", 1200.0)
            .macro_value(0, "pitches", 4.0)
            .macro_value(0, "chirp", 0.6)
            .macro_value(0, "damp", 0.5)
            .macro_value(0, "pool", 0.4)
            .macro_value(0, "splash", 0.2)
            .macro_value(0, "width", 0.9)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // one heavy drop a note into a full pool, with a hard splash: a tuned water drum
        Preset::init("Water Drum")
            .engine(0, Drip)
            .macro_value(0, "rate", 0.5)
            .macro_value(0, "regular", 1.0)
            .macro_value(0, "spread", 0.0)
            .macro_value(0, "pitches", 1.0) // Note
            .macro_value(0, "chirp", 0.25)
            .macro_value(0, "damp", 2.0)
            .macro_value(0, "pool", 1.0)
            .macro_value(0, "splash", 0.6)
            .macro_value(0, "width", 0.3)
            .macro_value(0, "tone", 6000.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.15),
        // one clear, long-ringing drop a note, barely rising: soft glassy keys
        Preset::init("Dew Keys")
            .engine(0, Drip)
            .macro_value(0, "rate", 0.5)
            .macro_value(0, "regular", 1.0)
            .macro_value(0, "spread", 0.0)
            .macro_value(0, "pitches", 1.0) // Note
            .macro_value(0, "chirp", 0.1)
            .macro_value(0, "damp", 0.3)
            .macro_value(0, "pool", 0.5)
            .macro_value(0, "splash", 0.05)
            .macro_value(0, "width", 0.5)
            .macro_value(0, "tone", 9000.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.35),
        // a steady drip ten times a second on the note and its octaves: a dripping lead
        Preset::init("Faucet")
            .engine(0, Drip)
            .macro_value(0, "rate", 10.0)
            .macro_value(0, "regular", 1.0)
            .macro_value(0, "spread", 0.0)
            .macro_value(0, "pitches", 2.0) // Octaves
            .macro_value(0, "chirp", 0.8)
            .macro_value(0, "damp", 1.5)
            .macro_value(0, "pool", 0.6)
            .macro_value(0, "splash", 0.2)
            .macro_value(0, "width", 0.3)
            .macro_value(0, "tone", 8000.0)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.15),
        // one slow, sweeping ping a second, rising all the way, echoing far
        Preset::init("Sonar Ping")
            .engine(0, Drip)
            .macro_value(0, "rate", 1.0)
            .macro_value(0, "regular", 1.0)
            .macro_value(0, "spread", 0.0)
            .macro_value(0, "pitches", 1.0) // Note
            .macro_value(0, "chirp", 1.0)
            .macro_value(0, "damp", 0.25)
            .macro_value(0, "pool", 0.2)
            .macro_value(0, "splash", 0.0)
            .macro_value(0, "width", 0.8)
            .macro_value(0, "tone", 5000.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.4)
            .part(0, Pp::SendReverb, 0.4),
        // random drops scattered over each note's harmonics: a garden in the rain
        Preset::init("Rain Garden")
            .engine(0, Drip)
            .macro_value(0, "rate", 15.0)
            .macro_value(0, "regular", 0.0)
            .macro_value(0, "spread", 700.0)
            .macro_value(0, "pitches", 4.0) // Harmonics
            .macro_value(0, "chirp", 0.5)
            .macro_value(0, "damp", 0.5)
            .macro_value(0, "pool", 0.3)
            .macro_value(0, "splash", 0.15)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "tone", 10000.0)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // a breathy flute: odd harmonics in a haze, a chiff that settles; harder notes breathier
        Preset::init("Breath Flute")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.35)
            .macro_value(0, "partials", 8.0)
            .macro_value(0, "tilt", 1.4)
            .macro_value(0, "oddeven", -0.6)
            .macro_value(0, "onset", 0.6)
            .macro_value(0, "settle", 0.15)
            .macro_value(0, "width", 0.4)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 1.0) // -> Bandwidth
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::Attack, 0.04)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendReverb, 0.3),
        // 24 hazy harmonics, wide and slow: a pad made of fog
        Preset::init("Fog Pad")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.25)
            .macro_value(0, "partials", 24.0)
            .macro_value(0, "tilt", 1.2)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // a clear harmonic walking up through the fog (LFO 1 on Focus at)
        Preset::init("Spotlight")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.55)
            .macro_value(0, "partials", 24.0)
            .macro_value(0, "tilt", 0.7)
            .macro_value(0, "focusat", 8.0)
            .macro_value(0, "focuswidth", 1.2)
            .macro_value(0, "focusamt", 0.8)
            .macro_value(0, "width", 0.8)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.15) // Hz
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 5.0) // -> Focus at
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.35),
        // 32 harmonics washing from tone into wind and back (LFO 1 on Bandwidth)
        Preset::init("Tide")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.5)
            .macro_value(0, "partials", 32.0)
            .macro_value(0, "tilt", 1.0)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.08) // Hz
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 1.0) // -> Bandwidth
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.4),
        // six dark harmonics with a burst of steam at each note
        Preset::init("Steam Bass")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.15)
            .macro_value(0, "partials", 6.0)
            .macro_value(0, "tilt", 1.6)
            .macro_value(0, "onset", 0.8)
            .macro_value(0, "settle", 0.08)
            .macro_value(0, "width", 0.2)
            .part(0, Pp::Mode, 1.0) // Mono
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, 0.0),
        // twelve nearly pure harmonics with a faint flutter: an airy organ
        Preset::init("Mist Organ")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.06)
            .macro_value(0, "partials", 12.0)
            .macro_value(0, "tilt", 0.8)
            .macro_value(0, "width", 0.5)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3),
        // breathy harmonics with a spotlight that drifts like a vowel: a whispering choir
        Preset::init("Whisper Choir")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.5)
            .macro_value(0, "partials", 20.0)
            .macro_value(0, "tilt", 1.3)
            .macro_value(0, "focusat", 3.0)
            .macro_value(0, "focuswidth", 2.5)
            .macro_value(0, "focusamt", 0.7)
            .macro_value(0, "onset", 0.3)
            .macro_value(0, "settle", 0.4)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.2) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 5.0) // -> Focus at
            .part(0, Pp::route(0, 2), 0.08)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.45),
        // harmonics almost all breath, cut short: a soft, airy pluck
        Preset::init("Air Pluck")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.85)
            .macro_value(0, "partials", 16.0)
            .macro_value(0, "tilt", 0.9)
            .macro_value(0, "onset", 1.0)
            .macro_value(0, "settle", 0.05)
            .macro_value(0, "width", 0.6)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.18)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -2.0),
        // thirty-two clear harmonics that the wheel dissolves into static
        Preset::init("Static Bloom")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.0)
            .macro_value(0, "partials", 32.0)
            .macro_value(0, "tilt", 0.8)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 1.0) // -> Bandwidth
            .part(0, Pp::route(0, 2), 0.8)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // three dark, breathy harmonics with vibrato, gliding: a ghostly whistle
        Preset::init("Ghost Whistle")
            .engine(0, Haze)
            .macro_value(0, "bandwidth", 0.12)
            .macro_value(0, "partials", 3.0)
            .macro_value(0, "tilt", 2.5)
            .macro_value(0, "oddeven", -0.3)
            .macro_value(0, "onset", 0.5)
            .macro_value(0, "settle", 0.2)
            .macro_value(0, "width", 0.3)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 5.0) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch: vibrato
            .part(0, Pp::route(0, 2), 0.01)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.12)
            .part(0, Pp::Attack, 0.08)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.4),
        // twenty prime partials that ring and die, the high ones first: clear, hollow bells
        Preset::init("Prime Bells")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 1.0)
            .macro_value(0, "count", 20.0)
            .macro_value(0, "tilt", 0.9)
            .macro_value(0, "decay", 3.0)
            .macro_value(0, "decaytilt", 1.0)
            .macro_value(0, "shimmer", 2.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 5.0) // -> Tilt
            .part(0, Pp::route(0, 2), -0.2)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendReverb, 0.3),
        // thirty-two golden partials: a gong that blooms and fades
        Preset::init("Golden Gong")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 3.0)
            .macro_value(0, "count", 32.0)
            .macro_value(0, "tilt", 0.7)
            .macro_value(0, "decay", 8.0)
            .macro_value(0, "decaytilt", 0.6)
            .macro_value(0, "shimmer", 4.0)
            .macro_value(0, "spread", 0.3)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.35),
        // the square roots: a cluster that thickens as it rises, beating between the sides
        Preset::init("Root Drone")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 4.0)
            .macro_value(0, "count", 32.0)
            .macro_value(0, "tilt", 0.8)
            .macro_value(0, "shimmer", 6.0)
            .macro_value(0, "spread", 0.5)
            .part(0, Pp::Attack, 2.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // Fibonacci partials folded into two octaves: a cluster around the fifth and sixth
        Preset::init("Fibonacci Pad")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 2.0)
            .macro_value(0, "count", 12.0)
            .macro_value(0, "fold", 2.0)
            .macro_value(0, "tilt", 0.8)
            .macro_value(0, "shimmer", 4.0)
            .macro_value(0, "spread", 0.4)
            .part(0, Pp::Attack, 0.6)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.4),
        // an organ that turns into a gong and back (LFO 1 on Morph)
        Preset::init("Series Morph")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 0.0)
            .macro_value(0, "seriesb", 3.0)
            .macro_value(0, "morph", 0.5)
            .macro_value(0, "count", 16.0)
            .macro_value(0, "tilt", 1.0)
            .macro_value(0, "shimmer", 3.0)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.1) // Hz
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> Morph
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.3),
        // a few prime partials that die fast, the high ones first: a woody, hollow bass
        Preset::init("Odd Bass")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 1.0)
            .macro_value(0, "count", 8.0)
            .macro_value(0, "tilt", 1.4)
            .macro_value(0, "decay", 0.9)
            .macro_value(0, "decaytilt", 1.4)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.12)
            .part(0, Pp::Level, -3.0),
        // golden partials struck like metal bars; harder notes ring brighter
        Preset::init("Bronze Keys")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 3.0)
            .macro_value(0, "count", 12.0)
            .macro_value(0, "tilt", 1.3)
            .macro_value(0, "decay", 1.6)
            .macro_value(0, "decaytilt", 1.5)
            .macro_value(0, "shimmer", 1.5)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 5.0) // -> Tilt
            .part(0, Pp::route(0, 2), -0.25)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.2)
            .part(0, Pp::SendReverb, 0.2),
        // harmonic partials that start bent toward the primes and settle into a clear tone
        Preset::init("Glint Lead")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 0.0)
            .macro_value(0, "seriesb", 1.0)
            .macro_value(0, "count", 10.0)
            .macro_value(0, "tilt", 1.2)
            .macro_value(0, "shimmer", 5.0)
            .macro_value(0, "spread", 0.3)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.25)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 3.0) // -> Morph
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.015)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.25),
        // golden partials that jump toward the primes and back at random, twice a second
        Preset::init("Stepped Chimes")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 3.0)
            .macro_value(0, "seriesb", 1.0)
            .macro_value(0, "morph", 0.3)
            .macro_value(0, "count", 20.0)
            .macro_value(0, "tilt", 1.0)
            .macro_value(0, "shimmer", 6.0)
            .macro_value(0, "spread", 0.7)
            .part(0, Pp::lfo(0, 0), 4.0) // S&H
            .part(0, Pp::lfo(0, 1), 2.0) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 3.0) // -> Morph
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.45),
        // four prime partials gone in a moment: a dry, tuned wood block
        Preset::init("Prime Blocks")
            .engine(0, Spiral)
            .macro_value(0, "seriesa", 1.0)
            .macro_value(0, "count", 4.0)
            .macro_value(0, "tilt", 0.6)
            .macro_value(0, "decay", 0.12)
            .macro_value(0, "decaytilt", 1.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 7.0) // -> Decay
            .part(0, Pp::route(0, 2), 0.15)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -2.0)
            .part(0, Pp::SendReverb, 0.15),
        // three strands on octaves turning slowly at different rates; each note starts further round
        Preset::init("Orbit Pad")
            .engine(0, Helix)
            .macro_value(0, "twist", 0.2)
            .macro_value(0, "strands", 3.0)
            .macro_value(0, "harmonics", 1.0)
            .macro_value(0, "ratio", 1.5)
            .macro_value(0, "tilt", 1.0)
            .macro_value(0, "guard", 0.4)
            .macro_value(0, "fan", 1.0)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.3),
        // one sine, its ears 4 Hz apart: a binaural beat that stays alive in mono
        Preset::init("Binaural Drone")
            .engine(0, Helix)
            .macro_value(0, "twist", 4.0)
            .macro_value(0, "strands", 1.0)
            .macro_value(0, "guard", 0.5)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.4),
        // two saws in unison turning opposite ways: a lead that twists between the ears
        Preset::init("Helix Lead")
            .engine(0, Helix)
            .macro_value(0, "wave", 2.0)
            .macro_value(0, "strands", 2.0)
            .macro_value(0, "harmonics", 0.0)
            .macro_value(0, "direction", 2.0)
            .macro_value(0, "twist", 1.5)
            .macro_value(0, "tilt", 0.0)
            .macro_value(0, "guard", 0.6)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.2),
        // two strands on harmonics swinging to the far side and back
        Preset::init("Pendulum")
            .engine(0, Helix)
            .macro_value(0, "motion", 1.0)
            .macro_value(0, "strands", 2.0)
            .macro_value(0, "harmonics", 2.0)
            .macro_value(0, "twist", 0.3)
            .macro_value(0, "width", 0.8)
            .macro_value(0, "wave", 1.0)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendReverb, 0.25),
        // six strands on odd harmonics, each turning twice as fast as the last; higher notes faster
        Preset::init("Spiral Stair")
            .engine(0, Helix)
            .macro_value(0, "strands", 6.0)
            .macro_value(0, "harmonics", 3.0)
            .macro_value(0, "tilt", 1.4)
            .macro_value(0, "twist", 0.1)
            .macro_value(0, "ratio", 2.0)
            .macro_value(0, "track", 0.5)
            .macro_value(0, "fan", 1.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Decay, 0.8)
            .part(0, Pp::Sustain, 0.5)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.25),
        // triangles on the note and the octave, turning slowly; the guard keeps the low end solid in mono
        Preset::init("Turning Bass")
            .engine(0, Helix)
            .macro_value(0, "wave", 1.0)
            .macro_value(0, "strands", 2.0)
            .macro_value(0, "harmonics", 1.0)
            .macro_value(0, "tilt", 0.6)
            .macro_value(0, "twist", 0.3)
            .macro_value(0, "width", 0.6)
            .macro_value(0, "guard", 1.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.003)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.7)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -4.0),
        // four sine strands spinning fast, each note fanned round: a pluck that flickers between the ears
        Preset::init("Spin Pluck")
            .engine(0, Helix)
            .macro_value(0, "strands", 4.0)
            .macro_value(0, "harmonics", 2.0)
            .macro_value(0, "tilt", 0.8)
            .macro_value(0, "twist", 6.0)
            .macro_value(0, "ratio", 1.3)
            .macro_value(0, "fan", 1.0)
            .part(0, Pp::Attack, 0.006)
            .part(0, Pp::Decay, 0.35)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.3),
        // triangles on odd harmonics swinging out and back, every other one the other way
        Preset::init("Sway Pad")
            .engine(0, Helix)
            .macro_value(0, "wave", 1.0)
            .macro_value(0, "motion", 1.0)
            .macro_value(0, "direction", 2.0)
            .macro_value(0, "strands", 5.0)
            .macro_value(0, "harmonics", 3.0)
            .macro_value(0, "tilt", 1.2)
            .macro_value(0, "twist", 0.15)
            .macro_value(0, "ratio", 1.2)
            .macro_value(0, "fan", 1.0)
            .part(0, Pp::Attack, 1.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.8)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.4),
        // six sine drawbars turning fast against each other: an organ through a spinning speaker
        Preset::init("Rotor Organ")
            .engine(0, Helix)
            .macro_value(0, "strands", 6.0)
            .macro_value(0, "harmonics", 2.0)
            .macro_value(0, "tilt", 0.7)
            .macro_value(0, "twist", 6.5)
            .macro_value(0, "ratio", 1.0)
            .macro_value(0, "direction", 2.0)
            .macro_value(0, "guard", 0.6)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.2),
        // three saws whose twist an LFO sweeps from a slow turn to a roar, sliding between notes
        Preset::init("Vortex")
            .engine(0, Helix)
            .macro_value(0, "wave", 2.0)
            .macro_value(0, "strands", 3.0)
            .macro_value(0, "harmonics", 0.0)
            .macro_value(0, "twist", 2.0)
            .macro_value(0, "ratio", 2.0)
            .macro_value(0, "track", 1.0)
            .macro_value(0, "guard", 0.5)
            .part(0, Pp::lfo(0, 0), 1.0) // Triangle
            .part(0, Pp::lfo(0, 1), 0.25) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 1.0) // -> Twist
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.2)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendDelay, 0.3)
            .part(0, Pp::SendReverb, 0.3),
        // Bloom: the classic octave bloom on a held note
        Preset::init("Hold Note")
            .engine(0, Bloom)
            .macro_value(0, "drive", 0.6)
            .macro_value(0, "harmonic", 2.0)
            .macro_value(0, "gain", 1.4)
            .macro_value(0, "onset", 0.8)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.2),
        // the 3rd harmonic wails, wavering as the player moves
        Preset::init("Fifth Wail")
            .engine(0, Bloom)
            .macro_value(0, "harmonic", 3.0)
            .macro_value(0, "drive", 0.8)
            .macro_value(0, "gain", 1.6)
            .macro_value(0, "sway", 0.4)
            .macro_value(0, "onset", 0.6)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.15)
            .part(0, Pp::SendReverb, 0.2),
        // chords into feedback: the room picks each note's harmonic
        Preset::init("Amp Wall")
            .engine(0, Bloom)
            .macro_value(0, "harmonic", 0.0)
            .macro_value(0, "distance", 1.5)
            .macro_value(0, "drive", 0.9)
            .macro_value(0, "sway", 0.5)
            .macro_value(0, "gain", 1.6)
            .macro_value(0, "onset", 0.5)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -11.0)
            .part(0, Pp::SendReverb, 0.35),
        // a clean string that slowly swells back on its own fundamental
        Preset::init("Clean Swell")
            .engine(0, Bloom)
            .macro_value(0, "drive", 0.15)
            .macro_value(0, "tone", 6000.0)
            .macro_value(0, "harmonic", 1.0)
            .macro_value(0, "onset", 2.5)
            .macro_value(0, "gain", 1.5)
            .macro_value(0, "pick", 0.3)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.5),
        // the player walks toward the amp and back: the bloom steps between harmonics
        Preset::init("Walk Up")
            .engine(0, Bloom)
            .macro_value(0, "harmonic", 0.0)
            .macro_value(0, "gain", 1.7)
            .macro_value(0, "drive", 0.7)
            .macro_value(0, "onset", 0.3)
            .macro_value(0, "sway", 0.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.1) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 7.0) // -> Distance
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::SendReverb, 0.3),
        // a thick string plucked mid-way into a hot, dark amp, no feedback: a fuzz bass
        Preset::init("Fuzz Bass")
            .engine(0, Bloom)
            .macro_value(0, "pick", 0.6)
            .macro_value(0, "position", 0.3)
            .macro_value(0, "sustain", 3.0)
            .macro_value(0, "drive", 0.8)
            .macro_value(0, "tone", 1400.0)
            .macro_value(0, "gain", 0.0)
            .macro_value(0, "mute", 0.05)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -5.0),
        // a clean, bright string near the bridge, muted quickly: scratchy funk rhythm
        Preset::init("Clean Funk")
            .engine(0, Bloom)
            .macro_value(0, "pick", 0.75)
            .macro_value(0, "position", 0.1)
            .macro_value(0, "sustain", 1.5)
            .macro_value(0, "drive", 0.05)
            .macro_value(0, "tone", 6000.0)
            .macro_value(0, "gain", 0.0)
            .macro_value(0, "mute", 0.03)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.05)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendChorus, 0.25),
        // driven hard, the double octave screams in fast and wavers; bend the held note
        Preset::init("High Scream")
            .engine(0, Bloom)
            .macro_value(0, "harmonic", 4.0)
            .macro_value(0, "drive", 0.9)
            .macro_value(0, "gain", 1.8)
            .macro_value(0, "onset", 0.25)
            .macro_value(0, "sway", 0.6)
            .macro_value(0, "level", 0.6)
            .macro_value(0, "tone", 4500.0)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.25),
        // chords left ringing far from the amp: the sixth harmonic rises slowly over each one
        Preset::init("Overtone Wash")
            .engine(0, Bloom)
            .macro_value(0, "harmonic", 6.0)
            .macro_value(0, "distance", 6.0)
            .macro_value(0, "drive", 0.3)
            .macro_value(0, "tone", 2500.0)
            .macro_value(0, "gain", 1.3)
            .macro_value(0, "onset", 0.6)
            .macro_value(0, "level", 0.35)
            .macro_value(0, "sway", 0.8)
            .macro_value(0, "pick", 0.3)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.6),
        // short, crunchy chord stabs, choked as soon as the keys come up
        Preset::init("Crunch Stabs")
            .engine(0, Bloom)
            .macro_value(0, "pick", 0.8)
            .macro_value(0, "position", 0.2)
            .macro_value(0, "drive", 0.75)
            .macro_value(0, "tone", 3000.0)
            .macro_value(0, "gain", 0.0)
            .macro_value(0, "mute", 0.02)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.03)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.15),
        // Just: a soft choir whose chords settle into pure ratios from their root
        Preset::init("Pure Choir")
            .engine(0, Just)
            .macro_value(0, "timbre", 0.35)
            .macro_value(0, "tone", 3000.0)
            .macro_value(0, "reference", 1.0)
            .macro_value(0, "retune", 0.12)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.8)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendChorus, 0.3)
            .part(0, Pp::SendReverb, 0.4),
        // an organ without the beating: retunes almost at once
        Preset::init("Still Organ")
            .engine(0, Just)
            .macro_value(0, "timbre", 0.8)
            .macro_value(0, "tone", 5000.0)
            .macro_value(0, "reference", 1.0)
            .macro_value(0, "retune", 0.02)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.25),
        // each chord slides audibly into tune from its lowest note
        Preset::init("Slow Settle")
            .engine(0, Just)
            .macro_value(0, "timbre", 1.0)
            .macro_value(0, "tone", 2500.0)
            .macro_value(0, "reference", 0.0)
            .macro_value(0, "retune", 1.2)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.3),
        // barbershop sevenths: 7-limit ratios from the root
        Preset::init("Blue Seventh")
            .engine(0, Just)
            .macro_value(0, "timbre", 0.6)
            .macro_value(0, "reference", 1.0)
            .macro_value(0, "limit", 1.0)
            .macro_value(0, "tone", 4000.0)
            .part(0, Pp::Attack, 0.08)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.3),
        // static just intonation in A: every note tuned from the tonic
        Preset::init("Fifths Drone")
            .engine(0, Just)
            .macro_value(0, "timbre", 0.5)
            .macro_value(0, "reference", 2.0)
            .macro_value(0, "key", 9.0)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.5),
        // dark saws that the mod wheel opens up, chords settling as they swell
        Preset::init("Pure Strings")
            .engine(0, Just)
            .macro_value(0, "timbre", 1.0)
            .macro_value(0, "tone", 900.0)
            .macro_value(0, "retune", 0.3)
            .part(0, Pp::route(0, 0), 3.0) // Wheel
            .part(0, Pp::route(0, 1), 7.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.9)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendChorus, 0.35)
            .part(0, Pp::SendReverb, 0.35),
        // a triangle that rings and fades, already in tune; harder notes are brighter
        Preset::init("Clear Keys")
            .engine(0, Just)
            .macro_value(0, "timbre", 0.5)
            .macro_value(0, "tone", 2500.0)
            .macro_value(0, "retune", 0.03)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 7.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.3)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 1.4)
            .part(0, Pp::Sustain, 0.25)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.25),
        // saws with a filter that blooms on each chord, sevenths tuned to 7/4
        Preset::init("Calm Brass")
            .engine(0, Just)
            .macro_value(0, "timbre", 1.0)
            .macro_value(0, "tone", 700.0)
            .macro_value(0, "limit", 1.0)
            .macro_value(0, "retune", 0.08)
            .part(0, Pp::env(0, 0), 0.06)
            .part(0, Pp::env(0, 1), 0.4)
            .part(0, Pp::env(0, 2), 0.4)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 7.0) // -> Tone
            .part(0, Pp::route(0, 2), 0.35)
            .part(0, Pp::Attack, 0.04)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.2),
        // Strength swings slowly from equal temperament to pure: the beating comes and goes
        Preset::init("Temper Sway")
            .engine(0, Just)
            .macro_value(0, "timbre", 0.75)
            .macro_value(0, "tone", 3000.0)
            .macro_value(0, "strength", 0.5)
            .macro_value(0, "retune", 0.05)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.2) // Hz
            .part(0, Pp::lfo(0, 3), 1.0) // Global
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 4.0) // -> Strength
            .part(0, Pp::route(0, 2), 0.5)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.3),
        // warm, nearly sine voices tuned from C with 7-limit ratios: a still pad in one key
        Preset::init("Warm Ratios")
            .engine(0, Just)
            .macro_value(0, "timbre", 0.25)
            .macro_value(0, "tone", 1400.0)
            .macro_value(0, "reference", 2.0)
            .macro_value(0, "key", 0.0)
            .macro_value(0, "limit", 1.0)
            .part(0, Pp::Attack, 1.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendChorus, 0.2)
            .part(0, Pp::SendReverb, 0.5),
        // Cicada: a summer field, eight callers per note swelling out of step
        Preset::init("Summer Field")
            .engine(0, Cicada)
            .macro_value(0, "callers", 8.0)
            .macro_value(0, "spread", 0.06)
            .macro_value(0, "phrase", 3.0)
            .macro_value(0, "rise", 0.7)
            .macro_value(0, "width", 1.0)
            .part(0, Pp::Attack, 0.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.35),
        // a cricket: a file scraped four times a second, each stroke a chirp
        Preset::init("Night Cricket")
            .engine(0, Cicada)
            .macro_value(0, "mode", 1.0)
            .macro_value(0, "stroke", 4.0)
            .macro_value(0, "sweep", 0.6)
            .macro_value(0, "body", 40.0)
            .macro_value(0, "divide", 8.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendDelay, 0.2),
        // ticking that follows the notes; harder notes snap more
        Preset::init("Tick Tock")
            .engine(0, Cicada)
            .macro_value(0, "divide", 48.0)
            .macro_value(0, "ribs", 2.0)
            .macro_value(0, "click", 0.6)
            .macro_value(0, "rest", 0.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.6)
            .part(0, Pp::Sustain, 0.4)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 5.0) // -> Click
            .part(0, Pp::route(0, 2), 0.3),
        // a rattling buzz bass
        Preset::init("Rattle Bass")
            .engine(0, Cicada)
            .macro_value(0, "divide", 12.0)
            .macro_value(0, "ribs", 5.0)
            .macro_value(0, "body", 8.0)
            .macro_value(0, "rise", 0.0)
            .macro_value(0, "rest", 0.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::route(0, 0), 1.0) // Velocity
            .part(0, Pp::route(0, 1), 5.0) // -> Click
            .part(0, Pp::route(0, 2), 0.25),
        // slow calls from four callers per note, swelling into the hall
        Preset::init("Cicada Choir")
            .engine(0, Cicada)
            .macro_value(0, "callers", 4.0)
            .macro_value(0, "phrase", 6.0)
            .macro_value(0, "rise", 0.9)
            .macro_value(0, "rest", 0.3)
            .part(0, Pp::Attack, 1.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.5),
        // one click a buckle into a body that rings: a tuned, hollow knock
        Preset::init("Seed Pod")
            .engine(0, Cicada)
            .macro_value(0, "divide", 64.0)
            .macro_value(0, "ribs", 1.0)
            .macro_value(0, "body", 70.0)
            .macro_value(0, "click", 0.3)
            .macro_value(0, "rise", 0.0)
            .macro_value(0, "rest", 0.0)
            .macro_value(0, "jitter", 0.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Decay, 0.25)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -2.0)
            .part(0, Pp::SendReverb, 0.2),
        // a tight buzz that slides between notes and wavers: an insect that sings the tune
        Preset::init("Hornet Lead")
            .engine(0, Cicada)
            .macro_value(0, "divide", 4.0)
            .macro_value(0, "ribs", 3.0)
            .macro_value(0, "body", 12.0)
            .macro_value(0, "click", 0.1)
            .macro_value(0, "rise", 0.0)
            .macro_value(0, "rest", 0.0)
            .macro_value(0, "jitter", 0.05)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 5.5) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.012)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.07)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.25)
            .part(0, Pp::Level, -5.0)
            .part(0, Pp::SendDelay, 0.2),
        // six scrapers a note, fast and ragged, spread wide: a meadow after dark
        Preset::init("Meadow Night")
            .engine(0, Cicada)
            .macro_value(0, "mode", 1.0)
            .macro_value(0, "callers", 6.0)
            .macro_value(0, "spread", 0.15)
            .macro_value(0, "width", 1.0)
            .macro_value(0, "stroke", 18.0)
            .macro_value(0, "sweep", 0.9)
            .macro_value(0, "jitter", 0.5)
            .macro_value(0, "divide", 6.0)
            .macro_value(0, "body", 30.0)
            .macro_value(0, "phrase", 2.5)
            .macro_value(0, "rest", 0.4)
            .part(0, Pp::Attack, 0.8)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.45),
        // the membrane buzzing almost at the note, eight ribs a buckle, never resting: a reedy organ
        Preset::init("Wing Organ")
            .engine(0, Cicada)
            .macro_value(0, "divide", 2.0)
            .macro_value(0, "ribs", 8.0)
            .macro_value(0, "body", 40.0)
            .macro_value(0, "click", 0.05)
            .macro_value(0, "callers", 3.0)
            .macro_value(0, "spread", 0.01)
            .macro_value(0, "rise", 0.0)
            .macro_value(0, "rest", 0.0)
            .macro_value(0, "jitter", 0.0)
            .part(0, Pp::Attack, 0.03)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -10.0)
            .part(0, Pp::SendReverb, 0.3),
        // calls a quarter of a second long, half rest: each chord pulses in quick chirps
        Preset::init("Chirp Pulse")
            .engine(0, Cicada)
            .macro_value(0, "divide", 10.0)
            .macro_value(0, "ribs", 3.0)
            .macro_value(0, "body", 25.0)
            .macro_value(0, "callers", 2.0)
            .macro_value(0, "phrase", 0.25)
            .macro_value(0, "rise", 1.0)
            .macro_value(0, "rest", 0.5)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.3),
        // Corona: a fog of five drifting saws stacked in octaves and fifths
        Preset::init("Morning Field")
            .engine(0, Corona)
            .macro_value(0, "drift", 0.4)
            .macro_value(0, "cutoff", 1200.0)
            .macro_value(0, "reso", 0.25)
            .part(0, Pp::Attack, 2.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.45),
        // five oscillators a few cents apart: a slow, rolling beat
        Preset::init("Cluster Hum")
            .engine(0, Corona)
            .macro_value(0, "tune2", -0.15)
            .macro_value(0, "tune3", 0.1)
            .macro_value(0, "tune4", 0.2)
            .macro_value(0, "tune5", 12.05)
            .macro_value(0, "peak", 0.3)
            .macro_value(0, "cutoff", 1800.0)
            .macro_value(0, "reso", 0.4)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 3.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.4),
        // the focused end: cross-modulated, band-passed, resonant and driven
        Preset::init("Copper Sky")
            .engine(0, Corona)
            .macro_value(0, "fm", 0.5)
            .macro_value(0, "peak", 1.0)
            .macro_value(0, "reso", 0.7)
            .macro_value(0, "drive", 0.6)
            .macro_value(0, "cutoff", 1400.0)
            .part(0, Pp::Attack, 1.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendReverb, 0.35),
        // streams of random beeps from the clocked chaos box
        Preset::init("Shortwave")
            .engine(0, Corona)
            .macro_value(0, "voice", 1.0)
            .macro_value(0, "clock", 9.0)
            .macro_value(0, "bend", 0.6)
            .macro_value(0, "random", 0.7)
            .macro_value(0, "chop", 0.3)
            .macro_value(0, "cutoff", 4000.0)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.3),
        // a slow siren wailing under a resonant filter
        Preset::init("Low Siren")
            .engine(0, Corona)
            .macro_value(0, "voice", 1.0)
            .macro_value(0, "clock", 0.4)
            .macro_value(0, "bend", 0.8)
            .macro_value(0, "reso", 0.5)
            .macro_value(0, "cutoff", 900.0)
            .part(0, Pp::Attack, 0.2)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.5)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3),
        // the melodic pair a few cents apart, gliding, through a singing filter
        Preset::init("Sun Lead")
            .engine(0, Corona)
            .macro_value(0, "voice", 2.0)
            .macro_value(0, "wave", 1.5)
            .macro_value(0, "tune2", 0.08)
            .macro_value(0, "drift", 0.25)
            .macro_value(0, "cutoff", 2200.0)
            .macro_value(0, "reso", 0.45)
            .macro_value(0, "drive", 0.3)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.06)
            .part(0, Pp::Attack, 0.02)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.6)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.25),
        // the melodic pair an octave apart, low and driven through a buzzing filter
        Preset::init("Grit Bass")
            .engine(0, Corona)
            .macro_value(0, "voice", 2.0)
            .macro_value(0, "wave", 1.0)
            .macro_value(0, "tune2", -12.0)
            .macro_value(0, "fm", 0.15)
            .macro_value(0, "drift", 0.1)
            .macro_value(0, "cutoff", 350.0)
            .macro_value(0, "reso", 0.5)
            .macro_value(0, "drive", 0.5)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.18)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 13.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.25)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -6.0),
        // five squares on a minor seventh chord from one key, a band-pass sweeping slowly through them
        Preset::init("Dusk Chord")
            .engine(0, Corona)
            .macro_value(0, "wave", 2.0)
            .macro_value(0, "tune2", -12.0)
            .macro_value(0, "tune3", 3.0)
            .macro_value(0, "tune4", 7.0)
            .macro_value(0, "tune5", 10.0)
            .macro_value(0, "drift", 0.35)
            .macro_value(0, "cutoff", 900.0)
            .macro_value(0, "reso", 0.4)
            .macro_value(0, "peak", 0.6)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 0.15) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 13.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.2)
            .part(0, Pp::Attack, 1.5)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 2.5)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendReverb, 0.45),
        // the chaos box clocked fast, chopped and random, cut short: ticking static
        Preset::init("Static Ticks")
            .engine(0, Corona)
            .macro_value(0, "voice", 1.0)
            .macro_value(0, "clock", 28.0)
            .macro_value(0, "bend", 0.5)
            .macro_value(0, "chop", 0.9)
            .macro_value(0, "random", 0.9)
            .macro_value(0, "cutoff", 6000.0)
            .macro_value(0, "reso", 0.3)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.15)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.3),
        // the pair a fifth apart, cross-modulated through a band-pass, with a slow vibrato
        Preset::init("Wire Lead")
            .engine(0, Corona)
            .macro_value(0, "voice", 2.0)
            .macro_value(0, "wave", 0.5)
            .macro_value(0, "tune2", 7.0)
            .macro_value(0, "fm", 0.45)
            .macro_value(0, "drift", 0.15)
            .macro_value(0, "cutoff", 1600.0)
            .macro_value(0, "reso", 0.55)
            .macro_value(0, "peak", 0.8)
            .macro_value(0, "drive", 0.25)
            .part(0, Pp::lfo(1, 0), 0.0) // Sine
            .part(0, Pp::lfo(1, 1), 5.0) // Hz
            .part(0, Pp::route(0, 0), 7.0) // LFO 2
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.012)
            .part(0, Pp::Mode, 2.0) // Legato
            .part(0, Pp::Glide, 0.15)
            .part(0, Pp::Attack, 0.03)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.5)
            .part(0, Pp::Level, -7.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.25),
        // a resonant filter snapping shut on every note: a mono pluck for arpeggios
        Preset::init("Flare Pluck")
            .engine(0, Corona)
            .macro_value(0, "voice", 2.0)
            .macro_value(0, "wave", 1.5)
            .macro_value(0, "tune2", 12.03)
            .macro_value(0, "drift", 0.1)
            .macro_value(0, "cutoff", 300.0)
            .macro_value(0, "reso", 0.6)
            .part(0, Pp::env(0, 0), 0.001)
            .part(0, Pp::env(0, 1), 0.15)
            .part(0, Pp::env(0, 2), 0.0)
            .part(0, Pp::route(0, 0), 8.0) // Env 1
            .part(0, Pp::route(0, 1), 13.0) // -> Cutoff
            .part(0, Pp::route(0, 2), 0.45)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.2)
            .part(0, Pp::Sustain, 0.3)
            .part(0, Pp::Release, 0.15)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendDelay, 0.3),
        // Ivory: a modelled acoustic piano that owns its loudness, its dampers and the
        // pedal (D93, D95): the amp envelope just holds; the engine ends the notes.
        // Piano 0 Concert, 1 Parlour, 2 Upright; Mic 0 Player, 1 Close, 2 Audience; Lid
        // 0 Closed, 1 Half, 2 Open.
        Preset::init("Concert Stage")
            .engine(0, Ivory)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendReverb, 0.15),
        // from the hall: the lid's reflection and more of the strings ringing together
        Preset::init("Recital Hall")
            .engine(0, Ivory)
            .macro_value(0, "mic", 2.0)
            .macro_value(0, "resonance", 0.6)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendReverb, 0.3),
        // mics inside the lid on a brighter hammer: a pop and jazz piano
        Preset::init("Studio Close")
            .engine(0, Ivory)
            .macro_value(0, "mic", 1.0)
            .macro_value(0, "hammer", 0.6)
            .macro_value(0, "mechanics", 0.4)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendReverb, 0.08),
        // a smaller grand with the lid half up and a little unevenness
        Preset::init("Parlour Grand")
            .engine(0, Ivory)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "lid", 1.0)
            .macro_value(0, "character", 0.5)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendReverb, 0.15),
        // the upright at home: lid shut, a worn action you can hear
        Preset::init("Home Upright")
            .engine(0, Ivory)
            .macro_value(0, "model", 2.0)
            .macro_value(0, "lid", 0.0)
            .macro_value(0, "character", 0.6)
            .macro_value(0, "mechanics", 0.5)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendReverb, 0.1),
        // the felt strip down: a soft, close, intimate upright with its noises
        Preset::init("Felt Night")
            .engine(0, Ivory)
            .macro_value(0, "model", 2.0)
            .macro_value(0, "lid", 0.0)
            .macro_value(0, "hammer", 0.05)
            .macro_value(0, "mechanics", 0.6)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, 0.0)
            .part(0, Pp::SendReverb, 0.2),
        // an upright with its unisons far apart, hard felt and a worn action: the bar-room piano
        Preset::init("Saloon Upright")
            .engine(0, Ivory)
            .macro_value(0, "model", 2.0)
            .macro_value(0, "lid", 1.0)
            .macro_value(0, "hammer", 0.75)
            .macro_value(0, "unison", 3.0)
            .macro_value(0, "character", 0.85)
            .macro_value(0, "mechanics", 0.6)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendReverb, 0.1),
        // the concert grand's low end struck hard, with all its knock and ring: play it in the bass
        Preset::init("Thunder Grand")
            .engine(0, Ivory)
            .macro_value(0, "hammer", 0.8)
            .macro_value(0, "dynamics", 1.0)
            .macro_value(0, "phantom", 1.0)
            .macro_value(0, "resonance", 0.8)
            .macro_value(0, "body", 0.8)
            .macro_value(0, "decay", 1.4)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -4.0)
            .part(0, Pp::SendReverb, 0.25),
        // from the back of the hall, lid half up on soft felt: a distant, blooming grand
        Preset::init("Far Hall")
            .engine(0, Ivory)
            .macro_value(0, "mic", 2.0)
            .macro_value(0, "lid", 1.0)
            .macro_value(0, "hammer", 0.3)
            .macro_value(0, "resonance", 0.85)
            .macro_value(0, "body", 0.7)
            .macro_value(0, "mechanics", 0.1)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -2.0)
            .part(0, Pp::SendReverb, 0.55),
        // a perfect machine: unisons in tune, no stretch, no unevenness, ringing long and pure
        Preset::init("Even Grand")
            .engine(0, Ivory)
            .macro_value(0, "unison", 0.0)
            .macro_value(0, "stretch", 0.0)
            .macro_value(0, "character", 0.0)
            .macro_value(0, "mechanics", 0.0)
            .macro_value(0, "decay", 1.6)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::SendReverb, 0.2),
        // the parlour grand miked close with the lid down and quick dampers: short, dry comping
        Preset::init("Club Parlour")
            .engine(0, Ivory)
            .macro_value(0, "model", 1.0)
            .macro_value(0, "mic", 1.0)
            .macro_value(0, "lid", 0.0)
            .macro_value(0, "hammer", 0.65)
            .macro_value(0, "decay", 0.7)
            .macro_value(0, "damper", 0.9)
            .macro_value(0, "resonance", 0.3)
            .part(0, Pp::Voices, 32.0)
            .part(0, Pp::Attack, 0.0)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Level, -2.0)
            .part(0, Pp::SendReverb, 0.12),
        // Walnut: a three-oscillator 70s monosynth with a voice card a note. Waves 0 Tri,
        // 1 Shark, 2 Saw, 3 Square, 4 Wide, 5 Narrow (Wave 3: 1 Rev saw, 6 Noise);
        // Keytrack 0, 1/3, 2/3, 1. Where they mimic the original, the amp's Release
        // equals its Decay.
        Preset::init("Walnut Bass")
            .engine(0, Walnut)
            .macro_value(0, "tune3", -12.0)
            .macro_value(0, "lvl3", 0.8)
            .macro_value(0, "drive", 0.6)
            .macro_value(0, "cutoff", 300.0)
            .macro_value(0, "emphasis", 0.25)
            .macro_value(0, "contour", 2.5)
            .macro_value(0, "fdecay", 0.25)
            .macro_value(0, "fsustain", 0.0)
            .macro_value(0, "keytrack", 0.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.7)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -6.0),
        // square and narrow pulse, a resonant snap, sliding between notes
        Preset::init("Thumb Funk")
            .engine(0, Walnut)
            .macro_value(0, "wave1", 3.0)
            .macro_value(0, "wave2", 5.0)
            .macro_value(0, "lvl3", 0.0)
            .macro_value(0, "cutoff", 400.0)
            .macro_value(0, "emphasis", 0.5)
            .macro_value(0, "contour", 3.0)
            .macro_value(0, "fattack", 0.001)
            .macro_value(0, "fdecay", 0.18)
            .macro_value(0, "fsustain", 0.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.03)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.2)
            .part(0, Pp::Sustain, 0.6)
            .part(0, Pp::Release, 0.2)
            .part(0, Pp::Level, -6.0),
        // the filter on the edge of singing, following the keys: the lead that whistles
        Preset::init("Singing Lead")
            .engine(0, Walnut)
            .macro_value(0, "tune2", 0.1)
            .macro_value(0, "tune3", 12.0)
            .macro_value(0, "lvl3", 0.4)
            .macro_value(0, "drive", 0.5)
            .macro_value(0, "cutoff", 700.0)
            .macro_value(0, "emphasis", 0.9)
            .macro_value(0, "contour", 1.0)
            .macro_value(0, "fattack", 0.04)
            .macro_value(0, "fdecay", 0.8)
            .macro_value(0, "fsustain", 0.5)
            .macro_value(0, "keytrack", 3.0)
            .part(0, Pp::Mode, 2.0)
            .part(0, Pp::Glide, 0.08)
            .part(0, Pp::Attack, 0.01)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.25),
        // three saws a few cents apart, the filter swelling open on each chord
        Preset::init("Brass Section")
            .engine(0, Walnut)
            .macro_value(0, "tune2", 0.1)
            .macro_value(0, "tune3", -0.12)
            .macro_value(0, "lvl3", 0.8)
            .macro_value(0, "cutoff", 500.0)
            .macro_value(0, "contour", 2.5)
            .macro_value(0, "fattack", 0.12)
            .macro_value(0, "fdecay", 0.6)
            .macro_value(0, "fsustain", 0.5)
            .part(0, Pp::Attack, 0.05)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.2),
        // triangle and shark tooth, dark, on older cards: the chords breathe
        Preset::init("Breathing Poly")
            .engine(0, Walnut)
            .macro_value(0, "wave1", 0.0)
            .macro_value(0, "wave2", 1.0)
            .macro_value(0, "lvl3", 0.0)
            .macro_value(0, "cutoff", 900.0)
            .macro_value(0, "contour", 1.0)
            .macro_value(0, "fattack", 0.4)
            .macro_value(0, "fdecay", 1.5)
            .macro_value(0, "fsustain", 0.6)
            .macro_value(0, "age", 0.7)
            .part(0, Pp::Attack, 0.4)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -12.0)
            .part(0, Pp::SendReverb, 0.35),
        // squares on the octave and the twelfth, driven into the loop
        Preset::init("Overdriven Organ")
            .engine(0, Walnut)
            .macro_value(0, "wave1", 3.0)
            .macro_value(0, "wave2", 3.0)
            .macro_value(0, "wave3", 3.0)
            .macro_value(0, "tune2", 12.0)
            .macro_value(0, "tune3", 19.0)
            .macro_value(0, "lvl2", 1.0)
            .macro_value(0, "lvl3", 1.0)
            .macro_value(0, "drive", 1.0)
            .macro_value(0, "cutoff", 2500.0)
            .macro_value(0, "emphasis", 0.1)
            .macro_value(0, "contour", 0.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.1)
            .part(0, Pp::Level, -12.0),
        // triangles on the note and an octave down, the filter nearly shut: a round, deep sub
        Preset::init("Round Sub")
            .engine(0, Walnut)
            .macro_value(0, "wave1", 0.0)
            .macro_value(0, "wave2", 0.0)
            .macro_value(0, "tune2", -12.0)
            .macro_value(0, "lvl2", 1.0)
            .macro_value(0, "lvl3", 0.0)
            .macro_value(0, "drive", 0.3)
            .macro_value(0, "cutoff", 180.0)
            .macro_value(0, "emphasis", 0.0)
            .macro_value(0, "contour", 1.0)
            .macro_value(0, "fdecay", 0.5)
            .macro_value(0, "fsustain", 0.2)
            .macro_value(0, "keytrack", 1.0)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Attack, 0.004)
            .part(0, Pp::Decay, 2.5)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 1.2)
            .part(0, Pp::Level, -3.0),
        // two saws a hair apart, the contour snapping the filter shut: a polyphonic pluck
        Preset::init("Poly Pluck")
            .engine(0, Walnut)
            .macro_value(0, "tune2", 0.07)
            .macro_value(0, "tune3", 12.0)
            .macro_value(0, "lvl3", 0.3)
            .macro_value(0, "cutoff", 250.0)
            .macro_value(0, "emphasis", 0.35)
            .macro_value(0, "contour", 3.5)
            .macro_value(0, "fattack", 0.001)
            .macro_value(0, "fdecay", 0.16)
            .macro_value(0, "fsustain", 0.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Decay, 0.4)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -9.0)
            .part(0, Pp::SendDelay, 0.3),
        // the ladder at the edge of singing, pinged by a fast contour: tuned drops of resonance
        Preset::init("Ladder Ping")
            .engine(0, Walnut)
            .macro_value(0, "wave1", 0.0)
            .macro_value(0, "lvl2", 0.0)
            .macro_value(0, "lvl3", 0.0)
            .macro_value(0, "drive", 0.2)
            .macro_value(0, "cutoff", 150.0)
            .macro_value(0, "emphasis", 0.92)
            .macro_value(0, "contour", 4.0)
            .macro_value(0, "fattack", 0.001)
            .macro_value(0, "fdecay", 0.12)
            .macro_value(0, "fsustain", 0.0)
            .macro_value(0, "keytrack", 3.0)
            .part(0, Pp::Attack, 0.001)
            .part(0, Pp::Decay, 0.3)
            .part(0, Pp::Sustain, 0.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.25)
            .part(0, Pp::SendReverb, 0.2),
        // two saws and a narrow pulse on old cards, slow to rise, with a gentle vibrato: string machine
        Preset::init("Old Strings")
            .engine(0, Walnut)
            .macro_value(0, "tune2", 0.12)
            .macro_value(0, "wave3", 5.0)
            .macro_value(0, "tune3", -0.1)
            .macro_value(0, "lvl3", 0.6)
            .macro_value(0, "drive", 0.25)
            .macro_value(0, "cutoff", 1600.0)
            .macro_value(0, "emphasis", 0.1)
            .macro_value(0, "contour", 0.5)
            .macro_value(0, "fattack", 0.8)
            .macro_value(0, "fdecay", 2.0)
            .macro_value(0, "fsustain", 0.7)
            .macro_value(0, "age", 0.85)
            .part(0, Pp::lfo(0, 0), 0.0) // Sine
            .part(0, Pp::lfo(0, 1), 5.0) // Hz
            .part(0, Pp::route(0, 0), 6.0) // LFO 1
            .part(0, Pp::route(0, 1), 19.0) // -> Pitch
            .part(0, Pp::route(0, 2), 0.008)
            .part(0, Pp::Attack, 0.7)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 1.0)
            .part(0, Pp::Level, -13.0)
            .part(0, Pp::SendChorus, 0.4)
            .part(0, Pp::SendReverb, 0.35),
        // saws on the note, the fifth and the octave below, glide on: a lead that plays in fifths
        Preset::init("Parallel Fifths")
            .engine(0, Walnut)
            .macro_value(0, "tune2", 7.0)
            .macro_value(0, "tune3", -12.0)
            .macro_value(0, "lvl2", 0.7)
            .macro_value(0, "lvl3", 0.6)
            .macro_value(0, "drive", 0.65)
            .macro_value(0, "cutoff", 900.0)
            .macro_value(0, "emphasis", 0.4)
            .macro_value(0, "contour", 1.5)
            .macro_value(0, "fattack", 0.02)
            .macro_value(0, "fdecay", 0.5)
            .macro_value(0, "fsustain", 0.5)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Glide, 0.05)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Sustain, 1.0)
            .part(0, Pp::Release, 0.3)
            .part(0, Pp::Level, -8.0)
            .part(0, Pp::SendDelay, 0.2),
        Preset::init("Bass + Pad")
            .engine(0, Analog)
            .macro_value(0, "wave2", 1.0)
            .macro_value(0, "detune", -12.0)
            .macro_value(0, "mix", 0.4)
            .macro_value(0, "sub", 0.4)
            .macro_value(0, "cutoff", 220.0)
            .macro_value(0, "reso", 0.25)
            .macro_value(0, "env", 3.0)
            .macro_value(0, "fdecay", 0.3)
            .macro_value(0, "fsustain", 0.15)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::KeyHi, 59.0)
            .part(0, Pp::Attack, 0.002)
            .part(0, Pp::Sustain, 0.8)
            .part(0, Pp::Release, 0.08)
            .part(0, Pp::Level, -5.0)
            .part(1, Pp::On, 1.0)
            .engine(1, Analog)
            .macro_value(1, "detune", 0.12)
            .macro_value(1, "cutoff", 1_400.0)
            .macro_value(1, "env", 1.0)
            .macro_value(1, "fattack", 0.2)
            .macro_value(1, "fsustain", 0.6)
            .part(1, Pp::KeyLo, 60.0)
            .part(1, Pp::Attack, 0.06)
            .part(1, Pp::Sustain, 0.9)
            .part(1, Pp::Release, 0.8)
            .part(1, Pp::Level, -16.0)
            .part(1, Pp::Pan, -0.3)
            .part(1, Pp::SendChorus, 0.7)
            .part(1, Pp::SendReverb, 0.35)
            .part(2, Pp::On, 1.0)
            .engine(2, Sine)
            .macro_value(2, "tone", 0.2)
            .part(2, Pp::KeyLo, 60.0)
            .part(2, Pp::Transpose, 12.0)
            .part(2, Pp::Attack, 0.002)
            .part(2, Pp::Decay, 0.9)
            .part(2, Pp::Sustain, 0.0)
            .part(2, Pp::Release, 0.6)
            .part(2, Pp::Level, -18.0)
            .part(2, Pp::Pan, 0.3)
            .part(2, Pp::SendReverb, 0.5)
            .with(P::Global(Gp::DelayOn), 0.0)
            .with(P::Global(Gp::ChorusRate), 0.5)
            .with(P::Global(Gp::ChorusDepth), 0.6)
            .with(P::Global(Gp::ReverbSize), 0.5)
            .with(P::Global(Gp::ReverbDecay), 1.8)
            .with(P::Global(Gp::ReverbLevel), 0.45),
        // a velocity layer: soft notes play sine keys, hard ones (velocity 90 and up) an
        // Analog brass stab
        Preset::init("Velocity Keys")
            .engine(0, Sine)
            .macro_value(0, "tone", 0.3)
            .part(0, Pp::VelHi, 89.0)
            .part(0, Pp::Attack, 0.005)
            .part(0, Pp::Decay, 1.0)
            .part(0, Pp::Sustain, 0.4)
            .part(0, Pp::Release, 0.4)
            .part(0, Pp::Level, -6.0)
            .part(0, Pp::SendReverb, 0.3)
            .part(1, Pp::On, 1.0)
            .engine(1, Analog)
            .macro_value(1, "detune", 0.1)
            .macro_value(1, "cutoff", 700.0)
            .macro_value(1, "reso", 0.15)
            .macro_value(1, "env", 3.5)
            .macro_value(1, "fattack", 0.02)
            .macro_value(1, "fdecay", 0.35)
            .macro_value(1, "fsustain", 0.4)
            .macro_value(1, "frelease", 0.2)
            .part(1, Pp::VelLo, 90.0)
            .part(1, Pp::Attack, 0.01)
            .part(1, Pp::Sustain, 0.85)
            .part(1, Pp::Release, 0.25)
            .part(1, Pp::Level, -13.0)
            .part(1, Pp::SendReverb, 0.3)
            .with(P::Global(Gp::ChorusOn), 0.0)
            .with(P::Global(Gp::DelayOn), 0.0)
            .with(P::Global(Gp::ReverbSize), 0.4)
            .with(P::Global(Gp::ReverbDecay), 1.2)
            .with(P::Global(Gp::ReverbLevel), 0.4),
    ]
}

/// Where user presets live, per platform. Never call this on the audio thread.
pub fn user_dir() -> Option<PathBuf> {
    Some(app_dir("Synthmorph", "synthmorph")?.join(if cfg!(any(target_os = "macos", target_os = "windows")) { "Presets" } else { "presets" }))
}

/// The per-user folder for an app name, per platform.
fn app_dir(name: &str, unix_name: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Application Support").join(name))
    } else if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(name))
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home.map(|h| h.join(".config"))).map(|c| c.join(unix_name))
    }
}

/// A file name for a preset name: letters, digits, spaces, `-` and `_` only.
pub fn file_stem(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' }).collect();
    if s.is_empty() {
        "preset".into()
    } else {
        s
    }
}

/// Which preset is selected.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot {
    Factory(usize),
    User(usize),
}

/// The factory list, the user folder, and the current selection.
pub struct PresetBank {
    pub factory: Vec<Preset>,
    pub user: Vec<Preset>,
    /// Single-part sounds: built in, and saved in the `Parts` subfolder.
    pub factory_parts: Vec<PartPreset>,
    pub user_parts: Vec<PartPreset>,
    dir: Option<PathBuf>,
    pub current: Option<Slot>,
    /// The last error, shown in the preset menu.
    pub error: Option<String>,
}

impl Default for PresetBank {
    fn default() -> Self {
        Self::with_dir(user_dir())
    }
}

impl PresetBank {
    /// A bank whose user presets live in `dir` (`None`: no user presets).
    pub fn with_dir(dir: Option<PathBuf>) -> Self {
        let mut b = Self { factory: factory(), user: Vec::new(), factory_parts: factory_parts(), user_parts: Vec::new(), dir, current: None, error: None };
        b.rescan();
        b
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Reload the user folder, keeping the selection by name.
    pub fn rescan(&mut self) {
        let selected = self.selected().map(|p| p.name.clone());
        let was_user = matches!(self.current, Some(Slot::User(_)));
        self.user.clear();
        if let Some(dir) = &self.dir {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let path = e.path();
                    if path.extension().is_some_and(|x| x == "json") {
                        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| Preset::from_json(&t)) {
                            Ok(p) => self.user.push(p),
                            Err(err) => self.error = Some(format!("{}: {err}", path.display())),
                        }
                    }
                }
            }
        }
        self.user.sort_by_key(|p| p.name.to_lowercase());
        self.user_parts.clear();
        if let Some(dir) = self.parts_dir() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for e in entries.flatten() {
                    let path = e.path();
                    if path.extension().is_some_and(|x| x == "json") {
                        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| PartPreset::from_json(&t)) {
                            Ok(p) => self.user_parts.push(p),
                            Err(err) => self.error = Some(format!("{}: {err}", path.display())),
                        }
                    }
                }
            }
        }
        self.user_parts.sort_by_key(|p| p.name.to_lowercase());
        if was_user {
            self.current = selected.and_then(|n| self.user.iter().position(|p| p.name == n)).map(Slot::User);
        }
    }

    pub fn part_name_taken(&self, name: &str) -> bool {
        let stem = file_stem(name).to_lowercase();
        self.user_parts.iter().any(|p| file_stem(&p.name).to_lowercase() == stem)
    }

    /// Where user part presets live.
    pub fn parts_dir(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join("Parts"))
    }

    /// Save one part's sound as a user part preset called `name`, replacing one with the same name.
    pub fn save_part(&mut self, name: &str, sound: &PartPreset) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("give the part preset a name".into());
        }
        let dir = self.parts_dir().ok_or("no preset folder on this system")?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let p = PartPreset { name: name.to_string(), ..sound.clone() };
        std::fs::write(dir.join(format!("{}.json", file_stem(name))), p.to_json()).map_err(|e| e.to_string())?;
        self.rescan();
        self.error = None;
        Ok(())
    }

    pub fn get(&self, s: Slot) -> Option<&Preset> {
        match s {
            Slot::Factory(i) => self.factory.get(i),
            Slot::User(i) => self.user.get(i),
        }
    }

    pub fn selected(&self) -> Option<&Preset> {
        self.current.and_then(|s| self.get(s))
    }

    /// Every preset in menu order: factory first, then user.
    pub fn all(&self) -> Vec<Slot> {
        (0..self.factory.len()).map(Slot::Factory).chain((0..self.user.len()).map(Slot::User)).collect()
    }

    /// The preset `step` places after (or before) the current one, wrapping around.
    pub fn neighbour(&self, step: isize) -> Slot {
        let all = self.all();
        let at = self.current.and_then(|c| all.iter().position(|&s| s == c));
        let len = all.len() as isize;
        let i = match at {
            Some(i) => (i as isize + step).rem_euclid(len),
            None if step >= 0 => 0,
            None => len - 1,
        };
        all[i as usize]
    }

    /// The first preset that sounds like `sound`, preferring user presets.
    pub fn find_match(&self, sound: &Preset) -> Option<Slot> {
        let user = self.user.iter().position(|p| p.same_sound(sound)).map(Slot::User);
        user.or_else(|| self.factory.iter().position(|p| p.same_sound(sound)).map(Slot::Factory))
    }

    /// A preset by exact name, preferring user presets.
    pub fn find_by_name(&self, name: &str) -> Option<Slot> {
        let user = self.user.iter().position(|p| p.name == name).map(Slot::User);
        user.or_else(|| self.factory.iter().position(|p| p.name == name).map(Slot::Factory))
    }

    pub fn name_taken(&self, name: &str) -> bool {
        let stem = file_stem(name).to_lowercase();
        self.user.iter().any(|p| file_stem(&p.name).to_lowercase() == stem)
    }

    fn path_for(&self, name: &str) -> Result<PathBuf, String> {
        let dir = self.dir.as_ref().ok_or("no preset folder on this system")?;
        Ok(dir.join(format!("{}.json", file_stem(name))))
    }

    /// Save `sound` as a user preset called `name`, replacing one with the same name. Selects it.
    pub fn save(&mut self, name: &str, sound: &Preset) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("give the preset a name".into());
        }
        let path = self.path_for(name)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let p = Preset { name: name.to_string(), ..sound.clone() };
        std::fs::write(&path, p.to_json()).map_err(|e| e.to_string())?;
        self.rescan();
        self.current = self.user.iter().position(|u| u.name == name).map(Slot::User);
        self.error = None;
        Ok(())
    }

    pub fn delete(&mut self, i: usize) -> Result<(), String> {
        let name = self.user.get(i).ok_or("no such preset")?.name.clone();
        std::fs::remove_file(self.path_for(&name)?).map_err(|e| e.to_string())?;
        if self.current == Some(Slot::User(i)) {
            self.current = None;
        }
        self.rescan();
        Ok(())
    }

    pub fn rename(&mut self, i: usize, new_name: &str) -> Result<(), String> {
        let old = self.user.get(i).ok_or("no such preset")?.clone();
        if file_stem(&old.name).to_lowercase() != file_stem(new_name).to_lowercase() && self.name_taken(new_name) {
            return Err(format!("'{}' already exists", new_name.trim()));
        }
        let old_path = self.path_for(&old.name)?;
        self.save(new_name, &old)?;
        if self.path_for(new_name)? != old_path {
            let _ = std::fs::remove_file(old_path);
        }
        self.rescan();
        self.current = self.user.iter().position(|u| u.name == new_name.trim()).map(Slot::User);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("synthmorph-presets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn factory_presets_are_grouped_by_engine_in_the_engine_lists_order() {
        let f = factory();
        assert_eq!(f[0].name, "Init");
        let ranks: Vec<usize> = f.iter().map(|p| EngineKind::ALL.iter().position(|&e| e == p.main_engine()).unwrap()).collect();
        assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "each engine's presets sit together, in the engine list's order");
    }

    #[test]
    fn factory_presets_are_valid_and_distinct() {
        let f = factory();
        for (i, a) in f.iter().enumerate() {
            for (s, &v) in specs().iter().zip(&a.values) {
                assert!(v >= s.min && v <= s.max, "{}: {}", a.name, s.id);
            }
            for b in &f[i + 1..] {
                assert_ne!(a.name, b.name);
                assert!(!a.same_sound(b), "{} sounds like {}", a.name, b.name);
            }
        }
        assert!(f[0].same_sound(&Preset::init("x")));
    }

    /// Second-harmonic level of `x` at `f0` (Goertzel), in dB.
    fn second_harmonic_db(x: &[f32], f0: f32, sr: f32) -> f32 {
        let w = 2.0 * std::f32::consts::PI * 2.0 * f0 / sr;
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for (i, &v) in x.iter().enumerate() {
            let hann = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / x.len() as f32).cos();
            let s0 = v * hann + 2.0 * w.cos() * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        let p = s1 * s1 + s2 * s2 - 2.0 * w.cos() * s1 * s2;
        10.0 * (p.max(1e-20)).log10()
    }

    /// The 2nd-harmonic level, window by window, of a held A2 (110 Hz) at 110 BPM.
    fn tone_track(preset: &Preset) -> Vec<f32> {
        use synth_core::{Event, Msg, Synth};
        let sr = 48_000.0;
        let mut synth = Synth::new(sr, 512);
        let mut s = preset.settings();
        s.tempo = 110.0;
        let n = sr as usize;
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        for (k, (cl, cr)) in l.chunks_mut(512).zip(r.chunks_mut(512)).enumerate() {
            let ev = [Event::new(0, Msg::note_on(0, 45, 0.9))];
            synth.process(if k == 0 { &ev } else { &[] }, cl, cr, &s);
        }
        // windows of five cycles (so the fundamental doesn't leak), every 10 ms, from 50 ms on
        let w = (5.0 * sr / 110.0) as usize;
        (2400..n - w).step_by(480).map(|i| second_harmonic_db(&l[i..i + w], 110.0, sr)).collect()
    }

    #[test]
    fn wobble_bass_moves_its_tone_and_does_not_without_its_routes() {
        let wobble = factory().into_iter().find(|p| p.name == "Wobble Bass").expect("a Wobble Bass preset");
        let swing = |t: &[f32]| t.iter().cloned().fold(f32::MIN, f32::max) - t.iter().cloned().fold(f32::MAX, f32::min);
        let moving = swing(&tone_track(&wobble));
        assert!(moving > 12.0, "the LFO should swing the 2nd harmonic by > 12 dB, got {moving:.1}");
        let mut still = wobble.clone();
        for k in 0..synth_core::modulation::ROUTES {
            still = still.part(0, Pp::route(k, 0), 0.0);
        }
        let flat = swing(&tone_track(&still));
        assert!(flat < 3.0, "without routes the tone should hold, swung {flat:.1} dB");
    }

    #[test]
    fn the_tempo_is_the_players_and_not_part_of_a_sound() {
        let a = factory().into_iter().find(|p| p.name == "Wobble Bass").unwrap();
        let b = a.clone().with(P::Global(specs::Gp::Tempo), 90.0);
        assert!(a.same_sound(&b), "a new BPM should not mark the preset as modified");
        assert!(!is_sound(specs::index(P::Global(specs::Gp::Tempo))));
        assert!(is_sound(specs::index(P::Global(specs::Gp::Master))));
        assert!(is_sound(specs::index(P::Part(0, Pp::route(0, 2)))));
    }

    #[test]
    fn every_factory_preset_stays_below_0_dbfs_on_every_phrase() {
        use synth_core::{Event, Synth};
        let sr = 48_000.0;
        // every preset on every phrase, each pair in its own synth: the pairs render in
        // parallel across the cores, each thread taking the next pair when it's free,
        // so one heavy preset doesn't hold the rest up; the result doesn't depend on it
        let presets = factory();
        let phrases = crate::demo::PHRASES;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let next_job = std::sync::atomic::AtomicUsize::new(0);
        let mut loud: Vec<String> = std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..threads)
                .map(|_| {
                    scope.spawn(|| {
                        let mut loud = Vec::new();
                        loop {
                            let job = next_job.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let Some(p) = presets.get(job / phrases.len()) else { break };
                            let name = phrases[job % phrases.len()];
                            let ev = crate::demo::phrase(name).unwrap();
                            let n = (crate::demo::length(&ev) * sr) as usize;
                            let mut s = p.settings();
                            s.tempo = crate::demo::tempo(name);
                            let mut synth = Synth::new(sr, 512);
                            let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
                            let (mut next, mut peak, mut es) = (0, 0.0f32, Vec::new());
                            for t0 in (0..n).step_by(512) {
                                es.clear();
                                while next < ev.len() && ((ev[next].0 * sr) as usize) < t0 + 512 {
                                    es.push(Event::new(((ev[next].0 * sr) as usize).saturating_sub(t0) as u32, ev[next].1));
                                    next += 1;
                                }
                                synth.process(&es, &mut l, &mut r, &s);
                                peak = l.iter().chain(&r).fold(peak, |m, x| m.max(x.abs()));
                            }
                            if peak >= 1.0 {
                                loud.push(format!("{} on {name}: {:.1} dBFS", p.name, 20.0 * peak.log10()));
                            }
                        }
                        loud
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        loud.sort();
        assert!(loud.is_empty(), "{loud:#?}");
    }

    #[test]
    fn json_roundtrip_and_tolerance() {
        for p in factory() {
            let back = Preset::from_json(&p.to_json()).unwrap();
            assert!(back.same_sound(&p), "{}", p.name);
        }
        // macros are saved by the engine's ids, in its units
        let json = factory()[1].to_json();
        assert!(json.contains("\"tone\""), "{json}");
        // unknown ids are ignored, missing ones fall back to defaults, values are clamped
        let q = Preset::from_json(r#"{"name":"Old","params":{"p1_release":999,"bogus":1},"macros":[{"tone":0.5,"kazoo":3}]}"#).unwrap();
        assert_eq!(q.get(P::Part(0, Pp::Release)), 20.0);
        assert_eq!(q.get(P::Part(0, Pp::Attack)), specs::spec(P::Part(0, Pp::Attack)).default);
        assert!((q.get(P::Macro(0, 0)) - 0.5).abs() < 1e-6);
        assert!((q.get(P::Macro(0, 1)) - 0.5).abs() < 1e-6, "fine stays at its default (0 ct)");
        assert!(Preset::from_json(r#"{"name":"  "}"#).is_err());
        assert!(Preset::from_json("not json").is_err());
    }

    #[test]
    fn save_rename_delete_on_disk() {
        let dir = temp_dir("crud");
        let mut b = PresetBank::with_dir(Some(dir.clone()));
        assert!(b.user.is_empty());
        let sound = factory()[2].clone();
        b.save("My Pluck", &sound).unwrap();
        assert_eq!(b.current, Some(Slot::User(0)));
        assert!(b.selected().unwrap().same_sound(&sound));
        assert!(b.name_taken("my pluck"));
        b.save("My Pluck", &Preset::init("x")).unwrap();
        assert_eq!(b.user.len(), 1, "same name replaces");
        b.save("Another / one", &sound).unwrap();
        let idx = |b: &PresetBank, n: &str| b.user.iter().position(|p| p.name == n).unwrap();
        b.rename(idx(&b, "Another / one"), "Renamed").unwrap();
        assert_eq!(b.current, Some(Slot::User(idx(&b, "Renamed"))));
        assert!(b.rename(idx(&b, "Renamed"), "my pluck").is_err(), "name clash");
        b.delete(idx(&b, "My Pluck")).unwrap();
        assert_eq!(PresetBank::with_dir(Some(dir.clone())).user.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn stepping_wraps_through_factory_then_user() {
        let mut b = PresetBank::with_dir(None);
        assert_eq!(b.neighbour(1), Slot::Factory(0));
        b.current = Some(Slot::Factory(0));
        assert_eq!(b.neighbour(-1), Slot::Factory(b.factory.len() - 1));
        assert_eq!(b.neighbour(1), Slot::Factory(1));
    }

    /// A part with a sound and a placement that differ from the defaults everywhere.
    fn bass_rack() -> Preset {
        Preset::init("Rack")
            .macro_value(0, "tone", 0.7)
            .part(0, Pp::Attack, 0.3)
            .part(0, Pp::Mode, 1.0)
            .part(0, Pp::Transpose, -12.0)
            .part(0, Pp::Level, -3.0)
            .part(0, Pp::Pan, -0.4)
            .part(0, Pp::Channel, 5.0)
            .part(0, Pp::KeyHi, 59.0)
            .part(0, Pp::VelLo, 30.0)
            .part(0, Pp::Solo, 1.0)
    }

    #[test]
    fn a_part_preset_round_trips_and_loads_into_another_part_keeping_its_placement() {
        let bass = PartPreset::capture(&bass_rack(), 0, "Deep Bass");
        let json = bass.to_json();
        assert!(json.contains("\"kind\": \"part\""), "{json}");
        assert!(!json.contains("channel") && !json.contains("keyhi") && !json.contains("solo"), "placement is not saved: {json}");
        let back = PartPreset::from_json(&json).unwrap();
        assert_eq!(back.name, "Deep Bass");
        for pp in Pp::ALL.into_iter().filter(|pp| !pp.is_placement()) {
            assert!((back.get(pp) - bass.get(pp)).abs() < 1e-5, "{pp:?}");
        }

        // part 4 sits on channel 9, above C4, muted
        let mut rack = Preset::init("Target").part(3, Pp::On, 1.0).part(3, Pp::Channel, 9.0).part(3, Pp::KeyLo, 60.0).part(3, Pp::Mute, 1.0);
        let untouched = rack.clone();
        back.apply_to(&mut rack, 3);
        let at = |pp| rack.get(P::Part(3, pp));
        assert_eq!(at(Pp::Attack), bass_rack().get(P::Part(0, Pp::Attack)), "the sound arrives");
        assert_eq!((at(Pp::Mode), at(Pp::Transpose), at(Pp::Level), at(Pp::Pan)), (1.0, -12.0, -3.0, -0.4));
        assert!((rack.get(P::Macro(3, 0)) - bass_rack().get(P::Macro(0, 0))).abs() < 1e-5, "and its macros");
        assert_eq!((at(Pp::On), at(Pp::Channel), at(Pp::KeyLo), at(Pp::KeyHi), at(Pp::Mute), at(Pp::Solo)), (1.0, 9.0, 60.0, 127.0, 1.0, 0.0), "the placement stays");
        for k in (0..PARTS).filter(|&k| k != 3) {
            for pp in Pp::ALL {
                assert_eq!(rack.get(P::Part(k, pp)), untouched.get(P::Part(k, pp)), "part {} {pp:?} untouched", k + 1);
            }
        }
    }

    #[test]
    fn part_and_multi_files_do_not_mix() {
        let part = PartPreset::capture(&bass_rack(), 0, "Deep Bass").to_json();
        assert!(Preset::from_json(&part).is_err(), "a part file is not a multi");
        let multi = bass_rack().to_json();
        assert!(multi.contains("\"kind\": \"multi\""));
        assert!(PartPreset::from_json(&multi).is_err(), "a multi file is not a part");
        // a multi from before "kind" existed still loads
        assert!(Preset::from_json(r#"{"name": "Old", "params": {"master": -3.0}}"#).is_ok());
        // a part file missing keys falls back to the defaults
        let p = PartPreset::from_json(r#"{"kind": "part", "name": "Bare", "params": {"attack": 0.5, "bogus": 3}}"#).unwrap();
        assert_eq!(p.get(Pp::Attack), 0.5);
        assert_eq!(p.get(Pp::Release), specs::spec(P::Part(0, Pp::Release)).default);
    }

    #[test]
    fn part_presets_save_to_their_own_folder() {
        let dir = temp_dir("parts");
        let mut bank = PresetBank::with_dir(Some(dir.clone()));
        let bass = PartPreset::capture(&bass_rack(), 0, "x");
        bank.save_part("Deep Bass", &bass).unwrap();
        assert!(dir.join("Parts").join("Deep Bass.json").exists());
        assert_eq!(bank.user_parts.len(), 1);
        assert_eq!(bank.user_parts[0].name, "Deep Bass");
        assert!(bank.user.is_empty(), "not listed with the multis");
        bank.rescan();
        assert_eq!(bank.user_parts.len(), 1, "found again on rescan");
        assert!(bank.error.is_none(), "{:?}", bank.error);
        assert!(bank.save_part("  ", &bass).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn factory_part_presets_have_unique_names() {
        let parts = factory_parts();
        assert!(parts.len() >= factory().len());
        let mut names: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), parts.len());
    }

    /// The split preset plays the `split` phrase (bass and chords on one channel) with
    /// the bass below C4 on part 1 and the chords from C4 up on part 2.
    #[test]
    fn the_split_preset_sends_bass_and_chords_to_their_parts() {
        use synth_core::{Event, Msg, Synth};
        let preset = factory().into_iter().find(|p| p.name == "Split Bass + Keys").expect("the split preset");
        let phrase = crate::demo::phrase("split").expect("the split phrase");
        let lows = phrase.iter().filter(|e| matches!(e.1, Msg::NoteOn { note, .. } if note < 60)).count();
        let highs = phrase.iter().filter(|e| matches!(e.1, Msg::NoteOn { note, .. } if note >= 60)).count();
        assert!(lows > 8 && highs > 8, "the phrase has a bass line and chords: {lows} {highs}");
        assert!(phrase.iter().all(|e| !matches!(e.1, Msg::NoteOn { channel, .. } if channel != 0)), "all on one channel");

        let settings = preset.settings();
        let (sr, block) = (48_000.0, 256);
        let mut synth = Synth::new(sr, block);
        let (mut l, mut r) = (vec![0.0; block], vec![0.0; block]);
        let mut most = [0usize; 2];
        let mut next = 0;
        let mut events = Vec::new();
        for b in 0..((crate::demo::length(&phrase) * sr) as usize / block) {
            let t0 = (b * block) as f32 / sr;
            events.clear();
            while next < phrase.len() && phrase[next].0 < t0 + block as f32 / sr {
                let at = (((phrase[next].0 - t0) * sr) as u32).min(block as u32 - 1);
                events.push(Event::new(at, phrase[next].1));
                next += 1;
            }
            synth.process(&events, &mut l, &mut r, &settings);
            for (k, m) in most.iter_mut().enumerate() {
                *m = (*m).max(synth.active_voices(k));
            }
            assert!((2..8).all(|k| synth.active_voices(k) == 0), "only parts 1 and 2 play");
        }
        assert_eq!(most[0], 1, "the bass is one mono voice");
        assert!(most[1] >= 3, "the chords play on part 2: {}", most[1]);
    }

    /// The most voices each part played, and which parts each note-on reached (its key
    /// is down there right after), for a factory preset playing a demo phrase.
    /// A note-on (key, velocity) and the parts its key went down on.
    type Reached = (u8, f32, [bool; 8]);

    fn play_phrase(name: &str, phrase: &str) -> ([usize; 8], Vec<Reached>) {
        use synth_core::{Event, Msg, Synth};
        let preset = factory().into_iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no preset {name}"));
        let ev = crate::demo::phrase(phrase).expect("phrase");
        let settings = preset.settings();
        let (sr, block) = (48_000.0, 64);
        let mut synth = Synth::new(sr, block);
        let (mut l, mut r) = (vec![0.0; block], vec![0.0; block]);
        let (mut most, mut reached, mut events, mut next) = ([0usize; 8], Vec::new(), Vec::new(), 0);
        for b in 0..(crate::demo::length(&ev) * sr) as usize / block {
            let t0 = b * block;
            events.clear();
            let mut ons = Vec::new();
            while next < ev.len() && ((ev[next].0 * sr) as usize) < t0 + block {
                events.push(Event::new(((ev[next].0 * sr) as usize - t0) as u32, ev[next].1));
                if let Msg::NoteOn { note, velocity, .. } = ev[next].1 {
                    ons.push((note, velocity));
                }
                next += 1;
            }
            synth.process(&events, &mut l, &mut r, &settings);
            for (note, vel) in ons {
                reached.push((note, vel, std::array::from_fn(|k| synth.keys_down(k)[note as usize / 64] >> (note % 64) & 1 == 1)));
            }
            for (k, m) in most.iter_mut().enumerate() {
                *m = (*m).max(synth.active_voices(k));
            }
        }
        (most, reached)
    }

    #[test]
    fn bass_and_pad_splits_the_bass_and_layers_two_sounds_above_it() {
        let (most, reached) = play_phrase("Bass + Pad", "split");
        assert_eq!(most[0], 1, "the bass is one mono voice");
        assert!(most[1] >= 3 && most[2] >= 3, "the chords play on parts 2 and 3: {most:?}");
        assert!(most[3..].iter().all(|&v| v == 0), "only parts 1-3 play: {most:?}");
        for (note, _, parts) in reached {
            if note >= 60 {
                assert!(parts[1] && parts[2], "{note} reaches both upper layers");
            }
        }
    }

    #[test]
    fn velocity_keys_plays_soft_notes_on_one_part_and_hard_notes_on_the_other() {
        let (most, reached) = play_phrase("Velocity Keys", "dynamics");
        assert!(most[0] >= 3 && most[1] >= 3, "{most:?}");
        assert!(most[2..].iter().all(|&v| v == 0), "only parts 1-2 play: {most:?}");
        assert!(reached.len() > 20);
        for (note, vel, parts) in reached {
            let hard = vel * 127.0 >= 90.0;
            assert_eq!((parts[0], parts[1]), (!hard, hard), "note {note} at velocity {}", vel * 127.0);
        }
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(file_stem("a/b:c"), "a_b_c");
        assert_eq!(file_stem("   "), "preset");
    }

    #[test]
    fn every_macro_slot_has_a_value() {
        let p = Preset::init("x");
        for part in 0..PARTS {
            for m in 0..synth_core::MACROS {
                assert!((0.0..=1.0).contains(&p.get(P::Macro(part, m))));
            }
        }
    }
}
