# Instrument: Mesh

## Identity
- **Engine id** (lowercase, stable, never renamed): `mesh`
- **Display name** (short, for chips): `Mesh`
- **One-line blurb** (shown as a tooltip): "A small vibrating sheet, struck or rubbed: from drumhead to sheet metal"

## The sound
Each note is a small square or oblong sheet, simulated as a grid of masses joined by springs. You strike it, or rub it, at one point and listen at another.
- **Loose and damped:** tom- and tabla-like skins with a clear pitch, where a hard hit makes the pitch drop.
- **Stiffer:** gongs, steel plates and thunder-sheet rumbles, with dense, inharmonic partials that spread upward.
- **Rubbed:** singing glass plates and bowed-metal drones.
- Moving the hit and listen points changes which modes you hear, the way a drummer moves from the centre to the edge.
- **What it's for:** melodic and pitched percussion, metallic hits, bowed drones, sound design.
- **Must never sound like:** a harmonic oscillator (the modes must be close to a square membrane's: 1, 1.58, 2, 2.24, …), or a blown-up simulation. It stays bounded at every setting.

## How it works
- **The grid:** Nx × Ny moving nodes with fixed (clamped) edges. Size sets the nodes per side (4 to 12) and Shape the aspect ratio (Square N × N, Oblong ≈ 2:3, Long ≈ 1:2, with about the same node count). Three time layers per voice (now, previous, next), at most 160 nodes each.
- **The update:** an explicit finite-difference scheme per sample, using the 5-point Laplacian L:
  - u⁺ = 2u − u⁻ + λ² c²ᵣ (L u) − μ² (L² u) − losses;
  - λ is the Courant number (wave speed), set from the note;
  - c²ᵣ is the per-node relative tension from Warp: 1 everywhere at Warp 0, up to 1.8× tighter at the centre and 0.2× at the corners (or the reverse) at the ends of its range;
  - μ is the stiffness (a plate's bending term), from Stiffness;
  - the losses are a frequency-independent term (Decay) and a term on the Laplacian of the velocity (Damp highs).
- **Tuning:** the discrete modes are known exactly. Mode (m, n) satisfies 4 sin²(ω Δt / 2) = λ² s + μ² s², with s = 4 sin²(mπ / 2(Nx + 1)) + 4 sin²(nπ / 2(Ny + 1)).
  - λ and μ are solved so that mode (1, 1) lands on the note.
  - Stiffness β is the share of the fundamental's restoring force that comes from bending: 0 is a pure membrane, and 0.9 a plate whose upper modes spread upward.
  - With Warp, the tuning is corrected by a first-order (Rayleigh) estimate over the unwarped fundamental's shape. It's a sum over the nodes, done when Size, Shape or Warp change.
- **Stability (CFL):** the scheme is stable when 8 λ² max(c²ᵣ) + 64 μ² ≤ 4. The engine keeps it under 3.8.
  - At note start it chooses an oversampling factor of 1, 2, 4 or 8 (substeps per sample) for the note plus 12 semitones of headroom (for bend, glide and Pitch drop).
  - For a membrane on an 8 × 8 grid at 48 kHz, 1× covers notes up to 2.67 kHz (note 100), so most notes cost one step per sample.
  - If 8× isn't enough (very high notes with high Stiffness), Stiffness is reduced for that note. If the pitch is pushed past the headroom, λ is clamped: the pitch stops rising instead of the grid blowing up.
  - Substeps are decimated by half-band filters.
- **Exciters at the Hit point:** the force is spread over the 4 nearest nodes (bilinear), so the point moves smoothly.
  - **Strike:** a raised-cosine force pulse, 5 ms wide (soft) to 0.2 ms (hard), set by Hardness.
  - **Rub:** seeded noise, low-passed at 500 Hz to 8 kHz (Hardness), pushed in for as long as the key is held.
- **Pitch drop:** the tension rises with the grid's energy (measured per render call). A hard strike starts up to 1 semitone sharp and falls as the sheet calms down, like a real drum.
- **Pickups:** bilinear reads at the Listen point (left) and its mirror image (right). Width blends from mono to that pair. Then a 20 Hz DC blocker, the output gain (normalised per Size so sizes are similar in level) and `soft_limit`.
- **Points:** Hit and Listen run along a path from the exact centre (0) to near a corner, off the diagonals (1), so 1 excites every mode.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | size | Size | 4–12 | 8 | | int | nodes per side: few, clear modes, or many, dense ones (read at note start) |
| 2 | shape | Shape | Square, Oblong, Long | Square | | choice | the sheet's proportions, which spaces its modes differently (read at note start) |
| 3 | excite | Excite | Strike, Rub | Strike | | choice | hit it once, or rub it for as long as the key is held |
| 4 | hardness | Hardness | 0–1 | 0.5 | % | linear | a soft beater or a hard stick; for Rub, a soft cloth or a rough one |
| 5 | hit | Hit point | 0–1 | 0.4 | % | linear | where it's struck: 0 is the centre (fewer modes), 1 near a corner (all modes) |
| 6 | listen | Listen point | 0–1 | 0.7 | % | linear | where it's heard from, like moving a microphone |
| 7 | decay | Decay | 0.05–20 | 1.5 | s | log | how long the fundamental rings |
| 8 | damphi | Damp highs | 0–1 | 0.4 | % | linear | how much faster the upper modes die: dull skin or bright metal |
| 9 | stiff | Stiffness | 0–0.9 | 0 | | linear | from a drumhead to a metal plate: the upper modes spread apart |
| 10 | warp | Warp | −1–1 | 0 | | linear | uneven tension: a tighter centre, or tighter edges; irregular, bell-like modes |
| 11 | pdrop | Pitch drop | 0–1 | 0.3 | % | linear | how far a hard hit starts sharp and settles, like a tom |
| 12 | width | Width | 0–1 | 0.5 | % | linear | listens at two mirrored points, for stereo |

## Per-voice behaviour
- **Note start:** the grid is cleared. Size, Shape and the oversampling factor are fixed for the note. A Strike pulse starts on the note-on sample.
- **Note release:** Rub stops (a 20 ms fade of the exciter). Strike: nothing. The part's amp envelope fades the voice.
- **Velocity:** loudness (from the part), and the energy that drives Pitch drop, so hard hits drop further. Presets route Velocity to Hardness.
- **Pitch:** λ and μ follow `ctx.note` per render call, ramped, so bend and glide retune the ringing sheet within the 12-semitone headroom. Legato moves a ringing sheet without a new strike (D12).

## Polyphony and CPU
- **Typical use:** 4 to 8 voices.
- **Budget:** an 8 × 8 grid is 64 nodes per sample, about 10 flops each for a membrane and 25 with Stiffness (a 13-point stencil). 8 voices of 8 × 8 at 1× under 8 % of one M2 core with Stiffness 0, and under 15 % with Stiffness. Size 12 costs about 2.3× Size 8. Write the inner loop to auto-vectorise (rows contiguous, no bounds checks in the stencil).
- **Memory:** 3 × 160 nodes + 160 tension weights per slot, so trivial.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Tight Drum | Square 6, Decay 0.6 s, Damp highs 0.7, Pitch drop 0.5, Hit 0.3 | hits (planned) |
| Talking Skin | Oblong 8, Pitch drop 1, Decay 1 s, Velocity → Hardness | bass |
| Sheet Metal | Long 12, Stiffness 0.7, Warp 0.6, Decay 6 s, Damp highs 0.1 | hits (planned) |
| Glass Plate | Rub, Square 10, Stiffness 0.5, Hardness 0.3, slow attack | drone (shared) |
| Mallet Mesh | Square 8, Stiffness 0.2, Hit 0.8, Decay 2 s: a soft, inharmonic mallet keyboard | chords |

## Tests that prove it works
- **Pitch:** Strike, Size 8, Stiffness 0, Warp 0, Hit 1: the lowest FFT peak is the note ±5 cents for notes 36, 57, 84 and 108 (oversampled), at 44.1, 48 and 96 kHz.
- **Membrane modes:** Square 8, Stiffness 0: the next 3 peaks match the discrete formula for modes (1,2), (2,2) and (1,3) ±10 cents. Their ratios to f0 are within 5 % of the continuous membrane's 1.58, 2.00 and 2.24 (the 8 × 8 grid gives about 1.56, 1.97 and 2.16).
- **Shape:** Long gives a different second-mode ratio from Square (at least 50 cents apart), matching the formula ±10 cents.
- **Stiffness:** at 0.6, the (2,2) / (1,1) ratio is at least 100 cents wider than at 0, and f0 is still ±5 cents.
- **Warp:** at Warp ±1, f0 is within ±20 cents of the note (the Rayleigh correction), and the mode ratios differ from Warp 0 by at least 30 cents for at least 2 of the first 4 modes.
- **Centre hit:** at Hit 0, modes (1,2) and (2,1) are at least 30 dB lower than at Hit 1.
- **Decay:** the fundamental's T60 is Decay ±10 % (Damp highs 0). At Damp highs 1, the T60 of the mode nearest 4 × f0 is at most ⅓ of the fundamental's.
- **Rub sustains:** the level at 3 s is within 3 dB of the level at 0.5 s. After release, the output falls by 60 dB within Decay × 1.2.
- **Pitch drop:** velocity 1, Pitch drop 1: the pitch in the first 30 ms is at least 50 cents above the pitch at 1 s. At Pitch drop 0 the difference is under 2 cents.
- **CFL always holds:** a unit test sweeps every Size, Shape, Stiffness and Warp corner, every note 0–127, a +24 semitone bend and 44.1, 48 and 96 kHz, and checks 8 λ² max(c²ᵣ) + 64 μ² ≤ 3.8 per substep.
- **Stable:** the same sweep rendered for 10 s with Rub at velocity 1: finite and below 0 dBFS.
- **No clicks:** sweeping Hit and Listen from 0 to 1 over 100 ms while ringing keeps the max sample step under the click threshold.
- **Level:** Size 4, 8 and 12 strikes peak within ±4 dB of each other.
- **Determinism:** the same phrase renders identically twice.
- **CPU (ignored in CI, run by hand):** 8 voices of 8 × 8 for 10 s render faster than 12× real time in release.

## Open questions
- Should the edges be selectable (clamped like a drum, free like a hanging plate)? Free edges change the modes a lot, but complicate tuning and stability.
- Should Rub be a real stick-slip bow, as in Hollow's Bow, instead of filtered noise? It would sing more, but risks instability on a 2-D grid.
