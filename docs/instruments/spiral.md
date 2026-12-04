# Instrument: Spiral

## Identity
- **Engine id** (lowercase, stable, never renamed): `spiral`
- **Display name** (short, for chips): `Spiral`
- **One-line blurb** (shown as a tooltip): "Partials placed by number series: primes, Fibonacci, golden ratio, square roots, and morphs between them"

## The sound
An additive engine whose partials sit on a number series instead of the harmonic series. Every series starts at 1, so the note is always the lowest partial and the pitch stays clear. What lies above it changes:
- **Harmonic:** 1, 2, 3, 4…: an organ, the familiar reference.
- **Prime:** 1, 2, 3, 5, 7, 11, 13…: the harmonic series with every composite removed. Clean and consonant at the bottom, and strangely gappy above. Hollow, like a stopped pipe that forgot some rules.
- **Fibonacci:** 1, 2, 3, 5, 8, 13, 21…: sparse and self-similar, each partial about 1.618× the last. Wide-open bells.
- **Golden:** powers of √φ (1, 1.272, 1.618, 2.058…): dense and fully inharmonic. Gongs and glass.
- **Root:** √1, √2, √3, √4…: a cluster that thickens as it rises, with harmonic anchors at 2, 3 and 4 (k = 4, 9, 16). Shimmering drones.
- **Morph** slides every partial in log frequency from one series to another, so a pad can drift from an organ into a bell.
- **What it's for:** bells, gongs, glassy keys, strange-but-consonant pads and drones.
- **Must never sound like:** random inharmonic mush. Each series has its own recognisable colour, and the morph must glide, never jump.

## How it works
- **Up to 32 sine partials per voice,** as recursive oscillators (a rotation pair, renormalised per render call). This is Prism's oscillator bank: share it.
- **Series tables:** `const` arrays of 32 ratios each, computed by hand or by a `const fn`:
  - Harmonic `k`; Prime `1, 2, 3, 5, …, 127` (1 then the first 31 primes); Fibonacci `1, 2, 3, 5, 8, …` (F(k+1)); Golden `φ^((k−1)/2)`; Root `√k`.
