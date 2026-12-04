# Engine plan: Prism (`prism`)

**Goal:** a 64-partial additive engine whose controls move partials you can see on the spectrogram: tilt, odd/even, stretch, a sweeping comb, a fixed formant, a brightness decay and drift. Spec: `docs/instruments/prism.md`.

## Scope
- **Partials:** up to 64 per voice, as recursive sine oscillators (a rotation pair per partial, renormalised once per render call). The state is in `Vec`s sized `SLOTS × 64` in `reset`.
- **Per render call** (32 samples), compute each partial's frequency (stretch, drift) and amplitude (tilt × odd/even × comb × formant × brightness envelope × spread), then ramp the amplitudes across the call.
- **Skip partials** above Nyquist or under −96 dB. This is required, and tested.
- **Drift:** smoothed per-partial noise (xorshift → one-pole), seeded from the slot and note.
- **The brightness envelope:** decay-only per voice. It lowers the effective partial count smoothly (fractional top partial).
- **Stereo spread** of odd and even partials.
- **13 macros,** as in the spec.

## Files
- `engines/prism.rs`, `engines/mod.rs` (append `EngineKind::Prism`), `tests/prism.rs`.
- Presets (5), `SAMPLES` and the docs.
- `tests/perf.rs`: a Prism row at 32 and 64 partials.

## Tests (write each before its code)
- The spec's tests:
  - single-partial pitch;
  - the tilt slope;
  - odd only;
  - the stretch position;
  - no aliasing at note 100;
  - the comb notch depth and shift;
  - the brightness decay;
  - drift on and off;
  - no step on a Comb shift jump.
- The standard ones, and `no_alloc`.
- **Perf:** 16 voices × 64 partials run at least 3× faster than real time (in the ignored perf test, printed and asserted).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Comb Sweep, looked at.
- A full-window screenshot of Comb Sweep on `chords` with part colours: the moving notches must be visible in the spectrogram. This is the engine's selling point, so it could become a README picture.
- The 5 presets rendered, spectrograms looked at. Perf numbers added to the README and the manual.

## Don't
- Don't use an inverse FFT (overlap-add) synthesis in this plan. The oscillator bank is simpler and needs no latency. Revisit only if the perf target fails.
