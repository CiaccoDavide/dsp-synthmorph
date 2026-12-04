# Instrument: Jawari

## Identity
- **Engine id** (lowercase, stable, never renamed): `sitar`
- **Display name** (short, for chips): `Jawari`
- **One-line blurb** (shown as a tooltip): "A sitar: a buzzing-bridge string with sympathetic strings tuned to a raga, made for slides"

## The sound
The sitar of Hindustani classical music: a bright metal string whose curved bone bridge (the jawari) makes its tone buzz and bloom, with a halo of sympathetic strings (the taraf) ringing behind every note, and long pulled-string slides (meend).
- **What it's for:** melodic leads and alap-style slow lines, drones, and plucked arpeggios with an Indian or psychedelic colour.
- **Must never sound like:** a Karplus–Strong pluck with a distortion pedal on it, a buzz that detunes the note, or slides that click, lose energy or go out of tune.

## How it works
- **The main string:** a delay loop one period long, as in Strand, with these differences:
  - **Fractional delay:** a 4-point Lagrange interpolator instead of an all-pass. It stays smooth while the delay length changes fast (slides), where an all-pass rings. Its small high-frequency loss is folded into the loss filter.
  - **Loss filter:** a one-pole low-pass (Damping) and a loop gain from Sustain (T60 in seconds), recomputed whenever the delay length changes, so a slide doesn't change the decay time.
