# Engine plan: Haze (`haze`)

**Goal:** an engine where each note is up to 32 bands of noise on its harmonics, and one Bandwidth knob moves it continuously from pure tone to breath to wind, with tilt, odd/even, a focus spotlight, onset haze and stereo width. Spec: `docs/instruments/haze.md`.

## Scope
- **Per-partial state** (rotation sine pair, four one-pole states for I and Q, a noise seed) in `Vec`s sized `SLOTS × 32` in `reset`.
- **The I/Q band:** `I·cos φ − Q·sin φ` with `I = c + n·i`, `Q = n·q`. The low-pass noises are scaled to unit RMS for any cutoff, using the closed-form variance of a two-one-pole cascade. The cutoff is set so the band's −3 dB width equals `w = f0 × 10^(−3 + 3b)`.
- **The mix law:** `c = cos x`, `n = sin x / √2`, `x = π/2 · min(b / 0.6, 1)`. Equal power, tested.
- **Per render call** (32 samples): each partial's level (tilt × odd/even × focus), its own bandwidth (`b` plus onset haze, times `1 − a·s_k`), the carrier and noise weights, and the cutoff. Ramp levels and weights across the call.
- **Skip partials** whose centre plus half-width is above 0.45 × the sample rate, or whose level is under −96 dB.
- **Onset haze:** a per-voice decay (Settle) started in `start`.
- **Stereo:** R crossfades from the L form to the quadrature form `I·sin φ + Q·cos φ` with Width.
- **Output:** normalised by `1/√(Σ level²)`, then `soft_limit`.
- **Seeding:** from the slot, the note and the partial number.
- **10 macros,** as in the spec.

## Files
- `engines/haze.rs`, `engines/mod.rs` (append `EngineKind::Haze`), `tests/haze.rs`.
- `tests/common/mod.rs`: a Welch-averaged spectrum helper (`welch(x, size)`) and a −3 dB width measure around a given frequency, if not there yet.
- Presets (5), `SAMPLES` and the docs. `drone` in `demo.rs` if no engine has added it yet.
- `tests/perf.rs`: a Haze row at 16 voices × 32 partials.

## Tests (write each before its code)
- The spec's tests:
  - single-partial pitch;
  - pure partials at Bandwidth 0;
  - the measured band width at 0.8;
  - the spectrum filling in at 1;
  - equal loudness across Bandwidth;
  - the tilt slope;
  - focus level and clarity;
  - onset haze clearing;
  - width at 0 and at 1;
  - no aliasing at note 100;
  - no step on a Bandwidth jump;
  - determinism;
  - stability at every macro's ends.
- A unit test inside `haze.rs`: the scaled low-pass noise has RMS 1 ±5 % at cutoffs of 0.5 Hz, 50 Hz and 5 kHz (over enough samples for each).
- The standard ones, and `no_alloc`.
- **Perf:** 16 voices × 32 partials run at least 3× faster than real time (in the ignored perf test).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Spotlight, looked at.
- The 5 presets rendered, spectrograms looked at: Tide must show sharp harmonic lines blurring into a continuous band and back. Spotlight must show one clear line walking up through a haze. Listen to Breath Flute: the onset must read as breath, not as a click.

## Don't
- Don't build the bands with resonant 2-pole band-pass filters. At the narrow end they need Q in the thousands and their level depends on Q. The I/Q form is exact and cheaper.
- Don't add inharmonic stretch (an open question in the spec).
