# Engine plan: Chorale (`chorale`)

**Goal:** a formant voice that sings vowels, walks through a word on each note, and can become a small section with Ensemble. Spec: `docs/instruments/chorale.md`.

## Scope
- **Glottal source:** a band-limited glottal pulse (polyBLEP-corrected segments) with Tension as its open quotient, gated breath noise, a delayed vibrato and Humanise jitter.
- **Formants:** 5 parallel `dsp::Svf` band-passes per singer group, from `const` tables of F1–F5 (frequency, bandwidth, level) for 7 vowels × 3 voices. Interpolated in log-frequency by Vowel, scaled by Size, and ramped per render call.
- **Words:** 8 `const` vowel sequences, walked at Word time per step from note start, then holding the last vowel.
- **Ensemble:** 3 sources per voice (detuned ±8 ct and delayed by 0–15 ms through per-voice delay lines sized in `reset`), sharing the formant bank.
- **Velocity** raises Tension by a fixed internal amount.
- **12 macros,** as in the spec.

## Files
- `engines/chorale.rs` (+ `engines/chorale_formants.rs` for the tables), `engines/mod.rs` (append `EngineKind::Chorale`), `tests/chorale.rs`.
- Presets (5), `SAMPLES` and the docs.
- **Formant table sources:** use published averages, for example Peterson & Barney (1952) for F1–F3, and standard F4–F5 values. Cite them in a comment in the table file.

## Tests (write each before its code)
- The spec's tests:
  - pitch;
  - F1 and F2 for "a" and "i" within 8 %;
  - formants not following the key;
  - the vowel morph;
  - the word walk timing;
  - the vibrato delay;
  - Size scaling;
  - stability at every macro's ends.
- A small LPC or cepstral-smoothed spectral envelope helper goes in `tests/common` if one doesn't exist. It's reusable for later engines.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Aah Choir, looked at.
- The 5 presets rendered, spectrograms looked at: the formant bands are visible as steady bright regions across notes, and Talking Bass and Robot Speech show them moving. Listen to Aah Choir and Soprano Lead: vowels must be recognisable by ear.

## Don't
- Don't add consonants (an open question in the spec).
- Don't build a vocoder or a text-to-speech engine.
