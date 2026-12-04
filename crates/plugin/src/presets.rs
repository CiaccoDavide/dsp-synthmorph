//! Presets: factory sounds built into the binary, plus user presets saved as small
//! JSON files that anyone can read, edit or share.
//!
//! A preset stores every parameter by its stable id (`specs::Spec::id`), and each
//! part's macros by the **engine's own macro ids** (`"tone": 0.3`), so engines can
//! add macros without breaking files. A missing value falls back to the default,
//! unknown ids are ignored, values are clamped.

use crate::specs::{self, specs, Pp, P};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use synth_core::{EngineKind, Settings, PARTS};

#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    /// Plain values in `specs()` order (macros normalized 0..1).
    pub values: Vec<f32>,
}

/// The on-disk format.
#[derive(Serialize, Deserialize)]
struct PresetFile {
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
        serde_json::to_string_pretty(&PresetFile { name: self.name.clone(), params, macros }).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let f: PresetFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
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
    pub fn same_sound(&self, other: &Preset) -> bool {
        specs().iter().zip(self.values.iter().zip(&other.values)).all(|(s, (a, b))| (a - b).abs() <= (s.max - s.min) * 1e-3)
    }
}

/// The built-in sounds. The first is the default ("Init").
pub fn factory() -> Vec<Preset> {
    use EngineKind::Sine;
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
            .part(1, Pp::On, 1.0)
            .engine(1, Sine)
            .macro_value(1, "fine", 7.0)
            .macro_value(1, "tone", 0.4)
            .part(1, Pp::Pan, 0.6)
            .part(1, Pp::Attack, 0.03),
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
        let mut b = Self { factory: factory(), user: Vec::new(), dir, current: None, error: None };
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
        if was_user {
            self.current = selected.and_then(|n| self.user.iter().position(|p| p.name == n)).map(Slot::User);
        }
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
