# Kickoff prompt

Paste this into a new Claude Code session started in the repo root (`cd synthmorph && claude`).

---

You are building Synthmorph, a multi-timbral, multi-engine software synthesizer in Rust (CLAP/VST3 via nih-plug, egui UI, a cpal live app). The skeleton already compiles and plays.

1. Read `CLAUDE.md`, then `docs/BLUEPRINT.md` and `docs/DECISIONS.md`.
2. Verify phase 0 by following `docs/plans/phase-0-bootstrap.md`.
   - Run every command it lists.
   - Open the demo-mode screenshot and look at it.
   - Report anything that fails before changing code.
3. Then do `docs/plans/phase-1-voice-layer.md`.

How to work:
- **Tests first.** For each DSP behaviour, write a test that measures the output (pitch by FFT, levels in dB, sample steps, exact timing), and make it fail, then pass. Use the helpers in `crates/synth-core/tests/common/`.
- **Keep the audio thread clean.** `cargo test -p synth-core --test no_alloc` after every DSP change. Use the `audio-thread-safety` skill when unsure.
- **Look at what you build.** Take demo-mode screenshots for UI changes (`run-and-screenshot` skill). For sound changes, render a demo or a gallery clip and look at the spectrogram (`docs-and-demos` skill).
- **Append-only ids.** Use the `add-parameter` skill for any new parameter.
- **Stop and ask** when the plan leaves a design choice open that changes the user-facing behaviour or the preset format. Record the answer in `docs/DECISIONS.md`.
- Don't commit unless asked.

When the phase is done, report:
- what was built;
- the test names that prove it;
- the screenshots you looked at;
- anything left open.
Then stop and wait for the next phase.
