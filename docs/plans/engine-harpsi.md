# Engine plan: Quill (`harpsi`)

**Goal:** a harpsichord engine: up to three plucked-string waveguides per key (8′, 8′, 4′), with lute and buff stops, staggered jacks, a soundboard and the jack thump on key-up. Spec: `docs/instruments/harpsi.md`.

## Before this plan
- **Strand (`pluck`) is a close relative.** If Strand is built first, move its waveguide (delay line, Thiran all-pass, loss filter, T60 → loop gain) into a shared `dsp/string.rs` and reuse it here. If Quill comes first, build that module here and let Strand reuse it. Don't copy the loop into two engines.
- **Velocity:** a harpsichord ignores velocity, but the part doesn't let it (the same question as Drawbar). Ask the user whether a flat velocity curve should be added to the part first. Without it, presets use the Soft curve.

## Scope
- **Three waveguide strings per voice** (8′ I, 8′ II, 4′), with delay lines sized in `reset` for MIDI 24 at the current sample rate. The Registers choice picks which ones run; unused strings are not rendered.
- **Exact tuning:** a first-order Thiran all-pass for the fractional part, with the loss filter's phase delay subtracted from the length.
- **The pluck:** an asymmetric triangle at the pluck point, with a corner rounded by Quill (and Touch × velocity), plus Pluck noise. Lute moves the pluck point from 1/8 to 1/40, the 8′ II jack 15 % nearer the end than 8′ I.
- **Stagger:** each string's excitation starts at its own sample offset (a per-string countdown in voice state, no buffers). It works across render calls of any length (D7).
- **Loop filters:** Brightness decay, Sustain T60 scaled by key, Buff raising the loss and lowering the loss filter's cutoff. Every continuous macro is ramped across the render call.
- **Soundboard:** 3 fixed `dsp::Svf` band-pass peaks per voice, mixed by Soundboard.
- **Key-up:** `release` switches to the Damper T60 and starts the jack thump (a 20 ms low-passed noise burst and a 5 % re-pluck). Noise from a per-engine xorshift seeded in `reset`, so renders are repeatable.
- **14 macros,** exactly as in the spec.

## Files
- `crates/synth-core/src/engines/harpsi.rs` (and `dsp/string.rs` if it is the first waveguide engine), `engines/mod.rs` (append `EngineKind::Harpsi`, and add it to `ALL`, `info()` and `EngineBank`).
- `crates/synth-core/tests/harpsi.rs`.
- `crates/plugin/src/presets.rs` and `crates/demos/src/main.rs` (`SAMPLES`): 5 presets.
- Docs: `docs/instruments/README.md` (a row and status), `docs/BLUEPRINT.md` (engine list), `README.md` (features and the Controls row for Quill's knobs), and `scripts/manual_modules.py` (`DESCRIPTIONS`) plus a manual section with an empty `<!-- BEGIN:engine:harpsi -->` block.

## Tests (write each before its code)
- Every test in the spec's "Tests that prove it works":
  - pitch at notes 69, 96 and 108 (8′) and 69 (4′), ±1 cent;
  - the Spread beat rate;
  - the 1/8 pluck notch and the Lute brightening;
  - Buff's shorter, duller decay;
  - Sustain and its key scaling;
  - the Damper time;
  - the jack thump present at Thump 1 and absent at 0;
  - the Stagger gap;
  - Touch 0 ignoring velocity;
  - a clean restart on a reused slot;
  - 30 s of stability at full registration.
- The standard ones: level (−12 to 0 dBFS), no NaN at every macro's ends, no denormal slowdown, and `no_alloc` (automatic through `EngineKind::ALL`; the three delay lines must not grow across `no_alloc`'s sample rates, as they are sized in `reset`).

## Acceptance
- The phase 0 definition of done.
- A demo-mode screenshot of the Engine card with Concert Harpsichord (`--card Engine`), looked at. With 14 macros it wraps to three rows; check it fits.
- The 5 presets rendered, with their spectrograms looked at: three onsets close together at each note, harmonic lines fading top-down, a small low burst at every key-up. Listen to Concert Harpsichord and Buff Pizzicato.
- Every preset's part release is at least Damper + 0.1 s, so the thump is never cut.
- The perf table gains a Quill row (full registration, 24 voices).

## Don't
- Don't add a second manual or a coupler: Registers covers the sounds, and a second part on another channel is the second manual.
- Don't cancel the part's velocity scaling inside the engine (D6). That is an open question for the user.
- Don't use samples for the pluck or the thump.
