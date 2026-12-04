# Instrument: Quill

## Identity
- **Engine id** (lowercase, stable, never renamed): `harpsi`
- **Display name** (short, for chips): `Quill`
- **One-line blurb** (shown as a tooltip): "A harpsichord: plucked strings with 8′ and 4′ registers, lute and buff stops, and the jack's thump on key-up"

## The sound
A two-manual concert harpsichord, in the spirit of the French and Flemish instruments of the 18th century: a bright, rich pluck that sings on, with a nasal lute stop and a muted buff stop. Two 8′ choirs a few cents apart give the shimmer of a full registration, and the 4′ adds sparkle an octave up.
- **What it's for:** baroque keys, continuo chords, arpeggios, and the 1960s pop harpsichord. With the buff stop it also does a dry, pizzicato-like pluck.
- **Must never sound like:** a generic Karplus–Strong guitar (no body, no register colour), a piano (it has almost no dynamics), or out of tune in the top octave. Key-up must never be silent: a real harpsichord always makes a small "tock" as the jack falls back.

## How it works
- **Up to three strings per key,** one waveguide each, chosen by Registers:
  - **8′ I:** at the note's pitch, plucked by the back jack (a little nearer the middle: rounder);
  - **8′ II:** at the note's pitch, detuned by Spread, plucked by the front jack (a little nearer the end: brighter);
  - **4′:** an octave up, at the level of 4′ level, detuned by −Spread / 2.
- **Each string** is a delay line with a Thiran all-pass for the fractional part (exact tuning), a two-tap loss filter (Brightness decay) and a loop gain from the Sustain T60. Sustain is the T60 at C4 and scales by key: half per two octaves up, longer in the bass.
- **The pluck:** a plectrum doesn't strike, it pulls the string aside and lets go. The excitation is a short asymmetric triangle (the string's displaced shape) at the pluck point, so the comb notches of the pluck position come for free.
  - **Quill** sets how sharp the release corner is: soft leather (rounded, darker) to hard quill (a sharp corner, bright).
  - **Pluck noise** adds a 3 ms burst of high-passed noise: the scratch of the quill passing the string.
- **Lute stop:** moves the pluck point of every string from about 1/8 of the length toward 1/40, near the nut: thin, nasal, buzzy.
- **Buff stop:** felt pads touch the strings. It raises the loop loss (shorter sustain, up to ÷8) and lowers the loss filter's cutoff (duller), so the pluck dies like a pizzicato.
- **Stagger:** the jacks of each register are set to pluck one after another, never at once. The 8′ II pluck comes Stagger ms after 8′ I, and the 4′ another Stagger ms later. The excitation is written into the delay line late; nothing else waits.
- **Soundboard:** three fixed resonant peaks (`dsp::Svf` band-pass at about 200, 520 and 1500 Hz, moderate Q) on the voice output, mixed by Soundboard. A harpsichord's lid and board are bright, so the peaks sit higher than a guitar's.
- **Key-up (the jack falls back):**
  - every string switches to the Damper T60 (the cloth dampers on each jack);
  - the **Jack thump** fires: a 20 ms burst of noise through a low-pass at about 600 Hz, plus a tiny re-excitation of each string at 5 % of the pluck (the quill brushing past on its way down).
- **Delay length:** sized in `reset` for the 8′ string at MIDI 24 at the sample rate. Pitch bend moves all three strings, ramped per render call.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | registers | Registers | 8′, 8′ + 8′, 4′, 8′ + 4′, 8′ + 8′ + 4′ | 8′ + 8′ | | choice | which strings each key plucks |
| 2 | four | 4′ level | 0–1 | 0.6 | % | linear | how loud the octave string is against the 8′ strings |
| 3 | spread | Spread | 0–10 | 2.5 | ct | linear | detune between the choirs: from dead in tune to a wide shimmer |
| 4 | quill | Quill | 0–1 | 0.6 | % | linear | the plectrum: soft leather (dark) to hard quill (bright) |
| 5 | pnoise | Pluck noise | 0–1 | 0.3 | % | linear | the scratch of the quill passing the string |
| 6 | lute | Lute | 0–1 | 0 | % | linear | moves the pluck toward the nut: thin and nasal |
| 7 | buff | Buff | 0–1 | 0 | % | linear | felt on the strings: duller and shorter, like pizzicato |
| 8 | sustain | Sustain | 0.5–30 | 8 | s | log | how long a held note rings at middle C (shorter up high) |
| 9 | damping | Brightness decay | 0–1 | 0.35 | % | linear | how fast the high harmonics fade against the fundamental |
| 10 | damper | Damper | 0.02–0.5 | 0.08 | s | log | how fast key-up silences the strings |
| 11 | thump | Jack thump | 0–1 | 0.4 | % | linear | the "tock" of the jack falling back on key-up |
| 12 | stagger | Stagger | 0–12 | 3 | ms | linear | the gap between the registers' plucks |
| 13 | board | Soundboard | 0–1 | 0.5 | % | linear | the wooden case and soundboard resonance |
| 14 | touch | Touch | 0–1 | 0 | % | linear | how much velocity brightens the pluck (a real harpsichord: none) |

