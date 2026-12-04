# Instrument: Hollow

## Identity
- **Engine id** (lowercase, stable, never renamed): `hollow`
- **Display name** (short, for chips): `Hollow`
- **One-line blurb** (shown as a tooltip): "Struck, bowed or blown objects whose material morphs from wood to glass to metal"

## The sound
Physical objects that don't exist: a wooden bar that slowly becomes a glass bowl, a bowed metal plate, a blown bottle made of steel.
- **What it sounds like:** mallets, marimbas, kalimbas, gongs, singing bowls, bowed cymbals and breathy, flute-like resonances. Material and Size morph continuously, so a held note can turn from wood into metal.
- **What it's for:** melodic percussion, ambient textures, cinematic hits and evolving drones.
- **Must never sound like:** a simple filter on noise. Every material needs its own clearly audible partial pattern and decay.

## How it works
**An exciter feeds a bank of 24 modal resonators** (two-pole, per voice).

**Exciter** (choice):
- **Strike:** a mallet impulse whose width is set by Hardness.
- **Bow:** a continuous stick-slip friction model. A simple friction curve on the velocity difference between the bow and the strongest mode is fed back into the bank. Bow pressure sets the curve.
- **Blow:** breath noise with a slow envelope, band-limited around the fundamental.

**Material** sets three things, morphing continuously through wood, glass and metal:
- the mode frequency ratios: from harmonic-ish bar modes (1, 2.76, 5.40, 8.93…, a free bar) through plate-like modes to inharmonic bell and gong modes;
- the decay per mode: wood loses high modes fast, while metal rings long and evenly;
- each mode's level from the strike position.

All three are interpolated between three built-in tables (`const`, 24 entries each).

**Size** scales the decay times and adds a low-mode emphasis: small means short and bright, big means long and deep.

**Position:** where it's struck or bowed. A comb weighting over the modes, so the centre cancels the odd modes.

**Morph:** routing an LFO or envelope to Material moves the mode frequencies and decays smoothly. Coefficients are recomputed per render call and ramped.

**Damping on release:** key-up multiplies all decays by Release damp (0 = ring on, 1 = stop quickly).

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | exciter | Exciter | Strike, Bow, Blow | Strike | | choice | how the object is played |
| 2 | material | Material | 0–1 | 0.3 | | linear | wood (0) → glass (0.5) → metal (1): partials and how they ring |
| 3 | size | Size | 0–1 | 0.5 | % | linear | small and short to big and long |
| 4 | hardness | Hardness | 0–1 | 0.5 | % | linear | mallet hardness: soft thud to bright click |
| 5 | position | Position | 0–1 | 0.3 | | linear | where it's struck or bowed: edge (bright) to centre (hollow) |
| 6 | pressure | Bow pressure | 0–1 | 0.5 | % | linear | bow: light and airy to scratchy and loud |
| 7 | breath | Breath | 0–1 | 0.3 | % | linear | blow: how much air noise against the tone |
| 8 | decay | Decay | 0.1–10 | 1 | × | log | scales every mode's ring time |
| 9 | damp | Release damp | 0–1 | 0.5 | % | linear | how much key-up stops the ringing |
| 10 | inharm | Inharmonic | 0–1 | 0 | % | linear | pushes modes further off harmonic, toward gongs |
| 11 | modes | Modes | 4–24 | 16 | | int | how many modes ring: fewer is simpler and cheaper |

## Per-voice behaviour
- **Note start:**
  - Strike resets the resonators (so repeats are clean) and fires the mallet;
  - Bow and Blow keep the resonators' state and start the exciter, giving a smooth re-bow on the same slot.
- **Note release:** `release` applies Release damp to the decays. Bow and Blow stop exciting.
- **Velocity:** with Strike, mallet hardness and level. With Bow and Blow, the exciter's intensity (presets can add more through the matrix).
- **Pitch:** the fundamental mode follows `ctx.note`. Other modes keep their ratios.

## Polyphony and CPU
- **Typical use:** 8 voices.
- **Budget:** 24 two-pole resonators per voice, plus the exciter. The bow feedback is per sample. 8 voices with 16 modes under 6 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Wood Marimba | Strike, material 0, small size, soft mallet | arp |
| Glass Bowl | Strike, material 0.5, big size, long decay, centre position | chords |
| Bowed Metal | Bow, material 1, high pressure, LFO → Material for a slow morph | new: `drone` (shared with Swarm) |
| Steel Flute | Blow, material 0.8, breath 0.4: a metallic, airy tone | lead |
| Gong Hit | Strike, material 1, inharmonic 0.8, big size | new: `hits` (a few spaced hits at low notes) |

## Tests that prove it works
- **Pitch:** Strike at material 0 measures the fundamental at the note's frequency ±2 cents (FFT after 100 ms).
- **Material ratios:**
  - at material 0, the 2nd mode lies at 2.76 × f0 ±1 %;
  - at material 1, the mode pattern matches the metal table ±1 %;
  - halfway (0.25) it lies between the two.
- **Material decay:** the high modes' T60 relative to the fundamental's is at least 3× longer at material 1 than at material 0.
- **Size:** Size 1 rings at least 3× longer than Size 0 (T60 of the fundamental).
- **Position:** Position 0.5 (centre) puts odd-numbered modes at least 20 dB below position 0.1.
- **Bow sustains:** a held Bow note is still above −20 dB of its peak after 3 s, while Strike is 30 dB down.
- **Bow stability:** at maximum pressure and every material, the output stays finite and below 0 dBFS over 10 s.
- **Morph:** a full-range Material jump between render calls has no step above the click threshold.
- **Release damp:** damp 1 silences to −60 dB within 300 ms after key-up; damp 0 lets the note keep ringing (under 6 dB lost in that time).

## Open questions
- Is a second, coupled resonator (a body, such as a tube under a marimba bar) worth adding later?
- Should Blow have its own pitch-lock (a jet model like a flute), or is the band-limited breath enough?
