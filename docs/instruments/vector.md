# Instrument: Compass

## Identity
- **Engine id** (lowercase, stable, never renamed): `vector`
- **Display name** (short, for chips): `Compass`
- **One-line blurb** (shown as a tooltip): "Vector synthesis: four waves at the points of a compass, blended by a position that travels during the note"

## The sound
Vector synthesis from the late 1980s, in the spirit of the Sequential Prophet VS and the Korg Wavestation: four sources sit at the corners of a diamond, and a joystick position blends them. The position can travel along a path during the note, so one held chord slowly changes character.
- **Character:** shifting, glassy, moving pads; tones that start as one instrument and end as another; spinning, rhythmic timbres when the path loops quickly.
- **What it's for:** pads, evolving textures, vocal-ish morphs, and basses that change colour on the attack.
- **Must never sound like:** a crossfade you can hear as two separate sounds, a level dip in the middle of the diamond on related waves, or zipper noise as the position moves.

## How it works
- **Four sources,** named North, East, South and West. Each is a band-limited single-cycle wave chosen from a list of 12 plus Off. The waves are built in `reset` with the same mipmapped table builder as Scan (`dsp/wavetable.rs`, one frame per wave), and shared read-only the same way.
- **The waves:** Off, Sine, Triangle, Saw, Square, Pulse, Organ, Reed, Vowel A, Vowel E, Vowel O, Bright and Noise.
  - **Organ:** harmonics 1, 2, 3, 4, 6 and 8, as drawbars.
  - **Reed:** odd harmonics with a nasal 3rd.
  - **Vowels:** a saw spectrum under two fixed formants.
  - **Bright:** sparse high harmonics, 7 to 24, a glassy edge.
  - **Noise:** xorshift white noise through a 2-pole low-pass at 8 × f0 (not a table), so it follows the key.
- **Tuning:** North and South play at the note. East and West are transposed by Interval (semitones). Detune spreads the four by ± cents (N +, S −, E +, W −), so each pair beats.
- **The position (X, Y)** lives in the diamond |x| + |y| ≤ 1:
  - North is (0, 1), East (1, 0), South (0, −1) and West (−1, 0);
  - with u = (1 + x + y) / 2 and v = (1 + y − x) / 2, the weights are North u·v, East u·(1 − v), South (1 − u)(1 − v) and West (1 − u)·v;
  - the four weights always add to 1;
  - a position outside the diamond is pulled back to its edge.
- **The path** moves the position during the note. Each voice has a path clock that starts at 0 in `start`. The position is (X, Y) + Size × path(t / Path time).
  - **Hold:** no movement.
  - **Circle:** clockwise from North.
  - **Eight:** a figure of eight, N–E–S–W crossing the centre.
  - **Diamond:** straight lines corner to corner, N → E → S → W.
  - **N→S** and **W→E:** straight sweeps.
  - **Wander:** a smoothed random walk, seeded per note.
- **Loop:** what happens at the end of the path.
  - **Once:** stops at the end, so it acts like an envelope.
  - **Loop:** starts again.
  - **Bounce:** runs back and forth.
