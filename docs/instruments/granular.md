# Instrument: Grain

## Identity
- **Engine id** (lowercase, stable, never renamed): `granular`
- **Display name** (short, for chips): `Grain`
- **One-line blurb** (shown as a tooltip): "Granular synthesis: clouds of tiny pitched grains read from built-in evolving sounds"

## The sound
Granular synthesis in the classic sense (Xenakis, Roads, Truax): many short, windowed grains read from a source sound and laid over each other. Without sample files, the sources are built-in, procedurally generated tones that change along their length, so Position picks a timbre.
- **Character:** from a smooth, slightly shimmering pad (long grains, high density, no spray) to sparse, glittering clouds and stuttering textures (short grains, low density, wide spray and jitter).
- **What it's for:** pads, drones, evolving textures, ambient keys and glassy arpeggios. Leads are secondary.
- **Must never sound like:** a comb-filtered, phasey mess on a plain held note (overlapping grains must line up), clicks at grain edges, or aliasing on high notes from reading a bright source fast.

## How it works
- **Sources:** 8 procedurally generated tables, each 2^15 frames at a fixed table rate of 48 kHz (about 0.68 s), built once per process in `reset` into a shared static (`OnceLock`, D36), so 8 parts don't each hold a copy.
  1. **Morph:** a harmonic tone that goes from a pure sine (start) to a full saw (end).
  2. **Choir:** harmonic partials shaped by formants, walking a, e, i, o, u along the table.
  3. **Bells:** four struck inharmonic chords (ratios such as 1, 2.76, 5.40, 8.93), each decaying before the next.
  4. **Strings:** a saw-like spectrum whose partials wobble slowly and independently, like a section.
  5. **Glass:** sparse odd partials (1, 3, 7, 11, 17) with slow beating.
  6. **Organ:** four drawbar registrations in a row, from flute to full.
  7. **Air:** band-passed noise whose band sweeps from low to high along the table.
  8. **Pulse:** a pulse whose width sweeps 5 % → 50 % → 5 %.
- **Pitch:** every harmonic source is built on a base pitch of C2 (65.41 Hz). A grain reads at rate `note_hz / 65.41 × 48000 / sample_rate`, so grains play at the note's pitch whatever the host rate.
- **Band limiting:** each table has 7 mip levels, one per octave up (level m keeps only partials that stay below 20 kHz when read 2^m times faster). A grain picks its level from its read rate, so high notes never alias.
- **Grains:** up to 24 per voice. A scheduler per voice starts a grain every `1 / Density` seconds, moved by up to ±half that interval by Scatter.
  - Each grain has its own position (Position + Scan travel + Spray offset), rate (pitch + Jitter, and maybe an octave), direction (Reverse chance), pan (Spread) and window (Window shape, length Size).
  - When all 24 grains are busy, a new grain is skipped.
