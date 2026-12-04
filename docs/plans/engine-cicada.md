# Engine plan: Cicada (`cicada`)

**Goal:** an insect-song engine: tymbal click trains (or a stridulating scraper) at a rate tied to the note, through a resonant body at the note's pitch, sung by a chorus of up to 8 offset callers in rising and falling phrases. Spec: `docs/instruments/cicada.md`.

## Scope
- **Per-caller state** (pulse phase, rib counter, phrase phase, offsets, pan, noise seed) in `Vec`s sized `SLOTS × 8` in `reset`. Per-voice state: two body resonators (L and R).
- **Clicks:** 4-sample Hann pulses written at fractional times. A click straddles render calls: keep a small per-caller carry of the pulse's remaining samples, so a call boundary never cuts or shifts a click.
- **Timing:** the buckle period is `Divide / f0`, divided by the phrase rate curve and the caller's offset, plus Jitter (seeded). Read per render call and ramped; the next click time is computed from the current period, never re-quantised to the call grid.
- **Stridulate:** tooth period from `Divide / f0`, bent by a per-voice stroke phase at Stroke Hz with ±Sweep × 40 %.
- **Phrase:** per-caller phase at `1 / Phrase`; raised-sine swell for `1 − Rest` of it, silent for the rest. Caller 0 starts at phase 0 and fires its first click at sample 0.
- **Body:** `dsp::svf` band-pass at `note_hz(ctx.note)` with Q = Body, one per side per voice, shared by the voice's callers (each caller is panned before it). Click mixes the raw clicks in.
- **Output:** normalised by `1/√callers` and the body's peak gain, then `soft_limit`.
- **No tempo:** Phrase and Stroke are in seconds and hertz. Tempo-locked calls go through a synced LFO routed to Phrase.
- **14 macros,** as in the spec.

## Files
- `engines/cicada.rs`, `engines/mod.rs` (append `EngineKind::Cicada`), `tests/cicada.rs`.
- `tests/common/mod.rs`: an onset detector (threshold crossing with a hold-off) and a normalised autocorrelation at a lag, if not there yet.
- `demo.rs` (`drone`, if no engine has added it yet), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - the click rate;
  - the body pitch;
  - the exact start sample;
  - ribs count and level;
  - phrase and rest;
  - rise;
  - the stridulation stroke rate and sweep;
  - chorus periodic at 1 and not at 8;
  - width at 0 and at 1;
  - jitter at 0 and at 1;
  - no aliasing at note 108;
  - determinism;
  - stability at every macro's ends.
- **Render-call independence:** the same note rendered in 1-sample, 7-sample and 32-sample calls gives the same output ±1e-6 (clicks straddling calls).
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Summer Field, looked at (14 macros: check the card fits).
- The 5 presets rendered, spectrograms looked at: Summer Field must show the calls as swelling bands that don't line up; Night Cricket must show the chirps of each stroke.
- Listen to all five. Whether Summer Field reads as a field of insects, and not as a synth with tremolo, is a judgement by ear.

## Don't
- Don't make callers of different notes interact (an open question in the spec).
- Don't use samples or wavetables for the clicks: they are Hann pulses, computed.
- Don't give each caller its own body resonator. One body per side per voice is the design (and the budget); Spread moves the callers' click rates, not the body's pitch.
