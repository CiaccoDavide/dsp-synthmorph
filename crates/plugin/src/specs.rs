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
use synth_core::fx::{self, ChorusParams, DelayParams, FxOrder, FxParams, ReverbParams};
use synth_core::modulation::{Dest, Lfo, LfoMode, LfoShape, Route, Source, Sync, DESTS, ENVS, LFOS, ROUTES};
use synth_core::{EngineKind, GlideMode, PartParams, PlayMode, Settings, Tuning, VelCurve, GLIDE_OFF, PARTS};

/// Global parameters, in table order. Append only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gp {
    Master,
    /// Concert pitch: the frequency of A4.
    Tune,
    /// BPM for synced LFOs when the host gives none (the live app always).
    Tempo,
    // the master effects (D31)
    ChorusOn,
    ChorusRate,
    ChorusDepth,
    ChorusLevel,
    DelayOn,
    DelayTime,
    DelaySync,
    DelayFeedback,
    DelayDamp,
    DelayPingpong,
    DelayLevel,
    ReverbOn,
    ReverbSize,
    ReverbDecay,
    ReverbDamp,
    ReverbPredelay,
    ReverbLevel,
    /// Which effect feeds which: an index into `FxOrder::NAMES`.
    FxOrder,
}
pub const GLOBAL_COUNT: usize = 21;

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
    /// Poly / Mono / Legato.
    Mode,
    Glide,
    GlideMode,
    VelCurve,
    Mpe,
    MpeBend,
    KeyLo,
    KeyHi,
    VelLo,
    VelHi,
    Transpose,
    Mute,
    Solo,
    // modulation: the two envelopes, the two LFOs, the eight matrix slots
    Env1Attack,
    Env1Decay,
    Env1Sustain,
    Env1Release,
    Env2Attack,
    Env2Decay,
    Env2Sustain,
    Env2Release,
    Lfo1Shape,
    Lfo1Rate,
    Lfo1Sync,
    Lfo1Mode,
    Lfo2Shape,
    Lfo2Rate,
    Lfo2Sync,
    Lfo2Mode,
    Mod1Src,
    Mod1Dest,
    Mod1Amt,
    Mod2Src,
    Mod2Dest,
    Mod2Amt,
    Mod3Src,
    Mod3Dest,
    Mod3Amt,
    Mod4Src,
    Mod4Dest,
    Mod4Amt,
    Mod5Src,
    Mod5Dest,
    Mod5Amt,
    Mod6Src,
    Mod6Dest,
    Mod6Amt,
    Mod7Src,
    Mod7Dest,
    Mod7Amt,
    Mod8Src,
    Mod8Dest,
    Mod8Amt,
    /// Sends to the master effects, by `fx` id.
    SendChorus,
    SendDelay,
    SendReverb,
}
pub const PP_COUNT: usize = 67;

impl Pp {
    /// Every part param, in table order.
    pub const ALL: [Pp; PP_COUNT] = [
        Pp::On, Pp::Channel, Pp::Engine, Pp::Voices, Pp::Level, Pp::Pan, Pp::Attack, Pp::Decay, Pp::Sustain, Pp::Release, Pp::BendRange,
        Pp::Mode, Pp::Glide, Pp::GlideMode, Pp::VelCurve, Pp::Mpe, Pp::MpeBend,
        Pp::KeyLo, Pp::KeyHi, Pp::VelLo, Pp::VelHi, Pp::Transpose, Pp::Mute, Pp::Solo,
        Pp::Env1Attack, Pp::Env1Decay, Pp::Env1Sustain, Pp::Env1Release, Pp::Env2Attack, Pp::Env2Decay, Pp::Env2Sustain, Pp::Env2Release,
        Pp::Lfo1Shape, Pp::Lfo1Rate, Pp::Lfo1Sync, Pp::Lfo1Mode, Pp::Lfo2Shape, Pp::Lfo2Rate, Pp::Lfo2Sync, Pp::Lfo2Mode,
        Pp::Mod1Src, Pp::Mod1Dest, Pp::Mod1Amt, Pp::Mod2Src, Pp::Mod2Dest, Pp::Mod2Amt, Pp::Mod3Src, Pp::Mod3Dest, Pp::Mod3Amt, Pp::Mod4Src, Pp::Mod4Dest, Pp::Mod4Amt, Pp::Mod5Src, Pp::Mod5Dest, Pp::Mod5Amt, Pp::Mod6Src, Pp::Mod6Dest, Pp::Mod6Amt, Pp::Mod7Src, Pp::Mod7Dest, Pp::Mod7Amt, Pp::Mod8Src, Pp::Mod8Dest, Pp::Mod8Amt,
        Pp::SendChorus, Pp::SendDelay, Pp::SendReverb,
    ];

    /// Mod envelope `k` (0, 1): stage 0 attack, 1 decay, 2 sustain, 3 release.
    pub const fn env(k: usize, stage: usize) -> Pp {
        Self::ALL[Pp::Env1Attack as usize + 4 * k + stage]
    }

    /// LFO `k` (0, 1): 0 shape, 1 rate, 2 sync, 3 mode.
    pub const fn lfo(k: usize, field: usize) -> Pp {
        Self::ALL[Pp::Lfo1Shape as usize + 4 * k + field]
    }

    /// Matrix slot `k` (0..8): 0 source, 1 destination, 2 amount.
    pub const fn route(k: usize, field: usize) -> Pp {
        Self::ALL[Pp::Mod1Src as usize + 3 * k + field]
    }

