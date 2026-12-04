# Engine plan: Life (`life`)

**Goal:** an additive engine where a 1-D cellular automaton (a Wolfram rule over up to 32 cells) switches partials on and off, one generation per step, so the spectrogram draws the automaton. Spec: `docs/instruments/life.md`.

## Before this plan
- **Prism's partial bank:** if Prism (or Fern) is built, reuse its recursive sine bank. If not, build it here in a form they can share. Don't write two.

## Scope
- **The automaton** in its own module, pure and unit-tested: `step(row: u32, rule: u8, cells: u32, edges) -> u32` with bit operations, and no allocation. The seeds are Single, Key (a hash of the note and the velocity in 8 steps) and Random (xorshift). Mutation is seeded from the slot and note. Revive keeps a ring of the last 8 rows (`[u32; 8]` per voice).
- **Per-voice state** in `Vec`s sized `SLOTS`: the row, the step clock (samples to the next step, fractional), the history ring, the seeds, and per-cell level, ramp phase and oscillator state (`SLOTS × 32`).
- **Levels:** target 0 or 1 × Tilt. Rise over Fade and fall over Trail as raised-cosine ramps, evaluated per sample, or per 4 samples with linear interpolation if the profiler says so.
- **Layouts:** Harmonic, Odd and Ladder (note + i × Spacing st). Frequencies are recomputed per render call and ramped. Partials above 0.45 × the sample rate are skipped.
- **Steps inside a call:** a step can fall mid-call. Split the call at the exact sample.
- **Output:** 1 / √(live + 1) gain, smoothed over 20 ms. Width by cell parity. Then `soft_limit`.
- **New phrase `solo`** (shared with Fern: whichever is built first adds it).
- **13 macros,** as in the spec.
- **A test hook:** `pub(crate)` access to a voice's row, and a test-only seed that sets an exact row.

## Files
- `engines/life.rs`, `engines/life_rule.rs` (the automaton, with unit tests), `engines/mod.rs` (append `EngineKind::Life`), `tests/life.rs`.
- `demo.rs` (`solo`, if new), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- In `life_rule.rs` first:
  - Rule 90 against Pascal's triangle mod 2;
  - Rule 30's centre column against A051023 (the 16 values as a `const` in the test);
  - Rule 184 conserves live cells;
  - Rule 204 is the identity;
  - Walls vs Ring at the edges;
  - Revive's loop detection.
- Then the spec's tests:
  - the pattern read back from the audio;
  - pitch;
  - step timing with no drift;
  - seeding by note and velocity;
  - no clicks at Rate 50 Hz;
  - Revive On and Off;
  - the level of a full vs a single-cell row;
  - no aliasing;
  - determinism.
- The standard ones, and `no_alloc` (Mutation on, Revive firing, a step mid-call).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Sierpinski, looked at: 13 knobs must fit.
- The 5 presets rendered, spectrograms looked at. Sierpinski on `solo` must show a recognisable Sierpinski triangle. Listen to Rule 30 Organ and Glider Bass.

## Don't
- Don't use a 2-D automaton (Conway's Game of Life): the row maps onto the frequency axis, so it must be 1-D.
- Don't sync the rate to a tempo: the engine has none.
- Don't share one automaton between voices (an open question in the spec).
