# Instrument: Vibe

## Identity
- **Engine id** (lowercase, stable, never renamed): `vibes`
- **Display name** (short, for chips): `Vibe`
- **One-line blurb** (shown as a tooltip): "Struck metal bars: vibraphone with tube resonators and motor tremolo, and glockenspiel"

## The sound
Mallet percussion on metal bars, in the spirit of a concert vibraphone and an orchestral glockenspiel.
- **Vibraphone:** a pure, round tone with a soft mallet "tick", a long ring, the warm boost of the tube resonators, and the slow pulsing of the motor. Jazz ballads, lounge chords, soft arpeggios.
- **Glockenspiel:** small steel bars, bright and bell-like, with inharmonic overtones and no tubes. Melodies doubled an octave up, sparkles, music-box lines.
- **Must never sound like:** a sine with a tremolo LFO (the bar's overtones and the tube's boost are the point), every voice pulsing in lockstep like a synth tremolo, or a click on every note from a resonator reset.

## How it works
- **The bar:** a bank of 5 two-pole resonators (modal synthesis), tuned by the Bar choice. Ratios and relative decays are `const` tables:
  - **Vibes** (an undercut aluminium bar, tuned): 1, 4, 10, 2.76 (a weak untuned flexural leftover) and 5.4. The tuned modes ring long, the leftovers die fast.
  - **Glock** (a plain steel bar, free–free): 1, 2.756, 5.404, 8.933 and 13.34. All ring long; the inharmonic partials make it bell-like.
- **Decay:** Ring is the fundamental's T60 at C4. It shortens up the keyboard (half per two octaves), and each upper mode decays faster by its table factor.
- **Strike position:** each mode is weighted by its shape at the strike point. A free–free bar's mode 2 has a node at the centre, so striking the centre removes it (and with Vibes, the 4× partial).
- **The mallet:** a raised-cosine force pulse into every resonator. Its width is set by Mallet (soft yarn, about 4 ms, to hard plastic, about 0.3 ms), and Vel → mallet makes harder hits shorter (brighter). Click adds a tiny noise burst for the contact sound.
- **Overtones:** scales the levels of modes 2–5 against the fundamental.
- **The tube resonator:** a separate resonator at the fundamental with a slower attack (it is driven by the bar, not struck), mixed by Tube. On a real vibraphone the tube is what makes the tone warm and long.
- **The motor:** the real instrument has rotating discs at the top of each tube. Here it is the engine's own tremolo, per voice:
  - its rate is Motor (0 = off), and each voice's rate is offset by up to ±5 % × Spread, drawn at note start;
  - its phase is random at note start, so a chord shimmers instead of pulsing in lockstep;
  - it modulates the **tube** signal fully (Depth), and the bar only at a third of Depth, as on the real instrument where the motor opens and closes the tubes.
