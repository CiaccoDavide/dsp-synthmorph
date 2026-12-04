# Engine plan: Strand (`pluck`)

**Goal:** a plucked-string engine (extended Karplus–Strong) with exact tuning, pluck position, stiffness, body and a mute. Spec: `docs/instruments/pluck.md`.

## Scope
- **Per-voice delay lines,** sized in `reset` for MIDI 24 at the current sample rate (and for the second string).
- **Fractional delay** by a first-order Thiran all-pass, so tuning is exact at every note.
- **The loop filter:** a two-tap loss filter (Damping), with the loop gain from the Sustain T60 per note. Key-up switches to the Mute T60. Stiffness adds an all-pass in the loop.
- **Excitation:** a noise/pulse blend (Pick), comb-filtered by Position and low-passed by Hardness × velocity.
- **The second, detuned string** (Detune > 0), and 3 fixed body peaks (`dsp::Svf` BP) mixed by Body.
- **9 macros,** as in the spec.

## Files
- `engines/pluck.rs`, `engines/mod.rs` (append `EngineKind::Pluck`), `tests/pluck.rs`.
- Presets (6), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - pitch at notes 69, 96 and 108 (±1 cent);
  - sustain and damping times;
  - the position notch;
  - stiffness inharmonicity;
  - the mute time;
  - a clean restart on a reused slot;
  - 30 s of stability at maximum sustain.
- The standard ones, and `no_alloc` (the delay lines must not grow when the sample rate changes in `no_alloc`'s three-rate loop: they're sized in `reset`).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Nylon, looked at.
- The 6 presets rendered, spectrograms looked at: harmonic lines fading top-down, with no stuck notes. Listen to Nylon and Koto.

## Don't
- Don't strum inside the engine. Staggered chords belong in the phrase.