    /// A modulation param (the Mod view and the host's "Part N/Mod" group).
    pub fn is_mod(self) -> bool {
        (Pp::Env1Attack as usize..=Pp::Mod8Amt as usize).contains(&(self as usize))
    }

    /// The send to master effect `unit` (`fx` id).
    pub const fn send(unit: usize) -> Pp {
        Self::ALL[Pp::SendChorus as usize + unit]
    }

    /// The id without its `p{n}_` prefix: the key in part preset files.
    pub fn key(self) -> &'static str {
        &spec(P::Part(0, self)).id[3..]
    }

    /// Where the part sits in the rack, rather than how it sounds: these stay with the
    /// part slot when a part preset is loaded or a part is pasted (D16).
    pub fn is_placement(self) -> bool {
        matches!(self, Pp::On | Pp::Channel | Pp::KeyLo | Pp::KeyHi | Pp::VelLo | Pp::VelHi | Pp::Mute | Pp::Solo)
    }
}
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
    /// A part's modulation params, nested in the part's group for hosts.
    PartMod(usize),
    /// The master effects.
    Fx,
}

impl Group {
    /// The host's group path ("/" nests a group).
    pub fn title(self) -> String {
        match self {
            Group::Master => "Master".into(),
            Group::Part(i) => format!("Part {}", i + 1),
            Group::PartMod(i) => format!("Part {}/Mod", i + 1),
            Group::Fx => "FX".into(),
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
/// In [`LfoShape::ALL`] order.
const LFO_SHAPES: &[&str] = &["Sine", "Triangle", "Saw", "Square", "S&H"];
/// In [`LfoMode`] order.
const LFO_MODES: &[&str] = &["Voice", "Global"];
/// In [`PlayMode`] order.
const MODES: &[&str] = &["Poly", "Mono", "Legato"];
/// In [`GlideMode`] order.
const GLIDE_MODES: &[&str] = &["Always", "Legato"];
/// In [`VelCurve`] order.
const VEL_CURVES: &[&str] = &["Soft", "Linear", "Hard", "Flat"];
const CHANNELS: &[&str] = &["Omni", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"];

/// Engine names, in [`EngineKind`] order.
pub fn engine_names() -> &'static [&'static str] {
    static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| EngineKind::ALL.iter().map(|k| k.info().name).collect());
    &NAMES
}

/// Matrix destination names for hosts, in index order.
fn dest_names() -> &'static [&'static str] {
    static NAMES: LazyLock<Vec<&'static str>> = LazyLock::new(|| (0..DESTS).map(|i| Dest::from_index(i).name()).collect());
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
    t.push(s(P::Global(Gp::Tune), "tune", "Tune (A4)", "Tune", Group::Master, (415.0, 466.0, 440.0), " Hz", Scale::Linear, false));
    t.push(s(P::Global(Gp::Tempo), "tempo", "Tempo", "Tempo", Group::Master, (20.0, 300.0, 120.0), " BPM", Scale::Linear, false));
    let (c, d, r) = (ChorusParams::default(), DelayParams::default(), ReverbParams::default());
    let on = |b: bool| if b { 1.0 } else { 0.0 };
    let fxp = |g: Gp, id, name, label, range, unit, scale, percent| s(P::Global(g), id, name, label, Group::Fx, range, unit, scale, percent);
    t.push(fxp(Gp::ChorusOn, "chorus_on", "Chorus on", "On", (0.0, 1.0, on(c.on)), "", Scale::Choice(ON_OFF), false));
    t.push(fxp(Gp::ChorusRate, "chorus_rate", "Chorus rate", "Rate", (0.05, 5.0, c.rate), " Hz", Scale::Log, false));
    t.push(fxp(Gp::ChorusDepth, "chorus_depth", "Chorus depth", "Depth", (0.0, 1.0, c.depth), "", Scale::Linear, true));
    t.push(fxp(Gp::ChorusLevel, "chorus_level", "Chorus level", "Level", (0.0, 1.0, c.level), "", Scale::Linear, true));
    t.push(fxp(Gp::DelayOn, "delay_on", "Delay on", "On", (0.0, 1.0, on(d.on)), "", Scale::Choice(ON_OFF), false));
    t.push(fxp(Gp::DelayTime, "delay_time", "Delay time", "Time", (0.01, fx::delay::MAX, d.time), " s", Scale::Log, false));
    t.push(fxp(Gp::DelaySync, "delay_sync", "Delay sync", "Sync", (0.0, (Sync::ALL.len() - 1) as f32, 0.0), "", Scale::Choice(&Sync::NAMES), false));
    t.push(fxp(Gp::DelayFeedback, "delay_feedback", "Delay feedback", "Feedback", (0.0, fx::delay::MAX_FEEDBACK, d.feedback), "", Scale::Linear, true));
    t.push(fxp(Gp::DelayDamp, "delay_damp", "Delay damping", "Damp", (0.0, 1.0, d.damp), "", Scale::Linear, true));
    t.push(fxp(Gp::DelayPingpong, "delay_pingpong", "Delay ping-pong", "Ping-pong", (0.0, 1.0, on(d.pingpong)), "", Scale::Choice(ON_OFF), false));
    t.push(fxp(Gp::DelayLevel, "delay_level", "Delay level", "Level", (0.0, 1.0, d.level), "", Scale::Linear, true));
    t.push(fxp(Gp::ReverbOn, "reverb_on", "Reverb on", "On", (0.0, 1.0, on(r.on)), "", Scale::Choice(ON_OFF), false));
    t.push(fxp(Gp::ReverbSize, "reverb_size", "Reverb size", "Size", (0.0, 1.0, r.size), "", Scale::Linear, true));
    t.push(fxp(Gp::ReverbDecay, "reverb_decay", "Reverb decay", "Decay", (0.2, 20.0, r.decay), " s", Scale::Log, false));
    t.push(fxp(Gp::ReverbDamp, "reverb_damp", "Reverb damping", "Damp", (0.0, 1.0, r.damp), "", Scale::Linear, true));
    t.push(fxp(Gp::ReverbPredelay, "reverb_predelay", "Reverb pre-delay", "Pre-delay", (0.0, fx::reverb::MAX_PREDELAY, r.predelay), " s", Scale::Linear, false));
    t.push(fxp(Gp::ReverbLevel, "reverb_level", "Reverb level", "Level", (0.0, 1.0, r.level), "", Scale::Linear, true));
    t.push(fxp(Gp::FxOrder, "fx_order", "Effect order", "Order", (0.0, (FxOrder::COUNT - 1) as f32, 0.0), "", Scale::Choice(&FxOrder::NAMES), false));
    let defaults = PartParams::default();
    for part in 0..PARTS {
        let g = Group::Part(part);
        let n = part + 1;
        let id = |k: &str| leak(format!("p{n}_{k}"));
        let name = |k: &str| leak(format!("P{n} {k}"));
        let on = if part == 0 { 1.0 } else { 0.0 };
        let fixed: [Row; 24] = [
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
            (Pp::Mode, "mode", "Play mode", "Mode", (0.0, 2.0, 0.0), "", Scale::Choice(MODES), false),
            // the bottom of the range is Off
            (Pp::Glide, "glide", "Glide", "Glide", (GLIDE_OFF, 10.0, GLIDE_OFF), " s", Scale::Log, false),
            (Pp::GlideMode, "glide_mode", "Glide mode", "Glide on", (0.0, 1.0, 0.0), "", Scale::Choice(GLIDE_MODES), false),
            (Pp::VelCurve, "vel_curve", "Velocity curve", "Velocity", (0.0, 3.0, 1.0), "", Scale::Choice(VEL_CURVES), false),
            (Pp::Mpe, "mpe", "MPE", "MPE", (0.0, 1.0, 0.0), "", Scale::Choice(ON_OFF), false),
            (Pp::MpeBend, "mpe_bend", "MPE bend range", "MPE bend", (0.0, 96.0, defaults.mpe_bend), " st", Scale::Int, false),
            (Pp::KeyLo, "keylo", "Key low", "Key low", (0.0, 127.0, defaults.key_lo as f32), "", Scale::Int, false),
            (Pp::KeyHi, "keyhi", "Key high", "Key high", (0.0, 127.0, defaults.key_hi as f32), "", Scale::Int, false),
            (Pp::VelLo, "vello", "Velocity low", "Vel low", (1.0, 127.0, defaults.vel_lo as f32), "", Scale::Int, false),
            (Pp::VelHi, "velhi", "Velocity high", "Vel high", (1.0, 127.0, defaults.vel_hi as f32), "", Scale::Int, false),
            (Pp::Transpose, "transpose", "Transpose", "Transpose", (-24.0, 24.0, 0.0), " st", Scale::Int, false),
            (Pp::Mute, "mute", "Mute", "Mute", (0.0, 1.0, 0.0), "", Scale::Choice(ON_OFF), false),
            (Pp::Solo, "solo", "Solo", "Solo", (0.0, 1.0, 0.0), "", Scale::Choice(ON_OFF), false),
        ];
        let mut rows: Vec<Row> = fixed.to_vec();
        for k in 0..ENVS {
            let e = defaults.mod_env[k];
            let n = k + 1;
            rows.push((Pp::env(k, 0), leak(format!("env{n}_attack")), leak(format!("Env {n} attack")), "Attack", (0.001, 10.0, e.attack), " s", Scale::Log, false));
            rows.push((Pp::env(k, 1), leak(format!("env{n}_decay")), leak(format!("Env {n} decay")), "Decay", (0.01, 20.0, e.decay), " s", Scale::Log, false));
            rows.push((Pp::env(k, 2), leak(format!("env{n}_sustain")), leak(format!("Env {n} sustain")), "Sustain", (0.0, 1.0, e.sustain), "", Scale::Linear, true));
            rows.push((Pp::env(k, 3), leak(format!("env{n}_release")), leak(format!("Env {n} release")), "Release", (0.005, 20.0, e.release), " s", Scale::Log, false));
        }
        for k in 0..LFOS {
            let l = defaults.lfo[k];
            let n = k + 1;
            rows.push((Pp::lfo(k, 0), leak(format!("lfo{n}_shape")), leak(format!("LFO {n} shape")), "Shape", (0.0, 4.0, 0.0), "", Scale::Choice(LFO_SHAPES), false));
            rows.push((Pp::lfo(k, 1), leak(format!("lfo{n}_rate")), leak(format!("LFO {n} rate")), "Rate", (0.01, 50.0, l.rate), " Hz", Scale::Log, false));
            rows.push((Pp::lfo(k, 2), leak(format!("lfo{n}_sync")), leak(format!("LFO {n} sync")), "Sync", (0.0, 15.0, 0.0), "", Scale::Choice(&Sync::NAMES), false));
            rows.push((Pp::lfo(k, 3), leak(format!("lfo{n}_mode")), leak(format!("LFO {n} mode")), "Mode", (0.0, 1.0, 0.0), "", Scale::Choice(LFO_MODES), false));
        }
        for k in 0..ROUTES {
            let n = k + 1;
            rows.push((Pp::route(k, 0), leak(format!("mod{n}_src")), leak(format!("Mod {n} source")), "Source", (0.0, (Source::ALL.len() - 1) as f32, 0.0), "", Scale::Choice(&Source::NAMES), false));
            rows.push((Pp::route(k, 1), leak(format!("mod{n}_dest")), leak(format!("Mod {n} destination")), "Dest", (0.0, (DESTS - 1) as f32, 0.0), "", Scale::Choice(dest_names()), false));
            rows.push((Pp::route(k, 2), leak(format!("mod{n}_amt")), leak(format!("Mod {n} amount")), "Amount", (-1.0, 1.0, 0.0), "", Scale::Linear, false));
        }
        for (u, key) in ["chorus", "delay", "reverb"].into_iter().enumerate() {
            let label = fx::NAMES[u];
            rows.push((Pp::send(u), leak(format!("send_{key}")), leak(format!("{label} send")), label, (0.0, 1.0, 0.0), "", Scale::Linear, true));
        }
        for (i, (pp, k, nm, label, range, unit, scale, percent)) in rows.into_iter().enumerate() {
            debug_assert_eq!(pp as usize, i);
            let group = if pp.is_mod() { Group::PartMod(part) } else { g };
            t.push(s(P::Part(part, pp), id(k), name(nm), label, group, range, unit, scale, percent));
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

/// A MIDI note as a name, with middle C (60) as C4.
pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", NAMES[note as usize % 12], note as i32 / 12 - 1)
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
    if matches!(s.p, P::Part(_, Pp::KeyLo | Pp::KeyHi)) {
        return note_name(v.round().clamp(0.0, 127.0) as u8);
    }
    if matches!(s.p, P::Part(_, Pp::Transpose)) && v.round() > 0.0 {
        return format!("+{v:.0}st");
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
    if matches!(s.p, P::Part(_, Pp::Glide)) && v <= GLIDE_OFF * 1.0001 {
        return "Off".into();
    }
    if matches!(s.p, P::Global(Gp::Tune)) {
        return format!("{v:.1}Hz");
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

/// The value a player typed, read the way [`format`] writes it: choice names, note
/// names, "L50" / "C" / "R30" for pan, "Off" for glide, percentages, and numbers with
/// their unit ("250ms", "1.5 s", "-12 dB", "2kHz"). Clamped to the range; `None` when
/// it isn't a value.
pub fn parse(s: &Spec, text: &str) -> Option<f32> {
    let t = text.trim();
    let clamp = |v: f32| v.is_finite().then(|| v.clamp(s.min, s.max));
    if let Scale::Choice(names) = s.scale {
        return names.iter().position(|n| n.eq_ignore_ascii_case(t)).map(|i| i as f32).or_else(|| t.parse::<f32>().ok().and_then(clamp));
    }
    if matches!(s.p, P::Part(_, Pp::KeyLo | Pp::KeyHi)) {
        if let Some(n) = parse_note(t) {
            return clamp(n as f32);
        }
    }
    if matches!(s.p, P::Part(_, Pp::Pan)) {
        let lower = t.to_ascii_lowercase();
        if lower == "c" {
            return Some(0.0);
        }
        if let Some(x) = lower.strip_prefix('l').and_then(|x| x.trim().parse::<f32>().ok()) {
            return clamp(-x / 100.0);
        }
        if let Some(x) = lower.strip_prefix('r').and_then(|x| x.trim().parse::<f32>().ok()) {
            return clamp(x / 100.0);
        }
    }
    if matches!(s.p, P::Part(_, Pp::Glide)) && t.eq_ignore_ascii_case("off") {
        return Some(GLIDE_OFF);
    }
    // a number, then its unit
    let end = t.char_indices().find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || ((c == '-' || c == '+') && i == 0))).map_or(t.len(), |(i, _)| i);
    let mut v: f32 = t[..end].parse().ok()?;
    let unit = t[end..].trim().to_ascii_lowercase();
    if s.percent {
        return clamp(v / 100.0);
    }
    match unit.as_str() {
        "ms" if s.unit.trim() == "s" => v /= 1000.0,
        "khz" => v *= 1000.0,
        _ => {}
    }
    clamp(v)
}

/// "C4" is 60, "C#-1" is 1.
fn parse_note(t: &str) -> Option<u8> {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let upper = t.to_ascii_uppercase();
    let (pc, octave) = NAMES.iter().enumerate().rev().find_map(|(i, n)| upper.strip_prefix(n).map(|rest| (i, rest)))?;
    let octave: i32 = octave.trim().parse().ok()?;
    u8::try_from((octave + 1) * 12 + pc as i32).ok().filter(|&n| n <= 127)
}

/// The engine playing on `part`, from a value reader.
pub fn engine_of(v: &impl Fn(usize) -> f32, part: usize) -> EngineKind {
    EngineKind::from_index(v(index(P::Part(part, Pp::Engine))).round().max(0.0) as usize)
}

/// The tooltip of a fixed parameter's knob (macros take theirs from the engine).
pub fn tip(p: P) -> &'static str {
    match p {
        P::Global(Gp::Master) => "Output level of the whole synth",
        P::Global(Gp::Tune) => "Concert pitch: the frequency of A4, for every part",
        P::Global(Gp::Tempo) => "Beats per minute for synced LFOs and the delay. A plugin host's tempo wins when it gives one",
        P::Global(Gp::ChorusOn | Gp::DelayOn | Gp::ReverbOn) => "Switch the effect on or off",
        P::Global(Gp::ChorusRate) => "How fast the chorus sweeps",
        P::Global(Gp::ChorusDepth) => "How far the chorus sweeps: more is wider and more seasick",
        P::Global(Gp::ChorusLevel | Gp::DelayLevel | Gp::ReverbLevel) => "How loud the effect is in the mix, and how much of it the next effects hear",
        P::Global(Gp::DelayTime) => "Time between echoes, when Sync is off",
        P::Global(Gp::DelaySync) => "Lock the echoes to the tempo, in notes. Off uses Time",
        P::Global(Gp::DelayFeedback) => "How much of each echo comes back: more repeats",
        P::Global(Gp::DelayDamp) => "Darkens each repeat a little more",
        P::Global(Gp::DelayPingpong) => "Echoes bounce between left and right",
        P::Global(Gp::ReverbSize) => "Room size: small and tight to large and spacious",
        P::Global(Gp::ReverbDecay) => "How long the reverb takes to fade by 60 dB",
        P::Global(Gp::ReverbDamp) => "Highs fade faster than lows: a darker, softer room",
        P::Global(Gp::ReverbPredelay) => "A gap before the reverb starts, so the dry note stays clear",
        P::Global(Gp::FxOrder) => "Which effect feeds which: each one hears the effects before it",
        P::Macro(..) => "",
        P::Part(_, pp) => match pp {
            Pp::On => "Switch the part on or off. An off part plays nothing",
            Pp::Channel => "The MIDI channel this part plays on. Omni: every channel",
            Pp::Engine => "The instrument this part plays",
            Pp::Voices => "How many notes can sound at once. The oldest note makes room for a new one",
            Pp::Level => "The part's volume",
            Pp::Pan => "Left or right in the stereo mix",
            Pp::Attack => "Time to reach full level after a key goes down",
            Pp::Decay => "Time to fall from full level to the Sustain level",
            Pp::Sustain => "Level held while the key stays down",
            Pp::Release => "Time to fade out after the key comes up",
            Pp::BendRange => "How far the pitch wheel bends, up and down, in semitones",
            Pp::Mode => "Poly: chords. Mono: one note at a time. Legato: one note, and overlapping notes don't restart it",
            Pp::Glide => "Time to slide from one note's pitch to the next. Fully left: off",
            Pp::GlideMode => "Always: every note glides. Legato: only notes played while another is held",
            Pp::VelCurve => "How hard you play maps to loudness. Soft: light playing is louder. Hard: you need to dig in. Flat: every note at full velocity, like an organ",
            Pp::Mpe => "MPE: each note on its own channel, with its own bend, pressure and brightness. Channel 1 is the master",
            Pp::MpeBend => "How far a single note bends in MPE, in semitones",
            Pp::KeyLo => "The lowest key this part plays. Set it with Key high to split the keyboard",
            Pp::KeyHi => "The highest key this part plays",
            Pp::VelLo => "The softest velocity this part answers. Set it with Vel high to layer by how hard you play",
            Pp::VelHi => "The hardest velocity this part answers",
            Pp::Transpose => "Shift the part's notes up or down, in semitones. Key ranges still follow the keys you press",
            Pp::Mute => "Silence the part. Its notes keep playing, so unmuting brings them straight back",
            Pp::Solo => "Hear only the soloed parts",
            Pp::SendChorus => "How much of this part goes to the chorus",
            Pp::SendDelay => "How much of this part goes to the delay",
            Pp::SendReverb => "How much of this part goes to the reverb",
            pp if pp.is_mod() => mod_tip(pp),
            _ => "",
        },
    }
}

fn mod_tip(pp: Pp) -> &'static str {
    let at = pp as usize;
    if at < Pp::Lfo1Shape as usize {
        ["Env attack: time to rise to full", "Env decay: time to fall to Sustain", "Env sustain: the level held while the key is down", "Env release: time to fall to zero after the key comes up"]
            [(at - Pp::Env1Attack as usize) % 4]
    } else if at < Pp::Mod1Src as usize {
        [
            "LFO shape: sine, triangle, saw, square, or S&H (a new random step each cycle)",
            "LFO speed, in cycles per second (when Sync is off)",
            "Lock the LFO to the tempo: one cycle per note length. Off: use Rate",
            "Voice: each note has its own LFO, starting with the note. Global: one LFO for the part, running free",
        ][(at - Pp::Lfo1Shape as usize) % 4]
    } else {
        ["What moves the destination", "What gets moved", "How much, and which way. Pitch: 1 = 12 semitones"][(at - Pp::Mod1Src as usize) % 3]
    }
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

/// A choice value as an index below `n`.
fn choice(v: f32, n: usize) -> usize {
    (v.round().max(0.0) as usize).min(n - 1)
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
    let mut s = Settings {
        master: db_to_gain(v(index(P::Global(Gp::Master)))),
        tuning: Tuning { a4: v(index(P::Global(Gp::Tune))), ..Tuning::default() },
        tempo: v(index(P::Global(Gp::Tempo))),
        fx: {
            let g = |g: Gp| v(index(P::Global(g)));
            FxParams {
                chorus: ChorusParams { on: g(Gp::ChorusOn) >= 0.5, rate: g(Gp::ChorusRate), depth: g(Gp::ChorusDepth), level: g(Gp::ChorusLevel) },
                delay: DelayParams {
                    on: g(Gp::DelayOn) >= 0.5,
                    time: g(Gp::DelayTime),
                    sync: Sync::ALL[choice(g(Gp::DelaySync), Sync::ALL.len())],
                    feedback: g(Gp::DelayFeedback),
                    damp: g(Gp::DelayDamp),
                    pingpong: g(Gp::DelayPingpong) >= 0.5,
                    level: g(Gp::DelayLevel),
                },
                reverb: ReverbParams {
                    on: g(Gp::ReverbOn) >= 0.5,
                    size: g(Gp::ReverbSize),
                    decay: g(Gp::ReverbDecay),
                    damp: g(Gp::ReverbDamp),
                    predelay: g(Gp::ReverbPredelay),
                    level: g(Gp::ReverbLevel),
                },
                order: FxOrder(choice(g(Gp::FxOrder), FxOrder::COUNT) as u8),
            }
        },
        ..Settings::default()
    };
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
            mode: [PlayMode::Poly, PlayMode::Mono, PlayMode::Legato][choice(pv(Pp::Mode), 3)],
            glide: if pv(Pp::Glide) <= GLIDE_OFF * 1.0001 { 0.0 } else { pv(Pp::Glide) },
            glide_mode: [GlideMode::Always, GlideMode::Legato][choice(pv(Pp::GlideMode), 2)],
            vel_curve: [VelCurve::Soft, VelCurve::Linear, VelCurve::Hard, VelCurve::Flat][choice(pv(Pp::VelCurve), 4)],
            mpe: pv(Pp::Mpe) >= 0.5,
            mpe_bend: pv(Pp::MpeBend),
            key_lo: pv(Pp::KeyLo).round().clamp(0.0, 127.0) as u8,
            key_hi: pv(Pp::KeyHi).round().clamp(0.0, 127.0) as u8,
            vel_lo: pv(Pp::VelLo).round().clamp(1.0, 127.0) as u8,
            vel_hi: pv(Pp::VelHi).round().clamp(1.0, 127.0) as u8,
            transpose: pv(Pp::Transpose).round().clamp(-24.0, 24.0) as i32,
            mute: pv(Pp::Mute) >= 0.5,
            solo: pv(Pp::Solo) >= 0.5,
            mod_env: [0, 1].map(|k| Adsr { attack: pv(Pp::env(k, 0)), decay: pv(Pp::env(k, 1)), sustain: pv(Pp::env(k, 2)), release: pv(Pp::env(k, 3)) }),
            lfo: [0, 1].map(|k| Lfo {
                shape: LfoShape::ALL[choice(pv(Pp::lfo(k, 0)), LfoShape::ALL.len())],
                rate: pv(Pp::lfo(k, 1)),
                sync: Sync::ALL[choice(pv(Pp::lfo(k, 2)), Sync::ALL.len())],
                mode: [LfoMode::Voice, LfoMode::Global][choice(pv(Pp::lfo(k, 3)), 2)],
            }),
            matrix: std::array::from_fn(|k| Route {
                source: Source::from_index(choice(pv(Pp::route(k, 0)), Source::ALL.len())),
                dest: Dest::from_index(choice(pv(Pp::route(k, 1)), DESTS)),
                amount: pv(Pp::route(k, 2)).clamp(-1.0, 1.0),
            }),
            sends: [0, 1, 2].map(|u| pv(Pp::send(u)).clamp(0.0, 1.0)),
        };
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_reads_back_from_its_text() {
        // a host shows `format` and lets the player type it back: it must parse to a
        // value that shows the same text (clap-validator's param-conversions)
        let mut bad = Vec::new();
        for s in specs() {
            for k in 0..=20 {
                let v = from_norm(s, k as f32 / 20.0);
                let text = format(s, v);
                match parse(s, &text) {
                    Some(back) if format(s, back) == text => {}
                    other => bad.push(format!("{} {text:?} -> {other:?}", s.id)),
                }
            }
        }
        assert!(bad.is_empty(), "{} failures, e.g. {:?}", bad.len(), &bad[..bad.len().min(12)]);
    }

    #[test]
    fn typed_values_parse_in_the_units_a_player_writes() {
        let at = |p: P, t: &str| parse(spec(p), t);
        assert_eq!(at(P::Global(Gp::DelayTime), "250ms"), Some(0.25));
        assert_eq!(at(P::Global(Gp::DelayTime), "1.5 s"), Some(1.5));
        assert_eq!(at(P::Global(Gp::DelaySync), "1/8D"), Some(15.0));
        assert_eq!(at(P::Part(0, Pp::Pan), "L50"), Some(-0.5));
        assert_eq!(at(P::Part(0, Pp::Pan), "c"), Some(0.0));
        assert_eq!(at(P::Part(0, Pp::KeyHi), "B3"), Some(59.0));
        assert_eq!(at(P::Part(0, Pp::KeyLo), "C#-1"), Some(1.0));
        assert_eq!(at(P::Part(0, Pp::Level), "-12 dB"), Some(-12.0));
        assert_eq!(at(P::Global(Gp::ChorusDepth), "25%"), Some(0.25));
        assert_eq!(at(P::Part(0, Pp::Glide), "off"), Some(GLIDE_OFF));
        assert_eq!(at(P::Global(Gp::Master), "+60"), Some(6.0), "clamped to the range");
        assert_eq!(at(P::Global(Gp::Master), "loud"), None);
    }

    #[test]
    fn the_table_is_complete_and_indexed() {
        assert_eq!(specs().len(), COUNT);
        for (i, s) in specs().iter().enumerate() {
            assert_eq!(index(s.p), i, "{}", s.id);
            assert!(s.min < s.max && (s.min..=s.max).contains(&s.default), "{}", s.id);
        }
    }

    #[test]
    fn pp_all_is_in_table_order() {
        for (i, pp) in Pp::ALL.into_iter().enumerate() {
            assert_eq!(pp as usize, i);
        }
        assert_eq!(Pp::Attack.key(), "attack");
        assert_eq!(Pp::GlideMode.key(), "glide_mode");
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<&str> = specs().iter().map(|s| s.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), COUNT);
    }

    #[test]
    fn the_fx_params_map_to_the_master_effects() {
        let mut vals: Vec<f32> = specs().iter().map(|s| s.default).collect();
        let mut set = |p: P, v: f32| vals[index(p)] = v;
        set(P::Global(Gp::ChorusOn), 0.0);
        set(P::Global(Gp::ChorusRate), 2.0);
        set(P::Global(Gp::DelayTime), 0.5);
        set(P::Global(Gp::DelaySync), 6.0);
        set(P::Global(Gp::DelayFeedback), 0.7);
        set(P::Global(Gp::DelayPingpong), 1.0);
        set(P::Global(Gp::ReverbDecay), 5.0);
        set(P::Global(Gp::ReverbPredelay), 0.05);
        set(P::Global(Gp::ReverbLevel), 0.25);
        set(P::Global(Gp::FxOrder), 4.0);
        set(P::Part(2, Pp::SendDelay), 0.8);
        let s = settings(|i| vals[i]);
        assert!(!s.fx.chorus.on && s.fx.delay.on && s.fx.reverb.on);
        assert_eq!(s.fx.chorus.rate, 2.0);
        assert_eq!((s.fx.delay.time, s.fx.delay.sync, s.fx.delay.feedback, s.fx.delay.pingpong), (0.5, Sync::Eighth, 0.7, true));
        assert_eq!((s.fx.reverb.decay, s.fx.reverb.predelay, s.fx.reverb.level), (5.0, 0.05, 0.25));
        assert_eq!(s.fx.order.units(), [2, 0, 1]);
        assert_eq!(s.parts[2].sends, [0.0, 0.8, 0.0]);
        // nothing is sent by default, and every effect starts switched on
        let d = settings(|i| specs()[i].default);
        assert!(d.parts.iter().all(|p| p.sends == [0.0; 3]));
        assert!(d.fx.chorus.on && d.fx.delay.on && d.fx.reverb.on);
    }

    #[test]
    fn effects_sit_in_an_fx_group_and_sends_travel_with_the_part() {
        for g in [Gp::ChorusOn, Gp::DelayTime, Gp::ReverbLevel, Gp::FxOrder] {
            assert_eq!(spec(P::Global(g)).group.title(), "FX");
        }
        for pp in [Pp::SendChorus, Pp::SendDelay, Pp::SendReverb] {
            assert_eq!(spec(P::Part(1, pp)).group.title(), "Part 2");
            assert!(!pp.is_mod() && !pp.is_placement());
        }
        assert!(Pp::Mod8Amt.is_mod());
        assert_eq!(Pp::SendReverb.key(), "send_reverb");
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
        assert_eq!(s.parts[0].mode, d.parts[0].mode);
        assert_eq!(s.parts[0].vel_curve, d.parts[0].vel_curve);
        assert_eq!(s.parts[0].glide, 0.0, "glide starts off");
        assert!(!s.parts[0].mpe);
        assert_eq!(s.parts[0].mpe_bend, d.parts[0].mpe_bend);
        assert_eq!(s.tuning, d.tuning);
    }

    #[test]
    fn the_play_params_map_to_the_voice_layer() {
        let mut vals: Vec<f32> = specs().iter().map(|s| s.default).collect();
        vals[index(P::Part(2, Pp::Mode))] = 2.0;
        vals[index(P::Part(2, Pp::Glide))] = 0.25;
        vals[index(P::Part(2, Pp::GlideMode))] = 1.0;
        vals[index(P::Part(2, Pp::VelCurve))] = 0.0;
        vals[index(P::Part(2, Pp::Mpe))] = 1.0;
        vals[index(P::Global(Gp::Tune))] = 432.0;
        let s = settings(|i| vals[i]);
        let p = s.parts[2];
        assert_eq!((p.mode, p.glide, p.glide_mode, p.vel_curve, p.mpe), (PlayMode::Legato, 0.25, GlideMode::Legato, VelCurve::Soft, true));
        assert_eq!(s.tuning.a4, 432.0);
    }

    #[test]
    fn the_rack_params_map_to_the_part() {
        let mut vals: Vec<f32> = specs().iter().map(|s| s.default).collect();
        for (pp, v) in [(Pp::KeyLo, 36.0), (Pp::KeyHi, 59.0), (Pp::VelLo, 20.0), (Pp::VelHi, 99.0), (Pp::Transpose, -12.0), (Pp::Mute, 1.0), (Pp::Solo, 1.0)] {
            vals[index(P::Part(4, pp))] = v;
        }
        let p = settings(|i| vals[i]).parts[4];
        assert_eq!((p.key_lo, p.key_hi, p.vel_lo, p.vel_hi, p.transpose, p.mute, p.solo), (36, 59, 20, 99, -12, true, true));
        let d = settings(|i| specs()[i].default).parts[4];
        assert_eq!((d.key_lo, d.key_hi, d.vel_lo, d.vel_hi, d.transpose, d.mute, d.solo), (0, 127, 1, 127, 0, false, false), "defaults play everything");
    }

    #[test]
    fn values_read_well() {
        assert_eq!(format(spec(P::Part(0, Pp::Pan)), 0.0), "C");
        assert_eq!(format(spec(P::Part(0, Pp::Pan)), -0.3), "L30");
        assert_eq!(format(spec(P::Part(0, Pp::Attack)), 0.005), "5ms");
        assert_eq!(format(spec(P::Part(0, Pp::Channel)), 0.0), "Omni");
        assert_eq!(format(spec(P::Part(0, Pp::Glide)), GLIDE_OFF), "Off");
        assert_eq!(format(spec(P::Part(0, Pp::Glide)), 0.08), "80ms");
        assert_eq!(format(spec(P::Part(0, Pp::Mode)), 1.0), "Mono");
        assert_eq!(format(spec(P::Global(Gp::Tune)), 432.0), "432.0Hz");
        assert_eq!(format(spec(P::Part(0, Pp::KeyLo)), 60.0), "C4");
        assert_eq!(format(spec(P::Part(0, Pp::KeyHi)), 127.0), "G9");
        assert_eq!(format(spec(P::Part(0, Pp::KeyLo)), 0.0), "C-1");
        assert_eq!(format(spec(P::Part(0, Pp::Transpose)), 12.0), "+12st");
        assert_eq!(format(spec(P::Part(0, Pp::Transpose)), -5.0), "-5st");
        assert_eq!(macro_label(EngineKind::Sine, 0), Some("Tone"));
        assert_eq!(macro_label(EngineKind::Sine, 15), None);
        assert_eq!(macro_text(EngineKind::Sine, 1, 0.5), "0.00ct");
    }

    #[test]
    fn the_mod_params_map_to_the_part_modulation() {
        use synth_core::modulation::{Dest, LfoMode, LfoShape, Source, Sync};
        let mut vals: Vec<f32> = specs().iter().map(|s| s.default).collect();
        let mut set = |p: P, v: f32| vals[index(p)] = v;
        set(P::Global(Gp::Tempo), 140.0);
        set(P::Part(2, Pp::env(1, 0)), 0.25);
        set(P::Part(2, Pp::env(1, 2)), 0.6);
        set(P::Part(2, Pp::lfo(0, 0)), 3.0); // Square
        set(P::Part(2, Pp::lfo(0, 1)), 7.5);
        set(P::Part(2, Pp::lfo(0, 2)), 5.0); // 1/4
        set(P::Part(2, Pp::lfo(0, 3)), 1.0); // Global
        set(P::Part(2, Pp::route(7, 0)), Source::Lfo1.index() as f32);
        set(P::Part(2, Pp::route(7, 1)), Dest::Pitch.index() as f32);
        set(P::Part(2, Pp::route(7, 2)), -0.25);
        let s = settings(|i| vals[i]);
        assert_eq!(s.tempo, 140.0);
        let p = &s.parts[2];
        assert_eq!((p.mod_env[1].attack, p.mod_env[1].sustain), (0.25, 0.6));
        assert_eq!((p.lfo[0].shape, p.lfo[0].rate, p.lfo[0].sync, p.lfo[0].mode), (LfoShape::Square, 7.5, Sync::Quarter, LfoMode::Global));
        assert_eq!((p.matrix[7].source, p.matrix[7].dest, p.matrix[7].amount), (Source::Lfo1, Dest::Pitch, -0.25));
        // every default leaves the matrix empty and the modulation off
        let d = settings(|i| specs()[i].default);
        assert!(d.parts.iter().all(|p| p.matrix.iter().all(|r| r.source == Source::Off && r.dest == Dest::Off && r.amount == 0.0)));
        assert_eq!(d.parts[0].mod_env, synth_core::PartParams::default().mod_env);
        assert_eq!(d.parts[0].lfo, synth_core::PartParams::default().lfo);
    }

    #[test]
    fn mod_params_sit_in_a_mod_group_and_travel_with_part_presets() {
        for k in 0..8 {
            for f in 0..3 {
                assert!(!Pp::route(k, f).is_placement());
                assert_eq!(spec(P::Part(4, Pp::route(k, f))).group.title(), "Part 5/Mod");
            }
        }
        assert_eq!(spec(P::Part(4, Pp::Attack)).group.title(), "Part 5");
        assert_eq!(Pp::route(0, 0).key(), "mod1_src");
        assert_eq!(Pp::lfo(1, 2).key(), "lfo2_sync");
        assert_eq!(Pp::env(0, 3).key(), "env1_release");
    }
}
