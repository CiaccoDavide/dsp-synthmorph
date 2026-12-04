# Engine plan: Helix (`helix`)

**Goal:** a stereo-field engine where each note is 1–6 pairs of oscillators whose left/right phase difference turns at the Twist rate (Spin or Swing), with a mid/side mono guard so the mono sum never cancels. Spec: `docs/instruments/helix.md`.

## Scope
- **Per-strand state** (centre phase `φ`, twist angle `θ`) in `Vec`s sized `SLOTS × 6` in `reset`.
- **Oscillators:** sine (a phase accumulator and `sin`, or a rotation pair), or polyBLEP triangle and saw from `dsp::blep`, evaluated at `φ ± θ/2`. The BLEP step size is each side's own rate (`f/sr ± twist/(2 sr)`).
- **θ:** integrated per sample, never reset after `start`. Spin adds `±2π · twist_j / sr`; Swing keeps its own phase `ψ` and uses `θ = π sin ψ`. Twist, ratio and track are read per render call and ramped.
- **The guard:** sum the strands into L and R, then `M' = M + Guard·S`, `S' = Width·S`, scaled by `1 / max(1, Guard + Width)`. Guard and Width are ramped across the call.
- **Fan:** an engine-wide angle, advanced by 137.5° and wrapped to 0..360° in each `start` (event time, between render chunks, so render order can't change it). Storing the wrapped angle, not a note count, keeps it exact in `f32` however long the session. The voice's start angle is `Start + Fan × angle`.
- **13 macros,** as in the spec.

## Files
- `engines/helix.rs`, `engines/mod.rs` (append `EngineKind::Helix`), `tests/helix.rs`.
- `tests/common/mod.rs`: helpers for an RMS envelope in frames, and the L/R phase difference at a frequency (from the cross-spectrum), if not there yet.
- `demo.rs` (`drone`, if no engine has added it yet), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - pitch at Width 0;
  - twist as a binaural offset, and Counter swapping it;
  - **the mono sum:** unguarded dips, guarded floors at 0.3 and 0.6, flat at 1;
  - the guard keeping the spin;
  - Swing never turning round;
  - Width 0 giving L == R;
  - the level cap at Guard 1 and Width 1;
  - saw harmonics spinning faster;
  - strand levels;
  - Fan angles;
  - no step on a Twist jump or a Direction switch;
  - determinism;
  - stability at every macro's ends.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Orbit Pad, looked at.
- The 5 presets rendered, spectrograms looked at. Render Orbit Pad and Binaural Drone to mono too, and listen to both: the mono version must keep playing, with only a gentle swell.
- Listen to Orbit Pad and Helix Lead on headphones: the motion must read as turning around the head, not as panning.
- If the UI has (or gains) a vectorscope, a screenshot of Binaural Drone on it. Not required.

## Don't
- Don't apply the guard per strand or per harmonic. One linear mid/side matrix on the sum guards every component at once.
- Don't add L/R frequency ratios (an open question in the spec).
- Don't add a tempo input to the engine. Tempo-locked motion goes through a synced LFO on Twist.
