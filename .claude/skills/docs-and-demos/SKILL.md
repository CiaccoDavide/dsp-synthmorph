---
name: docs-and-demos
description: Regenerate Synthmorph's sound samples, the gallery page and (once it exists) the PDF manual, and check them. Use after sound or preset changes, before a release, or when docs drift from the code.
---

# Docs and demos

## Samples and gallery
```sh
cargo run --release -p synthmorph_demos              # README samples -> docs/media/<stem>.{mp3,png}
cargo run --release -p synthmorph_demos -- --gallery # every preset x phrase -> docs/media/gallery + docs/SAMPLES.md
```
- The sample list is `SAMPLES` in `crates/demos/src/main.rs`. `check_coverage` panics if a factory preset has no sample.
- MP3s need `lame` (preferred) or `ffmpeg`. Without them the renderer keeps WAVs.
- **Check them:** put the PNGs in a contact sheet and look at it (`montage … /tmp/sheet.png`, output path last). Look for silence, clipping, stuck notes and clicks. Listen to new ones with `afplay docs/media/<stem>.mp3`.

## README
- The Listen table: one row per README sample, with the picture linking to the MP3:
  `[<img src="docs/media/<stem>.png" width="420">](docs/media/<stem>.mp3)`
- The controls tables must match `specs()` and each engine's `EngineInfo` macros.
- The screenshot comes from demo mode (`run-and-screenshot` skill): `docs/media/screenshot.png`.

## Manual (from phase 7)
- The pipeline is copied from `../dsp-spectrogram`: `docs/manual/manual.html` → `scripts/build-manual.sh`. It runs `scripts/manual_modules.py` if present, numbers the pages with `scripts/number_manual.py`, prints with headless Chrome and compresses with Ghostscript. The result is `docs/Synthmorph-Manual.pdf`.
- After building, open the PDF and check the pages: page breaks, images and the table of contents.

## Keep the blueprint true
When code changes the architecture, update `docs/BLUEPRINT.md` in the same change. Its invariant table names real tests, so grep them.
