# Phase 5: the reference engine "Analog" (done)

**Goal:** a real virtual-analog engine that proves the engine API end to end and serves as the model for the user's instruments.

## Scope
- **Two oscillators** (saw, square with PWM, triangle; polyBLEP antialiasing), plus a sub (square, −1 octave) and noise.
- **Detune and mix:** osc 2 can be detuned in semitones and cents. A mix control sets the balance.
- **Filter:** a ZDF state-variable filter (LP, BP and HP) or a 4-pole ladder, per voice, with key tracking. Its own envelope lives inside the engine (D6), with an env amount.
- **Macros** (at most 16). A suggested set:
  wave1, wave2, pw, detune, mix, sub, noise, cutoff (log Hz), resonance, env amount, f.attack, f.decay, f.sustain, f.release, keytrack, drive.
- **Factory presets (4–6):** bass, lead, pad, brass, pluck. Each needs a demo sample.

## Files
- `synth-core/src/engines/analog.rs` (+ `dsp/` helpers if useful: `blep.rs`, `svf.rs`)
- `engines/mod.rs`: append `EngineKind::Analog` and add it to the bank. Follow `.claude/skills/add-instrument-engine`.

## Tests (golden)
- **Pitch:** every waveform measures the note's fundamental within 1 cent.
- **Aliasing:** a saw at 4 kHz and 48 kHz has every component that falls below f0 (aliased) at least 60 dB down.
- **Filter:** cutoff at 1 kHz with no resonance makes the LP response −3 dB ±1.5 dB at 1 kHz, and −24 dB or less at 4 kHz for the ladder (−12 dB for the SVF).
- **Resonance at maximum** stays finite and doesn't blow up (no NaN or inf after 10 s).
- **Denormals:** a silent tail costs no more CPU than playing. Test it, or flush to zero in the engine.
- `no_alloc` covers it, through `EngineKind::ALL`.

## Acceptance
- The phase 0 definition of done.
- Screenshots of the Engine card with Analog.
- The gallery regenerated, with spectrograms looked at for every new preset.

## Don't
- Don't add an amp envelope inside the engine. The part has one.
