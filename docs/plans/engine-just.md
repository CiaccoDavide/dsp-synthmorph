# Engine plan: Just (`just`)

**Goal:** a clean oscillator engine whose held notes retune toward pure ratios with each other (adaptive just intonation), from a Lowest, Root or Key reference, with Strength and Retune speed, never drifting and never depending on the order voices render in. Spec: `docs/instruments/just.md`.

## Before this plan
- **Cross-voice state goes through `begin_chunk` (D35).** `Part::render_chunk` renders voice by voice, and a stolen voice gets a kill fade but no `release`. The hook solves both: voices read a snapshot rebuilt once per chunk, and the busy flags show stolen slots. If no earlier engine has added the hook, add it here (see `engine-sympathy.md`) and update BLUEPRINT's engine API.

## Scope
- **The oscillator:** sine, triangle and saw crossfaded by Timbre (`dsp::blep`), then an SVF low-pass (Tone, ramped). Phase reset in `start`.
- **Tables:** the 5-limit and 7-limit interval tables (cents) and the Root score weights, as `const` arrays.
- **Per-slot state** in `Vec`s sized `SLOTS` in `reset`: `key` (rounded note at `start`), `held`, `offset` (current cents) and `target`.
- **The snapshot:** `begin_chunk(len, busy)` rebuilds it. It reads only `held && busy`, and `key`, finds the reference (Lowest, Root or Key) and writes every slot's `target`. `start` and `release` only mark `held`; they run between chunks, so the next `begin_chunk` sees them.
- **Retune:** per piece, `offset += (target − offset) × (1 − exp(−piece / (Retune × sr)))`, ramped across the piece. A new slot's offset starts at its target.
- **Mono and Legato:** Key reference reads the slot's own `round(ctx.note)` in `render` (its own state only).
- **New phrase `cadence`.**
- **7 macros,** as in the spec.

## Files
- `engines/just.rs` (+ `engines/just_tables.rs` for the tables, if it reads better), `engines/mod.rs` (append `EngineKind::Just`), `tests/just.rs`, and unit tests inside `just.rs` (render order, the tables).
- `demo.rs` (`cadence`; and `drone` if no engine has added it yet), presets (5), `SAMPLES` and the docs.
- `engine.rs`, `engines/mod.rs`, `part.rs` and `docs/BLUEPRINT.md` for the `begin_chunk` hook, if this engine adds it (D35).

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
  - render order not mattering (ascending against descending, across a chord change);
  - a stolen voice dropped from the chord from the next chunk;
  - Mono and legato;
  - no step during retune glides;
  - determinism;
  - stability at every macro's ends.
- Unit tests: the interval table matches `1200·log2(ratio) − 100·n` for every entry, to 0.01 cent; the Root scores pick C for {C, E, G}, {E, G, C} and {G, C, E}.
- The standard ones, and `no_alloc` (`begin_chunk` must not allocate: it works on the fixed `SLOTS` arrays).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Slow Settle, looked at.
- The 5 presets rendered, spectrograms looked at: on Slow Settle the harmonics of each chord must visibly bend into line after each change. Listen to Still Organ against the same preset at Strength 0: the beating must be gone.

## Don't
- Don't measure a note's offset from another note's retuned pitch. Every target comes from equal temperament through the table, so there is no drift to correct.
- Don't let `render` read another voice's `offset` or any value written during the current chunk.
- Don't keep released-but-sounding notes in the chord (an open question in the spec).
