# Engine plan: Drawbar (`organ`)

**Goal:** a tonewheel organ with 9 drawbars, single-trigger percussion, key click and scanner vibrato/chorus. Spec: `docs/instruments/organ.md`.

## Scope
- **Nine sine partials per voice** at the drawbar ratios, with a `const` tonewheel cents table and foldback of partials above about 6 kHz. Drawbar levels are −3 dB per step; 0 is silent.
- **Percussion** (2nd or 3rd, Fast or Slow, a −3 dB drawbar drop when on). Single-trigger through an engine-wide count of held keys (incremented in `start`, decremented in `release`). A stolen voice gets no `release`, so correct the count from `begin_chunk`'s busy flags (D35); add the hook if no earlier engine has (see `engine-sympathy.md`).
- **Key click:** a short filtered noise burst, scaled by Click.
- **Scanner vibrato/chorus:** a per-voice modulated delay line (≤ 2 ms), with V1–V3 and C1–C3. The buffers are sized in `reset` from the sample rate.
- **Leakage and drive** (an asymmetric soft clip).
- **New phrase `comp`** (staccato comping, with some overlapping chords).
- **15 macros:** the drawbars are `Int` 0–8.

## Files
- `engines/organ.rs`, `engines/mod.rs` (append `EngineKind::Organ`), `tests/organ.rs`.
- `demo.rs` (`comp`), presets (5), `SAMPLES` and the docs.
- **UI check:** 15 knobs fit three rows of 6. A compact drawbar strip is an open question for the user; don't build it in this plan.

## Tests (write each before its code)
- The spec's tests: drawbar ratios and steps, foldback at note 108, single-trigger percussion, percussion decay times, the click at 0 and at 1, vibrato rate and depth, and the full-registration level.
- The standard ones, and `no_alloc` (the delay lines are a new allocation site, so check `reset`).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Full Organ, looked at.
- Spectrograms of the 5 presets: the drawbar harmonics show as steady horizontal lines. The percussion is visible only on detached chords in `comp`.

## Don't
- Don't add a rotary speaker: it's an effect on the part's output, and would be its own plan.
- Don't cancel velocity in the engine: organ presets use the part's Flat velocity curve (D38). If no earlier engine has added it, add it here first with the `add-parameter` skill.
