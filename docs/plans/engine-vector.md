# Engine plan: Compass (`vector`)

**Goal:** a vector synth: four band-limited sources at the corners of a diamond, blended by an X/Y position that can travel a path during the note. Spec: `docs/instruments/vector.md`.

## Before this plan
- **The table builder:** Compass reuses `dsp/wavetable.rs` from Scan (`docs/plans/engine-wavetable.md`). If Scan is not built yet, this plan builds the builder first, following that plan's "Before this plan" choices (inverse FFT, shared tables), and Scan reuses it later. Either way, there is one builder and one sharing rule.

## Scope
- **The wave set:** 12 single-cycle waves (Sine … Bright) as one table of mipmapped frames, built with `dsp/wavetable.rs` in the first `reset` and shared. Noise is not a table: xorshift white noise through a 2-pole low-pass at 8 × f0.
- **Four sources per voice** (phases in cycles, reset in `start`). Interval moves East and West. Detune spreads all four by ± cents. Off sources are skipped.
- **The weights:** a pure function `weights(x, y) -> [f32; 4]` with the edge clamp, computed at the start and end of each render call and ramped across it.
- **The path:** a per-voice clock in seconds, and a pure function `path(shape, t) -> (x, y)` on the unit diamond for Circle, Eight, Diamond, N→S and W→E.
  - **Wander:** a smoothed random walk from a per-voice xorshift seeded in `start`.
  - **Loop modes:** Once, Loop and Bounce.
  - The position is (X, Y) after modulation + Size × path, then clamped.
- **Filter:** a `dsp::Svf` low-pass with Cutoff, Reso and Vel → cutoff, ramped. Then `dsp::soft_limit`.
- **15 macros,** exactly as in the spec. The wave list starts with Off and is append-only.

## Files
- `crates/synth-core/src/engines/vector.rs`, plus `engines/mod.rs` (append `EngineKind::Vector`, and add it to `ALL`, `info()` and `EngineBank`).
- `crates/synth-core/src/dsp/wavetable.rs`, only if Scan hasn't created it.
- `crates/synth-core/tests/vector.rs`.
- `crates/plugin/src/demo.rs` (`drone`, if no engine has added it yet), `presets.rs` and `crates/demos/src/main.rs` (`SAMPLES`): 5 presets.
- Docs: `docs/instruments/README.md` (status, and the row for Compass), `docs/BLUEPRINT.md` (engine list), `README.md` (features and the Controls row), and `scripts/manual_modules.py` (`DESCRIPTIONS`) plus a manual section with an empty `<!-- BEGIN:engine:vector -->` block.

## Tests (write each before its code)
- **Unit tests:**
  - `weights` over a 101 × 101 grid (in 0..1, sum 1, the edge clamp);
  - `path` for each shape stays inside the diamond, and starts where the spec says (Circle at North);
  - Bounce returns to the start at twice the path time.
- Every test in the spec's "Tests that prove it works":
  - pitch and Interval;
  - the four corners, and the centre at −12.04 dB;
  - Circle at 1 Hz;
  - Once stops, and Bounce returns;
  - no zipper at the fastest path;
  - Wander differs per note;
  - aliasing at note 96, Noise follows the key, and stability.
- The standard ones: pitch, level (−12 to 0 dBFS), release, no NaN at every macro's ends, no denormal slowdown, and `no_alloc` (automatic through `EngineKind::ALL`).

## Acceptance
- The phase 0 definition of done.
- A demo-mode screenshot of the Engine card with Compass Pad (`--card Engine`), looked at: 15 knobs on three rows. A small X/Y diamond showing the live position would help players, but it's a UI change: propose it, don't build it here.
- The 5 presets rendered, spectrograms looked at: Compass Pad must show its harmonics changing in an 8 s cycle; Spinning Glass a visible rhythm at 2 Hz. Listen to Vowel Drift: the morph must sound like one voice changing, not two crossfading.
- The perf table gains a Compass row.

## Don't
- Don't copy the look of a vector joystick from any product. If a position display is added later, it's Synthmorph's own.
- Don't add a tempo-synced path: the engine has no tempo (open question).
- Don't build a second table builder: share `dsp/wavetable.rs` with Scan.
