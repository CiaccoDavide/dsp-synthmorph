# Engine plan: Fern (`fern`)

**Goal:** an additive engine whose partials are computed from a fractal: a Weierstrass-style stack of copies of a seed spectrum (Fronds), or the exact harmonics of a cycle drawn by a fractal interpolation function (Leaf). Spec: `docs/instruments/fern.md`.

## Before this plan
- **Prism's partial bank:** if Prism is built, reuse its recursive sine bank (per-voice frequencies, levels, renormalisation, the skip above Nyquist). If it isn't, build the bank here in a form Prism can share later. Don't write two.

## Scope
- **Seeds:** 4 `const` polylines (Arch, Ramp, Zigzag, Steps), each up to 9 points on 0..1. A helper gives the polyline's closed-form Fourier transform at any real ω.
- **Fronds:** the seed's first 6 harmonics (complex) × Ratioⁿ × gⁿ, with Twist's sign per generation. g = 0.05 + 0.9 × Roughness. Merge partials within 0.1 cent. Apply the Zoom window over generation positions: a raised-cosine fade-in on (−1, 0) and fade-out on (Depth − 1, Depth).
- **Leaf:** F(ω) = A(ω) F(ω / N) + B(ω), with N = Branches, dⱼ = ±|d| (Twist blends the odd maps' sign from + to −) and the line pieces qⱼ through the seed's values at j / N. Iterate Depth levels, ending on the seed polyline's transform. Harmonic k's complex amplitude is F(k). Write it as a loop over levels, not recursion, with fixed-size scratch arrays: no allocation.
- **Recompute** only when Mode, Seed, Depth, Roughness, Ratio, Branches, Twist or Zoom moves by more than 1e-4 (per voice, since macros are modulated per voice). At most once per render call.
- **Unfurl:** a per-voice fractional depth that rises from 1 to Depth over Unfurl. The partial levels cross-fade between floor and ceil depth.
- **Playback:** up to 64 recursive sines per voice. Levels are ramped across the call, partials above 0.45 × the sample rate or under −96 dB are skipped, the level is normalised by the RMS of the partials, Tone is a per-partial one-pole response, and Width pans by generation or by odd and even harmonics.
- **New phrase `solo`** (shared with Life: whichever is built first adds it).
- **11 macros,** as in the spec.

## Files
- `engines/fern.rs` (+ `engines/fern_math.rs` for the seeds, the polyline transform and the Leaf recursion, with unit tests), `engines/mod.rs` (append `EngineKind::Fern`), `tests/fern.rs`.
- `demo.rs` (`solo`, if new), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- In `fern_math.rs` first:
  - the polyline transform matches a 65 536-point DFT of the polyline ±0.1 dB;
  - Leaf at Depth 1 equals the seed;
  - Leaf against the brute-force IFS table.
- Then the spec's tests:
  - pitch in both modes;
  - the Fronds families and generation levels;
  - the Leaf self-similar 3k / k level;
  - Roughness vs slope;
  - no aliasing at note 108;
  - the Zoom wrap and level continuity;
  - Unfurl;
  - no clicks on Depth and Roughness jumps;
  - the level across Depth and Roughness;
  - determinism.
- The standard ones, and `no_alloc` (with an LFO on Roughness so the recompute path runs on the audio thread).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Koch Organ, looked at.
- The 5 presets rendered, spectrograms looked at. Fiddlehead must show families appearing one by one, and Endless Frond a slow, endless upward drift of repeated patterns. Listen to Koch Organ and Bramble Lead.

## Don't
- Don't play Leaf from a wavetable: it aliases at high Roughness. The recursion gives the exact harmonics.
- Don't recompute the spectrum every sample, or on pitch changes.
- Don't add a drawable seed (an open question in the spec).
