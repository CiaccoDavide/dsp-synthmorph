# Instrument: Haze

## Identity
- **Engine id** (lowercase, stable, never renamed): `haze`
- **Display name** (short, for chips): `Haze`
- **One-line blurb** (shown as a tooltip): "Harmonics made of filtered noise: one knob goes from pure tone to breath to wind"

## The sound
Each note is a row of narrow bands of noise sitting on the note's harmonics. One knob, Bandwidth, moves the whole row along the tone-to-noise line:
- **Bandwidth 0:** clean sine partials, an organ or a glass harmonica.
- **Low:** each partial gets a slow, living flutter, like a bowed glass or a choir held very still.
- **Middle:** breathy: a flute, a pan pipe, a whispered vowel.
- **High:** the bands widen until they touch, and the note dissolves into coloured wind with only a hint of pitch.
- **Focus** picks out some partials and keeps them clear while the rest go hazy, so a single harmonic can sing out of the fog.
- **What it's for:** breathy leads, flutes, airy pads, wind and sea textures, and sound design that crosses between pitch and noise.
- **Must never sound like:** a plain synth with a noise oscillator mixed in. The noise must sit on the harmonics, and the move from tone to noise must be continuous, with no loudness jump.

## How it works
- **Up to 32 partials per voice,** at `k × f0`. Each partial is one band of noise centred exactly on its harmonic.
- **Each band is built as an I/Q pair,** not as a resonant filter:
  - two low-passed white noises, `i(t)` and `q(t)` (xorshift → two cascaded one-poles each), each scaled to unit RMS at any cutoff (closed form for the one-pole cascade);
  - the band is `I·cos φ − Q·sin φ`, with `I = c + n·i(t)` and `Q = n·q(t)`, where `φ` is the partial's phase (a recursive sine, as in Prism).
  - This is a band-pass on noise with an exact centre and a width that goes down to a fraction of a hertz, without a 2-pole at Q 2000. The constant `c` is the clean carrier.
- **Bandwidth `b` (0..1) sets both the mix and the width:**
  - **Mix:** with `x = π/2 · min(b / 0.6, 1)`, the carrier is `c = cos x` and the noise is `n = sin x / √2`. The band's power is the same at every `b`, so loudness doesn't jump. From `b = 0.6` up there is no carrier left.
  - **Width:** the band's −3 dB width is `w = f0 × 10^(−3 + 3b)`, so 0.1 % of f0 at 0 and the full harmonic spacing at 1, where neighbouring bands touch and the spectrum fills in. The one-pole cutoff is set so the measured −3 dB width equals `w`.
- **Amplitude per partial:**
  - **Tilt:** `k^(−tilt)`;
  - **Odd/Even:** odd against even partials (−1 odd only, 0 both, +1 even only);
  - **Focus:** a spotlight over the partial number, `s_k = exp(−½ ((k − at) / width)²)`. With Focus amt `a`, the level is multiplied by `(1 − a) + a·s_k`, and the partial's own bandwidth becomes `b·(1 − a·s_k)`. Inside the spotlight partials are louder and clearer; outside they're quieter and hazier. Focus at is continuous, so an LFO can sweep the spotlight through the harmonics.
- **Onset haze:** at note start, extra bandwidth (Onset × 0.5, added to `b`) that clears with a decay of Settle seconds. A flute's chiff that settles into tone.
- **Stereo:** L uses `I·cos φ − Q·sin φ`, and R the quadrature form `I·sin φ + Q·cos φ`. Width crossfades R from the L form (mono) to the quadrature form. The two noises are uncorrelated, and the carriers are 90° apart, which never cancels in mono (−3 dB at worst on the carrier).
- **Efficiency:** widths, levels and the mix are computed per render call (32 samples) and ramped. A partial is skipped when its centre plus half its width is above 0.45 × the sample rate, or its level is under −96 dB.
- **Output:** the sum, normalised by `1/√(Σ level_k²)` over the audible partials, through `soft_limit`.
- **Determinism:** every noise is seeded from the voice slot, the note and the partial number.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | bandwidth | Bandwidth | 0–1 | 0.3 | % | linear | pure tone, then breath, then wind |
| 2 | partials | Partials | 1–32 | 16 | | int | how many harmonics |
| 3 | tilt | Tilt | 0–3 | 1 | | linear | the slope of the spectrum: bright to dark |
| 4 | oddeven | Odd/Even | −1–1 | 0 | | linear | odd harmonics only (hollow), both, or even only |
| 5 | focusat | Focus at | 1–32 | 1 | | linear | which harmonic the spotlight is on |
| 6 | focuswidth | Focus width | 0.5–16 | 2 | | log | how many harmonics the spotlight covers |
| 7 | focusamt | Focus amt | 0–1 | 0 | % | linear | how much the spotlight stands out, clear and loud, from the haze |
| 8 | onset | Onset haze | 0–1 | 0 | % | linear | extra breath at the start of each note |
| 9 | settle | Settle | 0.01–5 | 0.3 | s | log | how long the onset breath takes to clear |
| 10 | width | Width | 0–1 | 0.5 | % | linear | stereo: the noise in left and right becomes independent |

