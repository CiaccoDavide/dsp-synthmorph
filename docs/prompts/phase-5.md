# Prompt: Phase 5: the reference engine "Analog"

Paste into a Claude Code session in the repo root.

---

Read `CLAUDE.md`, then `docs/BLUEPRINT.md` and `docs/DECISIONS.md`. Do `plans/phase-5-analog-engine.md` fully, following its scope, files and tests.

- Skills to use: add-instrument-engine, audio-thread-safety, add-factory-preset, docs-and-demos (in `.claude/skills/`).
- Write each behaviour's test before its code. Keep `no_alloc` passing after every DSP change.
- Look at every UI change in a demo-mode screenshot, and look at the spectrogram of every new sound.
- If the plan leaves a user-facing choice open, ask before deciding. Record decisions in `docs/DECISIONS.md`.
- Update `docs/BLUEPRINT.md` where the architecture changed.
- Don't commit unless asked.

Report back against the plan's **Acceptance** list, item by item. For each item give what was done, the test or screenshot that proves it, and anything left open.