## Per-voice behaviour
- **Note start:** the three delay lines are cleared, then each active string is plucked at its staggered time. The soundboard filters keep their state, so repeated notes overlap naturally.
- **Note release:** `release` switches the strings to the Damper T60 and fires the jack thump. The part's amp envelope uses attack 0, sustain 1 and a release of at least Damper + 0.1 s, so both are heard. If the part's release is shorter, the thump is cut: presets must respect this.
- **Velocity:** with Touch at 0, timbre ignores velocity, as on the real instrument. Touch > 0 opens the Quill corner with velocity. Loudness still follows the part's velocity (see open questions).
- **Pitch:** follows the keyboard with exact tuning. Bend and glide move all strings together.

## Polyphony and CPU
- **Typical use:** 12 to 24 voices. Harpsichord music holds many ringing notes.
- **Budget:** three loops per voice at full registration, so about three Strand voices. Aim for 24 voices of 8′ + 8′ + 4′ under 6 % of one M2 core at 48 kHz. Strings that the registration doesn't use cost nothing.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Concert Harpsichord | 8′ + 8′ + 4′, Spread 2.5 ct, Stagger 3 ms, soundboard 0.6: the full instrument | arp |
| Single Eight | 8′ alone, a little thump: the clean continuo sound | chords |
| Lute Stop | 8′ with Lute 0.8: thin, nasal and buzzy | lead |
| Buff Pizzicato | 8′ + 8′ with Buff 0.9: a short, dry pluck | bass |
| Sixties Pop | 8′ + 4′, bright quill, Spread 6 ct, chorus send: the pop-record harpsichord | chords |

## Tests that prove it works
- **Pitch:** 8′ alone, note 69 measures 440 Hz ±1 cent, and so do notes 96 and 108. 4′ alone, note 69 measures 880 Hz ±1 cent.
- **Spread:** 8′ + 8′ with Spread 4 ct, note 69: the fundamental's amplitude beats at 1.02 Hz ±0.1 Hz (the difference of 440 Hz and 440 × 2^(4/1200)). At Spread 0 there is no beat (the envelope's ripple under 0.5 dB).
- **Pluck position:** 8′ alone, Lute 0: harmonics 8 and 16 are at least 15 dB below their neighbours (the 1/8 notch). Lute 1: the summed level of harmonics 10–20 relative to the fundamental is at least 8 dB higher than at Lute 0.
- **Buff:** 8′ alone, Buff 1: the fundamental's T60 is at most 1/6 of the T60 at Buff 0, and the spectral centroid 50 ms in is at least 30 % lower.
- **Sustain:** 8′ alone, Brightness decay 0, Buff 0, note 60: the note decays 60 dB within Sustain ±15 %. Note 84 decays in Sustain / 2 ±20 %.
- **Damper:** key-up with Thump 0 silences the note to −60 dB within Damper ±20 %.
- **Jack thump:** Thump 1, a key-up after 1 s: within 30 ms of the key-up, energy below 1 kHz rises by at least 6 dB over the same window with Thump 0. Thump 0 adds nothing (the two renders match to −80 dB up to the key-up).
- **Stagger:** 8′ + 8′ with Stagger 10 ms: the output's envelope has two onsets 10 ms ±0.5 ms apart. With Stagger 0, the first 1 ms of both strings starts on the same sample.
- **Touch:** with Touch 0, velocities 0.3 and 1 give spectral centroids within 2 % (after level matching). With Touch 1, velocity 1 has a centroid at least 30 % higher than velocity 0.3.
- **Clean restart:** the same slot replaying a different note has no energy at the old pitch 10 ms after start.
- **Stability:** Sustain at maximum, Brightness decay 0, full registration, held for 30 s: finite and below 0 dBFS.

## Open questions
- **A harpsichord has no dynamics,** but the part always scales loudness by velocity (D6). Drawbar raises the same question: add a flat velocity curve to the part, or let presets live with it? Until then, the presets use the Soft curve.
- Is a "Registers" choice enough, or do players want an on/off per choir (three switches cost two more macros)?
- Should the jack thump also play when a note is stolen (the jack does fall back), or only on key-up?
