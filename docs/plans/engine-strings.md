# Engine plan: Velvet (`strings`)

**Goal:** a divide-down string machine with violin, viola and cello registers and a three-phase ensemble chorus per voice. Spec: `docs/instruments/strings.md`.

## Scope
- **One master phase per voice** at the 16′ rate. The 8′ registers read it at double speed, so registers are phase-locked. The start phase is hashed from the note.
- **Registers:** Violin (polyBLEP saw, fixed high-shelf), Viola (polyBLEP pulse at 35 %, fixed band-pass), Cello (16′ polyBLEP saw, low-pass at 6 × f0 capped at 2 kHz). Use `dsp::blep` and `dsp::Svf`; no new oscillator code.
- **Body** (two fixed `Svf` band-pass peaks) and **Tone** (`Svf` low-pass, with Vel → bright).
- **Ensemble per voice:** a delay line of 15 ms at the current sample rate, sized `SLOTS` in `reset`. Three taps 120° apart, each swept by a 0.6 Hz and a 6.5 Hz sine (rates × Speed). Ensemble sets depth and wet mix; Width sets the tap panning. The LFOs restart at a fixed phase in `start`. Read the taps with linear interpolation; ramp Ensemble and Speed across each render call.
- **Output:** `dsp::soft_limit`, stereo.
- **9 macros,** exactly as in the spec.
- **New phrase `drone`** if no other engine has added it yet: two notes a fifth apart, each held 6 s.

## Files
- `crates/synth-core/src/engines/strings.rs`, plus `engines/mod.rs` (append `EngineKind::Strings`, and add it to `ALL`, `info()` and `EngineBank`).
- `crates/synth-core/tests/strings.rs`.
- `crates/plugin/src/demo.rs` (`drone`, if missing), `crates/plugin/src/presets.rs` and `crates/demos/src/main.rs` (`SAMPLES`): 5 presets.
- Docs: `docs/instruments/README.md` (status, and the row for Velvet), `docs/BLUEPRINT.md` (engine list), `README.md` (features and the Controls row), and `scripts/manual_modules.py` (`DESCRIPTIONS`) plus a manual section with an empty `<!-- BEGIN:engine:strings -->` block.

## Tests (write each before its code)
- Every test in the spec's "Tests that prove it works":
  - pitch at note 69, and the Cello octave at 220 Hz;
  - phase lock (autocorrelation above 0.99 at the 16′ period);
  - three distinct registers;
  - the ensemble swing (≥ 3 dB at 0.7, < 0.3 dB at 0), its rate at Speed 1 and 2, and no audible vibrato (±8 cents);
  - Width by L/R correlation;
  - Tone, aliasing at note 96, and level at every register's maximum.
- The standard ones: pitch, level (−12 to 0 dBFS), release, no NaN at every macro's ends, no denormal slowdown (flush the delay line and filters), and `no_alloc` (automatic through `EngineKind::ALL`; the delay lines are a new allocation site, so check they're sized only in `reset`).

## Acceptance
- The phase 0 definition of done.
- A demo-mode screenshot of the Engine card with Velvet Ensemble (`--card Engine`), looked at: 9 knobs on two rows.
- The 5 presets rendered, spectrograms looked at: steady harmonic lines with a slow shimmer in the upper harmonics, no visible vibrato on the fundamental. Listen to Velvet Ensemble and Slow Swell: the ensemble is judged by ear.
- The perf table gains a Velvet row.
- A line in `docs/DECISIONS.md` for the per-voice ensemble (why it's not shared across voices).

## Don't
- Don't detune oscillators inside a voice to fake the ensemble; the dry machine must stay static.
- Don't add a shared engine-wide chorus clock driven from `render` order: the part's render order is not a contract. Raise it with the user instead.
- Don't add a paraphonic shared envelope: the part's per-voice ADSR is the design.
