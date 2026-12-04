# Engine plan: Kit (`drums`)

**Goal:** an analog-style drum machine engine: one drum per key (GM map), each with its own internal envelopes, plus the open-hat choke. Spec: `docs/instruments/drums.md`.

## Before this plan
- **One-shots (D34):** drums ignore key-up. This engine implements the `Instrument::finished(voice) -> bool` hook if no earlier engine has: a default `false` on the trait, checked by `Part::render_chunk` next to `env.is_idle()`. Kit returns `true` once a voice's drum is below −90 dB. Test that a finished voice whose key is still held leaves no stale key in the allocator (a later note-off does nothing). Update BLUEPRINT's engine API.

## Scope
- **The key → drum map,** chosen once in `start` from the rounded note. Pitch bend shifts the tuned drums only.
- **Kick:** a sine, an exponential pitch drop, a click, and drive.
- **Snare and toms:** two sines with drops, plus band-passed noise (snare).
- **Hats and cymbal:** six squares at the classic non-harmonic ratios, through band-pass and high-pass, polyBLEP to keep them alias-free.
- **Clap:** three bursts plus a tail.
- **Cowbell:** two squares and a band-pass.
- **Choke:** a closed hat's `start` sets every sounding open hat to a 20 ms decay. Engine-wide state, no allocation.
- **New phrase `beat`:** 2 bars at 110 BPM on the GM keys, with accents and a choke.
- **16 macros,** as in the spec: the first engine to use all 16, so check the UI.

## Files
- `engines/drums.rs`, `engines/mod.rs` (append `EngineKind::Drums`), `tests/drums.rs`.
- `demo.rs` (`beat`), presets (4), `SAMPLES` and the docs.
- `engine.rs` (the `finished` trait method) and `part.rs` (the check), if this is the first engine to use D34; BLUEPRINT.

## Tests (write each before its code)
- The spec's tests:
  - the key map's centroids;
  - kick pitch settling and its drop;
  - kick decay;
  - alias-free hats;
  - the choke within 30 ms;
  - the clap's three peaks;
  - velocity → tone;
  - pitch bend on tuned drums;
  - key-up not shortening a hit.
- The standard ones, and `no_alloc` with a fast roll on every key.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with House Kit, looked at. The 16 knobs must fit, and the layout tests in `ui/layout.rs` (with `WIDE_TEST_ENGINE`) already cover a 16-macro engine.
- The 4 presets rendered on `beat`, spectrograms looked at: the kick's pitch sweeps, the hats are high and clean, and the open hat is cut where the closed hat hits.

## Don't
- Don't use samples.
- Don't add per-drum level macros: there's no room. Velocity does it.
