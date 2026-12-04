# Engine plan: Just (`just`)

**Goal:** a clean oscillator engine whose held notes retune toward pure ratios with each other (adaptive just intonation), from a Lowest, Root or Key reference, with Strength and Retune speed, never drifting and never depending on the order voices render in. Spec: `docs/instruments/just.md`.

## Before this plan
- **Cross-voice state is new.** Just is the first engine whose voices depend on each other. Two facts from `part.rs` shape the design:
  - `Part::render_chunk` renders voice by voice: each voice renders its whole chunk, in `CONTROL` pieces, before the next voice starts. So one voice reading another's live state would see a value from this chunk or the last, depending on slot order.
  - A stolen voice (`alloc.note_on` → `steal`, and `AllNotesOff`) gets a kill fade but no `release`. The engine can't see it stop.
- **The choice to confirm with the user:**
  - **A (no API change, recommended):** the snapshot and sample-clock rules in the spec. The engine stays self-contained; the cost is about 60 lines of bookkeeping and a ghost that lingers up to 1024 samples after a steal.
  - **B:** a new `Instrument::stop(voice)` with a default no-op, called by the part when a slot is killed by a steal or All notes off. Simpler engines, but it changes the engine API (a DECISIONS entry and a BLUEPRINT update). If Kit's plan already changes the voice lifecycle API, do B with it.
- **Either way, add a decision to `docs/DECISIONS.md`:** "Engines that share state across voices read only a snapshot rebuilt between chunks, never another voice's live state." Later engines (a shared-amp Bloom, interacting Swarm flocks) will need the same rule.

## Scope
- **The oscillator:** sine, triangle and saw crossfaded by Timbre (`dsp::blep`), then an SVF low-pass (Tone, ramped). Phase reset in `start`.
- **Tables:** the 5-limit and 7-limit interval tables (cents) and the Root score weights, as `const` arrays.
- **Per-slot state** in `Vec`s sized `SLOTS` in `reset`: `key` (rounded note at `start`), `held`, `born` and `rendered` (the sample clock), `offset` (current cents), and two snapshot targets (`target_old`, `target_new`).
- **The snapshot:** `rebuild()` reads only `held`, `key` and the ghost test, finds the reference (Lowest, Root or Key) and writes every slot's target. It is called:
  - in `start` (after marking the new slot held) and in `release` (after unmarking);
  - from `render`, when the clock crosses a multiple of 1024 samples. The new targets take effect from that clock time: a voice uses `target_new` for pieces starting at or after it, and `target_old` before. Pieces start at the same offsets for every voice, so all voices switch at the same sample.
- **The ghost test:** `born[v] + rendered[v] < clock − max_block` means slot *v* stopped sounding without a `release`. Leave it out of the chord.
- **Retune:** per piece, `offset += (target − offset) × (1 − exp(−piece / (Retune × sr)))`, ramped across the piece. A new slot's offset starts at its target.
- **Mono and Legato:** Key reference reads the slot's own `round(ctx.note)` in `render` (its own state only).
- **New phrase `cadence`.**
- **7 macros,** as in the spec.

## Files
- `engines/just.rs` (+ `engines/just_tables.rs` for the tables, if it reads better), `engines/mod.rs` (append `EngineKind::Just`), `tests/just.rs`, and unit tests inside `just.rs` (render order, rebuild timing, the tables).
- `demo.rs` (`cadence`; and `drone` if no engine has added it yet), presets (5), `SAMPLES` and the docs.
- `docs/DECISIONS.md` (the cross-voice rule). If option B: `engine.rs`, `part.rs` and `docs/BLUEPRINT.md` too.

## Tests (write each before its code)
- The spec's tests:
  - one note stays put;
  - the major triad offsets;
  - **the beating stops:** two peaks and a 6 dB swing at Strength 0, one peak and under 1 dB at Strength 1;
  - Strength 0.5;
  - Root reading C/E from C;
  - Key ignoring the rest of the chord;
  - the 7-limit seventh;
  - the Retune time constant;
  - new notes starting in tune;
  - no drift over 10 rounds of `cadence`;
  - render order not mattering (ascending against descending, across a rebuild);
  - ghosts dropped after a steal;
  - Mono and legato;
  - no step during retune glides;
  - determinism;
  - stability at every macro's ends.
- Unit tests: the interval table matches `1200·log2(ratio) − 100·n` for every entry, to 0.01 cent; the Root scores pick C for {C, E, G}, {E, G, C} and {G, C, E}.
- The standard ones, and `no_alloc` (`rebuild` must not allocate: it works on the fixed `SLOTS` arrays).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Slow Settle, looked at.
- The 5 presets rendered, spectrograms looked at: on Slow Settle the harmonics of each chord must visibly bend into line after each change. Listen to Still Organ against the same preset at Strength 0: the beating must be gone.
- The new decision in `docs/DECISIONS.md`.

## Don't
- Don't measure a note's offset from another note's retuned pitch. Every target comes from equal temperament through the table, so there is no drift to correct.
- Don't let `render` read another voice's `offset` or any value written during the current chunk.
- Don't keep released-but-sounding notes in the chord (an open question in the spec).