- **The jawari:** the bridge is a curved surface the string wraps onto as it vibrates. Following published sitar models, the loop's delay is shortened by an amount proportional to how far the string's displacement at the bridge goes past a threshold (the bridge's curve), limited to 2 samples. Energy is thrown upward into high partials over the first second of a note, which gives the buzz and its slow sweeping bloom. Jawari 0 is a plain string.
- **The pluck (mizrab):** a short, sharp pulse (the wire plectrum), comb-filtered by Position and low-passed by Pluck × velocity.
- **Chikari:** two thin drone strings tuned to Sa an octave and two octaves above the taraf's Sa, struck with every note at Chikari level, as a player strikes them between phrases. Short Karplus–Strong loops with a 1 s T60.
- **Taraf (sympathetic strings):** 11 strings tuned to the chosen raga (Raga) on the chosen tonic (Sa):
  - starting on Sa in the octave from C4 to B4, then the raga's notes upward, then into the next octave, until 11 strings are filled;
  - 12-TET tuning;
  - each a delay loop with its own T60 (Taraf decay) and a fixed darker loss filter.
  The main string's output feeds every taraf string at a small coupling gain. The taraf never feeds back into the main string, so the network stays stable. A note on (or near) a taraf pitch or its harmonics makes that string ring.
- **Body:** 3 fixed resonant peaks (the gourd, about 110, 240 and 520 Hz) on the voice output, mixed by Body.
- **Mute:** key-up drops the main string's loop gain to the Mute T60. The taraf and chikari keep ringing until the part's release ends the voice.
- **Raga sets** (a `const` 12-bit mask each, from Sa):
  - Bilawal 0 2 4 5 7 9 11 · Yaman 0 2 4 6 7 9 11 · Khamaj 0 2 4 5 7 9 10 · Kafi 0 2 3 5 7 9 10 · Asavari 0 2 3 5 7 8 10;
  - Bhairavi 0 1 3 5 7 8 10 · Bhairav 0 1 4 5 7 8 11 · Todi 0 1 3 6 7 8 11 · Purvi 0 1 4 6 7 8 11 · Marwa 0 1 4 6 9 11.
- **Output:** `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | jawari | Jawari | 0–1 | 0.6 | % | linear | the bridge's buzz: 0 is a plain string, 1 is a bright, blooming buzz |
| 2 | pluck | Pluck | 0–1 | 0.7 | % | linear | brightness of the wire plectrum; harder notes are brighter still |
| 3 | position | Position | 0.03–0.3 | 0.08 | | linear | where the string is struck: near the bridge is thin and bright |
| 4 | damping | Damping | 0–1 | 0.3 | % | linear | how fast high partials fade relative to the fundamental |
| 5 | sustain | Sustain | 0.5–20 | 6 | s | log | how long the main string rings (T60) |
| 6 | mute | Mute | 0.05–3 | 0.6 | s | log | how fast a released note is muted |
| 7 | sa | Sa | C, C♯, D, D♯, E, F, F♯, G, G♯, A, A♯, B | C♯ | | choice | the tonic the taraf and chikari are tuned to |
| 8 | raga | Raga | Bilawal, Yaman, Khamaj, Kafi, Asavari, Bhairavi, Bhairav, Todi, Purvi, Marwa | Yaman | | choice | the note set the sympathetic strings are tuned to |
| 9 | taraf | Taraf | 0–1 | 0.4 | % | linear | how strongly the sympathetic strings answer |
| 10 | tarafdecay | Taraf decay | 1–15 | 5 | s | log | how long the sympathetic strings ring |
| 11 | chikari | Chikari | 0–1 | 0.15 | % | linear | the high drone strings struck with each note |
| 12 | body | Body | 0–1 | 0.4 | % | linear | the gourd's resonance |

## Per-voice behaviour
- **Note start:** the main delay line is cleared and refilled with the pluck. The chikari strings are struck. The taraf strings keep their state if the slot was in use, so the halo carries across repeated notes on one voice.
- **Slides (meend):** the delay length follows `ctx.note` per sample, ramped across each render call, so the part's bend (presets set Bend range to 5 semitones), glide and Pitch routes slide the ringing string without a new pluck. A Legato move (D12) also slides without `start`: Legato with glide is the meend between two notes. Energy and decay are kept through a slide.
- **Note release:** `release` switches the main string to the Mute decay. Presets use sustain 1 and a part release of 3 to 5 s so the taraf rings on (see open questions).
- **Velocity:** besides loudness, it opens the pluck's low-pass (brighter) and drives the jawari harder (more buzz), a fixed internal amount.
- **Pitch:** the main string follows the keyboard with exact tuning. The taraf and chikari are fixed by Sa and Raga and don't follow the key or the bend.

## Polyphony and CPU
- **Typical use:** Mono or Legato for melodies, 4 to 6 voices for plucked chords.
- **Budget:** 14 delay loops per voice (main, 2 chikari, 11 taraf). 6 voices under 6 % of one M2 core at 48 kHz.
- **Memory:** per voice, a main line sized for MIDI 24 and 13 short lines (the taraf's lowest string is C4), all sized in `reset`. About 0.9 MB per part at 48 kHz, 3.4 MB at 192 kHz, because every per-voice Vec is sized for all 40 slots.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Sitar | Yaman on C♯, Jawari 0.6, Taraf 0.4, Legato with 120 ms glide, Bend range 5 | new: `meend` |
| Bright Jawari | Jawari 1, hard pluck near the bridge, short sustain: the 1960s pop sitar | lead |
| Taraf Drone | Jawari 0.3, Taraf 1, Taraf decay 12 s, Chikari 0.5, long release | drone |
| Raga Arp | Bhairavi on D, medium jawari, poly, short mute | arp |
| Dark Surbahar | Lower, rounder: Jawari 0.4, Damping 0.6, Body 0.8, long sustain, Mono | bass |

**New phrase `meend`:** a slow alap-like line at 70 BPM: long notes with pitch-bend slides of 1 to 4 semitones (Bend range 5), a few legato moves between overlapping notes, and a held last note.

## Tests that prove it works
- **Pitch:** Jawari 0, Taraf 0, Chikari 0: notes 57, 69 and 96 measure their pitch ±1 cent.
- **Buzz:** at Jawari 1 against 0, the energy above 8 × f0 between 100 and 300 ms is at least 12 dB higher, and the fundamental stays within 5 cents (the buzz doesn't detune).
- **Bloom:** at Jawari 1, the spectral centroid between 100 and 300 ms is higher than in the first 20 ms (the buzz grows after the pluck), and with Jawari 0 it isn't.
- **Taraf tuning:** with Taraf 1 and the main string excited at each taraf pitch, every taraf string's resonance peak lies within 2 cents of its 12-TET pitch (Bilawal and Marwa on C and on F♯).
- **Taraf response:** Bilawal on C: playing note 67 (G, in the set) gives a taraf response (Taraf 1 minus Taraf 0, 1 to 2 s after the start) at least 10 dB louder than playing note 66 (F♯, not in the set).
- **Meend:** a bend of +2 semitones over 300 ms on a ringing note ends within 3 cents of the target. The level at the end is within 2 dB of an unbent note at the same time, and no sample step exceeds the standard click threshold.
- **Legato slide:** in Legato with 200 ms glide, an overlapping move from note 64 to 66 has no new pluck: the energy above 4 kHz doesn't rise at the move by more than 3 dB.
- **Sustain and Mute:** with Jawari 0 and Damping 0, a note decays 60 dB within Sustain ±15 %. Key-up mutes the main string to −60 dB within Mute ±20 %.
- **Chikari:** Chikari 1, Sa C: peaks at 523 Hz and 1047 Hz (±2 cents) in the first 200 ms, absent with Chikari 0.
- **Stability:** Jawari 1, Sustain 20 s, Damping 0, Taraf 1 and Taraf decay 15 s stay finite and below 0 dBFS over 30 s.

## Open questions
- The taraf is per voice, so its ring is cut by the part's release, and two voices don't share sympathetic strings. A part-wide taraf would need the engine to render something outside a voice: an engine-API change.
- Should there be a "pull" tone change during meend (a pulled string gets slightly brighter), or is the plain slide enough?
- Is 11 taraf strings right? 13 is common on larger sitars; the cost is linear.
