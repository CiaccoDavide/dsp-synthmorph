//! The parameter table: every automatable parameter, its stable id, range, default
//! and display. The plugin (nih-plug params), the live app (atomics), presets and
//! the UI are all built from it, so a parameter is added in one place.
//!
//! Layout: the global block, then one block per part ([`PART_STRIDE`] each): the
//! fixed part parameters ([`Pp`]) followed by the [`MACROS`] engine macros.
//!
//! **Ids are append-only.** Hosts and preset files key on them: never rename or
//! remove one. `ids.txt` is the checked-in list, and a test fails when an id
//! disappears or a new one is not appended there.

use std::sync::LazyLock;
use synth_core::engine::MACROS;
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, PartParams, Settings, PARTS};

/// Global parameters, in table order. Append only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gp {
    Master,
}
pub const GLOBAL_COUNT: usize = 1;

/// Per-part parameters, in table order (macros follow them). Append only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pp {
    On,
    Channel,
    Engine,
    Voices,
    Level,
    Pan,
    Attack,
    Decay,
    Sustain,
    Release,
    BendRange,
}
pub const PP_COUNT: usize = 11;
pub const PART_STRIDE: usize = PP_COUNT + MACROS;
pub const COUNT: usize = GLOBAL_COUNT + PARTS * PART_STRIDE;

/// The address of a parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum P {
    Global(Gp),
    Part(usize, Pp),
    /// Part, macro slot (0..MACROS).
    Macro(usize, usize),
}

/// Its index in [`specs()`]: O(1).
pub const fn index(p: P) -> usize {
    match p {
        P::Global(g) => g as usize,
        P::Part(part, pp) => GLOBAL_COUNT + part * PART_STRIDE + pp as usize,
        P::Macro(part, m) => GLOBAL_COUNT + part * PART_STRIDE + PP_COUNT + m,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Master,
    /// Part index 0..PARTS.
    Part(usize),
}

impl Group {
    pub fn title(self) -> String {
        match self {
            Group::Master => "Master".into(),
            Group::Part(i) => format!("Part {}", i + 1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    Linear,
    /// Geometric between min and max (both > 0).
    Log,
    Int,
    Choice(&'static [&'static str]),
}

impl Scale {
    pub fn stepped(self) -> bool {
        matches!(self, Scale::Int | Scale::Choice(_))
    }
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub p: P,
    /// Stable id for hosts and preset files.
    pub id: &'static str,
    /// Host-facing name.
    pub name: &'static str,
    /// UI label (short).
    pub label: &'static str,
    pub group: Group,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: &'static str,
    pub scale: Scale,
    /// Shown as 0–100 %.
    pub percent: bool,
}

const ON_OFF: &[&str] = &["Off", "On"];
const CHANNELS: &[&str] = &["Omni", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"];

/// Engine names, in [`EngineKind`] order.
pub fn engine_names() -> &'static [&'static str] {
    static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| EngineKind::ALL.iter().map(|k| k.info().name).collect());
    &NAMES
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// One fixed part param: (param, id suffix, host name, UI label, (min, max, default), unit, scale, percent).
type Row = (Pp, &'static str, &'static str, &'static str, (f32, f32, f32), &'static str, Scale, bool);

/// The whole table, built once.
pub fn specs() -> &'static [Spec] {
    static TABLE: LazyLock<Vec<Spec>> = LazyLock::new(build);
    &TABLE
}

fn build() -> Vec<Spec> {
    let mut t = Vec::with_capacity(COUNT);
    let s = |p, id: &'static str, name: &'static str, label: &'static str, group, (min, max, default): (f32, f32, f32), unit, scale, percent| Spec {
        p,
        id,
        name,
        label,
        group,
        min,
        max,
        default,
        unit,
        scale,
        percent,
    };
    t.push(s(P::Global(Gp::Master), "master", "Master", "Master", Group::Master, (-48.0, 6.0, -6.0), " dB", Scale::Linear, false));
    let defaults = PartParams::default();
    for part in 0..PARTS {
        let g = Group::Part(part);
        let n = part + 1;
        let id = |k: &str| leak(format!("p{n}_{k}"));
        let name = |k: &str| leak(format!("P{n} {k}"));
        let on = if part == 0 { 1.0 } else { 0.0 };
        let fixed: [Row; PP_COUNT] = [
            (Pp::On, "on", "On", "On", (0.0, 1.0, on), "", Scale::Choice(ON_OFF), false),
            (Pp::Channel, "channel", "Channel", "Channel", (0.0, 16.0, 0.0), "", Scale::Choice(CHANNELS), false),
            // at least 0..1 so the range is never empty; extra values clamp to the last engine
            (Pp::Engine, "engine", "Engine", "Engine", (0.0, (EngineKind::ALL.len() - 1).max(1) as f32, 0.0), "", Scale::Choice(engine_names()), false),
            (Pp::Voices, "voices", "Voices", "Voices", (1.0, synth_core::MAX_VOICES as f32, defaults.voices as f32), "", Scale::Int, false),
            (Pp::Level, "level", "Level", "Level", (-48.0, 6.0, -6.0), " dB", Scale::Linear, false),
            (Pp::Pan, "pan", "Pan", "Pan", (-1.0, 1.0, 0.0), "", Scale::Linear, false),
            (Pp::Attack, "attack", "Attack", "Attack", (0.001, 10.0, defaults.amp.attack), " s", Scale::Log, false),
            (Pp::Decay, "decay", "Decay", "Decay", (0.01, 20.0, defaults.amp.decay), " s", Scale::Log, false),
            (Pp::Sustain, "sustain", "Sustain", "Sustain", (0.0, 1.0, defaults.amp.sustain), "", Scale::Linear, true),
            (Pp::Release, "release", "Release", "Release", (0.005, 20.0, defaults.amp.release), " s", Scale::Log, false),
            (Pp::BendRange, "bend", "Bend range", "Bend", (0.0, 24.0, defaults.bend_range), " st", Scale::Int, false),
        ];
        for (i, (pp, k, nm, label, range, unit, scale, percent)) in fixed.into_iter().enumerate() {
            debug_assert_eq!(pp as usize, i);
            t.push(s(P::Part(part, pp), id(k), name(nm), label, g, range, unit, scale, percent));
        }
        let macro_defaults = EngineKind::default().default_macros();
        for (m, &default) in macro_defaults.iter().enumerate() {
            let label = leak(format!("M{}", m + 1));
            t.push(s(P::Macro(part, m), id(&format!("m{}", m + 1)), name(&format!("Macro {}", m + 1)), label, g, (0.0, 1.0, default), "", Scale::Linear, true));
        }
    }
    debug_assert_eq!(t.len(), COUNT);
    t
}

pub fn spec(p: P) -> &'static Spec {
    &specs()[index(p)]
}

