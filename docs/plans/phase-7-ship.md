# Phase 7: ship (done)

**Goal:** a releasable 1.0.

## Scope
- **Factory presets:** at least 3 per engine, plus multis that show off splits and layers. Each needs a sample, and the gallery is regenerated.
- **README:**
  - the Listen table (images link to the MP3s, as in Spectromorph's README) and a feature list;
  - a screenshot (`docs/media/screenshot.png`, from demo mode);
  - controls tables generated or checked against `specs()`.
- **Manual:** copy the HTML → PDF pipeline from `../dsp-spectrogram/docs/manual/` (`scripts/build-manual.sh`, `number_manual.py` and an optional `manual_modules.py`). Chapters: Getting started, Parts, Engines (one section per engine), Modulation, Effects, Presets, MIDI.
- **The icon:** a new artwork for `scripts/build-icon.sh`. The current icons are Spectromorph's placeholder.
- **Validation:** `cargo xtask bundle-universal synthmorph --release`, `scripts/install-macos.sh`, then `scripts/validate.sh` (clap-validator and pluginval at strictness 8). Fix everything except the known nih-plug items listed in the script.
- **A performance table:** µs per 512-sample block at 48 kHz for 1, 8 and 8 × 16 voices per engine, from a bench in `synth-core/benches` or a test with `--ignored`.
- **Version bump:** in `Cargo.toml` (workspace), plus a CHANGELOG entry.

## Acceptance
- The phase 0 definition of done.
- Validators pass.
- The README and manual are rendered and looked at. The PDF was opened and its pages checked.
