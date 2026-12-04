# Instrument: Prism

## Identity
- **Engine id** (lowercase, stable, never renamed): `prism`
- **Display name** (short, for chips): `Prism`
- **One-line blurb** (shown as a tooltip): "Additive: 64 partials shaped by tilt, odd/even, a sweeping comb and stretch"

## The sound
An additive engine made for Synthmorph's spectrogram. Every control moves partials you can see.
- **Range:** organs and clean pads at rest, then hollow clarinet-like tones (odd only), glassy inharmonic bells (stretch), phaser-like sweeps (the comb moving through the partials), and shimmering, slowly evolving pads (partial drift).
- **What it's for:** pads, keys, evolving textures, and teaching what harmonics do.
- **Must never sound like:** aliasing (partials above Nyquist are silent, never folded), or a static, lifeless additive organ when the motion controls are up.

## How it works
- **64 sine partials per voice.** Partial *k* has frequency `f0 × k^(1 + stretch)`, so stretch > 0 makes it bell-like and stretch < 0 compressed and gong-like.
- **Amplitude** is the product of four shapers:
  - **Tilt:** `k^(−tilt)`. Tilt 0 is flat (buzzy), 1 is saw-like and 2 is dark.
  - **Odd/even:** balances odd against even partials (−1 odd only, 0 both, +1 even only).
  - **Comb:** a raised-cosine notch pattern over log-frequency. Comb depth sets how deep the notches are, Comb density how many per octave, and Comb shift moves them. Shift ramps continuously, so routing an LFO to it gives the phaser-like sweep.
  - **Formant:** one soft spectral peak at a fixed frequency (Formant Hz, width Formant Q). It stays put across the keyboard, so different notes get different colours, like a body.
- **Brightness envelope:** a per-voice decay-only envelope lowers the number of audible partials over time (Bright decay), so plucks are possible.
- **Drift:** each partial gets a slow, independent random pitch wobble (smoothed noise per partial, ±Drift cents). This makes pads shimmer.
- **Efficiency:** amplitudes are computed per render call (32 samples) and ramped. Partials above Nyquist, or with an amplitude under −96 dB, are skipped. Sine generation uses a fast recursive oscillator per partial (`sin` and `cos` rotation), renormalised once per call.
- **Stereo:** even and odd partials can be spread left and right (Spread).

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | partials | Partials | 1–64 | 32 | | int | how many partials (before Nyquist) |
| 2 | tilt | Tilt | 0–3 | 1 | | linear | the slope of the spectrum: buzzy, saw-like, dark |
| 3 | oddeven | Odd/Even | −1–1 | 0 | | linear | odd partials only (hollow), both, or even only |
| 4 | stretch | Stretch | −0.1–0.1 | 0 | | linear | spreads partials apart (bell) or squeezes them (gong) |
| 5 | combdepth | Comb depth | 0–1 | 0 | % | linear | how deep the moving notches are |
| 6 | combdens | Comb density | 0.5–8 | 2 | /oct | log | notches per octave |
| 7 | combshift | Comb shift | 0–1 | 0 | | linear | moves the notches; route an LFO here for sweeps |
| 8 | formant | Formant | 200–5000 | 1200 | Hz | log | a fixed resonance peak, the same for every note |
| 9 | formantq | Formant amt | 0–1 | 0 | % | linear | how strong the formant peak is |
| 10 | brightdecay | Bright decay | 0.05–20 | 20 | s | log | how fast upper partials fade during the note (short = pluck) |
| 11 | drift | Drift | 0–30 | 0 | ct | linear | each partial wanders a little in pitch: shimmer |
| 12 | driftrate | Drift rate | 0.05–5 | 0.5 | Hz | log | how fast partials wander |
| 13 | spread | Spread | 0–1 | 0 | % | linear | odd partials go left, even go right |

## Per-voice behaviour
- **Note start:** every partial's phase is reset to 0, so the attack is clean and repeatable. Drift states are seeded from the voice slot and note, so each note shimmers differently. The brightness envelope starts.
- **Note release:** nothing. The part's amp envelope ends it; the brightness envelope keeps running.
- **Velocity:** none inside the engine; presets route velocity to Tilt in the matrix. (Open question: a built-in Vel → bright?)
- **Pitch:** follows the keyboard. Partial frequencies are updated per call from `ctx.note`.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices.
- **Budget:** the most expensive engine so far. 64 partials × 16 voices is 1024 oscillators. Target 16 voices at 32 partials under 10 % of one M2 core, and report the 64-partial cost in the perf table. The partial skip (Nyquist and −96 dB) is required.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Hollow Reed | Odd only, tilt 1.2, a formant at 1.5 kHz: clarinet-like | lead |
| Glass Bells | Stretch +0.04, a short brightness decay, 24 partials | arp |
| Comb Sweep | Comb depth 0.8, LFO 1 (slow) → Comb shift: a phaser-like pad | chords |
| Shimmer Pad | 64 partials, Drift 12 ct, Spread 0.6, slow attack, reverb send | chords |
| Spectral Pluck | Tilt 0.6 with Bright decay 0.3 s | arp |

## Tests that prove it works
- **Pitch:** note 69 with Partials 1 measures 440 Hz ±1 cent.
- **Tilt:** with Tilt 1, partial *k* is at −20·log10(*k*) dB ±0.5 dB relative to partial 1 (k = 2, 4 and 8).
- **Odd only:** with Odd/Even −1, even partials are at least 60 dB below their odd neighbours.
- **Stretch:** at +0.05, partial 10 lies at f0 × 10^1.05 ±5 cents.
- **No aliasing:** note 100 with 64 partials has nothing below f0 except the noise floor (−90 dB). Partials over Nyquist are skipped, not folded.
- **Comb:** depth 1 with density 1/oct puts a notch at least 30 dB deep at the predicted frequency. Moving Shift from 0 to 0.5 moves the notch by half an octave.
- **Brightness decay:** with Bright decay 0.2 s, the spectral centroid at 1 s is at least 2 octaves below the centroid at 20 ms.
- **Drift:** at Drift 0, partial frequencies are steady (±0.1 cent over 2 s). At 20 ct, they move but stay within ±20 ct.
- **Ramped macros:** a full-range jump of Comb shift between render calls has no step above the click threshold.
- **CPU:** 16 voices of 64 partials, rendered offline in release, run faster than real time with a 3× margin (a check in the perf test, not a unit test).

## Open questions
- Should a "Freeze" or resynthesis mode (partial amplitudes from a short analysis of the master output) be a later idea? It would be a separate plan.
- Is 64 partials the right ceiling, or should Partials go to 128 for low notes?
