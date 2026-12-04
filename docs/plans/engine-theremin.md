# Engine plan: Ether (`theremin`)

**Goal:** a theremin and ondes-style lead engine: five tones, a fixed formant, a hand-like pitch response with scoop, a delayed wide vibrato and four resonant speakers. Spec: `docs/instruments/theremin.md`.

## Before this plan
- **Speaker tails (D34):** on `release` the engine fades its dry tone itself (over the Gong and Palm presets' short dry time) while the speaker keeps ringing. Presets use a long part release, so the part doesn't cut the ring, and the engine reports `finished` once the speaker is below −90 dB, so the voice frees early. Add the hook if no earlier engine has (see `engine-drums.md`).

## Scope
- **Tones:** Theremin (a sine through an asymmetric curve, plus Warmth saturation), Sine, Hollow and Bowed (`dsp::blep`), Nasal (polyBLEP saw into a `dsp::Svf` band-pass at 3 × f0). Octave and Air mixed in.
- **Fixed formant:** one `dsp::Svf` band-pass at Formant, ramped per render call.
- **Hand response:** a critically-to-under-damped second-order filter on the note (in semitones), its damping and speed from Hand. Hand 0 bypasses it exactly. Scoop sets its initial state in `start`.
- **Vibrato:** a sine with a delayed linear fade-in and a slow random walk on its rate (±5 %), per voice.
- **Speakers:** Springs (3 all-pass chains with feedback), Gong (8 `dsp::Svf` band-passes at a `const` inharmonic ratio table on a fixed base), Palm (12 comb resonators, C3–B3, 4 s T60). Per-voice delay lines sized in `reset` for the sample rate. Direct at any mix is an exact bypass.
- **13 macros,** as in the spec.
- **New phrase `swoop`:** legato, overlapping, wide leaps, long notes. Its test checks the overlaps.

## Files
- `engines/theremin.rs`, `engines/mod.rs` (append `EngineKind::Theremin`), `tests/theremin.rs`.
- `demo.rs` (`swoop` and its tempo), presets (5), `SAMPLES` and the docs (`docs/instruments/README.md` with the new phrase, `docs/BLUEPRINT.md`, `README.md`, `scripts/manual_modules.py` with a `<!-- BEGIN:engine:theremin -->` block).

## Tests (write each before its code)
- The spec's tests:
  - pitch at notes 45, 69 and 93;
  - the Theremin tone's harmonics and Warmth;
  - the fixed formant on two notes;
  - the hand: exact at 0, overshoot and settling at 1, on a legato move;
  - the scoop;
  - the vibrato delay;
  - Gong mode frequencies not following the note;
  - Palm strings ringing after a legato move;
  - Direct as a bit-exact bypass;
  - stability of every tone × speaker.
- A legato move must use the part (Legato mode, two overlapping notes), not a direct engine call, so it proves `start` isn't called.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Theremin, looked at.
- The 5 presets rendered, spectrograms looked at: on `swoop`, the pitch lines overshoot and settle at each leap, and the vibrato widens after each note's start. Gong Ondes shows fixed lines that don't move with the melody. Listen to Theremin and Space Signal.

## Don't
- Don't duplicate the part's glide: Hand shapes how a pitch lands, not how long the slide takes.
- Don't read the mod wheel or pressure for vibrato or volume; presets route them (D26).
- Don't make the speaker part-wide in this plan (an open question).
