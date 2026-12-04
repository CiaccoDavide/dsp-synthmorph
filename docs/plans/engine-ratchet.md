# Engine plan: Ratchet (`ratchet`)

**Goal:** an engine where each note emits pitched ticks at the note's frequency divided by 2^Divide, with Euclidean accents, so held chords become polyrhythms and high rates fuse into tones. Spec: `docs/instruments/ratchet.md`.

## Before this plan
- **Check the timing assumption** behind the shared downbeat: at every `start`, all sounding voices have rendered up to the same sample. It holds today: `Part::render` renders each busy voice over the whole block, and `Synth::process` splits blocks at events (D7). Pin it with a test in `tests/ratchet.rs` (two notes, the second at an odd sample offset inside a block). If the part's render loop ever changes, this test must catch it.

## Scope
- **Per-voice state** in `Vec`s sized `SLOTS`: the tick phase, the step counter, samples since the origin, the resonator (two-pole, state and current frequency), the chirp time, the noise seed, the Tone one-pole, and the sample the voice last rendered up to.
- **Engine-wide state:** a held-slot mask (`u64`), the lowest held note, and the shared origin. Update them in `start` and `release`. In `start`, clear the bit for the restarted slot and drop any slot whose last render doesn't reach the current sample.
- **Rate:** r = f0 / 2^Divide, with Snap toward a `const` ratio list (p / q, with p and q up to 8) of the lowest held note's rate, blended in log2. Ramp the rate across each render call. The phase stays continuous when the rate changes.
- **Ticks:** at each phase wrap, compute the fractional offset. Step accents use the Bresenham form of the Euclidean pattern with Rotate. Apply Swing to odd steps and Humanize (seeded) to time and level.
- **Grains:** a 2-sample raised-cosine impulse sampled at the fractional offset (Click), a 1 ms seeded noise burst (Noise), or an impulse plus an 8 ms exponential resonator-pitch fall from +24 st (Chirp). Resonator decay from Ring. Its pitch is clamped below 0.45 × the sample rate.
- **Output:** the Tone one-pole, Width panning by step parity, then `soft_limit`.
- **14 macros,** as in the spec.

## Files
- `engines/ratchet.rs`, `engines/mod.rs` (append `EngineKind::Ratchet`), `tests/ratchet.rs` (and unit tests in `ratchet.rs` for the Euclid pattern and the ratio snap).
- Presets (5), `SAMPLES`, `drone` if not yet added, and the docs.

## Tests (write each before its code)
- Unit tests first:
  - the Euclid pattern for (3, 8), (5, 8), (7, 16) and (Hits > Steps → all hits);
  - the ratio snap for the ET fifth, fourth and major third;
  - the held-mask bookkeeping (start, release, steal, restart).
- The timing-assumption test from "Before this plan".
- The spec's tests:
  - the first tick on the note-on sample;
  - the rate to ±1 sample;
  - the tone pitch;
  - fractional timing at note 96;
  - the Euclid accents;
  - sub-harmonics;
  - the shared downbeat and its reset;
  - Snap at 0 and at 1;
  - Swing;
  - Humanize at 0 and at 1;
  - the continuous Divide sweep;
  - stability;
  - determinism.
- The standard ones, and `no_alloc` (a held chord, a steal, and a sweep of Divide).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Clockwork, looked at: 14 knobs must fit.
- The 5 presets rendered, spectrograms looked at. Clockwork must show interlocking vertical tick columns, and Rhythm to Tone ticks merging into a horizontal pitch line. Listen to Phase Drift: the slow drift against 3:2 is the point.

## Don't
- Don't add a tempo or host sync: the engine has no clock, and the rhythm is meant to come from the pitch.
- Don't allocate a grain pool: one resonator per voice handles overlapping ticks.
- Don't round ticks to whole samples.
