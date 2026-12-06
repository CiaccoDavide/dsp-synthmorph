//! The README's controls tables are checked against the code: every parameter's
//! on-screen label and every engine knob's name appears in the Controls section,
//! so a new knob can't ship undocumented and a renamed one can't leave a stale name.

use synthmorph::specs::{specs, P};

/// The README's "## Controls" section, up to the next "## ".
fn controls() -> String {
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md")).expect("README.md");
    let start = readme.find("\n## Controls").expect("a Controls section");
    let rest = &readme[start + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |i| i + 3);
    rest[..end].to_string()
}

/// `word` as a whole word in `text` (labels such as "On" or "Pan" are short).
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

#[test]
fn the_readme_names_every_parameter_on_screen() {
    let text = controls();
    let mut missing: Vec<&str> = specs()
        .iter()
        .filter(|s| matches!(s.p, P::Global(_) | P::Part(0, _)))
        .map(|s| s.label)
        .filter(|label| !has_word(&text, label))
        .collect();
    missing.sort_unstable();
    missing.dedup();
    assert!(missing.is_empty(), "labels missing from the README's Controls: {missing:?}");
}

#[test]
fn the_readme_names_every_engine_and_its_knobs() {
    let text = controls();
    for kind in synth_core::EngineKind::ALL.into_iter().filter(|k| !k.hidden()) {
        let info = kind.info();
        assert!(has_word(&text, info.name), "engine {} missing from the README's Controls", info.name);
        let missing: Vec<&str> = info.macros.iter().map(|m| m.name).filter(|n| !has_word(&text, n)).collect();
        assert!(missing.is_empty(), "{} knobs missing from the README's Controls: {missing:?}", info.name);
    }
}

#[test]
fn whole_words_only() {
    assert!(has_word("Level (dB), Pan", "Pan"));
    assert!(!has_word("Panic", "Pan"));
    assert!(has_word("**Cutoff** (at C4)", "Cutoff"));
}
