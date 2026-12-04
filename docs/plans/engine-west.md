# Engine plan: Fold (`west`)

**Goal:** a west-coast engine: a complex oscillator (modulator into carrier by FM, AM and fold modulation), an antialiased wavefolder, and a vactrol low-pass gate that pings on note start. Spec: `docs/instruments/west.md`.

## Before this plan
- **One-shots:** Ping mode is a one-shot that relies on a long part release. Kit (`drums`) asks for an `Instrument::finished` call to free such voices early. If the user has decided on it, use it here (a voice is finished when the vactrol is below −80 dB in Ping mode). If not, ship with long releases in the presets and leave the question open.

## Scope
- **Oscillators:** the modulator (sine, or `dsp::blep` triangle, saw and square) at the ratio choice × Mod fine, and the sine-to-triangle carrier. Phases in cycles, reset in `start`.
- **Modulation:** through-zero phase modulation (FM), AM, and Mod → fold, all ramped across the render call.
- **The folder:** `sin(π/2 × g × (x + Symmetry))` with first-order ADAA (its antiderivative is a cosine; fall back to the direct value when the input barely moves), then a DC blocker.
- **2× oversampling:** oscillators, folder and the gate's filter run at twice the rate, decimated by a polyphase halfband IIR. The 2× scratch buffers are sized in `reset` from `max_block` (no allocation in `render`).
- **The low-pass gate:** a `dsp::Svf` low-pass and a VCA from one vactrol value, per LPG mode, with Resonance capped at Q 2.
- **The vactrol:** an asymmetric one-pole (3 ms charge, Decay discharge, the time constant growing to 3× near zero), driven by a 5 ms ping in `start` and, in Hold, by the held key until `release`.
- **15 macros,** as in the spec.
- **New phrase `steps`** (`demo.rs`), as described in the spec.

## Files
- `engines/west.rs`, a small halfband decimator in `dsp/halfband.rs` (the first engine to oversample; others can reuse it), `engines/mod.rs` (append `EngineKind::West`), `tests/west.rs`.
- `demo.rs` (`steps`, with its tempo in `demo::tempo`), presets (5), `SAMPLES` and the docs.
- If `Instrument::finished` exists by then: implement it for Ping mode.

## Tests (write each before its code)
- The spec's tests:
  - pitch and a clean sine with everything off;
  - the centroid rising with Fold;
  - even harmonics only with Symmetry;
  - the FM sideband against J1;
  - aliasing at note 96, Fold 1;
  - the ping's peak time and decay;
  - the vactrol's non-exponential tail;
  - the three LPG modes;
  - Hold staying open;
  - Vel → strike;
  - 16 clean repeats.
- A unit test for the halfband: at least 60 dB of rejection above 0.55 × the output Nyquist, under 0.1 dB of ripple below 0.4 ×.
- The standard ones, and `no_alloc` (the 2× buffers must not grow across `no_alloc`'s sample rates and block sizes).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Bongo Ping, looked at. With 15 macros it wraps to three rows; check it fits.
- The 5 presets rendered, spectrograms looked at: bright onsets whose top closes down faster than their bottom (Both mode), dense folded harmonics with no mirror-image lines (aliasing) on high notes. Listen to Bongo Ping and Growl Lead.
- Every Ping preset's part release is at least 2 × Decay, so the gate is never cut.
- The perf table gains a Fold row.

## Don't
- Don't add an ordinary filter with its own envelope: the gate is the filter.
- Don't fold without antialiasing, even as a "lo-fi" option.
- Don't let Resonance self-oscillate.
