# Engine plan: Shard (`shard`)

**Goal:** an engine that cuts a morphing oscillator into cycle-aligned shards and replays them by chance (repeat, reverse, skip, stutter, gap), then crushes the result, staying in tune with the note. Spec: `docs/instruments/shard.md`.

## Before this plan
- **The buffer is virtual:** the source is a stateless function of (cycle index, phase), so the "buffer" is a read position, not samples. That is what keeps per-voice memory at zero.
- **Read this before adding a filter:** if someone wants one inside the source, it would need state, and then a real buffer of `SLOTS × 2 s` per part. That's about 3.8 MB per part, across 8 parts. Raise it with the user before doing that.

## Scope
- **Per-voice state** in `Vec`s sized in `reset`:
  - the playhead (cycle index, phase, direction);
  - the slice's start cycle and length in cycles;
  - the stutter counter;
  - the action of the current slice;
  - the Edge crossfade state;
  - the sample-and-hold value and counter;
  - left and right decision seeds.
- **The source function** `(wave, morph_pos, phase, dt) -> f32`: `dsp::blep` saw and square, a pulse with sweeping width, a sine wavefolder, and a hard-synced saw.
  - In reverse, evaluate at 1 − φ and negate the BLEP correction's direction, so the edges stay band-limited.
- **The decision at each slice boundary:** one xorshift draw against the cumulative probabilities (scaled to sum ≤ 1). The first slice of a note is forced forward.
- **Splice crossfade:** Edge, a raised cosine. It only runs when the timbre or gain steps (Gap, or Skip with Morph > 0).
- **The output path:** Tone (a one-pole), then Crush (Bits; Rate held, rounded to a multiple of f0 with Rate lock Key, and at most the sample rate), then `soft_limit`.
- **Stereo:** a second decision stream for the right side, which follows the left unless a draw below Width says otherwise.
- **15 macros,** as in the spec.
- **A test hook:** `pub(crate)` access to a log of splice positions and actions. Keep it out of the public API.

## Files
- `engines/shard.rs`, `engines/mod.rs` (append `EngineKind::Shard`), `tests/shard.rs`.
- `demo.rs` (`drone`, if no engine has added it yet), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - clean when calm (pitch and harmonics vs a plain saw);
  - every splice on a whole cycle;
  - stays in tune with Rate lock Key (≥ 90 % harmonic energy);
  - leaves the key with Free (< 70 %);
  - reverse correlation;
  - repeat periodicity;
  - honest probabilities over 4000 boundaries;
  - smooth joins with Edge, and on a sine-like source;
  - Bits levels;
  - Rate changes per second;
  - stereo width at 0 and at 1;
  - stability at every macro's ends;
  - determinism.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Glass Shatter, looked at (15 knobs must fit the card).
- Spectrograms of the 5 presets: Chip Choir must keep clean harmonic lines through the crush, and Glass Shatter must show broken, blocky timbre patches sitting on the same harmonic lines. Listen to Broken Lead and Skip Bass: "in tune however broken" is a judgement by ear.

## Don't
- Don't allocate a sample buffer per voice. The virtual buffer is the design.
- Don't cut anywhere but at cycle boundaries, even for Stutter: sub-cycle cuts break the pitch and click.
- Don't pass Rate above the sample rate to the sample-and-hold, and don't let Rate lock Key round to 0 × f0 on very high notes (use at least 1 × f0).
