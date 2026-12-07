# Engine plan: Walnut (`walnut`)

**Goal:** a three-oscillator 1970s monosynth in the spirit of the Minimoog, played polyphonically. Each note takes one of 8 voice cards, and the analogue character is modelled where it arises:
- free-running, drifting oscillators with real wave shapes;
- a mixer that overdrives a nonlinear, 2× oversampled transistor ladder;
- RC contours;
- per-card tolerances scaled by Age.

Spec: `docs/instruments/walnut.md`. Analog stays the clean reference.

**Status: done (D98).** Built as planned, except: no Newton step (the ladder's stages use the secant `tanh_ratio`), the AC coupling at 1 Hz, the driven aliasing thresholds relaxed to −50/−40 dB, a CPU budget of 30 % for 32 driven voices, and the perf row named "Walnut, Drive 1 and Emphasis 0.8".

## Scope
- **`dsp/ladder.rs`:** add `NonlinearLadder` next to the linear `Ladder` (which doesn't change, so Analog's sound doesn't move).
  - **Model:** a ZDF ladder with `tanh` at the input and in each stage, solved by one Newton step from the previous state.
  - **Mismatch:** per-stage capacitor factors (for the cards).
  - **Resonance:** up to self-oscillation; it stays bounded through the `tanh`.
  - **Speed:** a rational `tanh` approximation, accurate to under 1e-4 over ±4, with a unit test.
- **Oversampling:** the mixer, input pair and ladder run at 2×. The oscillators make two samples a tick (BLEP at the doubled rate), and `dsp::halfband` decimates. `Halfband::settle` runs on `reset`.
- **`dsp/blep.rs`:** helpers for the shapes (curved saw, shark, flyback), if they don't fit in the engine; reuse Analog's BLAMP for the triangle.
- **`engines/walnut.rs`:**
  - **Cards:** 8 voice cards, sized in `reset`, each holding:
    - the three oscillator phases and drift walkers;
    - the AC-coupling states;
    - the tolerances (seeded once);
    - the ladder's state.
  - **Voices** (`SLOTS`): each voice points to a card, and the round-robin counter lives in the engine.
  - **A card shared by two notes** (chords of 9 or more): each voice owns its phases and ladder for the note, initialised from the card's values at `start`. The drift reads the card's walkers by absolute time, so two notes on one card drift together.
  - **Drift** runs on `ctx.clock` (absolute time), so call boundaries change nothing.
  - **Contour:** a per-voice RC envelope (attack target 1.5, exponential decay and release); a retrigger starts from the current level.
  - **Ramps:** the macros are ramped across each call (`Ramp`, as in Analog). The Wave choices are read at each call; a change crossfades over 2 ms.
- **16 macros,** as in the spec.

## Files
- **Engine:**
  - `engines/walnut.rs` and `tests/walnut.rs`;
  - `dsp/ladder.rs` (the new type), with unit tests for its slope, self-oscillation and stability;
  - `engines/mod.rs` (append `EngineKind::Walnut`, `ALL`, `info`, the bank field, `get`, `get_ref`).
- **Plugin:**
  - 6 presets before `Preset::init("Bass + Pad")`, with `Walnut` on the `use EngineKind::{…}` line:
    - the mono ones set the part's Mono or Legato and Glide;
    - the poly ones leave Poly;
    - all set the amp so that R = D where they mimic the original;
  - SAMPLES in `crates/demos/src/main.rs` (the phrases `bass`, `funk`, `lead`, `chords`, `swell` and `comp` exist).
- **Skin:** `WALNUT`, a classic look, recalling the original's case. Not Analog's, which already has a black 70s panel, so Walnut must differ visibly:
  - walnut `WoodCheeks` with `Grain`;
  - a black panel, with cream labels and a thin cream legend `Stripe` under the title;
  - aluminium-capped `Skirted` black knobs;
  - a warm amber accent.
  - No `Live` (a classic), so no `scope`, and not in `LIVE` in `tests/scope.rs`.
- **Perf:** a row "Walnut, 32 voices, Drive 1" in `tests/perf.rs` and the README.
- **Docs:** the instrument checklist, with no manual pages (D53). In the README, a line on Walnut against Analog. D-entries for:
  - the knob budget (open question 1's answer);
  - the voice cards and their rotation;
  - the nonlinear ladder beside the linear one;
  - 2× oversampling in this engine.

## Tests (write each before its code)
- **Every test in the spec's list:** pitch, Age 0 identical and 0.5 spread, drift, free running, tracking, wave shapes, aliasing, ladder slope, self-oscillation, bass loss, compression, the loop, contours, keytrack, the cards, determinism and block independence.
- **`dsp` unit tests:** the `tanh` approximation's error; at small signals the nonlinear ladder matches the linear `Ladder` within 0.5 dB up to 10 kHz (so the cutoff mapping agrees); a stress run at 44.1, 48 and 96 kHz with Emphasis 1 and Drive 1 for 10 s stays finite.
- **Regression:** Analog's suite and media unchanged (the linear ladder is untouched).
- **The standard ones:** level, release, NaN at the macro ends, denormals, `no_alloc`, `far_notes` and perf.
- **Final check:** `scripts/test-engine.sh walnut`, which must say EXIT 0.

## Acceptance
- **Tests:** the definition of done of phase 0; clippy clean (only the block v0.1.6 warning).
- **Screenshots:** two Engine card shots, looked at: 16 macros on two rows, labels readable on black and wood, and the part dot and edge visible. Analog's card is put next to it, to check the two look different.
- **Demos:** the six rendered and the montage looked at:
  - Walnut Bass shows a dense low end with growl harmonics;
  - Singing Lead shows the resonant peak tracking the notes;
  - Velvet Poly's chord partials visibly wobble (drift) at Age 0.7.
- **The analogue A/B, by ear:**
  1. render Velvet Poly at Age 0 and at Age 0.5, and play both to the user;
  2. render Walnut Bass against Analog's closest bass preset.
  The test is that the Age 0.5 version sounds like an instrument, not like a chorus.
- **Commit and push:** "Add Walnut, a polyphonic three-oscillator monosynth engine".

## Don't
- Don't name the original or its maker on the card, in presets or in the blurb (only in the spec, like the other classics).
- Don't fake the analogue with a global wobble, noise or tape effect: every deviation sits at its circuit point and is scaled by Age, and Age 0 is clean.
- Don't change Analog or the linear `Ladder`.
- Don't reset oscillator phases at note start.
- Don't seed anything from the slot, the time or a random source on the audio thread. Seed from the card index and a fixed constant.
