# Engine plan: Bow (`bowed`)

**Goal:** a bowed-string waveguide engine (violin to double bass) with a friction model, bow pressure, position and speed, a free ring after the bow lifts, and a wooden body. Spec: `docs/instruments/bowed.md`.

## Before this plan
- **Shared waveguide parts:** if Strand or Quill has already built a `dsp/string.rs` (delay line, Thiran all-pass, loss filter, T60 → loop gain), reuse it. Bow splits the loop in two at the bow point, so it may need a delay line that can be read at two taps; extend the shared module rather than copying it.

## Scope
- **Two delay segments per voice** (bridge side and nut side), sized together in `reset` for MIDI 24 at the current sample rate. Their lengths come from `ctx.note` and Position per render call, ramped, with the bridge side never under 2 samples.
- **The friction curve:** `(|Δv × s| + 0.75)^−4`, clamped to 1, with `s` from Pressure, evaluated per sample at the bow point.
- **The bow envelope:** per voice, Bow-in in `start`, Lift in `release`, Bite (velocity) as a 40 ms pressure and speed burst, and Rosin noise on the bow speed. When the bow speed reaches 0, the loop switches to the Ring T60.
- **The body:** 4 `dsp::Svf` band-pass peaks per voice, from a `const` table per size, mixed by Body amount. A Body change ramps the peaks' frequencies across the render call.
- **Output:** a DC blocker, `dsp::soft_limit`, and `dsp::flush` on every state.
- **Randomness:** one xorshift per engine, seeded in `reset`.
- **11 macros,** as in the spec.
- **New phrase `bowing`** (`demo.rs`), as described in the spec.

## Files
- `engines/bowed.rs` (and `dsp/string.rs` if it needs a two-tap read), `engines/mod.rs` (append `EngineKind::Bowed`), `tests/bowed.rs`.
- `demo.rs` (`bowing`, with its tempo in `demo::tempo`), presets (5, including their matrix routes), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - pitch for the violin and the bass (±3 cents);
  - the sawtooth-like harmonic slope;
  - the bow-position notch;
  - the centroid rising with Pressure;
  - the level rising with Speed;
  - the Bow-in time;
  - Lift and Ring;
  - the Cello and Violin bodies;
  - a click-free legato move;
  - stability across bodies, notes and extreme macros;
  - determinism.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Solo Violin, looked at.
- The 5 presets rendered, spectrograms looked at: a noisy start that locks into dense harmonic lines, a gentle slope of harmonics, and a free ring after the last note. Listen to Solo Violin, Cello and Pizz Bass.

## Don't
- Don't read `ctx.pressure` or `ctx.mod_wheel` for bow pressure or speed: presets route them through the matrix (D26).
- Don't add sympathetic strings or a mute (open questions).
- Don't stop the friction loop from reaching its raucous edge at maximum Pressure. Keep it bounded (the stability test), not tame.
