# Engine plan: Mesh (`mesh`)

**Goal:** an engine that simulates a small 2-D mass-spring sheet (a finite-difference wave equation with optional stiffness and uneven tension), struck or rubbed at one point and heard at another, tuned exactly to the note and always within its stability limit. Spec: `docs/instruments/mesh.md`.

## Scope
- **Per-voice state** in `Vec`s sized `SLOTS × 160`, three time layers plus the tension weights. Per voice: Nx, Ny, the oversampling factor, λ, μ, the loss coefficients, the exciter state, the decimators, the DC blocker and the Pitch drop energy.
- **Geometry:** `const` (Nx, Ny) per Size and Shape (Square N × N; Oblong ≈ 0.82N × 1.22N; Long ≈ 0.71N × 1.41N; at most 160 nodes). Fixed edges are implicit zeros (padding, not bounds checks).
- **Tuning maths** in its own module, pure and unit-tested: s(m, n); solving λ² and μ² for mode (1,1) = f0 at Stiffness β; the Rayleigh correction for Warp; the CFL check; and choosing the oversampling factor (1, 2, 4 or 8) for the note + 12 st, reducing β if 8× isn't enough.
- **The update:** explicit, one pass per substep. The membrane stencil uses 5 points, and with Stiffness a 13-point L² (L applied twice, through a scratch layer). Then the loss terms. Rotate the three layers by index, not by copying.
- **Exciters:** a Strike raised-cosine pulse (width from Hardness), or Rub, seeded noise through a one-pole low-pass at 500 Hz–8 kHz. Both are injected bilinearly at the Hit point, which moves along the `const` path from the centre to near a corner.
- **Pitch drop:** per render call, measure the grid energy (Σu² + Σ(u − u⁻)²), normalise it by a reference strike, and scale λ² by 1 + Pitch drop × 0.12 × the energy ratio, clamped to the headroom.
- **Pickups:** bilinear reads at the Listen point and its mirror, Width blend, decimation (half-band stages for 2×, 4× and 8×), the DC blocker, the per-Size gain and `soft_limit`.
- **Note start:** clear the layers, fix the geometry and oversampling. **Release:** fade the Rub exciter over 20 ms.
- **12 macros,** as in the spec. Size and Shape are read only at note start.

## Files
- `engines/mesh.rs`, `engines/mesh_tuning.rs` (the maths, with unit tests), `engines/mod.rs` (append `EngineKind::Mesh`), `tests/mesh.rs`.
- Presets (5), `SAMPLES`, `hits` and `drone` if not yet added, and the docs.

## Tests (write each before its code)
- In `mesh_tuning.rs` first:
  - the mode formula against an eigen-decomposition of a 4 × 4 Laplacian (test-only, a hand-written Jacobi);
  - the λ / μ solve hits f0 exactly in the formula;
  - the CFL sweep over every corner, note, bend and sample rate;
  - the Rayleigh correction within 20 cents of the true warped fundamental (from the same test-only eigen solver on a 6 × 6 grid).
- Then the spec's tests:
  - pitch over notes and sample rates;
  - the membrane mode ratios;
  - Shape;
  - Stiffness;
  - Warp;
  - the centre hit;
  - Decay and Damp highs;
  - Rub sustaining and stopping;
  - Pitch drop at 0 and at 1;
  - the 10 s stability sweep;
  - no clicks while moving the points;
  - the level across sizes;
  - determinism.
- The CPU check as an `#[ignore]` test.
- The standard ones, and `no_alloc` (a chord at Size 12 Long with Stiffness 0.9, so 8× oversampling runs on the audio thread).

## Acceptance
- The phase 0 definition of done.
- An Engine card screenshot with Tight Drum, looked at.
- The 5 presets rendered, spectrograms looked at. Sheet Metal must show a dense, inharmonic spread above the fundamental, and Talking Skin a visible downward bend at each hard hit. Listen to Tight Drum and Glass Plate.
- Measure the CPU of 8 voices of Sheet Metal and write it into the spec's budget line.

## Don't
- Don't use an implicit scheme or a matrix solve per sample: an explicit scheme within the CFL limit is enough at these sizes.
- Don't change Size or Shape mid-note: the grid's layout can't change while it rings.
- Don't let the pitch or Stiffness push past the CFL bound to "sound right". Clamp instead.
- Don't add free edges or a stick-slip bow (open questions in the spec).
