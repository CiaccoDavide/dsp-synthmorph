# Instrument: Pixel

## Identity
- **Engine id** (lowercase, stable, never renamed): `chip`
- **Display name** (short, for chips): `Pixel`
- **One-line blurb** (shown as a tooltip): "An 8-bit sound chip: stepped pulse, triangle and noise, ring and sync, fast arpeggios and sweeps"

## The sound
Game-console and home-computer sound chips, in the spirit of the NES 2A03 and the C64 SID:
- pulse leads with 12.5, 25 and 50 % duty;
- the stepped, slightly gritty 4-bit triangle bass;
- noise hats, snares and explosions from a shift register, and its metallic "short" mode;
- tracker-style chords played as fast arpeggios on one voice;
- SID-style ring and sync tones, laser and coin sweeps.

It's for leads, basses, arpeggios and chiptune effects. The grit must come from the chosen steps and the crusher, not from accidental aliasing: with the crusher off, high notes must stay clean and in tune.

## How it works
- **Main oscillator,** one of four waves (Wave):
  - **Pulse:** polyBLEP pulse with a duty of 12.5, 25, 50 or 75 % (Duty). An LFO route to Duty steps through the duties, like a chip's duty sweep.
  - **Triangle:** 32 steps per cycle on 16 levels (the 4-bit triangle). Each step is a jump corrected by polyBLEP, so the stairs are there but don't alias.
  - **Saw:** polyBLEP saw (the SID's).
  - **Noise:** a 15-bit LFSR clocked at 8 × the note frequency. **Long** mode (taps 0 and 1) repeats every 32767 clocks: hiss. **Short** mode (taps 0 and 6) repeats every 93 clocks: a metallic, pitched buzz. Transitions are polyBLEP-corrected.
- **Mod oscillator:** a hidden 50 % pulse, used by Ring and Sync only.
  - **Sync on:** the mod oscillator plays the note and resets the main oscillator's phase; the main oscillator plays at note + Mod pitch. The pitch heard stays the note's, and Mod pitch sweeps the timbre (the SID sync sound). The reset is polyBLEP-corrected.
  - **Ring on:** the main wave is multiplied by the sign of the mod oscillator at note + Mod pitch (the SID's ring, which flips the triangle by another oscillator).
- **Arpeggio:** when Arp is not Off, the pitch steps through a `const` pattern of semitone offsets (for example Major: 0, 4, 7) at Arp rate in Hz, starting with the first step at note start. Steps are instant, with continuous phase. No tempo is needed.
- **Pitch sweep:** at note start the pitch is offset by Sweep semitones and moves exponentially to 0 over Sweep time (a positive Sweep falls into the note, a negative one rises into it). Sweep 0 is off.
- **Detune:** a second copy of the whole oscillator, Detune cents up, mixed equally, like two chip channels on one note.
- **Crusher,** per voice, after the oscillators:
  - **Rate:** a sample-and-hold at Rate Hz. At the top of the range (48 kHz) it's off.
  - **Bits:** the output is quantized to 2^Bits levels. 16 is clean.
- **Output:** `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | wave | Wave | Pulse, Triangle, Saw, Noise | Pulse | | choice | the main oscillator's wave |
| 2 | duty | Duty | 12.5 %, 25 %, 50 %, 75 % | 25 % | | choice | the pulse width: thin and nasal to hollow |
| 3 | noisemode | Noise | Long, Short | Long | | choice | hiss, or a short metallic loop |
| 4 | ring | Ring | Off, On | Off | | choice | multiplies the wave by the mod oscillator: bell-like and clangy |
| 5 | sync | Sync | Off, On | Off | | choice | locks the wave to the note and lets Mod pitch tear its timbre |
| 6 | modpitch | Mod pitch | −24–24 | 7 | st | linear | the mod oscillator's pitch (Ring) or the synced wave's pitch (Sync) |
| 7 | arp | Arp | Off, Octave, Fifth, Major, Minor, Maj7, Min7, Sus4, Dim, Oct up-down | Off | | choice | plays a chord as a fast arpeggio on one note |
| 8 | arprate | Arp rate | 5–60 | 50 | Hz | log | arpeggio steps per second |
| 9 | sweep | Sweep | −48–48 | 0 | st | linear | pitch offset at note start that slides back to the note |
| 10 | sweeptime | Sweep time | 0.005–2 | 0.15 | s | log | how long the sweep takes |
| 11 | detune | Detune | 0–50 | 0 | ct | linear | adds a second copy this many cents up: fatter, chorused |
| 12 | bits | Bits | 2–16 | 8 | | int | output resolution: 16 is clean, 4 is crunchy |
| 13 | rate | Rate | 1000–48000 | 48000 | Hz | log | sample-and-hold rate: lower is grittier; the top is off |

**Arp patterns** (semitones): Octave 0, 12 · Fifth 0, 7 · Major 0, 4, 7 · Minor 0, 3, 7 · Maj7 0, 4, 7, 11 · Min7 0, 3, 7, 10 · Sus4 0, 5, 7 · Dim 0, 3, 6 · Oct up-down 0, 12, 24, 12.

## Per-voice behaviour
- **Note start:** oscillator phases reset to 0 and the LFSR to its seed (all ones), so every hit is the same, as on the chips. The arpeggio starts at step 0 and the sweep at its offset.
- **Note release:** nothing in the engine. The part's amp envelope fades it; chip presets use short attack and release.
- **Velocity:** loudness only. Velocity → Duty or → Bits are good preset routes.
- **Pitch:** follows the keyboard, with the arpeggio and sweep added on top. Noise follows it too (the LFSR clock), so noise drums can be tuned by key.

## Polyphony and CPU
- **Typical use:** Mono or Legato for leads and arps; 4 to 8 voices for chords.
- **Budget:** two cheap oscillators per voice (four with Detune) and a crusher. 16 voices under 2 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Square Lead | Pulse 25 %, Detune 8 ct, LFO 1 → Pitch vibrato route, Mono | lead |
| Triangle Bass | Triangle, Bits 4, short release, Mono | bass |
| Tracker Chord | Pulse 12.5 %, Arp Major at 50 Hz, Mono: one key plays a chord | arp |
| Sync Sweep | Saw, Sync on, Env 1 → Mod pitch for the classic sync sweep | lead |
| Laser Coin | Pulse 50 %, Sweep +24 st over 0.08 s, Rate 11 kHz | arp |
| Noise Kit | Noise, Short on high keys via Key → Noise, Sweep −12 st for kick-like thumps on low keys | beat |

## Tests that prove it works
- **Pitch:** Pulse 50 %, Bits 16, Rate off: notes 45, 69 and 96 measure their pitch ±1 cent.
- **Duty:** at 25 %, harmonics 4 and 8 are at least 30 dB under their neighbours. At 12.5 %, harmonic 8 is.
- **4-bit triangle:** at note 36, sampling the middle of each step gives exactly 16 distinct levels. Its 3rd harmonic sits within 1 dB of an ideal triangle's (−19.1 dB), and the step artefacts sit at 32 × f0 ± f0.
- **Noise modes:** Short mode's autocorrelation peaks at a lag of 93 LFSR clocks ±1 sample; Long mode's has no peak above 0.1 between 1 and 1000 clocks. Short mode's spectral flatness is at least 3× lower than Long's.
- **Sync:** with Sync on, moving Mod pitch from 0 to +12 keeps the fundamental at 440 Hz ±2 cents while the spectral centroid rises by at least 50 %.
- **Ring:** Triangle, Ring on, Mod pitch +7: the spectrum has components at the sum and difference frequencies of the two oscillators (within 1 %), and the fundamental at 440 Hz drops at least 20 dB.
- **Arpeggio:** Major at 50 Hz on note 60: the pitch in each 20 ms block is 60, 64, 67, 60, … ±10 cents, the first step starting at sample 0.
- **Sweep:** Sweep +12 over 0.2 s: the pitch at 5 ms is within 1 semitone of 72, and at 300 ms within 3 cents of 60.
- **Bits:** at Bits 4, the output has at most 16 distinct values over 1 s.
- **Rate:** at Rate 4000 Hz and 48 kHz, the output holds each value for runs of 12 samples (±1).
- **Aliasing:** Pulse, Bits 16, Rate off, note 96: every component below f0 is at least 50 dB under f0. Same for the triangle and Sync.
- **Repeats:** two hits on Noise Long are identical over their first 100 ms (the LFSR resets).

## Open questions
- The crusher runs per voice, before the part's amp envelope, so a release fades smoothly instead of in 4-bit volume steps. Is that right, or should Bits also step the volume? The engine can't see the amp envelope.
- A "held-keys" arpeggio (the voice cycles through every held key, as trackers fake chords) needs Mono mode to tell the engine about held keys it didn't `start`. Worth an engine-API change later?
- Should Duty also offer a continuous width (SID-style PWM), as a fifth choice "Free" with a Width macro?