/// Plain value to normalized 0..1.
pub fn to_norm(s: &Spec, v: f32) -> f32 {
    let v = v.clamp(s.min, s.max);
    let t = match s.scale {
        Scale::Log => (v / s.min).ln() / (s.max / s.min).ln(),
        _ => (v - s.min) / (s.max - s.min),
    };
    t.clamp(0.0, 1.0)
}

/// Normalized 0..1 to a plain value (stepped scales round).
pub fn from_norm(s: &Spec, n: f32) -> f32 {
    let n = n.clamp(0.0, 1.0);
    let v = match s.scale {
        Scale::Log => s.min * (s.max / s.min).powf(n),
        _ => s.min + (s.max - s.min) * n,
    };
    if s.scale.stepped() {
        v.round()
    } else {
        v
    }
}

pub fn choice_name(names: &[&'static str], v: f32) -> &'static str {
    names[(v.round().max(0.0) as usize).min(names.len() - 1)]
}

/// Short display text for a value (macros: see [`macro_text`], which knows the engine).
pub fn format(s: &Spec, v: f32) -> String {
    if let Scale::Choice(names) = s.scale {
        return choice_name(names, v).to_string();
    }
    if s.percent {
        return format!("{:.0}%", v * 100.0);
    }
    if s.scale == Scale::Int {
        return format!("{v:.0}{}", s.unit.trim_start());
    }
    if matches!(s.p, P::Part(_, Pp::Pan)) {
        return match (v * 100.0).round() as i32 {
            0 => "C".into(),
            x if x < 0 => format!("L{}", -x),
            x => format!("R{x}"),
        };
    }
    if s.unit == " s" && v < 1.0 {
        return format!("{:.0}ms", v * 1000.0);
    }
    if v.abs() >= 10.0 {
        format!("{v:.0}{}", s.unit.trim_start())
    } else {
        format!("{v:.2}{}", s.unit.trim_start())
    }
}

/// The engine playing on `part`, from a value reader.
pub fn engine_of(v: &impl Fn(usize) -> f32, part: usize) -> EngineKind {
    EngineKind::from_index(v(index(P::Part(part, Pp::Engine))).round().max(0.0) as usize)
}

/// A macro's UI label for this engine (`None`: the engine doesn't use the slot).
pub fn macro_label(engine: EngineKind, m: usize) -> Option<&'static str> {
    engine.info().macros.get(m).map(|s| s.name)
}

/// A macro's display text for this engine, from its normalized value.
pub fn macro_text(engine: EngineKind, m: usize, norm: f32) -> String {
    match engine.info().macros.get(m) {
        Some(s) => s.format(s.map(norm)),
        None => format!("{:.0}%", norm * 100.0),
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    if db <= -48.0 {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}

/// The audio thread's settings, from plain values read by index (the plugin reads its
/// FloatParams, the live app its atomics, presets their value list).
pub fn settings(v: impl Fn(usize) -> f32) -> Settings {
    let mut s = Settings { master: db_to_gain(v(index(P::Global(Gp::Master)))), ..Settings::default() };
    for (part, out) in s.parts.iter_mut().enumerate() {
        let pv = |pp: Pp| v(index(P::Part(part, pp)));
        let mut macros = [0.0; MACROS];
        for (m, x) in macros.iter_mut().enumerate() {
            *x = v(index(P::Macro(part, m)));
        }
        *out = PartParams {
            on: pv(Pp::On) >= 0.5,
            channel: pv(Pp::Channel).round().clamp(0.0, 16.0) as u8,
            engine: engine_of(&v, part),
            voices: pv(Pp::Voices).round().max(1.0) as usize,
            level: db_to_gain(pv(Pp::Level)),
            pan: pv(Pp::Pan),
            amp: Adsr { attack: pv(Pp::Attack), decay: pv(Pp::Decay), sustain: pv(Pp::Sustain), release: pv(Pp::Release) },
            bend_range: pv(Pp::BendRange),
            macros,
        };
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_complete_and_indexed() {
        assert_eq!(specs().len(), COUNT);
        for (i, s) in specs().iter().enumerate() {
            assert_eq!(index(s.p), i, "{}", s.id);
            assert!(s.min < s.max && (s.min..=s.max).contains(&s.default), "{}", s.id);
        }
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<&str> = specs().iter().map(|s| s.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), COUNT);
    }

    /// Ids are append-only: every id ever shipped stays, and new ones go at the end of ids.txt.
    #[test]
    fn ids_are_append_only() {
        let shipped: Vec<&str> = include_str!("../ids.txt").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        let now: Vec<&str> = specs().iter().map(|s| s.id).collect();
        for id in &shipped {
            assert!(now.contains(id), "id '{id}' was removed or renamed: ids are append-only");
        }
        let missing: Vec<&&str> = now.iter().filter(|id| !shipped.contains(id)).collect();
        assert!(missing.is_empty(), "append these new ids to crates/plugin/ids.txt: {missing:?}");
    }

    #[test]
    fn norm_round_trips() {
        for s in specs() {
            for v in [s.min, s.default, s.max] {
                let back = from_norm(s, to_norm(s, v));
                assert!((back - v).abs() <= (s.max - s.min) * 1e-4 + if s.scale.stepped() { 0.5 } else { 0.0 }, "{} {v} -> {back}", s.id);
            }
        }
    }

    #[test]
    fn defaults_match_the_engine_defaults() {
        let s = settings(|i| specs()[i].default);
        let d = Settings::default();
        assert_eq!(s.parts[0].on, d.parts[0].on);
        assert!(!s.parts[1].on);
        assert_eq!(s.parts[0].amp, d.parts[0].amp);
        assert_eq!(s.parts[0].macros, d.parts[0].macros);
        assert_eq!(s.parts[0].voices, d.parts[0].voices);
    }

    #[test]
    fn values_read_well() {
        assert_eq!(format(spec(P::Part(0, Pp::Pan)), 0.0), "C");
        assert_eq!(format(spec(P::Part(0, Pp::Pan)), -0.3), "L30");
        assert_eq!(format(spec(P::Part(0, Pp::Attack)), 0.005), "5ms");
        assert_eq!(format(spec(P::Part(0, Pp::Channel)), 0.0), "Omni");
        assert_eq!(macro_label(EngineKind::Sine, 0), Some("Tone"));
        assert_eq!(macro_label(EngineKind::Sine, 15), None);
        assert_eq!(macro_text(EngineKind::Sine, 1, 0.5), "0.00ct");
    }
}