- **The path runs on through the release.** X and Y are macros, so the matrix can move them too (LFO → X, Env 1 → Y). The path adds on top of the modulated X and Y.
- **Weights are computed per render call** at its start and end, and ramped linearly across it, so the blend never steps.
- **Filter:** an `Svf` low-pass (12 dB/oct) with Cutoff, Reso and Vel → cutoff. Then `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | north | North | Off, Sine, Triangle, Saw, Square, Pulse, Organ, Reed, Vowel A, Vowel E, Vowel O, Bright, Noise | Saw | | choice | the wave at the top corner |
| 2 | east | East | (same list) | Vowel A | | choice | the wave at the right corner |
| 3 | south | South | (same list) | Organ | | choice | the wave at the bottom corner |
| 4 | west | West | (same list) | Bright | | choice | the wave at the left corner |
| 5 | interval | Interval | −24–24 | 12 | st | int | East and West play this many semitones from the note |
| 6 | detune | Detune | 0–25 | 5 | ct | linear | spreads the four sources apart: beating and width |
| 7 | x | X | −1–1 | 0 | | linear | the position, West to East |
| 8 | y | Y | −1–1 | 0 | | linear | the position, South to North |
| 9 | path | Path | Hold, Circle, Eight, Diamond, N→S, W→E, Wander | Hold | | choice | the shape the position travels |
| 10 | pathtime | Path time | 0.05–30 | 4 | s | log | how long one trip along the path takes |
| 11 | size | Size | 0–1 | 1 | % | linear | how far the path reaches from (X, Y) |
| 12 | loop | Loop | Once, Loop, Bounce | Loop | | choice | what the path does at its end |
| 13 | cutoff | Cutoff | 50–20000 | 10000 | Hz | log | low-pass cutoff |
| 14 | reso | Reso | 0–1 | 0.1 | % | linear | low-pass resonance |
| 15 | velcut | Vel → cutoff | 0–1 | 0.3 | % | linear | harder notes open the filter, up to 3 octaves |

## Per-voice behaviour
- **Note start:** the four phases reset to 0, the path clock restarts, and the Wander seed is drawn from a hash of the note and a per-engine counter. A Once path always starts from the same place, so it's a repeatable gesture.
- **Note release:** nothing in the engine; the path keeps moving through the part's release.
- **Velocity:** loudness through the part, and Vel → cutoff. Velocity → X or Y is a matrix route (a harder note leans towards a brighter corner).
- **Pitch:** follows the keyboard, with bend. Interval is fixed per source.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices, mostly pads.
- **Budget:** 4 table reads (Off sources are skipped), a filter and the path per voice. 16 voices under 5 % of one M2 core at 48 kHz.
- **Memory:** 12 waves × 10 mip levels, under 300 KB, shared.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Compass Pad | Saw, Vowel A, Organ, Bright; Circle, 8 s, Loop; slow attack | drone |
| Vowel Drift | Vowel A, E, O and Reed; Eight, 3 s, Bounce: a choir-like morph | chords |
| Sweep Bass | Saw north, Sine south, Interval −12; N→S, 0.25 s, Once: a bright attack falling to a round low end, Mono | bass |
| Spinning Glass | Bright, Sine, Triangle, Organ; Diamond, 0.5 s, Loop: a rhythmic shimmer | arp |
| Wander Keys | Square, Organ, Reed, Vowel O; Wander, 2 s; LFO 1 → Pitch for a light vibrato | lead |

`drone` is a planned phrase (Swarm, Hollow and Orbit). The first engine to need it adds it.

## Tests that prove it works
- **Pitch:** North Sine, others Off, Y 1: note 69 measures 440 Hz ±1 cent. Interval 12 puts East at 880 Hz ±1 cent.
- **Corners:** at each corner, only that corner's source sounds. With North Sine, South Saw and East and West Saw at Interval 7, note 69 at X 0 and Y 1 leaves every component other than 440 Hz below −80 dB. Rotate the Sine to each corner in turn.
- **Weights add to 1:** a unit test over a grid of 101 × 101 positions: the four weights are in 0..1 and add to 1 within 1e-6. Positions outside the diamond map to its edge.
- **Centre:** with only North on (a Sine), the centre plays it at −12.04 dB ±0.1 dB relative to the North corner.
- **Circle:** North Sine at 440 Hz, South Sine at 660 Hz (East and West Off), Circle, Size 1, Path time 1 s, Loop. The 440 Hz level, in 20 ms frames, rises and falls at 1 Hz ±2 %, from 0 dB at North to below −60 dB at South.
- **Once:** N→S, Path time 0.5 s, Once: after 0.5 s the spectrum stops changing (frame-to-frame difference below −60 dB).
- **Bounce:** N→S, Bounce, 1 s: the North level is back at its maximum at 2 s ±20 ms.
- **No zipper:** a Circle at Path time 0.05 s (the fastest) on two sine sources keeps the max sample step under the click threshold.
- **Wander:** two notes on the same key get different paths (their 440 Hz level curves correlate below 0.9), and each path stays inside the diamond.
- **Aliasing:** all four sources Saw, note 96: every component below f0 is at least 60 dB down.
- **Noise follows the key:** the Noise source's spectral centroid on note 84 is at least 2 octaves above note 60's.
- **Stability:** every macro at 0 and 1, Reso 1: finite and below 0 dBFS.

## Open questions
- **Each source has no tuning of its own:** East and West share Interval, and North and South sit at the note. Per-source tuning would take 4 macros (the engine is at 15). Is the pairing enough?
- **The path is timed in seconds:** the engine has no tempo. A synced path needs either a tempo in `VoiceCtx` (an API change) or a Global LFO → X/Y route, which already syncs.
- **The Wavestation's wave sequencing** (stepping through a list of waves over time) is not in scope. Would it be its own engine?
- Should the path's start point be a knob (Phase), so two layers can run the same path offset?
