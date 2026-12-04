# Engine plan: Kink (`pd`)

**Goal:** a phase-distortion engine with eight waveforms, alternating waves, two lines with ring modulation, and a DCW envelope. Spec: `docs/instruments/pd.md`.

## Scope
- **The phase transfer φ → φ′** for each of the five bent waves (Saw, Square, Pulse, Double, Saw-pulse), as pure functions of (φ, d), where d comes from DCW. Unit-testable, and no tables beyond one cosine.
- **The resonant waves** (Reso 1, 2, 3): a cosine at m × f0, with m = 1 + 15 × DCW capped at 0.45 × sample rate / f0, under a saw, triangle or trapezoid window. The window's step at each cycle start gets a `dsp::blep::blep` correction.
- **Antialiasing:** the knee is never narrower than 2 samples (d ≥ 2 × phase step).
- **Alternating waves:** a per-line cycle counter picks wave a or wave b at each phase wrap.
- **Two lines per voice:** Octave 2 (Int −1..1) and Detune on line 2, Lines (mix), and Ring (blend towards line 1 × line 2).
- **One DCW envelope** (`crate::envelope::Envelope`, with DCW attack, decay, sustain and release), started in `start` and released in `release`. DCW = knob × envelope × velocity term × key term, clamped and ramped across each render call.
- **Output:** a 10 Hz one-pole DC blocker, then `dsp::soft_limit`.
- **16 macros,** exactly as in the spec. The choice lists for Wave 1 and Wave 1b are fixed now: append-only later.

## Files
- `crates/synth-core/src/engines/pd.rs`, plus `engines/mod.rs` (append `EngineKind::Pd`, and add it to `ALL`, `info()` and `EngineBank`).
- `crates/synth-core/tests/pd.rs`.
- `crates/plugin/src/presets.rs` and `crates/demos/src/main.rs` (`SAMPLES`): 5 presets.
- Docs: `docs/instruments/README.md` (status, and the row for Kink), `docs/BLUEPRINT.md` (engine list), `README.md` (features and the Controls row), and `scripts/manual_modules.py` (`DESCRIPTIONS`) plus a manual section with an empty `<!-- BEGIN:engine:pd -->` block.

## Tests (write each before its code)
- **Unit tests on the transfers:** every φ′ is continuous, maps 0 → 0 and 1 → 1, and is the identity at DCW 0 for Saw, Square and Pulse.
- Every test in the spec's "Tests that prove it works":
  - pitch, DCW 0 is a sine, the monotonic bend;
  - the resonance sweep (1st/2nd → 10th harmonic);
  - no cycle clicks and no DC;
  - alternating waves at f0 / 2;
  - ring sidebands at f0 and 3 × f0;
  - the Detune beat, the falling centroid, key and velocity;
  - aliasing at note 84 and stability.
- The standard ones: pitch, level (−12 to 0 dBFS), release, no NaN at every macro's ends, no denormal slowdown, and `no_alloc` (automatic through `EngineKind::ALL`).

## Acceptance
- The phase 0 definition of done.
- A demo-mode screenshot of the Engine card with Phase Brass (`--card Engine`), looked at. 16 macros wrap to three rows (6, 6, 4); check they fit at `MIN_SIZE`.
- The 5 presets rendered, spectrograms looked at: Reso Sweep must show a bright band rising over the note, Kink Bass a bright attack collapsing to a few harmonics. No folded aliasing lines on the arp.
- The perf table gains a Kink row.

## Don't
- Don't add a filter: the resonant waves are the filter.
- Don't add per-line DCW envelopes (an open question): the engine is at 16 macros.
- Don't oversample to fix aliasing before trying the knee limit and the blep; measure first.
