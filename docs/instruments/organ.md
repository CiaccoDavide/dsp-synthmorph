# Instrument: Drawbar

## Identity
- **Engine id** (lowercase, stable, never renamed): `organ`
- **Display name** (short, for chips): `Drawbar`
- **One-line blurb** (shown as a tooltip): "A tonewheel organ: nine drawbars, percussion, key click and scanner vibrato"

## The sound
The electric tonewheel organ, in the spirit of the Hammond B-3 as heard in jazz, gospel, soul and rock: Jimmy Smith, Booker T., Jon Lord.
- **Character:** from a soft flute-like 8′ to a full, buzzing "all drawbars out". The percussion gives a bright, plucked attack to staccato playing. The key click is that slightly dirty contact noise.
- **What it's for:** comping chords, basslines (left hand) and screaming leads with drive.
- **Must never sound like:** a clean sine organ with no life, or a click so loud it sounds broken.

## How it works
- **Nine sine partials per voice,** at the drawbar footages 16′, 5⅓′, 8′, 4′, 2⅔′, 2′, 1⅗′, 1⅓′ and 1′. These are frequency ratios 0.5, 1.5, 1, 2, 3, 4, 5, 6 and 8 to the note.
- **Tonewheel tuning:** each partial is slightly off equal temperament, as on real tonewheels. Use a fixed per-ratio cents table, under 2 cents.
- **Foldback:** partials above about 6 kHz fold back down an octave, as the real top wheels do. This also keeps the 1′ from aliasing on high notes.
- **Drawbars:** each is 0 to 8. The level is −3 dB per step from 8, and 0 is silence.
- **Percussion:** a decaying sine at the 2nd (4′) or 3rd (2⅔′) harmonic, added on top.
  - **Single-trigger:** it fires only when no other key of this part is held. The engine counts held voices through `start` and `release`.
  - Fast or slow decay. Percussion on lowers the other drawbars by 3 dB, as on the original.
- **Key click:** at note start, a 2 to 5 ms burst of filtered noise plus a phase-random onset of the partials, scaled by Click.
- **Scanner vibrato and chorus:** a per-voice modulated delay line (up to 2 ms, 6.9 Hz):
  - V1, V2 and V3 are vibrato only, at depths of 0.5, 1 and 2 ms;
  - C1, C2 and C3 mix the dry and delayed signals.
  The delay buffer is sized in `reset`.
- **Leakage:** a little of every partial at −50 dB, the "crosstalk hum" that makes it sound real.
- **Drive:** an asymmetric soft clip, like a tube preamp.
- **Not in scope:** a rotary speaker. It's a stereo effect on the part's output, not on a voice, so it would be a master FX, or a later per-part insert.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | db16 | 16′ | 0–8 | 8 | | int | sub-octave drawbar |
| 2 | db513 | 5⅓′ | 0–8 | 8 | | int | the fifth below the note's octave |
| 3 | db8 | 8′ | 0–8 | 8 | | int | the fundamental |
| 4 | db4 | 4′ | 0–8 | 0 | | int | octave |
| 5 | db223 | 2⅔′ | 0–8 | 0 | | int | octave + fifth |
| 6 | db2 | 2′ | 0–8 | 0 | | int | two octaves |
| 7 | db135 | 1⅗′ | 0–8 | 0 | | int | two octaves + major third |
| 8 | db113 | 1⅓′ | 0–8 | 0 | | int | two octaves + fifth |
| 9 | db1 | 1′ | 0–8 | 0 | | int | three octaves |
| 10 | perc | Percussion | Off, 2nd, 3rd | Off | | choice | adds a decaying harmonic on the first key of a phrase |
| 11 | percdecay | Perc decay | Fast, Slow | Fast | | choice | how long the percussion rings (about 200 ms or 1 s) |
| 12 | click | Click | 0–1 | 0.4 | % | linear | key contact noise at each note start |
| 13 | vibrato | Vibrato | Off, V1, V2, V3, C1, C2, C3 | Off | | choice | scanner vibrato (V) or chorus (C) |
| 14 | drive | Drive | 0–1 | 0.1 | % | linear | tube-like overdrive |
| 15 | leakage | Leakage | 0–1 | 0.3 | % | linear | crosstalk from the other tonewheels |

## Per-voice behaviour
- **Note start:** partial phases are free-running per voice, seeded from a hash of the note (tonewheels spin all the time). The click fires. Percussion fires if no other key is held.
- **Note release:** the engine decrements its held-key count. The part's amp envelope stops the sound; organ presets use attack about 5 ms, sustain 1 and release about 30 ms.
- **Velocity:** none, as on the real organ. Organ presets use a velocity curve that doesn't matter (the part has no "off", so presets keep it as it is). Open question.
- **Pitch:** follows the keyboard.

## Polyphony and CPU
- **Typical use:** 10 to 16 voices, as chords are often big.
- **Budget:** 9 sines, a delay line and noise. Under 2× Sine per voice; 16 voices under 4 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Full Organ | 888 000 000 with C3 and a little drive: the classic jazz/gospel sound | chords |
| Jazz Perc | 888 000 000 with 3rd percussion, fast decay, V1 | new: `comp` (staccato jazz comping) |
| Rock Organ | 888 888 888 with drive and C3 | chords |
| Flute | 008 000 000, no click, V2: a soft, pure tone | lead |
| Gospel Bass | 838 000 000 in Mono: left-hand bass | bass |

**New phrase `comp`:** short, detached jazz chords with some held notes, so the single-triggered percussion is heard on some chords and not on others.

## Tests that prove it works
- **Drawbar ratios:** each drawbar alone puts its peak at the right ratio of the note (±3 cents, tonewheel tuning included).
- **Drawbar levels:** each step down is −3 dB ±0.5 dB; drawbar 0 is silent (below −90 dB).
- **Foldback:** note 108 with only the 1′ drawbar puts no energy above 6.5 kHz (the partial folded down an octave).
- **Single-trigger percussion:** a note played while another is held has no 2nd/3rd harmonic burst. The same note played alone has one. Compare the harmonic's level at 20 ms.
- **Percussion decay:** Fast is down 60 dB in 200–400 ms and Slow in 0.8–1.5 s.
- **Click:** Click 0 makes the onset clean (max step under the click threshold). Click 1 puts broadband energy in the first 5 ms and none after 10 ms.
- **Vibrato:** V3 on a held note measures a pitch deviation of the expected depth at 6.9 Hz ±0.3 Hz. Off gives a steady pitch.
- **Level:** all nine drawbars at 8 plus drive at 1 keep one voice below 0 dBFS.

## Open questions
- Should velocity do nothing at all? If so, the engine could cancel the part's velocity scaling, but D6 says the part owns velocity. Alternative: presets use a flat curve if one is added.
- Is a rotary speaker wanted? It would be a separate plan (a master or per-part effect).
- Should the drawbar registration be shown as one compact strip instead of nine knobs? That would be a UI change.
