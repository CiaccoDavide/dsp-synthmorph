# Engine plan: Rip (`sync`)

**Goal:** a hard-sync engine for leads and basses: a master and a slave oscillator with band-limited resets, a sweep envelope on the slave, ring mod, a sub and a tone filter. Spec: `docs/instruments/sync.md`.

## Scope
- **The master:** saw or pulse phase at the note. Its wrap, found with its sub-sample position, drives the sync.
- **The slave:** Saw, Pulse or Triangle at note + Sync + sweep, clamped to 0.45 × the sample rate. At each master wrap it resets at the same sub-sample point.
- **Band-limited resets:** add two helpers to `dsp/blep.rs`, `blep_at(frac, jump)` and `blamp_at(frac, slope_change)`, that spread a jump or a slope change at a fractional sample position over the two samples around it. Use them for every sync reset, and the existing `dsp::blep` for the slave's own wraps. Two-sample corrections need a one-sample delay on the slave's output.
- **The sweep envelope:** attack–decay, started in `start`, scaled by Sweep × (1 − Vel → sweep + Vel → sweep × velocity). Ramp the slave's increment across each sample, never per call.
- **The mix:** slave, master, ring and a polyBLEP sub square, then a DC blocker, the `dsp::Svf` low-pass (Tone, 50 % key tracking, Resonance) and Drive into `dsp::soft_limit`.
- **14 macros,** as in the spec.

## Files
- `engines/sync.rs`, `dsp/blep.rs` (the two new helpers, with unit tests), `engines/mod.rs` (append `EngineKind::Sync`), `tests/sync.rs`.
- Presets (5), `SAMPLES` and the docs (`docs/instruments/README.md`, `docs/BLUEPRINT.md`, `README.md`, `scripts/manual_modules.py` and a manual section).

## Tests (write each before its code)
- Unit tests for `blep_at` and `blamp_at`: a reset at fractions 0.1, 0.5 and 0.9 of a sample gives the same alias level (within 3 dB) on a test tone, and a fraction of 0 matches `dsp::blep`.
- The spec's tests:
  - pitch with and without a fractional Sync;
  - the falling and the rising sweep;
  - antialiased sync for the saw (with a naive reset as the control) and the triangle;
  - no zipper on a sync ramp;
  - Sub, Ring and DC, Pulse width;
  - Legato not restarting the sweep;
  - bounded at the extremes.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Sync Lead, looked at.
- The 5 presets rendered, spectrograms looked at: the bright band sliding down the harmonic lines at each note, with no mirror lines (aliasing) on the lead's high notes. Listen to Sync Lead and Rip Bass.
- Clippy stays clean after the `blep.rs` change, and Analog's tests still pass (it uses the same file).

## Don't
- Don't oversample: the corrections are the point, and the test proves them.
- Don't add a filter envelope: the matrix (Env 1 → Tone) does it, and the sweep is the timbre.
- Don't change the existing `dsp::blep` functions' behaviour: only add to the file.
