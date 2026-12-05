# Instrument: Opal

## Identity
- **Engine id** (lowercase, stable, never renamed): `fm`
- **Display name** (short, for chips): `Opal`
- **One-line blurb** (shown as a tooltip): "Four-operator FM: bells, electric pianos, glassy pads and punchy basses"

## The sound
The classic 1980s digital FM sound, in the spirit of four-operator FM synths such as the Yamaha DX100 and TX81Z. Think glassy electric pianos, tubular bells, marimbas, slap and "solid" basses, brassy stabs, and thin metallic pads.
- **What it's for:** keys, bells, mallets and basses. Pads are secondary.
- **Must never sound like:** aliasing grit on high notes, or a feedback operator that turns to white noise when you didn't ask for noise. The DC thump of a badly reset operator on fast repeats.

## How it works
- **Four sine operators,** numbered 1 to 4. Each operator has a frequency ratio to the note (or op 4 detuned), an output level and an envelope.
- **Eight algorithms**, the standard four-operator set (where `>` means "modulates"):
  1. 4 > 3 > 2 > 1 (one stack)
  2. (3 + 4) > 2 > 1
  3. (2 + (4 > 3)) > 1
  4. ((4 > 2) + 3) > 1
  5. (4 > 3) + (2 > 1): two pairs, both heard
  6. 4 > (1 + 2 + 3): one modulator, three carriers
  7. (4 > 3) + 2 + 1
  8. 1 + 2 + 3 + 4: additive, all carriers
- **Op 4 has self-feedback.** It averages its last two outputs to avoid the 2-sample buzz.
- **Envelopes:** the carriers follow the part's amp envelope, so the engine has no envelope for them. The **modulators share one envelope** (attack 0, decay, sustain level, release) that scales their output levels. This is what makes the bright attack fading to a dull tail, which is FM's main gesture.
- **Index:** a modulator's level is its modulation index, 0 to about 4π radians at full level.
- **Phase:** phases are in cycles (f32), wrapped every sample. Phase modulation, not true FM, so pitch never drifts.

## Controls (macros, at most 16)
Built as decided in D41 (the user's answers to this spec's open questions).

| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | algo | Algorithm | 1–8 | 1 | | choice | which operators modulate which (see above) |
| 2 | ratio1 | Ratio 1 | 0.5–16 | 1 | × | choice | op 1 frequency as a multiple of the note |
| 3 | ratio2 | Ratio 2 | 0.5–16 | 1 | × | choice | op 2 frequency |
| 4 | ratio3 | Ratio 3 | 0.5–16 | 2 | × | choice | op 3 frequency |
| 5 | ratio4 | Ratio 4 | 0.5–16 | 1 | × | choice | op 4 frequency (with Op 4 fixed: × 400 Hz) |
| 6 | level2 | Level 2 | 0–1 | 0.5 | % | linear | op 2 output: index when it modulates, loudness when it's a carrier |
| 7 | level3 | Level 3 | 0–1 | 0.5 | % | linear | op 3 output |
| 8 | level4 | Level 4 | 0–1 | 0.3 | % | linear | op 4 output |
| 9 | feedback | Feedback | 0–1 | 0 | % | linear | op 4 self-modulation (up to 0.6 cycles): sine, saw-like, noisy |
| 10 | fine2 | Fine 2 | −50–50 | 0 | ct | linear | op 2 fine tuning |
| 11 | fine3 | Fine 3 | −50–50 | 0 | ct | linear | op 3 fine tuning |
| 12 | fine4 | Fine 4 | −50–50 | 0 | ct | linear | op 4 fine tuning |
| 13 | mdecay | M.Decay | 0.01–10 | 0.6 | s | log | how fast the modulators fade after the attack, and after key-up |
| 14 | msustain | M.Sustain | 0–1 | 0.3 | % | linear | the modulator level held while the key is down |
| 15 | cdecay | C.Decay | 0.05–30 | 30 (holds) | s | log | the carriers other than op 1 fade to −60 dB in this time |
| 16 | fixed | Op 4 fixed | Off, On | Off | | choice | op 4 ignores the key and plays Ratio 4 × 400 Hz |

**Ratio choice list:** 0.5, 1, 1.41, 2, 2.82, 3, 3.5, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 16. The two irrational values give bell-like inharmonics.

**Velocity and key scaling** are matrix routes in presets (Velocity → Level 4, Key → Level 2), not knobs.

## Per-voice behaviour
- **Note start:** all four phases reset to 0 for a repeatable attack. The modulator envelope restarts from 0, with no click because attack is instantaneous on the index, not on the audio level.
- **Note release:** `release` releases the modulator envelope (Mod release).
- **Velocity:** besides loudness, presets route Velocity to the modulator levels in the matrix (harder notes are brighter).
- **Pitch:** follows the keyboard. There is no fixed-frequency mode at first (open question).

## Polyphony and CPU
- **Typical use:** 8 to 16 voices.
- **Budget:** under Analog's cost per voice (4 sines and an envelope, no filter). Aim for 16 voices under 3 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Glass EP | The 1980s electric piano: algorithm 5, a 1:1 pair and a 14:1 tine pair, velocity-bright | chords |
| Tubular Bell | Ratio 1 : 3.5 with a long decay; inharmonic and bell-like | lead |
| FM Slap Bass | A short, bright pluck that drops to a round low end; Mono | bass |
| Marimba | Ratio 1 : 4 with a very short mod decay and short amp release | arp |
| Crystal Pad | Algorithm 8, all carriers slightly detuned, slow attack, reverb send | chords |

## Tests that prove it works
- **Pitch:** with algorithm 8 and only op 1 sounding, note 69 measures 440 Hz ±1 cent.
- **Sidebands:** a single pair (algorithm 5, op 2 at level 0, ratio 1 = 1 and ratio 3 = 2, op 3 → op 4 path muted) puts sidebands at f0 ± 2f0. The levels match the Bessel functions J1 and J2 for the set index, within 1 dB.
- **Feedback limits:** at maximum feedback, the output stays finite and below 0 dBFS. The spectrum has no component above −40 dB below 20 Hz (no DC drift).
- **Modulator envelope:** the brightness falls over time. The spectral centroid 50 ms in is at least an octave above the centroid 1 s in, with Mod decay at 0.3 s.
- **Algorithms:** each of the 8 algorithms gives a different spectrum for the same settings (pairwise correlation below 0.99), and none is silent.
- **Aliasing:** note 96 with level 4 at maximum keeps every component below f0 at least 50 dB down (Key scaling at default).
- **Repeats:** 16 fast repeats of one note show no DC step at the start (max step under the standard click threshold).

## Open questions
- None left: the three in the first draft were answered (D41).
