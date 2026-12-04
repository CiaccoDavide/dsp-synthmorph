# Engine plan: Jawari (`sitar`)

**Goal:** a sitar engine: a plucked string with the jawari's buzzing-bridge nonlinearity, chikari drones, 11 sympathetic strings tuned by raga and tonic, and smooth slides for meend. Spec: `docs/instruments/sitar.md`.

## Before this plan
- **Strand (`pluck`) first,** if possible: Jawari reuses its loop structure, pluck shaping and body filters. Move what's shared into `dsp/` (for example `dsp/string.rs`) rather than copying it. If Strand isn't built, write the string here and leave the sharing to Strand's plan.
- **Long tails (D34):** the taraf rings past key-up only as long as the part's release, so drone presets use a long release. The engine reports `finished` once the taraf is below −90 dB, so those voices free early. Add the hook if no earlier engine has (see `engine-drums.md`).

## Scope
- **Main string:** a delay loop with 4-point Lagrange fractional delay, a one-pole loss filter (Damping), and a loop gain from Sustain recomputed as the length changes. Key-up switches to the Mute T60.
- **Jawari:** a displacement-dependent shortening of the loop delay past a threshold, limited to 2 samples, scaled by Jawari and by velocity (fixed internal amount).
- **Pluck:** a sharp pulse comb-filtered by Position, low-passed by Pluck × velocity.
- **Chikari:** two short loops at Sa + 1 and + 2 octaves above the taraf's Sa, struck in `start`.
- **Taraf:** 11 loops tuned from `const` raga masks and Sa (the octave from C4), fed by the main string at a fixed coupling gain, one-way. Retuned when Sa or Raga changes (at the next render call, with the lines' contents kept).
- **Body:** 3 fixed `dsp::Svf` peaks.
- **Slides:** the main delay length ramps per sample across each render call from `ctx.note`.
- **Per-voice Vecs** for all 14 delay lines, sized in `reset` for the sample rate and `SLOTS`.
- **12 macros,** as in the spec.
- **New phrase `meend`:** a slow line at 70 BPM with pitch-bend slides (`Msg::PitchBend`) and legato moves. Its test checks the bends return to 0 and the phrase ends with every note off.

## Files
- `engines/sitar.rs`, `engines/mod.rs` (append `EngineKind::Sitar`), `tests/sitar.rs`; `dsp/string.rs` if shared with Strand.
- `demo.rs` (`meend` and its tempo), presets (5), `SAMPLES` and the docs (`docs/instruments/README.md` with the new phrase, `docs/BLUEPRINT.md`, `README.md`, `scripts/manual_modules.py` with a `<!-- BEGIN:engine:sitar -->` block).
- `drone` in `demo.rs` if no earlier engine added it.

## Tests (write each before its code)
- The spec's tests:
  - pitch at notes 57, 69 and 96;
  - the buzz (high-band energy up 12 dB, fundamental within 5 cents);
  - the bloom (centroid rising after the pluck);
  - taraf tuning within 2 cents on two ragas and two tonics;
  - taraf response to an in-set note against an out-of-set note;
  - meend by pitch bend: target pitch, level kept, no clicks;
  - a legato slide with no new pluck;
  - sustain and mute times;
  - chikari peaks;
  - 30 s of stability at the extremes.
- The standard ones, and `no_alloc` (the three-rate loop must not grow the delay lines: they're sized in `reset`).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Sitar, looked at.
- The 5 presets rendered, spectrograms looked at: on `meend`, the harmonic lines bend smoothly and the jawari's high partials bloom after each pluck; fixed taraf lines stay put under the melody. **Listen to Sitar and Taraf Drone:** the buzz must sound like a bridge, not a distortion.
- The perf table gains a Jawari row (6 voices).

## Don't
- Don't use an all-pass fractional delay in the main loop: it rings under fast slides.
- Don't let the taraf feed back into the main string.
- Don't make the taraf follow the key or the bend.
