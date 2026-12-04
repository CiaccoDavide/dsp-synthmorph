# Phase 6: master effects (done)

**Goal:** a small master effects rack with sends per part.

## Scope
- **Effects:** chorus, tempo-syncable stereo delay, and reverb (an FDN; a spectral reverb borrowed from `../dsp-spectrogram`'s `spectral-core` is an option).
- **Per part:** a send amount to each effect, or two sends (A: chorus and delay, B: reverb) to keep the parameter count down.
- **Effect order:** use Spectromorph's ChainOrder/ChainCell pattern (`crates/spectral-core/src/order.rs` there). Store the order lock-free and persist it with the project.
- **The Master card** grows into an "FX" card: a chip per effect plus its knobs.

## Files
- `synth-core/src/fx/` (new). `synth.rs` mixes the sends.
- `plugin/specs.rs`: append the params. Also `presets.rs`, `ui/layout.rs`, and `lib.rs` (persisting the order).

## Tests
- The delay echo arrives at the set time to within 1 sample.
- Reverb decay (RT60) is within 20% of the setting.
- A send at 0 leaves that part dry and bit-identical to no effects at all (for that part).
- `no_alloc` covers the effects at extreme settings.
- Effects tails keep the plugin alive: return `ProcessStatus::Tail` with the longest tail.

## Acceptance
- The phase 0 definition of done.
- Demos with effects and a screenshot of the FX card.
