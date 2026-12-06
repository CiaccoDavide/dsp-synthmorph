---
name: add-instrument-engine
description: Add a new Synthmorph instrument engine (a synth-core Instrument with its macros, tests, presets and demos). Use when building an instrument from a docs/instruments spec or adding any EngineKind.
---

# Add an instrument engine

The minimal model is `crates/synth-core/src/engines/sine.rs`; the full reference is `engines/analog.rs` (per-voice state in a `Voice` struct, its own filter envelope, macros ramped across each call through a `Ramp`) with its tests in `tests/analog.rs`. Reuse the building blocks in `crates/synth-core/src/dsp/` (polyBLEP oscillators, the SVF and ladder filters, `flush`, `soft_limit`) before writing new ones. The API is in `crates/synth-core/src/engine.rs`, and the rules are in `docs/BLUEPRINT.md` and `docs/DECISIONS.md` (D3–D6).

## Steps

1. **Read the spec** (`docs/instruments/<id>.md`). List its macros: id, name, range, default, unit and scale. At most 16. Leave out anything the part already does: amp ADSR, velocity → loudness, level, pan and bend. Ask about anything that is unclear.
2. **Write the module:** `crates/synth-core/src/engines/<id>.rs`.
   - A `pub static INFO: EngineInfo` with a stable `id`, a short `name` (it fits a chip), a one-line `blurb` and `macros: &[MacroSpec::new(..).with_blurb("…")]`. Every macro needs a blurb: it is the knob's tooltip (`every_knob_has_a_tooltip`).
   - A struct holding **per-voice state in `Vec`s sized `SLOTS` in `reset`**. `reset` may allocate. Nothing else may.
   - `start(voice, ctx)` resets that voice's state.
   - `render(voice, ctx, l, r)` **writes** (doesn't add) one voice before the amp envelope. Map macros with `INFO.macros[i].map(ctx.macros[i])`. It must handle any length from 1 to `max_block`.
   - `ctx.macros` (a `[f32; MACROS]`, by value) already holds the matrix's modulation, and `ctx.note` the Pitch modulation. They can move every call (32 samples), so ramp any timbre control across the call. Don't read controllers (`mod_wheel`, `pressure`, `brightness`) for timbre: the player routes them in the matrix (D26).
   - `release(voice)` is only needed if the engine reacts to key-up.
   - Keep the output around ±1 peak for one voice at full velocity, like the Sine.
3. **Register it** in `crates/synth-core/src/engines/mod.rs`:
   - Append the `EngineKind` variant, and add it to `ALL` and `info()`.
   - Add a field in `EngineBank`, initialized in `new` (via `Default`), with an arm in `get`.
   - **Append only:** the variant index is a stored parameter value.
4. **Write the tests** in `crates/synth-core/tests/<id>.rs`, using `tests/common` (`render`, `on`, `off`, `peak_hz`, `rms`, `db`, `max_step`):
   - **pitch:** note 69 → 440 Hz ±1 cent (or the spec's tuning);
   - **level:** one note at velocity 1 peaks between −12 and 0 dBFS;
   - **release:** silence (below −80 dB) after the release time plus 50 ms;
   - **no NaN or inf** at the extremes of every macro (set each to 0 and to 1);
   - **no denormal slowdown:** render 5 s of silence after a note and check it finishes quickly, or flush tiny values in the engine;
   - **the spec's own checks** (spectral content, aliasing, decay times…);
   - `tests/no_alloc.rs` already loops over `EngineKind::ALL`. Run it: `cargo test -p synth-core --test no_alloc`.
5. **Check the plugin side.**
   - The engine choice list comes from `EngineKind::ALL` automatically, and so do the macro labels. Run `cargo test -p synthmorph`: the specs, presets and UI tests must all pass. The engine range grows, and hosts store plain values, so that's fine.
   - Take a demo-mode screenshot of the Engine card with a preset using it (`run-and-screenshot` skill, `--card Engine`) and look at it. More than 8 macros wrap to a second row.
6. **Presets and demos:** 4–6 factory presets (`add-factory-preset` skill), each with a README sample in `crates/demos/src/main.rs::SAMPLES`. Render them and look at the spectrograms.
7. **Skin:** add the engine's `Skin` in `crates/plugin/src/ui/skins.rs` (D53). A classic design recalls the original's colours, materials and knob caps, with no names, logos or copied panels; a new idea gets a fictional look and a `Live` backdrop fed by `Instrument::scope` (D54): implement `scope`, add a painter to `ui/live.rs` (or reuse one), and add the engine to `LIVE` in `crates/synth-core/tests/scope.rs`. Take two shots at different `--after` times to see it move. Screenshot the Engine card and look at it: labels readable, the part-colour dot and edge visible.
8. **Docs:** set the engine row in `docs/instruments/README.md` to done and add it to its **Manual backlog**, add the engine list in `docs/BLUEPRINT.md`, and update the README and CHANGELOG. Append any decision to `docs/DECISIONS.md`. **No manual pages** (D53): only the presets' one-line `DESCRIPTIONS` in `scripts/manual_modules.py`.
9. **Final checks, each run once:**
   - While you work, run only the engine's own tests (`cargo test --release -p synth-core --test <id>`) and the crate you touched (`-p synthmorph --lib demo`). They take seconds.
   - At the end, run `scripts/test-engine.sh <id> <scratchpad>/te` **once, in the background** (`run_in_background`), and wait for the notification. It checks the diff against HEAD:
     - **Only the engine's own files and the usual ones changed** (its module and test, `engines/mod.rs`, presets, skins, live, demos, docs): it runs the engine's tests, the tests that loop over every engine (synth-core's lib, `scope`, `modulation`), the plugin, live and demos crates, and both no_alloc tests. A new engine can't change what another engine's own tests measure, so skipping them is safe.
     - **Anything shared changed** (`part.rs`, `engine.rs`, `dsp/`, another engine…): it runs the full workspace suite instead.
     - It runs every step even after a failure (`--no-fail-fast`), prints a summary and the failing tests, and leaves one log per step. Read the summary; never start a second run just to read the result another way.
   - Never keep `cargo test` flags in a shell variable: zsh doesn't split `$T`, so `--test a --test b` arrives as one test-name filter and every binary passes with 0 tests run. Use an array (`"${args[@]}"`) or the script.
   - The no_alloc tests abort without printing a `test result`; the script reads their exit codes.
   - `cargo clippy --workspace --all-targets --release` must be clean (the `block` future-incompat warning is the only exception).

## Pitfalls
- Phase must be in cycles, wrapped with `ph -= ph.floor()`. Don't accumulate radians in f32 for long notes.
- Anything with feedback (filters, FM) must stay finite at maximum settings. Test it.
- The demos normalize their level, so they hide clipping: `every_factory_preset_stays_below_0_dbfs_on_every_phrase` catches it. Lower a chord preset's part Level rather than the engine's output.
- Don't size anything from `ctx.sample_rate` inside `render`. Size it in `reset`.
- A voice slot is reused for unrelated notes. `start` must clear everything that matters.
