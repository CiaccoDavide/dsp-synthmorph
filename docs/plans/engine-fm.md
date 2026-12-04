# Engine plan: Opal (`fm`)

**Goal:** a four-operator FM engine for electric pianos, bells, mallets and basses. Spec: `docs/instruments/fm.md`.

## Scope
- **Four sine operators,** phase-modulated, with phases in cycles wrapped every sample, and the 8 algorithms of the spec. Store the algorithms as a `const` table of modulation edges and carrier flags, not as 8 code paths.
- **Op 4 self-feedback,** averaged over its last two outputs.
- **One shared modulator envelope** (`crate::envelope::Envelope`, attack 0): started in `start`, released in `release`, scaling the levels of every operator that modulates in the current algorithm.
- **Velocity → brightness and key scaling** are applied to the modulator levels at control rate. Levels and feedback ramp across each render call.
- **The ratio choice list** (18 values) as a `MacroScale::Choice`.
- **15 macros,** exactly as in the spec.

## Files
- `crates/synth-core/src/engines/fm.rs`, plus `engines/mod.rs` (append `EngineKind::Fm`, and add it to `ALL`, `info()` and `EngineBank`).
- `crates/synth-core/tests/fm.rs`.
- `crates/plugin/src/presets.rs` and `crates/demos/src/main.rs` (`SAMPLES`): 5 presets.
- Docs: `docs/instruments/README.md` (status), `docs/BLUEPRINT.md` (engine list), `README.md` (features and the Controls row for Opal's knobs), and `scripts/manual_modules.py` (`DESCRIPTIONS`) plus a manual section with an empty `<!-- BEGIN:engine:fm -->` block.

## Tests (write each before its code)
- Every test in the spec's "Tests that prove it works": the sidebands against Bessel J1/J2, bounded feedback, the falling centroid, 8 distinct algorithms, aliasing at note 96, and clean repeats.
- The standard ones: pitch, level (−12 to 0 dBFS), release, no NaN at every macro's ends, no denormal slowdown, and `no_alloc` (automatic through `EngineKind::ALL`).

## Acceptance
- The phase 0 definition of done.
- A demo-mode screenshot of the Engine card with Glass EP (`--card Engine`), looked at. With 15 macros it wraps to three rows of 6; check it fits.
- The 5 presets rendered, with their spectrograms looked at, and the gallery regenerated.
- The perf table gains an Opal row.

## Don't
- Don't add per-carrier envelopes (open question in the spec); the part's ADSR shapes the carriers.
- Don't use true frequency modulation (phase increments): it detunes with the index.
