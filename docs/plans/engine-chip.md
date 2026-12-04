# Engine plan: Pixel (`chip`)

**Goal:** an 8-bit sound-chip engine: stepped pulse, 4-bit triangle, saw and LFSR noise, ring and sync, arpeggio and pitch sweep in Hz and seconds, and a per-voice crusher. Spec: `docs/instruments/chip.md`.

## Before this plan
- **The `beat` phrase** comes with Kit (`docs/plans/engine-drums.md`). If Kit isn't built yet, Pixel adds `beat` as `docs/instruments/drums.md` describes it, or the Noise Kit preset uses `arp` until it exists. Ask the user.

## Scope
- **Main oscillator:** pulse (4 duties), the 32-step 4-bit triangle with a polyBLEP correction at each step, polyBLEP saw, and the 15-bit LFSR (long and short taps) clocked at 8 × note frequency, with polyBLEP-corrected transitions. Use `dsp::blep`.
- **Mod oscillator:** a 50 % pulse for Ring (sign multiply) and Sync (it plays the note and resets the main phase, with the main at note + Mod pitch; the reset is polyBLEP-corrected).
- **Arpeggio:** 9 `const` patterns, a per-voice step counter in samples at Arp rate, continuous phase across steps.
- **Sweep:** an exponential pitch offset from Sweep to 0 over Sweep time, from note start.
- **Detune:** a second copy of the oscillator pair, Detune cents up.
- **Crusher:** sample-and-hold at Rate (off at 48 kHz) and quantization to 2^Bits levels, then `dsp::soft_limit`.
- **Mod pitch and Detune** ramp across each render call. The choice macros switch at the next call.
- **13 macros,** as in the spec.

## Files
- `engines/chip.rs`, `engines/mod.rs` (append `EngineKind::Chip`), `tests/chip.rs`.
- Presets (6), `SAMPLES` and the docs (`docs/instruments/README.md`, `docs/BLUEPRINT.md`, `README.md`, `scripts/manual_modules.py` with a `<!-- BEGIN:engine:chip -->` block).
- `demo.rs` only if `beat` is added here (see "Before this plan").

## Tests (write each before its code)
- The spec's tests:
  - pitch at notes 45, 69 and 96;
  - the duty notches;
  - 16 triangle levels and its 3rd harmonic;
  - the noise loop lengths (93 and 32767) and flatness;
  - sync holding the fundamental while the centroid rises;
  - ring sidebands;
  - arpeggio steps per 20 ms block;
  - sweep start and end;
  - Bits levels and Rate hold length;
  - aliasing at note 96 with the crusher off;
  - identical noise hits.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Square Lead, looked at.
- The 6 presets rendered, spectrograms looked at: Tracker Chord shows the three-note ladder, Laser Coin the falling sweep, Triangle Bass the stair harmonics at 32 × f0. Listen to Tracker Chord and Square Lead.

## Don't
- Don't copy a chip's lookup tables or ROM data; build everything from the descriptions above.
- Don't sync the arpeggio to a tempo: there's no clock in the engine.
- Don't step the volume envelope (an open question).