- **Phase alignment:** a grain's start position is nudged by less than one period of the base pitch, so it lines up with a running phase per voice. With Spray and Jitter at 0, overlapping grains add up without comb filtering, and a held note is a clean tone. Spray and Jitter break the alignment on purpose.
- **Level:** the sum is divided by the expected overlap (`Density × Size`, capped at 24, times the window's mean), then `dsp::soft_limit`.
- **Random numbers:** a xorshift per voice, seeded from the slot and the note at `start`, so a render is repeatable.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | source | Source | Morph, Choir, Bells, Strings, Glass, Organ, Air, Pulse | Morph | | choice | which built-in sound the grains are read from |
| 2 | position | Position | 0–1 | 0.3 | % | linear | where in the source the grains start: picks the timbre |
| 3 | scan | Scan | −1–1 | 0 | /s | linear | moves Position while the note is held, in source lengths per second; it wraps |
| 4 | size | Size | 0.005–0.5 | 0.08 | s | log | how long each grain lasts |
| 5 | density | Density | 1–200 | 30 | Hz | log | grains started per second |
| 6 | scatter | Scatter | 0–1 | 0.2 | % | linear | random timing between grains: even to irregular |
| 7 | spray | Spray | 0–1 | 0.1 | % | linear | random position per grain, up to half the source |
| 8 | jitter | Jitter | 0–100 | 0 | ct | linear | random pitch per grain |
| 9 | octaves | Octaves | 0–1 | 0 | % | linear | chance that a grain plays an octave up or down |
| 10 | window | Window | Smooth, Gauss, Flat, Perc, Swell | Smooth | | choice | grain shape: Hann, Gaussian, flat-top, fast attack, or fast release |
| 11 | reverse | Reverse | 0–1 | 0 | % | linear | chance that a grain plays backwards |
| 12 | spread | Spread | 0–1 | 0.5 | % | linear | random pan per grain: mono to wide |

Velocity → Spray, LFO → Position and Wheel → Density are good matrix routes for presets; the engine doesn't read controllers.

## Per-voice behaviour
- **Note start:** the grain list is cleared, the scheduler fires its first grain at sample 0, the running phase starts at 0 and the random generator is seeded from the slot and the note. Scan travel starts from Position.
- **Note release:** nothing in the engine. Grains keep coming until the part's amp envelope has faded.
- **Velocity:** loudness only (from the part). A Velocity route can drive any macro.
- **Pitch:** follows the keyboard. Running grains follow pitch changes (bend, glide, Pitch routes) because their rate is recomputed each render call and ramped across it.

## Polyphony and CPU
- **Typical use:** 6 to 12 voices for pads.
- **Budget:** up to 24 grains per voice, each a table read with linear interpolation and a window lookup. 8 voices at default settings under 5 % of one M2 core at 48 kHz; 16 voices at maximum density under 15 %.
- **Memory:** the tables are about 2 MB, shared by all parts. Per-voice grain state is small (24 grains × SLOTS).

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Glass Cloud | Glass, long grains, density 60, light spray and jitter 10 ct, wide spread, slow attack | chords |
| Choir Drift | Choir, slow Scan 0.05/s, size 0.2 s, LFO 1 → Position for a slow vowel walk | drone |
| Bell Dust | Bells, short Perc grains, density 15, high spray, octaves 0.3 | arp |
| Morph Pad | Morph, Env 1 → Position (dark to bright over 3 s), smooth window | chords |
| Air Texture | Air, size 0.03 s, density 120, scatter 1, reverse 0.5: a granular breath | drone |

## Tests that prove it works
- **Pitch:** Morph at Position 0 (a sine), Spray 0, Jitter 0, Scatter 0, Size 0.1 s, Density 40: note 69 measures 440 Hz ±2 cents. Notes 45 and 93 measure their pitches ±2 cents too.
- **Phase alignment:** the same settings give a steady tone. The RMS in 50 ms windows varies by under 1 dB over 1 s, so overlapping grains don't comb-filter.
- **Density:** Size 0.005 s, Density 20, Scatter 0: the output has 20 grain onsets in 1 s ±1, each 2400 samples apart ±1 at 48 kHz.
- **Scatter:** at Scatter 1 the onset intervals' standard deviation is at least 20 % of the mean interval. At 0 it's under 1 sample.
- **Position:** on Morph, Position 0 has its 2nd harmonic at least 40 dB under the fundamental. Position 1 has it within 3 dB of the saw's −6 dB.
- **Spray:** at Spray 0, two consecutive grains correlate above 0.99; at Spray 1 below 0.8.
- **Jitter:** at Jitter 50 ct, the pitch of 100 single grains (Size 0.05 s, Density 5) has a spread of 20 to 60 cents standard deviation, centred on the note ±5 cents.
- **Windows:** Size 0.005 s on every window shape: no sample-to-sample step above the standard click threshold.
- **Level:** the RMS at (Density 10, Size 0.05 s) and at (Density 200, Size 0.5 s) are within 6 dB of each other, and both peak below 0 dBFS.
- **Grain cap:** Density 200 with Size 0.5 s never has more than 24 grains sounding in a voice (an internal counter checked by a unit test).
- **Aliasing:** Pulse at Position 0, note 96: every component below f0 is at least 50 dB under f0.
- **Repeatable:** two renders of the same notes with the same settings are bit-identical.
- **Tables:** every table is finite, peaks between 0.5 and 1, and has no DC above −40 dB.

## Open questions
- Should the scheduler sync grains to the note's period at high densities (pitch-synchronous granular, a buzzy formant sound)? It would be a Window or Mode choice.
- Is a 0.68 s source long enough for slow scans, or should tables be 2^16 frames (4 MB shared)?
- A future user-sample source would need file I/O and a preset format change: out of scope here.
