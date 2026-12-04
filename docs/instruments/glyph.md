# Instrument: Glyph

## Identity
- **Engine id** (lowercase, stable, never renamed): `glyph`
- **Display name** (short, for chips): `Glyph`
- **One-line blurb** (shown as a tooltip): "Draws pictures on the spectrogram: each note plays a small image as sound"

## The sound
An engine that writes on Synthmorph's own centrepiece, the spectrogram.
- **What it is:** each note plays a small built-in bitmap (a "glyph") as a band of sine tones, read left to right over time. The image appears in the spectrogram, anchored at the note's pitch.
- **What it sounds like:** buzzing, chirping, rhythmic clusters. It can be a sci-fi texture, a percussive gesture or a "talking" arpeggio, and it's always visual.
- **What it's for:** a showpiece and an educational toy, also usable as a strange percussive or textural voice.
- **Must never sound like:** clicks at column edges, or noise. Column changes must cross-fade.
- **The reference:** artists who hid pictures in spectrograms (Aphex Twin's "Windowlicker" face, Venetian Snares' cats). Here it's playable, from the keyboard.

## How it works
- **Glyph banks:** built-in, `const` data, with no files and no allocation. Each glyph is 16 rows × up to 32 columns of 1-bit (or 2-bit, for shading) pixels:
  - **Letters:** A–Z and 0–9, from a tiny bitmap font;
  - **Shapes:** heart, star, wave, spiral, smiley, arrow, checker and the Synthmorph logo.
  About 50 glyphs, under 4 KB total.
- **The key picks the pixel row frequencies:** row 0 (the bottom) is the note's pitch. Row *r* is `note + r × Row step` semitones (Row step 0.5–3 st, default 1). The glyph spans a band from the note upward.
- **Which glyph a note plays:**
  - **Glyph mode Fixed:** Glyph picks one.
  - **Glyph mode Spell:** consecutive notes play the letters of a word, chosen from a built-in word list by Word ("SYNTH", "HELLO", "MORPH"…). Each note takes the next letter.
  - **Glyph mode Key:** the key's position in the octave picks the glyph (12 glyphs per bank).
- **Reading:** columns are read at Speed (columns per second). Each pixel that's "on" is a sine at its row frequency. Amplitudes cross-fade between columns over Smear (1–50 ms), so edges never click.
- **Loop:** Once, or loop while held.
- **Oscillators:** 16 rows means 16 sines per voice, recursive oscillators like Prism. Each row's level is normalised by the number of lit pixels in the column (Normalise), so dense columns don't get louder.
- **Visual check:** the demo phrase writes "SYNTHMORPH" across the spectrogram. That's the screenshot for the README.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | mode | Mode | Fixed, Spell, Key | Fixed | | choice | how a note picks its glyph |
| 2 | glyph | Glyph | 0–49 | 0 | | int | which glyph (Fixed mode) |
| 3 | word | Word | 0–15 | 0 | | int | which word to spell (Spell mode) |
| 4 | speed | Speed | 2–200 | 20 | col/s | log | how fast the image is read |
| 5 | rowstep | Row step | 0.5–3 | 1 | st | linear | pitch distance between pixel rows: the image's height |
| 6 | smear | Smear | 0.001–0.05 | 0.008 | s | log | cross-fade between columns: sharp or blurred |
| 7 | loop | Loop | Once, Loop | Once | | choice | play once or repeat while held |
| 8 | normalise | Normalise | 0–1 | 1 | % | linear | evens out loud, dense columns |
| 9 | tilt | Tilt | 0–1 | 0.3 | % | linear | quietens higher rows: a softer, less shrill sound |
| 10 | shimmer | Shimmer | 0–20 | 0 | ct | linear | random per-row detune: a blurry, chorused picture |

## Per-voice behaviour
- **Note start:** the read position resets to column 0. In Spell mode, the engine-wide letter counter advances. It goes back to the first letter when a note starts with no other key of the part held. So you spell a word by playing legato, and lifting every finger starts the word again.
- **Note release:** in Loop mode, the current pass finishes and then stops. In Once mode, nothing changes.
- **Velocity:** loudness only (from the part).
- **Pitch:** the bottom row follows the key. Bend and Pitch modulation move the whole picture.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices.
- **Budget:** 16 sines per voice, cheaper than Prism.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Spell Synthmorph | Spell mode, the word "SYNTHMORPH", row step 1.5 st | new: `spell` (10 notes, one per letter, a rising line) |
| Heartbeat | The heart glyph, looped, slow speed | lead |
| Star Arp | Key mode over the shapes bank: each key draws a different shape | arp |
| Pixel Rain | Checker glyph, fast speed, shimmer: a granular, glittery texture | chords |

**New phrase `spell`:** 10 notes, 0.6 s each, at rising pitches, so the letters read left to right across the spectrogram. Each note overlaps the next by 50 ms, so the word isn't restarted.

## Tests that prove it works
- **Row frequencies:** a single lit pixel in row 0 measures the note's frequency ±1 cent. Row 4 with Row step 1 st measures 4 semitones higher.
- **The image is in the output:** render a known 16×8 test glyph and compute an FFT per column at the row frequencies. The on/off pattern recovered by thresholding matches the bitmap exactly.
- **Speed:** at Speed 20, column 10 begins at 0.5 s ±Smear.
- **No clicks:** with Smear at its minimum, the max sample step stays under the click threshold across column changes.
- **Spell:** 5 notes in Spell mode with the word "HELLO" read back as H, E, L, L, O by the same recovery.
- **Normalise:** a fully lit column and a single-pixel column differ by under 3 dB at Normalise 1.
- **Data:** every built-in glyph is non-empty, and every word uses only glyphs that exist (a test over the `const` tables).

## Open questions
- Should users load their own images (PNG → glyph)? That needs file I/O off the audio thread and a preset format change: a later plan.
- What should the words be? The default list is the product name, "HELLO", the part names and some musical words.
