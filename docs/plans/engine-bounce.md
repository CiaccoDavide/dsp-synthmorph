# Engine plan: Bounce (`bounce`)

**Goal:** an engine where each note drops up to 8 balls onto a tuned 6-mode surface. Impact times and speeds follow bouncing-ball physics (restitution, gravity, height), and every impact rings the surface. Spec: `docs/instruments/bounce.md`.

## Before this plan
- **Ending voices:** a bounce ends on its own, but the engine can't free its slot. This is the same question as Kit's one-shots (`docs/plans/engine-drums.md`). If Kit has already added `Instrument::finished`, implement it here: `true` once every ball rests and the resonators are below −96 dB. If not, don't add it here: presets use Sustain 1 and a Release that covers the bounce. Ask the user if unsure.

## Scope
- **Per-ball state** in `Vec`s sized `SLOTS × 8`: the next impact time (in samples, f64 or a split integer + fraction so long bounces don't drift), the speed of the next impact, its bounciness and height after Scatter, the pan, and a rolling flag with its rumble time.
- **Scheduling:** in `render`, for each ball, emit every impact that falls inside the call. Place the raised-cosine pulse at its fractional offset (a pulse can straddle two calls: keep its remaining samples in the ball's state). Then compute the next gap 2 e v / g with the current macro values. Switch to rolling under 2 ms or 1e-4 × v₀.
- **Surface:** `const` tables (6 ratios, levels and relative decays) for Wood, Glass, Metal and Skin. 6 two-pole resonators per voice, with coefficients updated per call from the note (ramped), Ring and Surface. Clamp modes above 0.45 × the sample rate to silent.
- **Pulse width:** from 4 ms to 0.1 ms by Hardness × (impact speed / v₀).
- **Catch** in `release`: mark every ball resting, with no roll.
- **Seeding:** each ball's scatter, delay and pan from (slot, note, ball).
- **Output:** per-ball pan into a stereo force, so the resonators run per channel (2 × 6 per voice). Then Tone and `soft_limit`.
- **12 macros,** as in the spec.
- **A test hook:** `pub(crate)` access to the scheduled impact times, for the timing checks without onset detection.

## Files
- `engines/bounce.rs` (+ `engines/bounce_surfaces.rs` for the tables), `engines/mod.rs` (append `EngineKind::Bounce`), `tests/bounce.rs`.
- Presets (5), `SAMPLES`, `hits` if not yet added (Hollow's phrase: a few spaced hits at low notes), and the docs.
- If `Instrument::finished` exists by then: implement it, and test that the slot frees after the bounce.

## Tests (write each before its code)
- The spec's tests:
  - the first impact on the note-on sample;
  - the impact times to ±1 ms;
  - geometric gaps;
  - speed in level and in brightness;
  - pitch on every surface;
  - the surface mode ratios;
  - coming to rest;
  - Catch, and Keep bouncing;
  - several balls without flams;
  - Gravity scaling;
  - the stability sweep with the impacts-per-call cap;
  - determinism.
- The standard ones, and `no_alloc` (8 balls, a chord, a release with Catch).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Marble Drop, looked at.
- The 5 presets rendered, spectrograms looked at. Ping Pong must show vertical impact lines closing up like a comb, and Steel Rain a dense shower that thins out. Listen to Ping Pong and Superball: the acceleration must feel physical.

## Don't
- Don't simulate the ball per sample: the impact times are closed-form.
- Don't change the engine API for voice ending in this plan (see "Before this plan").
- Don't add surface tilt (an open question in the spec).
