# Engine plan: Drip (`drip`)

**Goal:** an engine where each note is a stream of tuned bubble drops (damped sines with a rising pitch, after van den Doel), with a rate from one drip to a brook, a pitch spread that can snap to the harmony, and a pool body ringing at the note. Spec: `docs/instruments/drip.md`.

## Scope
- **Per-voice state** in `Vec`s sized in `reset`:
  - 16 drops per voice (`SLOTS × 16`: phase, base pitch, damping, rise, level, envelope, pan gains, age);
  - the time to the next drop;
  - the splash click state;
  - 3 pool resonators;
  - the xorshift seeds from the slot and note;
  - a "released" flag.
- **Drop synthesis** per sample: the envelope by multiplying by `e^(−d/sr)` each sample, and the pitch by `f_b (1 + ξ d t)` with the phase accumulated.
  - f_b is solved at the drop's start so the half-life pitch is the drawn pitch.
  - The pitch is clamped below 0.45 × sample rate. Skip a drop whose pitch would land above.
- **Scheduling:** the interval from Regular and Rate, the quietest-drop replacement when all 16 are busy, and the extra velocity drops at note start (≤ 3, within 30 ms).
- **Pitch choice:** Gaussian in cents (Box–Muller from xorshift), clamped, then snapped by Pitches.
- **Pool:** three two-pole resonators at 1, 2 and 3 × f0, fed by the drop sum. The mix and T60 come from Pool, with coefficients recomputed per render call and ramped.
- **The output:** level normalisation by `1 / √(1 + Rate × ring time)`, a one-pole Tone, then `soft_limit`. Continuous macros ramp across each render call.
- **10 macros,** as in the spec.
- **A test hook:** `pub(crate)` access to a log of drop start samples and pitches. Keep it out of the public API.

## Files
- `engines/drip.rs`, `engines/mod.rs` (append `EngineKind::Drip`), `tests/drip.rs`.
- `demo.rs` (`drone`, if no engine has added it yet), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - one drop on the note;
  - the first drop on sample 0 with a smooth rise;
  - the chirp rising, centred at the half-life, and its range;
  - small drops dying faster, by the model's ratio;
  - the rate at Regular 0 and 1, and at 44.1 and 96 kHz;
  - the Free spread's standard deviation, and the Octaves and Harmonics snaps;
  - the pool T60 at 0 and at 1;
  - level across rates;
  - no drops after release;
  - stereo width at 0 and at 1;
  - stability at every macro's ends;
  - determinism.
- The standard ones, and `no_alloc` (with Rate 400, so the replacement path runs).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Brook, looked at.
- Spectrograms of the 5 presets: Cave Drip must show single short upward hooks on the note, and Brook a dense field of hooks clustered on the chord's notes and fifths. Listen to Plink Keys and Brook: whether it sounds like water rather than blips is a judgement by ear.

## Don't
- Don't centre the drop's start pitch on the note. Centre the half-life pitch, or every chirped drop sounds flat.
- Don't evaluate `exp` per sample per drop. Use the per-sample multiplier.
- Don't share the pool between voices (an open question in the spec).
