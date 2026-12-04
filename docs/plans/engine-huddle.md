# Engine plan: Huddle (`huddle`)

**Goal:** an engine where each note is 2 to 16 oscillators coupled by the Kuramoto model, starting apart and pulling into one locked tone, with Sync choosing between endless beating and a lock time in seconds. Spec: `docs/instruments/huddle.md`.

## Scope
- **Per-voice state** in `Vec`s sized `SLOTS × 16` in `reset`:
  - phases;
  - natural-frequency ratios;
  - pan gains;
  - noise seeds;
  - and per voice: the smoothed r (for Swell), K, the Let go ramp and the xorshift seed.
- **Laying out the offsets** at `start`: even spacing across ±Spread, seeded jitter, then re-centred to a mean of exactly 0 cents. Store them as ratios.
- **Integration:** per sample, with the mean field `r e^{iψ}` from a fast sin/cos. The phase update uses explicit Euler on the phase, which is stable here because the coupling term is bounded by K. Wrap the phases to 0..1.
- **The coupling map:** K from Sync, the note and N, using the `const` lock-threshold factors per N (2 to 16). Measure them with a test-only helper (bisect K until r ≥ 0.99 within 20 s at Jitter 0) and check them with a test. The lock-time constant c comes the same way.
- **Waveforms:** sine, triangle, and `dsp::blep` saw and pulse.
- **The rest:** Swell normalisation, Let go on `release`, a one-pole Tone and `soft_limit`. Continuous macros ramp across each render call; K ramps too, so Sync moves never click.
- **11 macros,** as in the spec.
- **A test hook:** `pub(crate)` read access to a voice's r and its oscillators' instantaneous frequencies. Keep it out of the public API.

## Files
- `engines/huddle.rs`, `engines/mod.rs` (append `EngineKind::Huddle`), `tests/huddle.rs`, plus unit tests inside `huddle.rs` for the lock-threshold constants.
- `demo.rs` (`drone`, if no engine has added it yet), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - lands on the note ±1 cent;
  - locks within T ±25 % at Sync 1 and 0.75;
  - never locks at Sync 0.25;
  - lock time the same on notes 45 and 81;
  - the 4 free peaks at Sync 0;
  - the sudden lock;
  - the two Start modes;
  - Swell at 0 and at 1;
  - Let go;
  - stereo before and after the lock;
  - stability at every macro's ends;
  - determinism.
- **The constants:** the stored lock-threshold factor for each N reproduces a lock (r ≥ 0.99) at 1.05 × K_L, and no lock at 0.95 × K_L, within 20 s.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Gathering, looked at.
- Spectrograms of the 5 presets: Fireflies must show a wide fan of lines clumping, then merging into one line per note. Restless must never merge. Listen to Gathering and Snap Lead: whether the lock sounds sudden rather than like a detune fade is a judgement by ear.

## Don't
- Don't use random natural frequencies without re-centring them: the lock would land a few cents off the note.
- Don't set K in Hz from the knob directly. Lock times would then depend on the note, and the "above half always locks" promise would break at wide Spreads.
- Don't couple voices to each other (an open question in the spec).
