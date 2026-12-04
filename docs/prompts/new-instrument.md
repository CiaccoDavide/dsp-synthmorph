# Prompt: add an instrument

Fill in the spec path, then paste into a Claude Code session in the repo root.

---

Add the instrument specified in `docs/instruments/<NAME>.md` as a new Synthmorph engine.

1. Read `CLAUDE.md`, `docs/BLUEPRINT.md` (the engines section) and the spec.
   - If the spec leaves something open that changes the sound or the controls, ask before building. Ranges, defaults and the macro list count as open.
2. Follow `.claude/skills/add-instrument-engine/SKILL.md` step by step.
   - Use `crates/synth-core/src/engines/sine.rs` as the minimal model, and `analog.rs` if it exists.
3. Build the tests the spec lists, plus the standard golden tests: pitch, level, release, no NaN or denormals, and `no_alloc`.
4. Make the 4–6 factory presets the spec asks for (or that suit it) with the `add-factory-preset` skill. Give each a demo sample on a phrase that suits it.
   - Add a phrase to `crates/plugin/src/demo.rs` if none fits.
   - Render each sample and look at the spectrograms.
5. Screenshot the Engine card with the new engine selected (`--card Engine`) and look at it.
6. Update `docs/BLUEPRINT.md` (the engine list) and the README features. Append decisions to `docs/DECISIONS.md`.

Report:
- the macros, with their ranges;
- the tests;
- the presets, with their sample paths;
- the screenshot;
- anything in the spec you could not do, or did differently, and why.
Don't commit unless asked.
