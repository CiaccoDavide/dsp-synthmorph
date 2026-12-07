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
- The controls tables must name every param label and engine knob: `cargo test -p synthmorph --test readme` checks it.
- The screenshot comes from demo mode (`run-and-screenshot` skill): `docs/media/screenshot.png`.

## Manual
```sh
scripts/build-manual-media.sh   # the screenshots in docs/manual/media (demo mode, ~3 s each)
scripts/build-manual.sh         # fill the generated blocks, number the pages, write docs/MANUAL.md, print the PDF
```
- Edit `docs/manual/manual.html` by hand, except inside `<!-- BEGIN:… -->` blocks: `scripts/manual_modules.py` writes the engine knob tables, the preset pages and the parameter list there, from `render_demos --manual-data`.
- **A new factory preset needs a line in `DESCRIPTIONS`** in `manual_modules.py`, or the build stops.
- `docs/MANUAL.md` is generated from the HTML by `scripts/manual_md.py` (also its `docs/manual/media/diagram-*.svg`): never edit it by hand.
- A new engine needs a section with an empty `<!-- BEGIN:engine:ID -->` block, and a tab in the contents if it is a chapter.
- **Check the pages:** `gs -q -sDEVICE=png16m -r60 -o /tmp/p%02d.png docs/Synthmorph-Manual.pdf`, make a contact sheet and look at it. Pages hide what overflows (`overflow: hidden`), so a table running past the page number is cut silently. Move content to a new `<section class="page odd">`; the numbering script fixes the parity, the page numbers and the contents.

## Keep the blueprint true
When code changes the architecture, update `docs/BLUEPRINT.md` in the same change. Its invariant table names real tests, so grep them.
