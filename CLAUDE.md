# Synthmorph: notes for agents

Synthmorph is a multi-timbral software synthesizer: 8 parts, each on its own MIDI channel with its own instrument engine, mixed to stereo. It ships as a CLAP/VST3 instrument, a standalone app and a live app, with the output spectrogram as the centre of the UI. It reuses the base of Spectromorph (`../dsp-spectrogram`): the same stack, look and working habits.

Read `docs/BLUEPRINT.md` before you change anything structural. The phased plans are in `docs/plans/`, and the reasons behind past choices are in `docs/DECISIONS.md`.

## Commands

```sh
cargo test --workspace --release                 # all tests
cargo test -p synth-core --test no_alloc         # debug build: the audio thread never allocates
scripts/test-engine.sh <id>                      # an engine's final check: the tests it can affect (full suite if shared code changed)
cargo clippy --workspace --all-targets --release # must be clean
cargo run --release -p synthmorph_live           # play it (MIDI in, computer keys A..K, Z/X octave)
cargo run --release -p synthmorph_live -- --demo chords --preset "Soft Organ" --screenshot /tmp/s.png --after 3
cargo run --release -p synthmorph_demos          # README samples -> docs/media
cargo run --release -p synthmorph_demos -- --gallery   # every preset x phrase -> docs/SAMPLES.md
scripts/record-showcase.sh                       # showcase videos (synthmorph_live --record ENGINE|songs)
cargo xtask bundle synthmorph --release          # target/bundled/Synthmorph.{clap,vst3}
scripts/validate.sh                              # clap-validator + pluginval
```

Write screenshots and other scratch files outside the repo (a temp or scratchpad folder), never into `docs/` unless they are meant to ship.

## Layout

- `crates/synth-core`: all the DSP. No UI, no nih-plug. It holds the voices, envelopes, smoothing, the engines (`src/engines/`), parts and the rack (`Synth`).
- `crates/plugin`: the `synthmorph` package (lib, cdylib and standalone bin), with these modules:
  - `specs` (the parameter table), `engine` (the audio-thread wrapper: events, spectrogram analysis and meters), `presets`, `demo` (MIDI phrases);
  - `ui/` (the shared egui UI) and `editor` (the nih-plug glue).
- `crates/live`: the `synthmorph_live` app: cpal output, midir input, and demo mode for screenshots.
- `crates/demos`: `render_demos`, which renders presets × phrases offline to MP3 and PNG.

## Rules that are not negotiable

1. **The audio thread does not allocate, lock, log or make syscalls.** This covers `Synth::process`, `Part::*`, `Instrument::{start, release, render}`, `Engine::process` and the plugin's `process`.
   - Allocate in `new` / `reset`. Size voice state with `voice::SLOTS`.
   - Use only atomics and `rtrb` rings between threads.
   - Every new engine is added to `tests/no_alloc.rs`, through `EngineKind::ALL`.
2. **Parameter ids and engine/macro ids are append-only.** Hosts and preset files store them.
   - `crates/plugin/ids.txt` is the snapshot and a test enforces it.
   - Never rename or reorder an id, an `EngineKind` variant, `EngineInfo::id` or `MacroSpec::id`. Only add new ones at the end.
3. **Every DSP change comes with a behavioural test that listens to the output**, in the style of `crates/synth-core/tests/voices.rs`:
   - pitch measured by FFT;
   - level in dB;
   - steps between samples (clicks);
   - the exact sample a note starts on.
   "It compiles" is not a test.
4. **Look at every UI change.** Take a demo-mode screenshot and read the PNG. Crop to one card with `--card TITLE`. The headless UI tests in `ui/layout.rs` must still pass: every param has one home, and the cards fit 1200×760.
5. **Every factory preset has a demo sample.** `render_demos` checks this. Listen to new presets, or at least look at their spectrograms.

## Conventions

- Test names are sentences (`a_note_sounds_at_its_pitch`). Every file starts with a `//!` paragraph that says what it is for.
- UI and docs text is plain, short and concrete. Name things the way a player would ("Release", not "Envelope stage 4 time").
- Every factory preset has a row in `crates/plugin/src/showcase/table/` (role, piece, transpose); a test enforces it. Check a new one with `render_demos --showcase DIR NAME`.
- Macros: each part has 16 normalized slots (`p{n}_m1..m16`). The engine's `EngineInfo::macros` names them and maps them to real units. The UI shows only the macros the engine uses.
- A new param needs a spec row (`specs.rs`), a mapping in `specs::settings`, a home on one card (`ui/layout.rs`), and a line in `ids.txt`. Follow `.claude/skills/add-parameter`.
- When you take a decision another agent would otherwise re-open, add it to `docs/DECISIONS.md`.

## Borrowing from Spectromorph

`../dsp-spectrogram` is the reference for the look, the live-app patterns, the manual pipeline and the gallery. `docs/reference/spectromorph.md` maps what was taken and where it came from. Copy what fits and rename it, but never change files in that repo from here.

## Git

Commit or push only when the user asks.
