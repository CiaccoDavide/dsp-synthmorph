# Engine plan: Squelch (`acid`)

**Goal:** a one-oscillator acid bassline engine with a diode-style filter, accent and slide. Spec: `docs/instruments/acid.md`.

## Scope
- **Oscillator:** a polyBLEP saw (`dsp::blep::saw`), and the "square" as a waveshaped saw (asymmetric, sloped top).
- **Filter:** a diode-style four-pole low-pass built on `dsp::Ladder`, with a one-pole high-pass (about 100 Hz) in the feedback and unequal stage gains for the 18 dB/oct character. Resonance is clamped below self-oscillation. If `Ladder` can't take a feedback filter, add `dsp/diode.rs` rather than changing `Ladder`'s behaviour; Analog's tests must not move.
- **The decay-only filter envelope,** and the accent:
  - a level boost done inside the engine;
  - a short extra filter decay;
  - an engine-wide sweep accumulator charged by consecutive accents and decaying over about 1 s. It's engine-level state, reset in `reset`.
- **Slide:** D12 already guarantees that a Legato note moves the voice without calling `start`, so the filter envelope isn't retriggered. Pin that with a test.
- **Drive** through `dsp::soft_limit`.
- **New phrase `acid`** in `crates/plugin/src/demo.rs`, with its test (sorted, balanced, accents and overlapping slides present).
- **10 macros,** as in the spec.

## Files
- `engines/acid.rs` (+ `dsp/diode.rs` if needed), `engines/mod.rs` (append `EngineKind::Acid`), `tests/acid.rs`.
- `demo.rs` (the `acid` phrase and its tempo), presets (4) and `SAMPLES`.
- Docs as for every engine: the instruments README, BLUEPRINT, README Controls, manual `DESCRIPTIONS` and an engine section.

## Tests (write each before its code)
- The spec's tests: the asymmetric square's 2nd harmonic, the 18 dB/oct slope, bounded resonance, accent level and brightness, the rising accent sweep, no retrigger on a slide, and bounded drive.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Acid Line, looked at.
- The spectrograms of the 4 presets on the `acid` phrase show the accents (brighter columns) and the slides (continuous pitch lines). Listen to Acid Line: this sound is judged by ear.

## Don't
- Don't build a step sequencer here. That would be its own plan.
- Don't copy the 303's look or name in the UI or the presets.
