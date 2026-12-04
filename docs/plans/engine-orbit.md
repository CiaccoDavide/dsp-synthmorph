# Engine plan: Orbit (`orbit`)

**Goal:** an oscillator that is a chaotic attractor (Lorenz, Rössler, double scroll), time-scaled to the note and pulled toward periodicity by Order. Spec: `docs/instruments/orbit.md`.

## Scope
- **Per-voice state** (x, y, z), integrated with RK2 at the sample rate, with 2× oversampling above 2 kHz. The time step comes from the note and each system's measured natural period (a `const` per system, measured once by a test-only helper and checked by a test).
- **Chaos** maps to each system's main parameter range.
- **Order:** a coupling force toward a phasor at f0 × Speed (see the open question; choose the default with the user).
- **Output projections** (X, Y, Z, XY, XZ), a 10 Hz DC blocker, the Tone low-pass and Drive (`soft_limit`).
- **Bounds:** a soft clamp to each system's box, and a reset to a start point if the state ever goes non-finite or escapes. Count resets in test builds.
- **Note start:** a `const` start point per slot, plus a velocity-scaled kick.
- **8 macros,** as in the spec.

## Files
- `engines/orbit.rs`, `engines/mod.rs` (append `EngineKind::Orbit`), `tests/orbit.rs`.
- Presets (4), `SAMPLES`, `drone` if not yet added, and the docs.

## Tests (write each before its code)
- The spec's tests:
  - the locked pitch for every system;
  - Order vs spectral flatness;
  - the Rössler period-doubling sub-harmonic;
  - a 10 s corner sweep with no NaN and **zero resets**;
  - DC under −60 dBFS;
  - pitch the same at 44.1, 48 and 96 kHz;
  - determinism.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Strange Bass, looked at.
- The 4 presets rendered, spectrograms looked at. Period Doubling must show the sub-harmonic lines appearing as the note holds. Listen to Strange Bass and Butterfly Lead.

## Don't
- Don't integrate with explicit Euler: it drifts and blows up at high notes.
- Don't use f64 unless a test shows f32 can't hold the lock. If it's needed, use it per voice, not per sample in a hot loop.