- **Morph:** partial *k*'s ratio is `exp((1 − m)·ln A_k + m·ln B_k)` between Series A and Series B. Frequencies are ramped across each render call and phases stay continuous, so moving Morph never clicks.
- **Fold:** with Fold `n > 0`, any partial above `2^n × f0` is moved down by whole octaves until it is below that. Prime folded into one octave is an 11- and 13-limit just chord; Fibonacci folded is a cluster around the fifth and the sixth.
- **Amplitude:** `k^(−tilt)` by partial number (not by frequency, so every series has the same balance).
- **Decay per partial:** each partial has its own exponential decay with T60 `Decay × r_k^(−decay tilt)`, where `r_k` is its ratio. Higher partials die faster, as in a struck bell. At Decay 60 s the partials effectively sustain and the part's amp envelope shapes the note.
- **Shimmer:** each partial is detuned by a seeded ±Shimmer cents, positive in L and negative in R, so it beats slowly between the channels.
- **Spread:** odd partial numbers lean left and even ones right.
- **Phases:** at note start each partial's phase is a seeded random value (from the slot, the note and *k*). Thirty-two partials in phase make a hard click and a high crest factor; seeded phases keep the attack smooth and repeatable.
- **Efficiency:** partials above Nyquist or under −96 dB are skipped. Fibonacci and Golden thin out fast: at most about 12 of their partials are below Nyquist.
- **Output:** normalised by `1/√(Σ a_k²)` over the audible partials, then `soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | seriesa | Series A | Harmonic, Prime, Fibonacci, Golden, Root | Prime | | choice | the series at Morph 0 |
| 2 | seriesb | Series B | Harmonic, Prime, Fibonacci, Golden, Root | Golden | | choice | the series at Morph 1 |
| 3 | morph | Morph | 0–1 | 0 | % | linear | slides every partial from Series A to Series B |
| 4 | count | Partials | 1–32 | 16 | | int | how many partials |
| 5 | tilt | Tilt | 0–3 | 1 | | linear | the slope of the spectrum: bright to dark |
| 6 | fold | Fold | 0–6 | 0 | oct | int | folds partials down into this many octaves (0 = off) |
| 7 | decay | Decay | 0.05–60 | 60 | s | log | how long the lowest partial rings (60 = sustains) |
| 8 | decaytilt | Decay tilt | 0–2 | 0.5 | | linear | how much faster the higher partials die |
| 9 | shimmer | Shimmer | 0–20 | 0 | ct | linear | each partial is detuned a little, opposite in L and R |
| 10 | spread | Spread | 0–1 | 0 | % | linear | odd partials go left, even go right |

## Per-voice behaviour
- **Note start:** seeded phases and shimmer offsets (slot and note); every partial's decay starts at full level.
- **Note release:** nothing. The part's amp envelope ends the note; the partial decays keep running.
- **Velocity:** loudness only (part). Presets route velocity to Tilt (harder is brighter).
- **Pitch:** follows the keyboard; ratios are applied to `note_hz(ctx.note)` per call.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices.
- **Budget:** as Prism at 32 partials: 16 voices × 32 partials under 8 % of one M2 core. Fold and Morph are per-call arithmetic, not per sample.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Prime Bells | Prime, 20 partials, Decay 3 s, Decay tilt 1: clear, slightly hollow bells | arp |
| Golden Gong | Golden, 32 partials, Decay 8 s, Decay tilt 0.6, Tilt 0.7 | hits |
| Root Drone | Root, 32 partials, Shimmer 6 ct, Spread 0.5, slow attack | drone |
| Fibonacci Pad | Fibonacci folded into 2 octaves, Tilt 0.8, Shimmer 4 ct, reverb send | chords |
| Series Morph | Harmonic → Golden, LFO 1 (0.1 Hz, triangle) → Morph: an organ that turns into a gong and back | chords |

## Tests that prove it works
- **Pitch:** note 69 with Partials 1 measures 440 Hz ±1 cent, for every series.
- **Series positions** (note 45, 110 Hz, Morph 0, Decay 60 s), each partial's FFT peak within ±2 cents of:
  - Harmonic: partial 6 at 6 f0;
  - Prime: partial 4 at 5 f0 and partial 6 at 11 f0, with nothing at 4 f0 (−60 dB below partial 4);
  - Fibonacci: partial 5 at 8 f0;
  - Golden: partial 3 at 1.618 f0;
  - Root: partial 2 at 1.414 f0, and partial 9 at 3 f0.
- **Morph:** Harmonic → Root at 0.5 puts partial 2 at √(2 × √2) = 1.682 f0 ±2 cents.
- **Fold:** Prime, Fold 1: every partial lies between f0 and 2 f0 (no peak above 2 f0 + 1 %), and partial 4 (5 f0) sits at 1.25 f0 ±2 cents.
- **Tilt:** with Tilt 1 (Harmonic), partial *k* is at −20·log10(*k*) dB ±0.5 dB relative to partial 1 (k = 2, 4, 8).
- **Decay:** Decay 2 s, Decay tilt 0: partial 1 falls 60 dB in 2 s ±10 %. With Decay tilt 1, partial 4 (Harmonic) falls 60 dB in 0.5 s ±10 %.
- **No aliasing:** note 100 with 32 Root partials has nothing below f0 above the noise floor (−90 dB).
- **Morph glides:** a full-range jump of Morph between render calls has no step above the click threshold.
- **Shimmer and Spread:** with both at 0, L == R. At Shimmer 10 ct, partial 1 sits at +d in L and −d in R: its L and R peaks differ by 2|d|, which is above 0.5 cent and at most 20 cents. The same note on the same slot gives the same d.
- **Determinism:** two renders of the same phrase are sample-identical.
- **Stability:** every macro at 0 and at 1, for every pair of series, stays finite and under 0 dBFS for 10 s.

## Open questions
- An undertone mode (partials at `f0 / s_k`, with the note as the top partial)? It would make dark, subharmonic versions of every series, but the pitch would sit at the top.
- Should Morph go through all five series in a row (one continuous 0–4 knob) instead of A and B? A and B are clearer on the card; a 0–4 knob is nicer for one LFO.
