# Engine plan: Glyph (`glyph`)

**Goal:** an engine that plays small built-in bitmaps as bands of sines, so each note draws a picture or a letter on the spectrogram. Spec: `docs/instruments/glyph.md`.

## Scope
- **Glyph data** in `engines/glyph_data.rs`: about 50 `const` glyphs, 16 rows × up to 32 columns at 1–2 bits per pixel. A tiny bitmap font for A–Z and 0–9, a shapes bank, and 16 words. Design the font by hand (original pixels, not copied from a commercial font). Under 4 KB.
- **16 recursive sine oscillators per voice,** one per row, at `note + row × Row step`.
- **Column reading** at Speed, with amplitude cross-fades over Smear. Normalise by the column's lit count, and Tilt by row.
- **Modes:** Fixed, Spell and Key. Spell uses an engine-wide letter counter, advanced in `start`. It goes back to the first letter when a note starts while no other key of the part is held (a new phrase). The engine counts held keys in `start` and `release`, as Drawbar does for its percussion, so it needs no clock. A stolen voice gets no `release`; if that leaves the count high, use `begin_chunk`'s busy flags (D35) to correct it.
- **Loop or Once,** and Shimmer (per-row detune, seeded per note).
- **New phrase `spell`:** legato, each note overlapping the next, so the word doesn't restart. Its test checks the overlaps.
- **10 macros,** as in the spec.

## Files
- `engines/glyph.rs`, `engines/glyph_data.rs`, `engines/mod.rs` (append `EngineKind::Glyph`), `tests/glyph.rs`.
- `demo.rs` (`spell`), presets (4), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - row frequencies;
  - **recovering a test bitmap from the output** (per-column FFT at the row frequencies, thresholded, equal to the bitmap);
  - column timing;
  - no clicks at the minimum Smear;
  - Spell reading back "HELLO";
  - Normalise;
  - every glyph non-empty and every word valid.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Spell Synthmorph, looked at.
- **A full-window demo-mode screenshot of Spell Synthmorph on `spell`,** where the word SYNTHMORPH must be readable in the spectrogram. Check whether the analyzer's `ROWS = 160` (30 Hz–18 kHz) resolution makes 16 rows readable at the default Row step. If not, raise the preset's Row step; don't change the analyzer.
- The 4 presets rendered, spectrograms looked at.

## Don't
- Don't load user images. That's file I/O and a preset format change, and would be a later plan.
