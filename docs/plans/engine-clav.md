# Engine plan: Snap (`clav`)

**Goal:** a clavinet: a struck waveguide string with two pickups, a mute, a key-up thump, tone switches and a wah. Spec: `docs/instruments/clav.md`.

## Before this plan
- **The string loop is shared with Strand** (`docs/plans/engine-pluck.md`): a delay line sized in `reset`, a Thiran fractional delay, a two-tap loss filter, and a T60-to-loop-gain conversion.
  - **If Strand is built:** move its loop into `crates/synth-core/src/dsp/string.rs` first, in its own change, with Strand's tests still green. Then use it here.
  - **If not:** build `dsp/string.rs` in this plan, and Strand reuses it.
  - Either way, one loop implementation. Add a line to `docs/DECISIONS.md`.
  - The `harpsi`, `sitar` and `bowed` plans name the same module. Whichever waveguide engine comes first creates it; the others reuse or extend it.

## Scope
- **The string** from `dsp/string.rs`, with the loop gain from Sustain and from Mute (which also adds loss), and the Damp T60 after `release`.
- **The strike:** a one-sided pulse 0.3–1.5 ms wide (Hardness × velocity), one-pole low-passed, injected at the tangent end in `start` after the line is cleared.
- **Pickups:** two comb taps on the loop signal (p = 1/9 and 1/5 of the current period, read with linear interpolation), combined as Upper, Lower, Both or Thin.
- **Key-up:** the switch to Damp, a negative pulse into the loop, and a 15 ms low-passed (400 Hz) noise burst, both scaled by Thump.
- **Drive** (asymmetric soft clip), then **Tone** (four fixed `Svf` settings, chosen per render call), then the **Wah** (`Svf` band-pass, Q 4, 350 Hz × 7^Wah, blended by Wah amt, ramped; a true bypass at 0). Then `dsp::soft_limit`.
- **Bend:** the delay length follows `ctx.note`, ramped across each render call.
- **10 macros,** exactly as in the spec.
- **New phrase `funk`** in `demo.rs`, with its tempo (100 BPM) in `demo::tempo`.

## Files
- `crates/synth-core/src/dsp/string.rs` (new or moved), `dsp/mod.rs`.
- `crates/synth-core/src/engines/clav.rs`, plus `engines/mod.rs` (append `EngineKind::Clav`, and add it to `ALL`, `info()` and `EngineBank`).
- `crates/synth-core/tests/clav.rs`.
- `crates/plugin/src/demo.rs` (`funk`), `presets.rs` and `crates/demos/src/main.rs` (`SAMPLES`): 5 presets.
- Docs: `docs/instruments/README.md` (status, the row for Snap, and the `funk` phrase), `docs/BLUEPRINT.md` (engine list and `dsp/string.rs`), `README.md` (features and the Controls row), and `scripts/manual_modules.py` (`DESCRIPTIONS`) plus a manual section with an empty `<!-- BEGIN:engine:clav -->` block.

## Tests (write each before its code)
- **`dsp/string.rs` unit tests,** if it's new: exact tuning at notes 69, 96 and 108 (±1 cent), and the loop gain giving a T60 within ±10 %.
- Every test in the spec's "Tests that prove it works":
  - pitch at notes 69 and 96;
  - the Upper and Lower notches, and Thin against Both;
  - the Sustain and Mute decay times;
  - Tone and velocity centroids;
  - the thump's low-band energy, its click-free bypass, and the −60 dB time;
  - the wah's peak positions and its bypass;
  - a clean restart;
  - 30 s of stability.
- **Phrase:** `funk` is sorted and balanced, and its ghost notes are at velocity 0.3.
- The standard ones: level (−12 to 0 dBFS), release, no NaN at every macro's ends, no denormal slowdown, and `no_alloc` (automatic through `EngineKind::ALL`; the delay lines must not grow when `no_alloc` changes the sample rate).

## Acceptance
- The phase 0 definition of done.
- A demo-mode screenshot of the Engine card with Funk Clav (`--card Engine`), looked at: 10 knobs on two rows.
- The 5 presets rendered, spectrograms looked at: short, bright vertical strikes with a low smudge at each key-up on `funk`; the Auto Wah Clav's band visibly sweeping down after each note. Listen to Funk Clav and Auto Wah Clav: the thump must sound like part of the groove, not a click.
- The perf table gains a Snap row.

## Don't
- Don't add a body resonance: a clav has no acoustic body worth hearing; that's what separates it from Strand.
- Don't fake the thump with the part's envelope: it's the engine's own sound on `release`.
- Don't keep a second copy of the string loop: share `dsp/string.rs` with Strand.
