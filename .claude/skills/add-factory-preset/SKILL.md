---
name: add-factory-preset
description: Add a factory preset to Synthmorph with its demo sample, and check it by ear or eye. Use when an engine or feature needs presets, or for the release.
---

# Add a factory preset

## Steps
1. **Build it** in `crates/plugin/src/presets.rs`, in `factory()`, with the builder:
   ```rust
   Preset::init("Glass Keys")
       .engine(0, EngineKind::Sine)            // resets part 1's macros to the engine defaults
       .macro_value(0, "tone", 0.6)            // engine-local macro id, in engine units
       .part(0, Pp::Attack, 0.002)
       .part(0, Pp::Release, 0.8)
       .part(1, Pp::On, 1.0)                   // layers: switch on more parts
   ```
   - Names are short and evocative, two words at most. They must be unique: a test checks.
   - The test `factory_presets_are_valid_and_distinct` must pass.
2. **Add a demo sample.**
   - Add a `Sample { stem, preset, phrase }` row in `crates/demos/src/main.rs::SAMPLES`.
   - Pick a phrase that shows it off (`chords`, `bass`, `lead`, `arp`). Add a phrase in `crates/plugin/src/demo.rs` if none fits, and keep it under 9 s.
3. **Render it:** `cargo run --release -p synthmorph_demos`. `check_coverage` fails if a preset has no sample.
4. **Check it.** Put the new spectrograms in one contact sheet and look at it:
   ```sh
   montage docs/media/<stem>.png docs/media/<other>.png -tile 1x -geometry +0+4 -background '#111' /tmp/sheet.png   # output path LAST
   ```
   Look for silence, clipping (a flat, saturated top), stuck notes (energy that never decays after the phrase) and clicks (vertical lines). Listen to the MP3 too if you can.
5. **Showcase row:** add `(name, Role, piece, transpose)` to its engine's block in `crates/plugin/src/showcase/table/gN.rs`. Pick the role for what the preset is good for, and a piece no other preset of the engine plays. Then check it with `cargo run --release -p synthmorph_demos -- --showcase /tmp/s "<name>"`, which must report no failure, and look at the PNG. `every_factory_preset_has_a_showcase_entry` fails without the row.
6. **Optional:** regenerate the gallery with `-- --gallery`, and check the preset in the live app: `--demo <phrase> --preset "<name>" --screenshot ...`.
7. **Docs:** add a README Listen row when phase 7's README exists.
