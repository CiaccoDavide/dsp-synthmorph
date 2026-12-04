# Instrument: Tine

## Identity
- **Engine id** (lowercase, stable, never renamed): `epiano`
- **Display name** (short, for chips): `Tine`
- **One-line blurb** (shown as a tooltip): "An electric piano: struck tines or reeds, with bell, bark and pickup tone"

## The sound
The electromechanical electric piano. Two flavours:
- **Tine:** in the spirit of the Fender Rhodes Mark I. Soft notes are mellow and round. Hard notes "bark", with growl from pickup overdrive and a bright bell on the attack. The long decay has a slow beat. Think Herbie Hancock, Stevie Wonder, Billy Joel's "Just the Way You Are".
- **Reed:** in the spirit of the Wurlitzer 200A. A reedier, nasal, slightly distorted tone that breaks up when played hard. Think Supertramp, Ray Charles.

It's for keys, chord comping and soft ballads. It must never sound like a static sample loop or a sine with a filter: the timbre must change with velocity and over the note's life.

## How it works
A small modal model per voice:
- **Hammer:** a short raised-cosine force pulse. Its width shrinks with velocity, so harder means a shorter pulse and a brighter attack. Scaled by Hardness.
- **Tine/reed resonators:** 4 two-pole resonators (modes):
  - **Tine:** the fundamental, a strong inharmonic "bell" mode near 7× (tuned per key, falling to about 5× at the top), and two weak upper modes. The bell mode decays 5 to 10× faster than the fundamental.
  - **Reed:** harmonic-ish modes at 1, 2.01, 3.03 and 4.1, with a nasal 2nd.
  - **Decay times** shorten up the keyboard (Decay scales them all) and get much shorter after key-up (damper, Release).
- **Pickup:** the sum goes through an asymmetric nonlinearity, a pickup-position transfer curve. Pickup sets the asymmetry and with it the even harmonics. Bark sets the drive, which grows with the vibration amplitude: hard notes growl and soft notes stay clean.
- **Tremolo:** not inside the engine. Presets route the part's LFO 1 (Global mode) to Pan for the stereo tremolo, or to Level for the Reed's amplitude tremolo, through the Mod matrix.
- The output is a `soft_limit` pass. Phases are in cycles per resonator, all sized `SLOTS` in `reset`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | model | Model | Tine, Reed | Tine | | choice | Rhodes-like tines or Wurlitzer-like reeds |
| 2 | hardness | Hardness | 0–1 | 0.5 | % | linear | how hard the hammer is: a brighter attack, more so on hard notes |
| 3 | bell | Bell | 0–1 | 0.4 | % | linear | level of the bright inharmonic attack partial |
| 4 | bark | Bark | 0–1 | 0.4 | % | linear | pickup overdrive on loud notes: the growl |
| 5 | pickup | Pickup | −1–1 | 0.2 | | linear | pickup position: symmetric (hollow) to offset (more 2nd harmonic) |
| 6 | decay | Decay | 0.2–3 | 1 | × | log | scales how long notes ring while held |
| 7 | release | Damper | 0.02–1 | 0.12 | s | log | how fast the damper stops a note after key-up |
| 8 | detune | Beating | 0–10 | 2 | ct | linear | detunes the upper modes against the fundamental: slow beating |
| 9 | tone | Tone | 500–12000 | 5000 | Hz | log | a gentle output low-pass, like the instrument's tone control |

## Per-voice behaviour
- **Note start:** resonator states are zeroed and the hammer pulse starts. No phase reset is needed: the resonators are driven, not free-running.
- **Note release:** `release` switches the resonators to the damper decay (Damper). The part's amp envelope uses sustain 1 and a release a little longer than Damper, so the engine's damper shapes the end.
- **Velocity:** yes, central. It sets the hammer width (brightness), the drive into the pickup (bark) and the bell level. The part's velocity sets the loudness on top.
- **Pitch:** follows the keyboard. Resonator coefficients are recomputed per render call from `ctx.note`, so pitch bend works.

## Polyphony and CPU
- **Typical use:** 16 voices; sustain-pedal playing can reach 32.
- **Budget:** 4 resonators, a nonlinearity and a one-pole per voice. 32 voices under 6 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Suitcase | Tine model, moderate bark, stereo tremolo (LFO → Pan) | chords |
| Bell Keys | Tine model, high Bell, low Bark: the glassy ballad sound | dynamics |
| Barking Tines | Tine model, Bark and Hardness high: the funky, overdriven sound | dynamics |
| Reed Piano | Reed model, a little drive, amp tremolo (LFO → Level) | chords |
| Soft Reed | Reed model, low hardness, dark Tone: a mellow comping sound | arp |

## Tests that prove it works
- **Pitch:** note 69 measures 440 Hz ±2 cents, measured after 300 ms, once the bell has faded.
- **Velocity changes timbre:** the spectral centroid of a velocity 1.0 note is at least an octave above a velocity 0.3 note's, after level normalisation.
- **Bark grows with velocity:** with Bark at 0.8, the 2nd and 3rd harmonics relative to the fundamental are at least 10 dB stronger at velocity 1 than at 0.3.
- **Bell decays faster:** in Tine mode, the bell partial's level at 300 ms is at least 20 dB below its level at 20 ms, while the fundamental has dropped by under 10 dB.
- **Keyboard decay:** note 84 falls 40 dB faster than note 48 (Decay 1).
- **Damper:** after key-up, the note is below −60 dB within Damper × 7 ±30 %.
- **Model:** Tine and Reed give clearly different spectra for the same note (the 2nd harmonic's relative level differs by more than 6 dB).
- **Stability:** every macro at 0 and at 1 at velocity 1 stays finite and below 0 dBFS.

## Open questions
- Should a half-pedal (CC 64 values between 0 and 127, for a partial damper) be supported? The part treats the pedal as on or off.
- Should there be a dedicated tremolo inside the engine? The matrix route works, but a preset user has to know where it is.