## Per-voice behaviour
- **Note start:** partial phases reset to 0 and the noise states are seeded from the slot and note, so the attack is repeatable. The onset haze starts.
- **Note release:** nothing. The part's amp envelope ends the note.
- **Velocity:** loudness only (part). Presets route velocity to Bandwidth or Onset haze, so harder notes are breathier.
- **Pitch:** follows the keyboard. Partial frequencies and widths (which are relative to f0) are updated per call from `ctx.note`.

## Polyphony and CPU
- **Typical use:** 6 to 12 voices.
- **Budget:** per band, one rotation sine, two noises and four one-poles. 16 voices × 32 partials (512 bands) under 10 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Breath Flute | 8 partials, odd-heavy, Bandwidth 0.35, Onset 0.6 with Settle 0.15 s, velocity → Bandwidth | lead |
| Fog Pad | 24 partials, Bandwidth 0.25, Width 1, slow attack, reverb send | chords |
| Spotlight | Bandwidth 0.55, Focus amt 0.8, LFO 1 (0.15 Hz) → Focus at: a clear harmonic walking up through the fog | chords |
| Tide | 32 partials, LFO 1 (0.08 Hz) → Bandwidth: tone washing into wind and back | drone |
| Steam Bass | 6 partials, Tilt 1.6, Bandwidth 0.15, Onset 0.8 with Settle 0.08 s | bass |

## Tests that prove it works
- **Pitch:** Bandwidth 0, Partials 1, note 69 measures 440 Hz ±1 cent.
- **Pure at 0:** Bandwidth 0, 16 partials: the level halfway between harmonics (at 4.5 f0) is at least 60 dB below partial 4.
- **Band width:** Bandwidth 0.8 (noise only, `w = 0.25 f0`), note 57 (220 Hz): the −3 dB width of partial 4's band, from a Welch average over 4 s, is 55 Hz ±20 %.
- **Fills in at 1:** Bandwidth 1: between 200 Hz and 4 kHz, the peak-to-valley between harmonic and mid-harmonic frequencies (Welch average, tilt removed) is under 4 dB. At Bandwidth 0 it is over 60 dB.
- **Equal loudness:** with Tilt 1 and 16 partials, the RMS over 2 s at Bandwidth 0, 0.3, 0.6 and 1 is the same ±1.5 dB.
- **Tilt:** at Bandwidth 0 and Tilt 1, partial *k* is at −20·log10(*k*) dB ±0.5 dB relative to partial 1 (k = 2, 4, 8).
- **Focus:** Bandwidth 0.5, Focus at 5, width 1, amt 1: partial 5 is at least 20 dB above partials 2 and 10. The ratio of partial 5's peak to its skirt (2 % of f0 away) is at least 25 dB larger than at Focus amt 0.
- **Onset haze:** Bandwidth 0, Onset 1, Settle 0.2 s: the energy between harmonics in the first 50 ms is at least 30 dB above its level at 1 s.
- **Width:** Width 0 gives L == R. Width 1 at Bandwidth 1 gives an L/R correlation below 0.3.
- **No aliasing:** note 100 with 32 partials at Bandwidth 0.5 has nothing above the noise floor (−90 dB) below f0 − w.
- **Ramped macros:** a full-range jump of Bandwidth between render calls has no step above the click threshold.
- **Determinism:** two renders of the same phrase are sample-identical.
- **Stability:** every macro at 0 and at 1 stays finite and under 0 dBFS for 10 s.

## Open questions
- Should the bands follow a stretched (inharmonic) series too, so Haze can make breathy bells? It would cost one macro.
- Should Focus also be able to leave the spotlight hazy and clear the rest (a negative Focus amt)?
