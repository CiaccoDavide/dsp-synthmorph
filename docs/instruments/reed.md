# Instrument: Bellows

## Identity
- **Engine id** (lowercase, stable, never renamed): `reed`
- **Display name** (short, for chips): `Bellows`
- **One-line blurb** (shown as a tooltip): "Free reeds: accordion, harmonica and harmonium, with musette tuning, register switches and bellows pressure"

## The sound
Free-reed instruments, where a metal tongue swings through a slot and chops the air:
- the accordion with its register switches, from a single dry reed to the wavering three-reed musette of a Paris café, and the dark tango sound of low and middle reeds together;
- the harmonica, small, bright and breathy, bending flat under hard blowing;
- the harmonium (pump organ), soft and churchy.

Bellows pressure is the expression: pushing harder makes it louder, brighter and a little flat. It's for chords, waltzes, folk melodies, blues leads and drones. It must never sound like an organ (the reeds must have their buzzy, slightly unsteady edge) or like a detuned saw pad.

## How it works
- **One reed:** the air flow through the slot is modelled as a clipped sine, `max(0, sin φ − c) / (1 − c)`: the slot opens only over part of the reed's swing. A higher clip level c gives narrower, sharper pulses and more harmonics. c comes from Bright and Pressure. The clip corners are corrected with polyBLAMP (`dsp::blep::blamp`), so high notes don't alias. The DC is removed by a one-pole high-pass.
- **Reed sets:** a voice sounds up to 5 reeds, chosen by Register. L is an octave down, M is at pitch, H is an octave up. M+ and M− are middle reeds tuned Musette beats per second above and below:

  | Register | Reeds |
  |---|---|
  | Clarinet | M |
  | Bassoon | L |
  | Piccolo | H |
  | Violin | M, M+ |
  | Musette | M−, M, M+ |
  | Oboe | M, H |
  | Organ | L, H |
  | Tango | L, M |
  | Accordion | L, M, M+ |
  | Master | L, M−, M, M+, H |

- **Musette tuning in beats:** M+ and M− are detuned by a fixed number of beats per second (Musette, in Hz), not cents, as accordions are tuned. The waver is the same speed across the keyboard.
- **Pressure:** the bellows. It sets the loudness (above a small threshold where the reed starts to speak), raises the clip level (brighter), and lowers the pitch by up to Sag × 30 cents. It's a macro so the matrix can drive it: Wheel, Pressure, Velocity or an envelope → Pressure is how presets play the bellows.
- **Kind** sets the reed shape and the chamber:
  - **Accordion:** reeds in a block, with a tone chamber (a resonant low-pass around 1.2 kHz) that Chamber deepens.
  - **Harmonica:** a single bright reed; Chamber is the player's cupped hands (two `dsp::Svf` peaks near 700 Hz and 1.8 kHz). Air is continuous breath.
  - **Harmonium:** softer reeds (a lower clip level) in a wooden box (a peak near 300 Hz and a gentle low-pass). Its Speak is slower.
