# Engine plan: Kit (`drums`)

**Goal:** an analog-style drum machine engine: one drum per key (GM map), each with its own internal envelopes, plus the open-hat choke. Spec: `docs/instruments/drums.md`.

## Before this plan
- **One-shots:** drums ignore key-up, so the part's amp envelope must not cut them. Option A is presets with sustain 1 and a 2 s release (no API change). Option B is a way for an engine to say a voice is finished, so its slot is freed early: an `Instrument::finished(voice) -> bool` with a default `false`, polled by the part. Ask the user. B is cleaner for drum rolls with 16+ voices, but changes the engine API (a new decision, a BLUEPRINT update).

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
- If option B is chosen: `engine.rs` (the trait), `part.rs` (the poll), DECISIONS and BLUEPRINT.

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
