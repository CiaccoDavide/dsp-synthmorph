# Instruments

Each Synthmorph instrument is an **engine**: a module in `crates/synth-core/src/engines/` that implements `Instrument` and names up to 16 macro controls. The engine API and its rules are in `docs/BLUEPRINT.md`. The reasons behind them are in `docs/DECISIONS.md` (D3–D6).

## How to add one

1. Copy `TEMPLATE.md` to `<name>.md` here (for example `fm.md`, `piano.md`, `drums.md`) and fill it in. Be as specific as you can about the sound and the controls. "Unknown" is a fine answer: the agent will ask.
2. Start a Claude Code session in the repo and paste `docs/prompts/new-instrument.md`, with the spec path filled in.
3. The agent builds the engine, its tests, 4–6 presets with demo samples and a screenshot, then reports back.

## The engines

| Engine | Spec | Status |
|---|---|---|
| Sine | (placeholder, no spec) | in the skeleton |
| Analog | `docs/plans/phase-5-analog-engine.md` | planned (phase 5) |

Add a row for each new spec.
