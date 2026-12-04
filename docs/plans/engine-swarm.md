# Engine plan: Swarm (`swarm`)

**Goal:** an engine where each note is a flock of up to 12 oscillators moving in pitch and pan under boids rules: scatter, cohesion, separation, alignment, gravity to the note and energy. Spec: `docs/instruments/swarm.md`.

## Scope
- **Per-voice bird state** (offset, velocity, pan, pan velocity, phase, noise seed) in `Vec`s sized `SLOTS × 12` in `reset`.
- **The flock update** once per render call (dt = the call's length). The O(n²) neighbour loop is capped at 12 birds. Bird speeds are clamped to Speed max, with damping.
- **Oscillators:** polyBLEP saw or triangle, or a sine. Pitch and pan are ramped across the call. The output is scaled by 1/√birds, with a one-pole Tone low-pass and `soft_limit`.
- **Seeding:** from the slot and note, so renders are deterministic.
- **New phrase `drone`** (shared with Hollow and Orbit: whichever is built first adds it).
- **11 macros,** as in the spec.
- **A test hook:** `#[cfg(test)]` or `pub(crate)` access to the bird offsets, for the state checks. Keep it out of the public API.

## Files
- `engines/swarm.rs`, `engines/mod.rs` (append `EngineKind::Swarm`), `tests/swarm.rs` (and unit tests inside `swarm.rs` for the state checks).
- `demo.rs` (`drone`, if new), presets (4), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - convergence to the note within 2 s;
  - the scattered start;
  - separation spread;
  - energy at 0 and at 1;
  - the speed cap;
  - stereo width at 0 and at 1;
  - determinism;
  - stability at every macro's ends.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Murmuration, looked at.
- Spectrograms of the 4 presets: Murmuration must show a wide cloud folding onto the chord's notes. Listen to Murmuration and Starling Drone: whether the motion is "organic, not an LFO" is a judgement by ear.

## Don't
- Don't make flocks of different notes interact (an open question in the spec).
