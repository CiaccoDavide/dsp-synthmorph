# Engine plan: Hammer (`piano`)

**Goal:** an acoustic piano from additive, inharmonic partials on one to three strings per note, with a velocity-bright hammer, double decay, dampers, soundboard and a sympathetic shimmer. Spec: `docs/instruments/piano.md`.

## Before this plan
- **The sustain pedal (CC 64)** is already handled by the part (D12): a pedal-held note gets `release` only at pedal-up. So the dampers act on pedal-up, with no engine change. Add the test from the spec (a note released under the pedal keeps ringing).
- **Pedal resonance (D39):** `VoiceCtx` gains `sustain: bool`. If no earlier engine has added it, add it here: the part fills it from its pedal flag. Test that it follows CC 64, and update BLUEPRINT. With the pedal down, every undamped voice also feeds the shared string resonance.
- **Voice lifetime (D34):** undamped top notes and pedalled tails report `finished` once below −90 dB, so they free their slot without waiting for the part's release. Add the hook if no earlier engine has (see `engine-drums.md`).

## Scope
- **`const` tables, interpolated by key** (about 10 points each, for Grand and Upright):
  - B (inharmonicity);
  - the fundamental's T60;
  - the stretch curve in cents;
  - the strings per key: 1 below 32, 2 for 32–46, 3 from 47.
- **The partial bank per voice:**
  - decaying complex rotators, sized `SLOTS` × 72 in `reset`;
  - up to 40 partials on string 1, and partials 1–12 on the extra strings, all below 0.45 × sample rate;
  - coefficients recomputed per render call from `ctx.note`;
  - a partial below −90 dB is skipped for the rest of the note.
- **The hammer:**
  - the strike-point weighting |sin(π·n/8)| / n;
  - a 2-pole low-pass in n whose corner moves with Hardness, Vel → bright and velocity;
  - a raised-cosine contact ramp of 4 ms (soft) to 1 ms (hard).
- **Double decay:** on multi-string notes, each partial is a fast (85 %) and a slow (15 %) decay. Use two rotators only where the budget allows. Otherwise, use one rotator with a decay coefficient that eases from fast to slow: measure which passes the test at the budget.
- **Unison and Stretch** on the string tunings. Stiffness scales B. Decay scales the T60s.
- **Dampers:** `release` switches the T60s to Damper for notes ≤ 88. Notes 89 and up ignore it.
- **Soundboard:** a 30 ms velocity-scaled noise burst into three `dsp::Svf` band-pass peaks (Grand or Upright set), mixed by Soundboard.
- **Resonance:** 8 quiet rotators at the note's partials as placed by the strings an octave, a twelfth and two octaves below (their own B and stretch), at −24 dB × Resonance, decaying twice as slowly, and damped with the note.
- **Tone:** an `Svf` low-pass, ramped. Then a fixed key pan (±0.3) and `dsp::soft_limit`.
- **11 macros,** exactly as in the spec.
- **New phrase `pedal`** in `demo.rs`: a left-hand arpeggio and a melody, 2 s per chord, with `Msg::Sustain` lifted and pressed again at each change.

## Files
- `crates/synth-core/src/engines/piano.rs` (with the tables in a `piano/tables.rs` submodule if it grows past about 600 lines), plus `engines/mod.rs` (append `EngineKind::Piano`, and add it to `ALL`, `info()` and `EngineBank`).
- `crates/synth-core/tests/piano.rs`.
- `crates/plugin/src/demo.rs` (`pedal`, and its tempo in `demo::tempo`), `presets.rs` and `crates/demos/src/main.rs` (`SAMPLES`): 5 presets.
- Docs: `docs/instruments/README.md` (status, the row for Hammer, and the `pedal` phrase), `docs/BLUEPRINT.md` (engine list), `README.md` (features and the Controls row), and `scripts/manual_modules.py` (`DESCRIPTIONS`) plus a manual section with an empty `<!-- BEGIN:engine:piano -->` block.

## Tests (write each before its code)
- **Unit tests on the tables:** B, T60 and stretch are smooth (no jump of more than 10 % between neighbouring keys). Strings per key match the spec's ranges.
- Every test in the spec's "Tests that prove it works":
  - pitch at notes 21, 69 and 108;
  - inharmonic partials at note 36, and harmonic at Stiffness 0;
  - Stretch at notes 24, 69 and 100;
  - the strike-point dip at partial 8;
  - velocity → centroid;
  - double decay (2× rate ratio; constant on one string);
  - beating at Unison 0 and 3;
  - keyboard decay;
  - the damper on note 60, and no damper on note 96;
  - the pedal;
  - Soundboard and Resonance energy;
  - the exact onset sample with no click;
  - stability of a 10-note cluster.
- **Budget check:** 32 voices of note 47 (the densest range) render 1 s of audio in under 0.15 s in release mode. Report it in the perf table; as a test, assert a loose bound (under 0.5 s) so it isn't flaky.
- The standard ones: level (−12 to 0 dBFS), no NaN at every macro's ends, no denormal slowdown (flush the rotators below 1e-20), and `no_alloc` (automatic through `EngineKind::ALL`).
- **Phrase:** `pedal` is sorted and balanced (every note-on has its note-off), its pedal presses and lifts alternate, and it ends with the pedal up.

## Acceptance
- The phase 0 definition of done.
- A demo-mode screenshot of the Engine card with Concert Grand (`--card Engine`), looked at: 11 knobs on two rows.
- The 5 presets rendered, spectrograms looked at. The upper partials must fan out sharp of the harmonic grid on low notes. Notes must ring on through the pedal and stop at the lifts. Concert Grand on `dynamics` must show clearly brighter loud chords.
- **Listen** to Concert Grand, Felt Piano and Honky Keys: a piano is judged by ear first. Note anything that sounds like an organ (too harmonic) or a sample loop (too static).
- The perf table gains a Hammer row with the 32-voice figure.

## Don't
- Don't use samples or impulse responses: everything is partials, small tables and filters.
- Don't add a per-voice convolution or a long soundboard reverb; the master reverb is there for room.
- Don't make every string carry all 40 partials: the extra strings stop at 12, or the budget fails.
- Don't change the part's pedal handling in this plan.
