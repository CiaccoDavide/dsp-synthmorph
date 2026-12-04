# What came from Spectromorph

Spectromorph (`../dsp-spectrogram`, a spectrogram motion-blur effect) is the sister project. It is the reference for the look and the working habits. These paths are relative to its repo root. Copy from it, but don't edit it from here.

| Synthmorph | From Spectromorph | Changes |
|---|---|---|
| `Cargo.toml`, `Cargo.lock`, `xtask/`, `bundler.toml`, `.cargo/config.toml` | same paths | renamed; members changed |
| `crates/plugin/src/ui/theme.rs` | `crates/plugin/src/ui/theme.rs` | group accents → `PART_COLORS` |
| `crates/plugin/src/ui/knob.rs` | `crates/plugin/src/ui/knob.rs` | unchanged |
| `crates/plugin/src/ui/view.rs` | `crates/plugin/src/ui/view.rs` | spiders, lag and tiles removed; the hero image, palettes and hover readout kept |
| `crates/plugin/src/ui/layout.rs` | `crates/plugin/src/ui/layout.rs` | the card, chip and title helpers kept; the layout is new (parts, engine card, keyboard) |
| `crates/plugin/src/ui/preset_bar.rs` | `crates/plugin/src/ui/preset_bar.rs` | blend, FFT size and chain removed |
| `crates/plugin/src/presets.rs` | `crates/plugin/src/presets.rs` | new value format (params plus macros by engine id); `PresetBank`, files and naming kept |
| `crates/plugin/src/specs.rs` | `crates/plugin/src/specs.rs` | the same table idea, generated per part, with O(1) `index` |
| `crates/plugin/src/lib.rs`, `editor.rs` | same paths | instrument instead of effect; MIDI → `Msg`; UI note ring |
| `crates/plugin/src/engine.rs` | `crates/plugin/src/engine.rs` | analysis only (`Column`); the synth replaces the spectral engine |
| `crates/live/src/shared.rs` | `crates/live/src/shared.rs` | `AtomicF32` kept; the effect state removed; the note ring added |
| `crates/live/src/audio.rs` | `crates/live/src/audio.rs` | output only, no elastic buffer |
| `crates/live/src/demo_mode.rs` | `crates/live/src/demo_mode.rs` | plays MIDI phrases; `screenshot_step`, `crop` and `save_png` unchanged |
| `crates/live/src/main.rs` | `crates/live/src/main.rs` | the same app shape; MIDI and fewer device options |
| `crates/demos/src/main.rs` | `crates/demos/src/main.rs` | `finish`, `write_wav`, `to_mp3_at`, `spectrogram_png` and `slug` kept; renders phrases |
| `scripts/*` | `scripts/*` | renamed; `build-manual.sh` runs `manual_modules.py` only if it exists |
| `assets/icon/*` | `assets/icon/*` | **placeholder**: still Spectromorph's artwork (phase 7 replaces it) |

## Worth borrowing later
- **The manual pipeline:** `docs/manual/manual.html`, `scripts/manual_modules.py` and `scripts/number_manual.py` (phase 7).
- **Effect ordering and persistence:** `crates/spectral-core/src/order.rs` (`ChainOrder`, `ChainCell`) and how `crates/plugin/src/lib.rs` persists them (phase 6).
- **The gallery layout and the README Listen tables:** `README.md` and `docs/SAMPLES.md`.
- **The live app's device options:** `crates/live/src/audio.rs` (`choose_rate`, `rate_hint`), if output-device trouble shows up.
