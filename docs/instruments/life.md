# Instrument: Life

## Identity
- **Engine id** (lowercase, stable, never renamed): `life`
- **Display name** (short, for chips): `Life`
- **One-line blurb** (shown as a tooltip): "A cellular automaton plays the partials: watch its pattern grow on the spectrogram"

## The sound
Each note runs a one-dimensional cellular automaton: a row of up to 32 cells, each alive or dead. Every cell is a partial. A live cell sounds, a dead one is silent. At every step the whole row is rewritten by the Rule from each cell and its two neighbours, so the chord of partials changes in steps.
- **On the spectrogram** (time across, frequency up), the sound draws the automaton's history: Rule 90 from a single cell draws a Sierpinski triangle, Rule 30 a chaotic, shell-like texture, Rule 184 diagonal "traffic" streaks.
- **Sound:** a stepping, glittering organ whose timbre is never quite the same twice in a bar, but always the same for the same key and velocity. Slow rates give chord changes. Fast rates (20–50 Hz) blur into a buzzing, granular texture.
- **What it's for:** generative pads and arps, "computer music" textures, teaching what rules do, and drawing on the spectrogram.
- **Must never sound like:** random noise. The steps must be audible as steps, each pattern must be clearly the rule's, and cell changes must never click.

## How it works
- **The row:** up to 32 cells in a `u32`, with Cells setting its length. Edges are either a Ring (wrap around) or Walls (dead cells beyond the ends).
- **The step:** for each cell, the 3-bit neighbourhood (left, self, right) picks a bit of the Rule (Wolfram's numbering, 0–255). Bit tricks on the `u32` do the whole row in a few operations.
- **Timing:** each voice steps at Rate Hz from its own note-on. The seed row sounds from the note-on sample, and step k starts at k × sample rate / Rate, accumulated with a fractional remainder so there is no drift.
- **Seeding** (from the note and velocity, so the same key at the same velocity always grows the same pattern):
  - **Single:** one live cell in the middle;
  - **Key:** the row's bits come from a hash of the note and the velocity in 8 steps (so a light and a hard touch grow different patterns);
  - **Random:** half the cells alive, drawn by a xorshift seeded from the note and the velocity step.
- **Mutation:** at each step, with probability Mutation, one cell is flipped. The choice is seeded from the slot and note, so it's deterministic.
- **Revive:** when On, a row that is empty or repeats one of the last 8 rows (a still life or short loop) is reseeded from the seed plus the step count, so the sound keeps evolving.
- **Cells to partials** (Layout):
  - **Harmonic:** cell i is harmonic i + 1;
  - **Odd:** cell i is harmonic 2i + 1 (hollow, clarinet-like);
  - **Ladder:** cell i is at the note + i × Spacing semitones. Evenly spaced on the spectrogram's log axis, so the pattern isn't squashed at the top.
- **Levels:** each partial's target is 1 (alive) or 0 (dead), times a Tilt roll-off: k^(−Tilt) for Harmonic and Odd, and −6 dB × Tilt per octave for Ladder. A cell switching on rises over Fade, and a cell switching off falls over Trail (a raised-cosine ramp, so there are no clicks). A long Trail leaves the pattern's history ringing.
- **Playback:** one recursive sine per cell (as in Prism), with phases seeded per cell so 32 partials don't start in phase. Partials above 0.45 × the sample rate are skipped. The output is scaled by 1 / √(live cells + 1), smoothed, so a full row and a single cell are close in level.
- **Width:** even cells lean left and odd cells lean right.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | rule | Rule | 0–255 | 90 | | int | the automaton's rule: 90 draws triangles, 30 is chaos, 110 is complex, 184 is traffic |
| 2 | rate | Rate | 0.1–50 | 6 | Hz | log | how many generations per second |
| 3 | seed | Seed | Single, Key, Random | Single | | choice | how the first row is made: one cell, from the key and velocity, or scattered |
| 4 | cells | Cells | 8–32 | 32 | | int | how many cells, so how many partials |
| 5 | edges | Edges | Ring, Walls | Ring | | choice | whether the row wraps around |
| 6 | layout | Layout | Harmonic, Odd, Ladder | Ladder | | choice | which partial each cell plays |
| 7 | spacing | Spacing | 0.25–12 | 1 | st | log | Ladder: the interval between neighbouring cells |
| 8 | tilt | Tilt | 0–2 | 0.7 | | linear | how much quieter the higher cells are |
| 9 | fade | Fade | 1–500 | 10 | ms | log | how fast a cell sounds when it comes alive |
| 10 | trail | Trail | 1–3000 | 40 | ms | log | how long a cell rings after it dies: short is crisp, long leaves a haze |
| 11 | mutation | Mutation | 0–1 | 0 | % | linear | the chance per step that one random cell flips |
| 12 | revive | Revive | Off, On | On | | choice | reseeds a row that dies or loops, so the pattern never stops |
| 13 | width | Width | 0–1 | 0.5 | % | linear | spreads neighbouring cells left and right |

## Per-voice behaviour
- **Note start:** the row is seeded, the step clock starts at the note-on sample, and the partial levels jump to the seed row with a Fade rise from 0.
- **Note release:** nothing. The automaton keeps running while the part's amp envelope fades it.
- **Velocity:** loudness (from the part), and with Seed on Key or Random, which pattern grows.
- **Pitch:** the partials follow `ctx.note` per render call, ramped. Legato moves the voice and keeps its row and clock (D12), so a legato line carries one pattern through many notes.
- **Rate:** in Hz, since the engine has no tempo. Route Key to Rate in the matrix to make higher notes step faster.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices.
- **Budget:** up to 32 recursive sines per voice (half of Prism's 64) and a few bit operations per step. 16 voices under 4 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Sierpinski | Rule 90, Single, Ladder 1 st, Rate 6 Hz, Walls: draws a triangle | new: `solo` |
| Rule 30 Organ | Rule 30, Key seed, Harmonic, Rate 3 Hz, Trail 300 ms | chords |
| Traffic | Rule 184, Random seed, Ladder 2 st, Rate 12 Hz: streaks sliding up the spectrum | arp |
| Glider Bass | Rule 110, Key seed, Odd, Cells 16, Rate 8 Hz, Mono | bass |
| Mutant Haze | Rule 22, Mutation 0.3, Trail 2 s, Rate 20 Hz: a granular cloud | drone (shared) |

**New phrase `solo`:** one note (C3, velocity 0.8) held for 8 s, so a single pattern is visible on its own. Shared by Life and Fern: whichever is built first adds it.

## Tests that prove it works
- **Rules (unit tests):** Rule 90 from a single cell gives the first 15 rows of Pascal's triangle mod 2, exactly. Rule 30's centre cell matches the first 16 values of OEIS A051023 (before the 32-cell ring wraps). Rule 184 conserves the number of live cells on a Ring. Rule 204 leaves every row unchanged.
- **The pattern is in the output:** Rule 90, Single, Ladder Spacing 2 st, note 60, Rate 4 Hz, Fade and Trail 1 ms. For 16 steps, an FFT of each step's window (skipping 20 ms at each edge) at each cell's frequency reads back the row: live cells at least 30 dB above dead ones, and every row matches the engine's.
- **Pitch:** Rule 204, Single on cell 0 (a test-only seed), Harmonic: the FFT peak is the note ±5 cents.
- **Step timing:** Rate 10 Hz at 48 kHz: cell changes begin at multiples of 4800 samples from the note-on ±1 sample, with no drift after 200 steps.
- **Seeding:** with Key seed, all 128 notes at velocity 0.8 give 128 different rows, the same note and velocity always give the same row, and velocities 0.2 and 0.9 give different rows.
- **No clicks:** at Fade and Trail 5 ms and Rate 50 Hz, the max sample step stays under the click threshold.
- **Revive:** Rule 0 with Revive On: the 50 ms RMS never falls below −40 dB over 5 s. With Revive Off it is silent after the first step plus Trail.
- **Level:** a full row and a single live cell differ in RMS by under 6 dB.
- **No aliasing:** Harmonic layout at note 100: every FFT peak above −80 dB is a partial below Nyquist.
- **Determinism:** the same phrase renders identically twice, Mutation included.

## Open questions
- Should a part's voices share one automaton (each note shifting a shared row) instead of one per note? It's possible, since the engine owns every voice, but it's a different instrument.
- Is a 0–255 knob usable, or should Rule be a Choice of about 12 named rules? A knob reaches every rule and can be modulated. A Choice is easier to browse.
