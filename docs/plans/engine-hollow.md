# Engine plan: Hollow (`hollow`)

**Goal:** a modal engine where objects are struck, bowed or blown, and Material morphs continuously from wood to glass to metal. Spec: `docs/instruments/hollow.md`.

## Scope
- **Mode tables** in `const` arrays: 24 ratios, relative decays and levels each, for wood (a free bar), glass (a plate) and metal (a bell or gong). Material interpolates between them in log-ratio.
- **Up to 24 two-pole resonators per voice** (Modes sets the count). Coefficients are recomputed per render call from the note, Material, Size, Decay and Inharmonic, then ramped.
- **Exciters:**
  - **Strike:** a raised-cosine mallet; Hardness × velocity sets its width.
  - **Bow:** stick-slip friction. The bow velocity against the summed resonator velocity, through a friction curve set by Bow pressure, fed back per sample.
  - **Blow:** breath noise, band-passed near the fundamental.
- **Position weighting, Release damp in `release`,** and a resonator reset on Strike starts only.
- **New phrase `hits`.** `drone` is shared with Swarm and Orbit.
- **11 macros,** as in the spec.

## Files
- `engines/hollow.rs` (+ `engines/hollow_modes.rs` for the tables), `engines/mod.rs` (append `EngineKind::Hollow`), `tests/hollow.rs`.
- `demo.rs` (`hits`, and `drone` if new), presets (5), `SAMPLES` and the docs.

## Tests (write each before its code)
- The spec's tests:
  - pitch;
  - the mode ratios at material 0, 1 and 0.25;
  - the decay ratio across materials;
  - the Size T60;
  - the centre-position odd-mode cancellation;
  - a bow sustaining;
  - bow stability at maximum pressure for every material;
  - no step on a Material jump;
  - Release damp at 0 and at 1.
- The standard ones, and `no_alloc`.

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Glass Bowl, looked at.
- The 5 presets rendered, spectrograms looked at: Bowed Metal's slow material morph shows partials bending. Listen to Wood Marimba and Bowed Metal.

## Don't
- Don't add a coupled body resonator (an open question in the spec).
