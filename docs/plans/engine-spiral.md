# Engine plan: Spiral (`spiral`)

**Goal:** an additive engine whose up to 32 partials sit on a number series (Harmonic, Prime, Fibonacci, Golden, Root), with a morph between two series, an octave fold, tilt, per-partial decay, shimmer and spread. Spec: `docs/instruments/spiral.md`.

## Before this plan
- **The oscillator bank:** Prism already plans a recursive sine bank (a rotation pair per partial, renormalised per call, skip above Nyquist and under −96 dB). If Prism is built, move its bank into `dsp/partials.rs` and use it from both. If not, build the bank in `dsp/partials.rs` here, so Prism and Glyph can reuse it. Either way, one bank, not two.

## Scope
- **Series tables:** five `const [f32; 32]` arrays (Harmonic, Prime, Fibonacci, Golden, Root), with a unit test that checks them against their definitions (primes, F(k+1), `φ^((k−1)/2)`, `√k`).
- **Per render call** (32 samples), for each partial: the ratio (log-interpolated between Series A and B by Morph, then folded), the frequency (with the shimmer offset per channel), the level (tilt × spread × its decay envelope), ramped across the call.
- **Per-partial decay:** a multiplier per call from `T60_k = Decay × r_k^(−decay tilt)`. The state is in `Vec`s sized `SLOTS × 32` in `reset`.
- **Seeded phases and shimmer offsets** from the slot, the note and the partial number.
- **Output:** normalised by `1/√(Σ a_k²)`, then `soft_limit`.
- **10 macros,** as in the spec.

## Files
- `dsp/partials.rs` (the shared bank, see above), `engines/spiral.rs`, `engines/mod.rs` (append `EngineKind::Spiral`), `tests/spiral.rs`.
- `demo.rs` (`hits` and `drone`, if no engine has added them yet), presets (5), `SAMPLES` and the docs.
- `tests/perf.rs`: a Spiral row at 16 voices × 32 partials.

## Tests (write each before its code)
- The spec's tests:
  - pitch for every series;
  - the series positions;
  - the morph midpoint;
  - fold into one octave;
  - the tilt slope;
  - decay and decay tilt;
  - no aliasing at note 100;
  - no step on a Morph jump;
  - shimmer and spread;
  - determinism;
  - stability for every pair of series at every macro's ends.
- A unit test for the series tables.
- The standard ones, and `no_alloc`.
- **Perf:** 16 voices × 32 partials at least 3× faster than real time (in the ignored perf test).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Series Morph, looked at.
- The 5 presets rendered, spectrograms looked at: Series Morph must show the partial lines bending from even spacing into the golden pattern and back. Listen to Prime Bells and Golden Gong next to each other: they must sound like two different families of bells.

## Don't
- Don't add an undertone mode or a 0–4 morph knob (open questions in the spec).
- Don't compute the series at run time on the audio thread: they are `const` tables.
