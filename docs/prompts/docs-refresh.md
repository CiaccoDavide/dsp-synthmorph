# Prompt: refresh docs and demos

Paste into a Claude Code session in the repo root.

---

Bring the docs in line with the code. Use the `docs-and-demos` skill.

1. `docs/BLUEPRINT.md`: check every claim against the code: the module names, the trait signatures, the parameter counts and the invariant table with its test names. Fix whichever side is wrong; ask if it's the code.
2. `README.md`: features, controls tables (compare against `specs()` and each engine's `EngineInfo`), the Listen table (one row per README sample in `crates/demos/src/main.rs::SAMPLES`), and the screenshot.
3. Regenerate the samples (`cargo run --release -p synthmorph_demos`) and the gallery (`-- --gallery`). Put the new spectrograms in one contact sheet with `montage` (the output path goes last), look at it, and flag any preset that sounds broken (silence, clipping, a stuck note).
4. Retake the README screenshot in demo mode and look at it.
5. If the manual exists, rebuild it (`scripts/build-manual.sh`) and open the PDF.

Report what changed. Don't commit unless asked.