- **The damper bar:** key-up (after the part's sustain pedal, which the part already handles) moves every mode to the Damper T60. With the pedal down, notes ring through their Ring time, as with a real damper pedal.
- **Randomness:** a per-engine xorshift, seeded in `reset`, so renders are repeatable.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | bar | Bar | Vibes, Glock | Vibes | | choice | which bar: tuned aluminium with tubes, or a bright steel bell bar |
| 2 | mallet | Mallet | 0–1 | 0.4 | % | linear | soft yarn (round) to hard plastic (bright) |
| 3 | velmallet | Vel → mallet | 0–1 | 0.5 | % | linear | harder hits get brighter, not just louder |
| 4 | position | Strike | 0–1 | 0.2 | | linear | where the bar is hit: the edge (full) to the centre (hollow, fewer overtones) |
| 5 | click | Click | 0–1 | 0.2 | % | linear | the mallet's contact sound |
| 6 | overtones | Overtones | 0–1 | 0.5 | % | linear | the upper partials against the fundamental |
| 7 | ring | Ring | 0.3–20 | 6 | s | log | how long a held note rings at middle C (shorter up high) |
| 8 | tube | Tube | 0–1 | 0.6 | % | linear | the resonator tube: a warmer, longer fundamental |
| 9 | motor | Motor | 0–10 | 0 | Hz | linear | tremolo speed; 0 stops the motor |
| 10 | depth | Motor depth | 0–1 | 0.5 | % | linear | how deep the tremolo is |
| 11 | mspread | Motor spread | 0–1 | 0.3 | % | linear | how much each note's tremolo speed differs from the others |
| 12 | damper | Damper | 0.03–2 | 0.15 | s | log | how fast key-up stops the bar (the pedal holds it) |

## Per-voice behaviour
- **Note start:** the resonators are cleared and struck (a fresh voice has nothing ringing to keep). The motor phase is drawn at random and its rate offset is drawn once. Struck from zero state, the start never clicks: the mallet pulse is smooth.
- **Note release:** `release` switches every mode and the tube to the Damper T60. The part's amp envelope uses attack 0, sustain 1 and a release a little longer than Damper; the engine's damper shapes the end.
- **Legato moves (D12):** the resonators retune to the new note without a new strike; the motor keeps its phase. Presets are Poly, so this only matters in Mono or Legato.
- **Velocity:** besides loudness, Vel → mallet shortens the mallet pulse (brighter), as with a real mallet.
- **Pitch:** follows the keyboard. Every mode frequency follows `ctx.note`, recomputed per render call and ramped. Glock presets play an octave up through the part's transpose, not inside the engine.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices; with the pedal down, up to 24.
- **Budget:** 6 two-pole resonators and one sine LFO per voice, cheaper than Opal. Aim for 24 voices under 3 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Ballad Vibes | Vibes, soft mallet, Tube 0.8, Motor 4.5 Hz at depth 0.5 | chords |
| Dry Vibes | Vibes, motor off, harder mallet, shorter Damper: the bebop sound | lead |
| Slow Motor | Vibes, Motor 1.5 Hz at depth 0.8, spread 0.6, long Ring, reverb send | chords |
| Glockenspiel | Glock, hard mallet, Click 0.4, transpose +12 | arp |
| Celesta Box | Glock, soft mallet, low Overtones, short Ring: a music box | arp |

## Tests that prove it works
- **Pitch:** Vibes, note 69 measures 440 Hz ±1 cent. Glock, note 81 measures 880 Hz ±1 cent.
- **Mode ratios:** Vibes, note 57: peaks at 4 × f0 and 10 × f0, each within 5 cents. Glock, note 69: a peak at 2.756 × f0 ±0.5 %, and no peak at 2 × f0 (at least 30 dB below the fundamental).
- **Strike position:** Strike 1 (the centre) puts mode 2 at least 25 dB lower than Strike 0, while the fundamental changes by less than 3 dB.
- **Ring:** Tube 0, Motor 0, held: the fundamental decays 60 dB within Ring ±15 % at note 60. Mode 2 decays at least 2× faster than the fundamental.
- **Tube:** Tube 1 gives the fundamental at least 6 dB more level 200 ms in than Tube 0, and the upper modes move by less than 1 dB.
- **Motor rate and depth:** Motor 5 Hz, Depth 1, Spread 0: the fundamental's envelope is modulated at 5 Hz ±0.1 Hz, at least 12 dB peak to trough. Motor 0: the envelope has no ripple above 0.5 dB beyond the smooth decay.
- **Random phase:** 8 voices started on the same sample at the same note (engine-level, one slot each), Motor 5 Hz: their tremolo phases (from each voice's envelope) are not all within 30° of each other, and with a fixed seed two runs give the same phases.
- **Spread:** Spread 1: across 8 voices, the measured tremolo rates span at least 4 % of Motor. Spread 0: all within 0.5 %.
- **Damper:** key-up silences the note to −60 dB within Damper ±20 %.
- **Velocity:** Vel → mallet 1: velocity 1 has a spectral centroid at least 30 % above velocity 0.3 (level matched). Vel → mallet 0: within 3 %.
- **Clean start:** 16 fast repeats on one note, motor on: no step above the standard click threshold.

## Open questions
- On a real vibraphone one shaft turns every disc, so all notes pulse together. The spec asks for a phase per voice. Should there be a "Shaft" choice (one shared phase) later? The engine owns all voices, but it has no clock: it would need to track time from its render calls.
- Marimba and xylophone (wooden bars) are close relatives. Add them to the Bar choice, or leave wood to Hollow?
- Should the motor slow down and stop smoothly when Motor is turned to 0, as a real motor does, instead of stopping at once?
