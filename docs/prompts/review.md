# Prompt: review

Paste into a fresh Claude Code session (a reviewer that did not write the code).

---

Review the changes since `<COMMIT OR BRANCH>` in this repo against `CLAUDE.md` and `docs/BLUEPRINT.md`. Look for:

1. **The audio thread:**
   - any allocation, lock, log, syscall or unbounded loop reachable from `Synth::process`, `Part::*`, `Instrument::{start, release, render}`, `Engine::process` or the plugin's `process`;
   - `Vec::push` beyond its capacity, `format!`, `Box`, `Arc::new`, `println!`, `Mutex`;
   - whether `no_alloc` covers the new code.
2. **Ids:**
   - any renamed or reordered parameter id, `EngineKind` variant, `EngineInfo::id` or `MacroSpec::id`;
   - whether `ids.txt` was updated for new params.
3. **Tests:** does each behaviour change have a test that measures the output? Are the tolerances meaningful, neither so loose that they never fail nor so tight that they flake?
4. **DSP correctness:**
   - aliasing above Nyquist;
   - DC offset;
   - NaN or inf at extreme settings;
   - denormals in tails;
   - discontinuities on parameter changes (unsmoothed);
   - behaviour at 44.1, 48 and 96 kHz;
   - blocks of 1 sample and of `max_block`.
5. **UI:** every param has one home; the cards fit; the text is plain and short; demo-mode screenshots were looked at.
6. **Presets:** old preset JSON still loads, and new factory presets have samples.

Run `cargo test --workspace --release`, `cargo test -p synth-core --test no_alloc` and `cargo clippy --workspace --all-targets --release`.

Report the findings ranked by severity, each with file:line and a concrete failure scenario. Don't fix anything unless asked.
