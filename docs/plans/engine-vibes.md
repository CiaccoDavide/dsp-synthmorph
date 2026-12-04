# Engine plan: Vibe (`vibes`)

**Goal:** a struck metal bar engine (vibraphone and glockenspiel), modal, with a tube resonator, a per-voice motor tremolo with random phase, and a damper. Spec: `docs/instruments/vibes.md`.

## Scope
- **Bar tables** in `const` arrays: 5 ratios, relative decays, levels and strike-position weights each, for Vibes and Glock.
- **Per voice:** 5 two-pole resonators for the bar and one for the tube, with coefficients recomputed per render call from the note, Ring, Overtones and Strike, then ramped. The tube is excited by the bar's fundamental mode, not by the mallet.
- **The mallet:** a raised-cosine pulse whose width comes from Mallet and Vel → mallet × velocity, plus Click noise. The pulse may span render calls: keep its position in voice state.
- **The motor:** per voice, a phase drawn at random and a rate offset (±5 % × Spread) drawn in `start`. It advances per sample, modulates the tube by Depth and the bar by Depth / 3, and keeps running on legato moves.
- **Damper:** `release` switches every resonator to the Damper T60.
- **Randomness:** one xorshift per engine, seeded in `reset`, so `render_demos` is repeatable.
- **12 macros,** as in the spec.

## Files
- `engines/vibes.rs`, `engines/mod.rs` (append `EngineKind::Vibes`), `tests/vibes.rs`.
- Presets (5), `SAMPLES` and the docs (`docs/instruments/README.md`, `docs/BLUEPRINT.md`, `README.md`, `scripts/manual_modules.py` and a manual section).

## Tests (write each before its code)
- The spec's tests:
  - pitch for Vibes and Glock;
  - the mode ratios (4× and 10× for Vibes, 2.756× for Glock);
  - the centre strike removing mode 2;
  - Ring and the faster upper modes;
  - the tube's boost;
  - the motor's rate and depth, and no ripple with the motor off;
  - random phases across 8 voices, repeatable with a fixed seed;
  - the Spread of rates;
  - the Damper time;
  - Vel → mallet brightness;
  - 16 clean repeats.
- The standard ones, and `no_alloc` (automatic through `EngineKind::ALL`).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Ballad Vibes, looked at.
- The 5 presets rendered, spectrograms looked at: Vibes shows the 4× and 10× lines, Glock its inharmonic lines; the motor shows as a regular pulsing of the fundamental, out of step between notes. Listen to Ballad Vibes and Glockenspiel.

## Don't
- Don't use the part's LFO for the motor: the spec asks for a per-voice rate and random phase, which a Voice LFO (phase 0 at every note) can't give.
- Don't add wooden bars (an open question; Hollow covers wood).
- Don't read the sustain pedal: the part already delays `release` while it is down.
