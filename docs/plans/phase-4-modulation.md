# Phase 4: shared modulation (done)

**Goal:** every part has its own modulation sources and a small matrix, which every engine gets for free.

## Scope
- **Per part:**
  - 2 extra envelopes (ADSR, per voice) and 2 LFOs (sine, triangle, saw, square and S&H shapes; rate in Hz or tempo-synced; per-voice or global, with phase reset on note);
  - an 8-slot matrix: source → destination, with an amount from −1 to 1.
- **Sources:** velocity, key (centred at C4), mod wheel, pressure, the LFOs, the envelopes, and a random value per note.
- **Destinations:** any macro (in normalized units, clamped), the part's level, pan and pitch (± semitones), and the amp envelope times.
- **Tempo sync:** read the host transport in the plugin. The live app uses a BPM param.
- **The audio thread:** compute modulated macros per voice, per block, into a `[f32; MACROS]` copy in `VoiceCtx`. Use control rate (once per 32 samples) with linear interpolation where engines need it smooth.

## Files
- `synth-core/modulation.rs` (new), `part.rs`, `engine.rs` (`VoiceCtx` carries modulated macros).
- `plugin/specs.rs`: append the mod params per part. That is many params (2 envelopes × 4, 2 LFOs × 4 and 8 slots × 3), so it may be time for groups in the host.
- `ui`: a "Mod" card or a modal. Keep the main window uncluttered.

## Tests
- An LFO at 5 Hz on pitch with ±1 semitone measures 5 Hz vibrato (track the pitch over time by FFT on short windows).
- Velocity → macro: two velocities give two different spectra.
- A mod envelope on Tone sweeps the harmonics. Compare energy at 2f early and late in the note.
- `no_alloc` covers modulation at full matrix use.
- Modulation never pushes a macro outside 0..1.

## Acceptance
- The phase 0 definition of done.
- A preset that relies on modulation, with its demo.
- A screenshot of the mod UI.

## Don't
- Don't modulate host parameters themselves. Modulation is internal and per voice.
