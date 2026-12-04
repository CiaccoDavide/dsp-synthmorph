# Engine plan: Squall (`squall`)

**Goal:** an engine where each note is a pitched storm: rain drops ringing on the note's harmonics, a wind whistle at the note and a thunder rumble an octave below, shaped by Intensity and a random gust. Spec: `docs/instruments/squall.md`.

## Scope
- **Per-voice state** in `Vec`s sized in `reset`:
  - 8 drop resonators per voice (`SLOTS × 8`: state, coefficients, pan, level);
  - the time to the next drop;
  - the wind SVF and the thunder low-pass;
  - the brown-noise integrator;
  - the gust walk (target, two one-pole states, time to the next target);
  - the thunder strike envelope and the time to the next strike;
  - a xorshift seed from the slot and note.
- **Drops:** scheduled per sample from exponential intervals. A drop takes the quietest of the 8 resonators.
  - Its decay comes from Drop ring.
  - Its frequency is clamped below 0.45 × sample rate: drop the harmonic if it would land above.
- **Wind:** SVF band-pass at f0 × 2^(bend × gust / 1200), with the resonance from Howl, capped so the filter never self-oscillates. The level follows the gust.
- **Thunder:** a leaky-integrated white noise through the resonant low-pass at f0 / 2. The strikes are swell envelopes, and velocity > 0.8 strikes at the start.
- **Intensity:** it scales the drop rate, the gust floor and the strike rate.
- **The output:** the mix, a one-pole Tone, then `soft_limit`. Continuous macros ramp across each render call.
- **14 macros,** as in the spec.
- **A test hook:** `pub(crate)` access to a log of drop times and frequencies, for the pitch and rate checks. Keep it out of the public API.

## Files
- `engines/squall.rs`, `engines/mod.rs` (append `EngineKind::Squall`), `tests/squall.rs`.
- `demo.rs` (`drone`, if no engine has added it yet), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - the wind's pitch and energy share;
  - the drops on integer harmonics, and their FFT peak;
  - the drop rate, its halving with Intensity, and the same rate at 44.1 and 96 kHz;
  - the first drop on sample 0 or 1;
  - the gust at 0 and at 1, and no LFO-like autocorrelation peak;
  - the Bend span;
  - the thunder below f0, and the hard-note thunderclap;
  - stereo width at 0 and at 1;
  - stability at every macro's ends;
  - determinism.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Monsoon, looked at (14 knobs must fit the card).
- Spectrograms of the 5 presets: Tin Roof must show short dots stacked on harmonic lines, and Howl a single wavering line at the note. Listen to Monsoon and Howl: whether the storm "says its pitch" is a judgement by ear.

## Don't
- Don't let the wind SVF self-oscillate. Howl tops out below that, so the wind stays wind.
- Don't use one shared gust for all voices. Each note's storm moves on its own, from its own seed.
- Don't read the mod wheel or pressure directly (D26): presets route them to Intensity or Gust.
