# Engine plan: Bloom (`bloom`)

**Goal:** a plucked string coupled to a per-voice amp and room loop, so held notes bloom into feedback on a chosen harmonic (or one the distance picks), with a loop gain that is calibrated to the threshold and bounded so it never runs away. Spec: `docs/instruments/bloom.md`.

## Before this plan
- **The string:** Strand (`pluck.md`) plans the same delay-line string (burst, Position comb, Thiran fractional delay, loss filter from a T60). If Strand is built, move its string into `dsp/string.rs` and use it from both. If not, build it in `dsp/string.rs` here, so Strand can reuse it. One string, not two.
- **The loop delay line:** use `fx::Line` (the power-of-two interpolated delay of the master effects) if it fits a per-voice owner, rather than a new delay type.

## Scope
- **Per-voice state:** the string, the loop delay line (10 m plus the Sway margin), the Tone one-pole, the band-pass (`dsp::svf`, BP output), the DC blocker, the AGC follower, the Onset and Mute ramps, and the Sway noise. Delay buffers are sized `SLOTS ×` their length in `reset`.
- **Per render call** (32 samples):
  - the string length from `ctx.note`, ramped;
  - the loop delay: from Distance and Sway, then trimmed to whole periods of `H × f0` minus the Tone filter's phase lag (fixed Harmonic), or left as is (Auto); ramped;
  - the coupling `c = Gain · (1 − g_H) / (amp gain · band-pass gain)`, with `g_H` the string's loss at `H × f0` (in Auto, at the harmonic nearest the loop's in-phase frequency).
- **Per sample:** string → Drive → `tanh` → Tone → out; out → loop delay → band-pass (fixed Harmonic only) → DC blocker → `c × onset × AGC` → soft clip ±2 → into the string.
- **AGC:** a follower on the amp output; above `0.7 × Bloom level` it scales the coupling by `target / level`, so the loop gain settles at 1 there.
- **Release:** the string's loop gain drops to the Mute T60 and the coupling ramps to 0 over Mute.
- **New phrase `riff`.**
- **12 macros,** as in the spec.

## Files
- `dsp/string.rs` (shared, see above), `engines/bloom.rs`, `engines/mod.rs` (append `EngineKind::Bloom`), `tests/bloom.rs`.
- `demo.rs` (`riff`; and `drone` if no engine has added it yet), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - pitch with Feedback 0;
  - the plain decay;
  - no bloom below threshold;
  - blooming on harmonic 2 and on harmonic 3;
  - Auto following distance;
  - **never running away:** the 30 s worst-case grid, finite, |x| ≤ 2, settled at the predicted level;
  - Bloom level scaling;
  - Onset;
  - Mute stopping the feedback;
  - no step on a Distance jump;
  - determinism with Sway;
  - stability at every macro's ends.
- A unit test inside `bloom.rs`: the calibrated coupling gives a measured small-signal loop gain of Gain ±5 % at harmonics 1, 2 and 3 (open the loop, inject a sine at `H × f0`, compare what comes back).
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Hold Note, looked at.
- The 5 presets rendered, spectrograms looked at: Hold Note's held A must show the fundamental fading while the octave line rises and holds. Walk Up must show the bloom stepping between harmonics.
- Listen to all five. Whether the bloom sounds like an amp and not like a sine fading in is a judgement by ear: if it sounds synthetic, raise Drive in the presets before touching the DSP.

## Don't
- Don't share one amp between voices (an open question in the spec).
- Don't remove any of the three bounds (`tanh`, AGC, soft clip) because "the others already cover it". The worst-case test must pass with each one alone too: run it three times, each time with two of them disabled through a test-only switch.
