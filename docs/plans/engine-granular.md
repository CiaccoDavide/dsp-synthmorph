# Engine plan: Grain (`granular`)

**Goal:** a granular engine that reads pitched, windowed grains from 8 built-in procedural sources, with size, density, position, scan, spray, jitter and window shape. Spec: `docs/instruments/granular.md`.

## Before this plan
- **Shared tables:** the sources (about 2 MB) are built once per process in a `static OnceLock` on the first `reset`, and each instance keeps a `&'static` to them. No engine does this yet. Confirm with the user, then add a decision to `docs/DECISIONS.md` ("engines may share read-only tables built in `reset` through a `OnceLock`"). The audio thread only reads the reference: no lock, no allocation.

## Scope
- **Source tables** in `engines/granular_tables.rs`: 8 sources, 2^15 frames at a fixed 48 kHz table rate, base pitch C2, each with 7 octave mip levels built by additive synthesis with a partial limit per level (Air: noise filtered per level). A build cost under 0.5 s in release.
- **Per-voice scheduler** (sample countdown, Density and Scatter) and **up to 24 grains per voice**, in Vecs sized `SLOTS × 24` in `reset`. A full grain list skips the new grain.
- **Grain reading:** linear interpolation, mip level from the read rate, direction (Reverse), an octave choice (Octaves), Jitter in cents, a pan per grain (Spread, equal-power).
- **Windows:** 5 shapes as `const` 256-point tables, read with linear interpolation.
- **Phase alignment:** a running phase per voice at the note's frequency; a grain's start is nudged by less than one base period to match it.
- **Normalisation** by the expected overlap (capped at 24) and the window's mean, then `dsp::soft_limit`.
- **Pitch** follows `ctx.note`: grain rates are recomputed each render call and ramped across it.
- **A xorshift per voice,** seeded from the slot and the note in `start`.
- **12 macros,** as in the spec.

## Files
- `engines/granular.rs`, `engines/granular_tables.rs`, `engines/mod.rs` (append `EngineKind::Granular`), `tests/granular.rs`.
- Presets (5), `SAMPLES` and the docs: `docs/instruments/README.md` (a row and status), `docs/BLUEPRINT.md` (engine list), `README.md`, and `scripts/manual_modules.py` (`DESCRIPTIONS`) with a `<!-- BEGIN:engine:granular -->` block.
- `demo.rs` gains `drone` if Swarm, Hollow or Orbit hasn't added it yet (two notes a fifth apart, 6 s each).
- `docs/DECISIONS.md`: the shared-tables decision.

## Tests (write each before its code)
- The spec's tests:
  - pitch at notes 45, 69 and 93 (±2 cents);
  - phase alignment (RMS steady within 1 dB);
  - density onsets and scatter spread;
  - Position on Morph (2nd harmonic);
  - Spray correlation and Jitter spread;
  - clicks on every window at 5 ms;
  - level across density and size (within 6 dB);
  - the 24-grain cap;
  - aliasing at note 96;
  - bit-identical repeats;
  - table sanity (finite, peak, no DC).
- The standard ones: level (−12 to 0 dBFS), release, no NaN at every macro's ends, no denormal slowdown, and `no_alloc` (through `EngineKind::ALL`). The first `reset` builds the tables; `no_alloc` measures only after `reset`, so it holds.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Glass Cloud (`--card Engine`), looked at.
- The 5 presets rendered, spectrograms looked at: Glass Cloud and Morph Pad show clean harmonic lines, Bell Dust and Air Texture show scattered specks. Listen to Glass Cloud: a held chord must not phase or flutter.
- The perf table gains a Grain row at default and at maximum density.

## Don't
- Don't load audio files or add a sample source (an open question).
- Don't sync grains to a tempo: there's no clock in the engine.
- Don't give each part its own copy of the tables.
