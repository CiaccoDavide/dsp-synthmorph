# Engine plan: Breath (`wind`)

**Goal:** a physical-model wind engine (flute, clarinet and pan pipe waveguides) with its own breath envelope, noise, a jet or reed nonlinearity and overblowing. Spec: `docs/instruments/wind.md`.

## Scope
- **Per-voice delay lines** (bore and jet), sized in `reset` for MIDI 24 at the current sample rate.
- **The breath envelope:** per voice, Blow-in in `start`, Blow-off in `release`, a velocity overshoot of 30 ms, Air noise scaled by the breath, and the Tongue burst.
- **Three models,** read from the Model macro in `start` only: a change while a note sounds applies from the next note (switching a waveguide mid-note would click).
  - **Flute:** bore with a reflection filter and a sign flip, jet delay at Jet ratio × bore, `x − x³`, Lip as the jet offset;
  - **Clarinet:** half-length bore, the reed table (`offset + slope × Δp`, clamped), Lip as the slope;
  - **Pan pipe:** the jet on a stopped bore.
- **Overblow:** the jet ratio for flute and pan pipe; a register vent (a leak at a third of the bore) for the clarinet.
- **Tuning:** each delay length minus its filters' phase delay at f0, with a Thiran all-pass for the fraction. Lengths follow `ctx.note` per render call, ramped (legato slurs and bends).
- **Output:** a DC blocker, `dsp::soft_limit`, and `dsp::flush` on every filter state.
- **9 macros,** as in the spec.
- **New phrase `breaths`** (`demo.rs`), as described in the spec.

## Files
- `engines/wind.rs`, `engines/mod.rs` (append `EngineKind::Wind`), `tests/wind.rs`.
- `demo.rs` (`breaths`, with its tempo in `demo::tempo`), presets (5, including their matrix routes), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - pitch for each model (±5 cents);
  - odd harmonics for the clarinet and pan pipe, even ones for the flute;
  - the breath threshold;
  - overblowing to the octave (flute) and the twelfth (clarinet);
  - the Blow-in and Blow-off times;
  - Air raising the noise floor;
  - a click-free legato move that lands in tune;
  - stability and DC across models, notes and extreme macros;
  - determinism.
- The standard ones, and `no_alloc` (the delay lines must not grow across `no_alloc`'s sample rates).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Concert Flute, looked at.
- The 5 presets rendered, spectrograms looked at: soft, noisy onsets that settle into harmonic lines, gliding slurs, and odd-only lines for the clarinet. Listen to Concert Flute, Low Clarinet and Shakuhachi Air.
- Every preset that routes Pressure → Breath still sounds with no aftertouch (its Breath macro alone is above the threshold): checked by rendering the demo phrase, which sends no pressure.

## Don't
- Don't read `ctx.pressure`, `ctx.mod_wheel` or `ctx.brightness`: expression goes through the matrix (D26).
- Don't add a "Breath" matrix source here. It is an open question, and it would be a change to the part's ids (append-only).
- Don't add a sax or brass bore in this plan.
