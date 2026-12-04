# Engine plan: Lexi (`speech`)

**Goal:** an LPC-style talking engine: a buzz or hiss source into a 10-stage lattice filter, driven by a small `const` table of frames for 10 words, spoken at the note's pitch. Spec: `docs/instruments/speech.md`.

## Scope
- **The word table** in `engines/speech_words.rs`: about 200 frames (F1, F2, F3, energy, voiced, pitch offset) for the 10 words, written by hand from published formant averages. Cite the sources in a comment. Under 2 KB.
- **Frame to filter:** per voice at each frame boundary, F1–F5 (F4, F5 fixed) × Size → pole pairs (dropping those above the internal Nyquist) → a 10th-order polynomial → reflection coefficients by step-down recursion. Fixed-size arrays, no allocation.
- **Interpolation** of reflection coefficients, energy and pitch in 8 steps per frame.
- **Sources:** procedural Chirp (a 40-sample decaying sine sweep at 8 kHz, built in `reset`), Pulse, Saw, and xorshift noise, mixed by Hiss and the voiced flag.
- **The lattice** at the internal Rate, a phase accumulator against the host rate, sample-and-hold output, and a `dsp::Svf` low-pass at 0.45 × Rate.
- **Crunch** on the coefficients (clamped inside ±1) and the output.
- **Playback:** Start, Speed and End (Hold, Silence, Loop).
- **Modes:** Fixed, Cycle (an engine-wide counter, advanced in `start`, reset when Word, Mode or Count changes) and Key.
- **New phrase `count`:** 8 detached quarter notes at 120 BPM (a four-note tune, twice), with its test (sorted, balanced, no overlaps).
- **12 macros,** as in the spec.

## Files
- `engines/speech.rs`, `engines/speech_words.rs`, `engines/mod.rs` (append `EngineKind::Speech`), `tests/speech.rs`.
- `demo.rs` (`count` and its tempo), presets (5), `SAMPLES` and the docs (`docs/instruments/README.md` with the new phrase, `docs/BLUEPRINT.md`, `README.md`, `scripts/manual_modules.py` with a `<!-- BEGIN:engine:speech -->` block).
- `drone` in `demo.rs` if no earlier engine added it.
- The spectral-envelope helper in `tests/common`, if Chorale hasn't added it yet.

## Tests (write each before its code)
- The spec's tests:
  - pitch on a held Ah;
  - F1 and F2 within 10 %, and not following the key;
  - Size scaling;
  - lattice stability over the whole table (a unit test in `speech.rs`, no audio);
  - word length at Speed 1 and 2;
  - unvoiced centroid and flatness;
  - Cycle through four words, by correlation;
  - Key mode;
  - the three End behaviours;
  - Rate band limit and Crunch levels;
  - stability at every macro's ends on every word.
- The standard ones, and `no_alloc` with Cycle mode and fast repeats.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Count In, looked at.
- The 5 presets rendered, spectrograms looked at: formant bands that jump every 25 ms, noise columns on the "s" of Yes, the band limit at 4 kHz on 8 kHz presets. **Listen to Count In and Robot Hello: the words must be recognisable.** If they aren't, fix the frames, not the filter.

## Don't
- Don't copy frame data, chirp tables or coefficient tables from any speech chip or product ROM.
- Don't build a text-to-speech front end: words are table entries.
- Don't add a word without appending it to the end of the Word choice list.
