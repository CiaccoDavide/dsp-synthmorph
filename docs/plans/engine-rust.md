# Engine plan: Rust (`rust`)

**Goal:** an engine where each note is one cycle on a tape loop exactly one period long, worn a little on every pass (dull, drive, dropouts, print-through, hiss, wow and flutter), with Fresh rewriting the clean cycle to hold the note at an age. Spec: `docs/instruments/rust.md`.

## Scope
- **Per-voice tables:** `SLOTS × 2048` for the tape and `SLOTS × 2048` for the clean cycle, sized in `reset`. The loop length P comes from the note at `start`, capped at 2048.
  - Notes below `sample_rate / 2048` (about 23 Hz at 48 kHz) use 2048 samples, and the read speed makes up the difference.
- **Writing the source** at `start`: `dsp::blep` saw, pulse and square at dt = 2 / P; sine and triangle directly; scaled by the velocity write level. It costs O(P) once per note.
- **Playback:** a fractional read head with 4-point cubic reads. Its speed is `f0 × P / sample_rate`, times the wow and flutter ratio, times the tape-stop factor after release.
- **Write-after-read wear** on each point the head passes: Dull, Drive, Dropouts (a raised-cosine dip that is written as the head moves across it), Print, Hiss with its leak, Fresh, then the ±1.5 soft clip.
  - The wear per pass is `w = P / (sample_rate × Life)`.
  - The constant *k* comes from a test-only helper and is stored as a `const`, checked by a test.
- **Per-voice age:** wow (a smoothed random walk), and flutter (two sines plus jitter) scaled by age.
- **The right head** at an offset of Width × P/4, with its own flutter phase.
- **The output:** a one-pole Tone, then `soft_limit`. Continuous macros ramp across each render call.
- **13 macros,** as in the spec.
- **A test hook:** `pub(crate)` read access to a voice's table, its age and its dropout count. Keep it out of the public API.

## Files
- `engines/rust.rs`, `engines/mod.rs` (append `EngineKind::Rust`), `tests/rust.rs`.
- `demo.rs` (`drone`, if no engine has added it yet), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - clean at the start (pitch and the saw's 2nd harmonic);
  - the treble falls ≥ 20 dB by 4 s;
  - Life in seconds (doubling it, and on two notes);
  - Fresh 1 keeps the spectrum within 0.5 dB;
  - Fresh 0.5 settles;
  - periodic with no noise sources;
  - no seam on a sine;
  - wow grows with age;
  - the tape stop;
  - width;
  - a 30 s corner sweep with no NaN and under 0 dBFS;
  - determinism.
- The standard ones, and `no_alloc`. The `no_alloc` test must play a note that wraps the loop and wears it (hold it for at least 1 s).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Old Cassette, looked at.
- Spectrograms of the 5 presets: Burial must show harmonics fading from the top down, then noise filling in, over the drone's 6 s. Listen to Old Cassette and Melting Lead: whether aging sounds like tape rather than a filter sweep is a judgement by ear.

## Don't
- Don't make the wear per pass a fixed amount. It must scale with P / sample rate, or high notes age dozens of times faster than low ones.
- Don't wear the whole table at the wrap. Wear point by point behind the read head, or there's a seam and a CPU spike every cycle.
- Don't rewrite the tape on a legato move (an open question in the spec).
