# Engine plan: Sympathy (`sympathy`)

**Goal:** an engine where each note is a resonator bank and held notes excite each other's matching partials, one chunk late and independent of slot order. Spec: `docs/instruments/sympathy.md`.

## Before this plan
- **Cross-voice state goes through `begin_chunk` (D35).** If no earlier engine has added the hook, add it here: the trait method `begin_chunk(&mut self, len, busy: &[bool; SLOTS])` (a default no-op), the `EngineBank` accessor, and the call in `Part::render_chunk` before the per-voice loop. Update BLUEPRINT's engine API.

## Scope
- **Per-voice state** in `Vec`s sized `SLOTS × 16` in `reset`:
  - two-pole resonator states and coefficients;
  - drive phasors and their target frequencies;
  - amplitude followers;
  - exciter state (Pluck burst, Strike pulse, Bow noise), seeded from the slot and note;
  - the published state: f0 and 16 amplitudes, written at the end of every `render` call.
- **The snapshot:** `SLOTS × 17` floats, sized in `reset`. `begin_chunk` copies every busy slot's published state into it and marks the others silent.
- **The partner search** once per render call. For each own resonator, find the best (A × w) partner partial among the other slots in the snapshot. Ramp the drive amplitude across the call; phasor frequencies step per call (they are sine drivers, so phase stays continuous).
- **Coefficients:** recomputed per call from the note, Partials, Stretch, Decay, Damping, and Damper after release, then ramped.
- **Release:** stop the Bow and ramp the decay to Damper over 20 ms.
- **The output path:** Buzz (jawari), the odd/even Width split, a one-pole Tone, then `soft_limit`.
- **New phrase `rub`.** `drone` is shared (add it if no engine has yet).
- **12 macros,** as in the spec.
- **A test hook:** `pub(crate)` access to a voice's drive sum and to the snapshot it read, for the order and ended-voice tests. Keep it out of the public API.

## Files
- `engines/sympathy.rs`, `engines/mod.rs` (append `EngineKind::Sympathy`), `tests/sympathy.rs`, plus unit tests inside `sympathy.rs` for the order checks. `engine.rs`, `engines/mod.rs` and `part.rs` for the `begin_chunk` hook, if this engine adds it.
- `demo.rs` (`rub`, and `drone` if new), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - the pitch;
  - one note is identical at Coupling 0 and 1;
  - the fifth's shared partial is up ≥ 6 dB and its unshared partial changes < 1 dB;
  - the minor second's 15.6 Hz beat;
  - Buzz above 4 kHz;
  - order-free (engine unit test: identical buffers; part test: within 0.2 dB);
  - block size 64 vs 1024 within 0.5 dB;
  - an ended voice (`busy` false) stops driving from the next chunk;
  - the Damper T60;
  - the 8-voice unison stress test with no runaway;
  - determinism.
- The standard ones, and `no_alloc` (through `EngineKind::ALL`).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Open Strings, looked at.
- Spectrograms of the 5 presets. On `rub`, the C–G step must show the shared harmonic lines thickening, and the C–D♭ step must show beating (striped) lines. Listen to Open Strings and Tanpura: whether chords "bloom" is a judgement by ear.

## Don't
- Don't read another voice's current-chunk state, even when it happens to be ready. Always go through the `begin_chunk` snapshot, or the sound depends on slot order.
- Don't sum drives from every partner into one resonator. Take the single best match: the max keeps the loop gain below 1.
- Don't exchange audio between voices. Amplitudes and frequencies are enough, and they keep the one-chunk lag inaudible.