- **Speak:** the reed's own onset. A reed starts small, dark and about 10 cents flat and grows to its full swing over Speak, while a short puff of Air marks the valve opening.
- **Wear:** each reed of each key gets a fixed random detune of up to Wear × 10 cents, seeded from the key and the reed, so an old instrument is out of tune the same way every time.
- **Width:** spreads the reeds in stereo (L and M− left, H and M+ right).
- **Output:** `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | kind | Kind | Accordion, Harmonica, Harmonium | Accordion | | choice | which free-reed instrument |
| 2 | register | Register | Clarinet, Bassoon, Piccolo, Violin, Musette, Oboe, Organ, Tango, Accordion, Master | Musette | | choice | which reeds sound (see the table) |
| 3 | musette | Musette | 0–10 | 5 | Hz | linear | how fast the detuned reeds waver against each other |
| 4 | pressure | Pressure | 0–1 | 0.7 | % | linear | the bellows: louder, brighter and a little flatter; route the wheel or an envelope here |
| 5 | bright | Bright | 0–1 | 0.5 | % | linear | the reed's edge: mellow to buzzy |
| 6 | speak | Speak | 0.005–0.3 | 0.03 | s | log | how long the reed takes to start speaking |
| 7 | air | Air | 0–1 | 0.15 | % | linear | breath and valve noise |
| 8 | chamber | Chamber | 0–1 | 0.4 | % | linear | the tone chamber, hands or box: drier to deeper |
| 9 | sag | Sag | 0–1 | 0.3 | % | linear | how much hard pressure pulls the pitch flat (up to 30 ct) |
| 10 | wear | Wear | 0–1 | 0 | % | linear | fixed random tuning per reed: from new to old and wobbly |
| 11 | width | Width | 0–1 | 0.4 | % | linear | spreads the reeds left and right |

## Per-voice behaviour
- **Note start:** reed phases start at random values seeded from the slot and the key (real reeds aren't phase-locked, and a fixed start would make chords phasey). The Speak onset starts, with its puff of air.
- **Note release:** nothing in the engine. The part's amp envelope closes the valve; accordion presets use a short release (about 60 ms).
- **Velocity:** loudness only (from the part). Free reeds aren't velocity-sensitive; presets that want it route Velocity → Pressure.
- **Pitch:** follows the keyboard, plus the pressure sag and the Speak settle. Harmonica presets bend with the part's pitch bend (Bend range 2).

## Polyphony and CPU
- **Typical use:** 8 to 12 voices for accordion chords; Mono or Legato for harmonica.
- **Budget:** up to 5 reed oscillators and 2 SVFs per voice. 12 voices in Master register under 4 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Paris Musette | Accordion, Musette register, 7 Hz beats, Wheel → Pressure | new: `swell` |
| Harmonium | Harmonium, Organ register, Speak 0.1 s, Chamber 0.6, slow release | chords |
| Blues Harp | Harmonica, Clarinet register, Sag 1, Air 0.3, Pressure → Pressure and Velocity → Pressure, Legato, Bend range 2 | lead |
| Tango Reeds | Accordion, Tango register, Musette 0, Chamber 0.7: dark and dry | comp |
| Reed Bass | Accordion, Bassoon register, Bright 0.7, Mono | bass |

**New phrase `swell`:** three held chords, each with a mod-wheel swell (0.2 up to 1 and back over 2 s), so a Wheel → Pressure route plays the bellows.

## Tests that prove it works
- **Pitch:** Clarinet register, Wear 0, Sag 0, after Speak: notes 45, 69 and 93 measure their pitch ±1 cent.
- **Registers:** Bassoon puts its strongest low component at f0 / 2 (±1 cent); Piccolo at 2 × f0. Organ has peaks at both f0 / 2 and 2 × f0 within 6 dB of each other, and Tango has f0 / 2 and f0.
- **Musette in beats:** Violin register, Musette 6 Hz: the amplitude envelope's modulation spectrum peaks at 6 Hz ±0.3 on note 57 and on note 81 (constant beats, not cents).
- **Pressure:** Pressure 1 against 0.4: the level is at least 6 dB higher and the spectral centroid at least 30 % higher.
- **Sag:** Sag 1: Pressure 1 is 25 to 35 cents flatter than Pressure 0.2. At Sag 0 the two are within 1 cent.
- **Speak:** Speak 0.1 s: the centroid at 10 ms is lower than at 200 ms, and the pitch at 10 ms is 5 to 15 cents flat.
- **Pressure route:** a Wheel → Pressure route swept from 0 to 1 in 50 ms gives no sample step above the standard click threshold.
- **Wear:** Wear 1: the same key played twice has identical tuning; keys 60 and 61 have different reed offsets, each within ±10 cents.
- **Aliasing:** Bright 1, Pressure 1, Piccolo, note 96: every component below f0 is at least 50 dB under f0.
- **Stability:** every Kind × Register with every macro at 0 and 1 stays finite and below 0 dBFS, and Pressure 0 gives silence (under −90 dB).

## Open questions
- Should the accordion's left-hand bass and chord buttons (one key plays a chord) be a mode? It would need a Mode macro and a `const` chord table.
- Bellows reversal (a tiny dip in pressure when the bellows changes direction) needs a clock or a phrase gesture. Leave it to presets with an LFO → Pressure route?
- Should harmonica Kind add blow/draw bends (a pressure-driven bend deeper than Sag) on specific holes?
