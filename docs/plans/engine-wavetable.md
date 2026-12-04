# Engine plan: Scan (`wavetable`)

**Goal:** a wavetable engine scanning six procedural, mipmapped banks of 32 waves, with two oscillators and a ladder filter. Spec: `docs/instruments/wavetable.md`.

## Before this plan
Two choices for the user (the spec's open questions). Record both answers in `docs/DECISIONS.md`.
- **The inverse FFT:** synth-core has no dependencies.
  - Option A: promote `realfft` (already a dev-dependency) to a normal dependency, called only from `reset`.
  - Option B: write a small radix-2 inverse transform in `dsp/fft.rs`.
  - A is less code; B keeps synth-core dependency-free.
- **Table sharing:**
  - Option A: one process-wide, read-only table set in a `OnceLock`, built by the first `reset` and shared by every part (about 4 MB once).
  - Option B: each engine instance builds its own, smaller set.
  - A is recommended. The audio thread only reads a pointer held since `reset`.

## Scope
- **The table builder, in `dsp/wavetable.rs`** (so Compass, `vector`, can reuse it):
  - a frame is a spectrum (amplitude and phase per harmonic);
  - a table is 32 frames × 10 mip levels, level k keeping harmonics up to 512 >> k in max(4 × harmonics, 256) samples;
  - normalize each frame to the same peak, so the scan never jumps in level.
- **The six banks** as procedural spectrum functions: Classic, Pulse, Sync (time domain, then forward transform, then truncation), Formant, Harmonic and Fold. Keep each a short function of (frame index, harmonic) where possible.
- **Playback:** a per-voice phase in cycles, mip level chosen per render call from the highest pitch in the call, 4-point Hermite reads. Smooth crossfades two frames; Step changes frame only at a phase wrap.
- **Osc 2** (Detune, Offset, Mix), **Sub** (sine, one octave down), then the `dsp::Ladder` with Cutoff, Reso, Keytrack (from C4, as Analog) and Vel → cutoff. Continuous macros ramp across each render call (Analog's `Ramp`). Then `dsp::soft_limit`.
- **11 macros,** exactly as in the spec.

## Files
- `crates/synth-core/src/dsp/wavetable.rs` (and `dsp/fft.rs` if option B), `dsp/mod.rs`.
- `crates/synth-core/src/engines/wavetable.rs`, plus `engines/mod.rs` (append `EngineKind::Wavetable`, and add it to `ALL`, `info()` and `EngineBank`).
- `crates/synth-core/tests/wavetable.rs`.
- `crates/plugin/src/demo.rs` (`drone`, if no engine has added it yet), `presets.rs` and `crates/demos/src/main.rs` (`SAMPLES`): 5 presets.
- Docs: `docs/instruments/README.md` (status, and the row for Scan), `docs/BLUEPRINT.md` (the engine list and `dsp/wavetable.rs`), `README.md` (features and the Controls row), and `scripts/manual_modules.py` (`DESCRIPTIONS`) plus a manual section with an empty `<!-- BEGIN:engine:wavetable -->` block.

## Tests (write each before its code)
- **Table builder unit tests** (in `dsp/wavetable.rs`): a 1/n spectrum rebuilds a saw within −60 dB error; level k has no harmonic above 512 >> k; every frame of every bank has the same peak ±0.1 dB.
- Every test in the spec's "Tests that prove it works":
  - pitch;
  - Classic at 0 and 1, and Pulse at 50 %;
  - six distinct banks;
  - aliasing at notes 96 and 108 (with a bend);
  - mip switches on a glide;
  - low notes keep their top;
  - Smooth and Step scans (no centroid jump above 5 %; at most 32 spectra, no click);
  - the Detune beat, the filter, the shared tables, and stability.
- **Build time:** building every bank in release mode takes under 50 ms (a generous bound, so it isn't flaky).
- The standard ones: pitch, level (−12 to 0 dBFS), release, no NaN at every macro's ends, no denormal slowdown, and `no_alloc` (automatic through `EngineKind::ALL`). The three-rate loop in `no_alloc` must not rebuild or reallocate the tables.

## Acceptance
- The phase 0 definition of done.
- A demo-mode screenshot of the Engine card with Scan Pad (`--card Engine`), looked at: 11 knobs on two rows.
- The 5 presets rendered, spectrograms looked at: Scan Pad and Fold Sweep must show the harmonics changing shape over the note; Digital Bells must show the steps. No aliasing lines folding down on high notes.
- The perf table gains a Scan row, and the table build time is noted.

## Don't
- Don't load wave files or embed large tables in the source: every bank is computed in `reset`.
- Don't add an engine envelope for Position: Env 1 → Position in the matrix is the design.
- Don't change frames mid-cycle in Step mode: it clicks.
- Don't allocate the tables per voice or per note.
