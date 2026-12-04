# Decisions

Short records of choices another agent might otherwise re-open. Newest last. Format: what, why, consequence.

## D1. One plugin, many engines, multi-timbral by MIDI channel
- **What:** Synthmorph is one CLAP/VST3 instrument with 8 parts. Each part has its own MIDI channel (or omni) and its own engine.
- **Why:**
  - The user asked for a "multi-instrument" synth.
  - One plugin keeps one UI, one preset system and one build.
  - Splits and layers come from channel and key ranges.
- **Consequence:** every engine must fit the shared `Instrument` API and the 16-macro model.

## D2. Same stack and look as Spectromorph
- **What:** Rust, nih-plug at the pinned rev, egui (glow), cpal + midir for the live app. Spectromorph's theme, knob, cards and preset bar.
- **Why:** they are proven in the sister project: they pass clap-validator and pluginval, and the screenshot pipeline works.
- **Consequence:** keep `Cargo.lock` versions in step with `../dsp-spectrogram` unless there is a reason to move.

## D3. 16 normalized macros per part, named by the engine
- **What:** each part has 16 host parameters `p{n}_m1..m16`, stored 0..1. The selected engine's `MacroSpec`s give them names, ranges, units and curves.
- **Why:** hosts need a fixed parameter list. A table that grew per engine would give 8 parts × every engine × every control.
- **Consequence:**
  - An engine has at most 16 user controls. Deeper settings go in engine-specific choice macros or in the modulation matrix (phase 4).
  - Switching engine resets the part's macros to that engine's defaults (UI and presets).
  - Host automation of `m3` means different things on different engines, which is acceptable.

## D4. Presets store macros by engine-local id, in engine units
- **What:** `"macros": {"1": {"tone": 0.4, "fine": 7.0}}` instead of raw `m1..m16`.
- **Why:** engines can then add, reorder or rescale macros without breaking presets. A missing key falls back to its default.
- **Consequence:** `MacroSpec::id` is append-only and never renamed, just like parameter ids.

## D5. Every engine preallocated per part; switching is an index
- **What:** `EngineBank` holds one instance of every engine for each part, created in `new` / `reset`.
- **Why:** switching engine on the audio thread must not allocate.
- **Consequence:**
  - Memory grows with (engines × parts). An engine with large tables (samples, wavetables) should share them read-only through `Arc` built off the audio thread, not copy them per part.
  - Dispatch is `&mut dyn Instrument` from a `match`. That costs no allocation and one virtual call per voice per block.

## D6. The part owns envelope, velocity, level, pan and bend; the engine makes the raw voice
- **Why:** voice handling stays identical across engines (stealing, kill fade, sustain), and each engine stays small.
- **Consequence:** an engine that needs its own envelopes (FM operators, a filter envelope) keeps them internally and reacts to `start` / `release`. The part's amp envelope still applies on top. Phase 4 adds shared mod envelopes and LFOs.

## D7. Sample-accurate events by splitting the block
- **What:** `Synth::process` renders up to each event's time, applies the event, and continues.
- **Why:** timing is exact and needs no per-sample event checks inside engines.
- **Consequence:** engines must handle `render` calls of any length from 1 sample to `max_block`.

## D8. The UI talks plain values, not nih-plug's normalized values
- **What:** `ParamAccess::norm` is `specs::to_norm(plain)`.
- **Why:** the spec table's log curve differs from nih-plug's skewed range, and the live app has no nih-plug at all.
- **Consequence:** knob travel can differ slightly from a host's generic slider for log params. Values are always exact.

## D9. The Engine choice range is at least 0..1
- **What:** with one engine, the range is 0..1 and the extra value clamps to the last engine.
- **Why:** a range of 0..0 breaks normalization (NaN) and nih-plug.
- **Consequence:** none for users. The range grows as engines are added, and hosts store plain values.
