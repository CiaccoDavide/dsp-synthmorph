# Engine plan: Tine (`epiano`)

**Goal:** an electric piano with tine and reed models, velocity-driven bark and bell, and a damper. Spec: `docs/instruments/epiano.md`.

## Before this plan
- **The sustain pedal (CC 64)** is already handled by the part (D12): a pedal-held note gets `release` only when the pedal lifts. So the Damper acts on pedal-up, as on a real piano. Add a test for it: a note released under the pedal keeps ringing until pedal-up.

## Scope
- **Hammer:** a raised-cosine pulse whose width shrinks with velocity and Hardness.
- **4 two-pole modal resonators per voice,** from `const` mode tables for Tine and Reed. The bell mode's ratio falls up the keyboard, and decays are scaled by key, by Decay and, after `release`, by Damper.
- **Pickup:** an asymmetric nonlinearity whose drive grows with amplitude (Bark) and whose offset is Pickup. Then the Tone low-pass and `soft_limit`.
- **Coefficients** are recomputed per render call from `ctx.note` (bend works) and ramped.
- **Tremolo:** none in the engine. The presets route the part's LFO 1 (Global) to Pan or Level.
- **9 macros,** as in the spec.

## Files
- `engines/epiano.rs`, `engines/mod.rs` (append `EngineKind::Epiano`), `tests/epiano.rs`.
- Presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests: the velocity → centroid change, bark harmonics growing with velocity, the bell fading faster than the fundamental, faster decay up the keyboard, the damper time, Tine vs Reed spectra, and stability at every macro's ends.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Suitcase, looked at.
- The 5 presets rendered, spectrograms looked at. Bell Keys and Barking Tines on the `dynamics` phrase must show clearly different soft and hard chords. Listen to them: an electric piano is judged by ear.

## Don't
- Don't use samples. The model must stay small and allocation-free.
