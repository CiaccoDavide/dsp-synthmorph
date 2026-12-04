# Phase 0: bootstrap (done)

The compiling skeleton. This file says how to verify it, and what "done" means for every later phase.

## What exists
- **synth-core:** voices and stealing, ADSR and kill fade, smoothers, sample-accurate events, 8 parts, the `Instrument` API and the `Sine` engine.
- **plugin:**
  - the parameter table (217 params) and presets (4 factory);
  - the MIDI phrases;
  - the full UI: header, spectrogram, Parts card, part cards and keyboard;
  - the CLAP/VST3 export and the standalone app.
- **live:** output device picker, MIDI in, computer keys, demo mode with screenshots.
- **demos:** README samples and the gallery.

## Verify
```sh
cargo test --workspace --release
cargo test -p synth-core --test no_alloc
cargo clippy --workspace --all-targets --release
cargo xtask bundle synthmorph --release
cargo run --release -p synthmorph_live -- --demo chords --preset "Wide Layer" --screenshot /tmp/s.png --after 3
cargo run --release -p synthmorph_demos
```
Open the screenshot. It should show the header, a spectrogram with chords on it, the Parts card with parts 1 and 2 active, and the part cards.

## Definition of done (every phase)
1. All the commands above pass, and clippy is clean.
2. New DSP has behavioural tests that measure the output (see `crates/synth-core/tests/voices.rs`), and `no_alloc` covers it.
3. New UI was looked at in a demo-mode screenshot, and the headless UI tests pass.
4. `ids.txt` was updated when params were added. Nothing was renamed.
5. `docs/BLUEPRINT.md` matches the code. New decisions are in `docs/DECISIONS.md`.
6. The report back lists what was done, what was tested and how, any screenshots taken, and any open questions.
