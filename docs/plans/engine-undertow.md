# Engine plan: Undertow (`undertow`)

**Goal:** an engine where each note is a breaking wave: noise through pitched combs, shaped by a wave clock into swell, crest, foam and backwash, wave after wave. Spec: `docs/instruments/undertow.md`.

## Scope
- **Per-voice state** in `Vec`s sized `SLOTS` in `reset`: the wave phase, this wave's period and height, two noise seeds, the SVF, 3 comb lines per channel (sized for 20 Hz at the sample rate), the comb loop filters, the foam and backwash filters, the smoothed height and a `released` flag.
- **The wave clock** per voice: φ advances by 1 / (period × sample rate) per sample. At wrap, draw the next wave's period and height from the seed (Variance). Compute h, the foam and backwash envelopes per sample from φ (cheap closed forms), then smooth h with a 10 ms one-pole.
- **The rush:** noise × h through the SVF low-pass. The cutoff is Swell × (Crest / Swell)^h, prewarped, updated per sample or per 8 samples.
- **The combs:** 1 to 3 per channel (Voicing: Root; Root + Octave; Root + Fifth; Root + 3rd + 5th). Fractional delay with linear interpolation. Feedback is Pitch × h, capped at 0.995. The loop one-pole uses the same cutoff. Drag lowers the comb pitch by Drag × the backwash envelope. The note and Pitch are ramped across each render call.
- **Foam:** a Bernoulli impulse stream (probability per sample from Foam × the foam envelope), through a 3 kHz high-pass, panned randomly within Width.
- **Backwash:** noise through a band-pass that falls from 2 kHz to 500 Hz over the phase.
- **Release:** if φ is before the backwash, move it to the backwash's start (h is already smoothed, so this doesn't step) and stop new waves. Report `finished` (D34) once a released voice is below −90 dB; add the hook if no earlier engine has (see `engine-drums.md`).
- **Stagger:** the first wave's phase offset, Stagger × hash(note) × 0.5.
- **Output:** a 10 Hz DC blocker, then `soft_limit`.
- **14 macros,** as in the spec.
- **A test hook:** `pub(crate)` access to a voice's φ and current wave period, for the stagger and variance checks.

## Files
- `engines/undertow.rs`, `engines/mod.rs` (append `EngineKind::Undertow`), `tests/undertow.rs`.
- Presets (5), `SAMPLES`, `drone` if not yet added, and the docs.

## Tests (write each before its code)
- The spec's tests:
  - pitch at the crest at 44.1, 48 and 96 kHz;
  - wave period by autocorrelation;
  - crest vs swell centroid;
  - Pitch 0 vs Pitch 0.98 peak height;
  - foam energy above 4 kHz;
  - Drag in the backwash;
  - Start at;
  - Variance at 0 and at 1;
  - Stagger at 0 and at 1;
  - release to backwash without a click;
  - no clicks across waves;
  - stability over every note and voicing;
  - determinism.
- The standard ones, and `no_alloc` (a chord in every voicing, released mid-swell).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Shoreline, looked at: 14 knobs must fit.
- The 5 presets rendered, spectrograms looked at. Shoreline must show regular bright crests with harmonic lines inside them and a high fan of foam after each. Listen to Shoreline and Spray Lead: whether it sounds like surf, not a swept filter, is a judgement by ear.

## Don't
- Don't use a sample of real surf, or any recorded noise: everything is procedural.
- Don't add a reverb inside the engine: the master reverb is one send away.
- Don't make waves of different notes interact (an open question in the spec).
