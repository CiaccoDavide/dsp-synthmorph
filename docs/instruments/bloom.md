# Instrument: Bloom

## Identity
- **Engine id** (lowercase, stable, never renamed): `bloom`
- **Display name** (short, for chips): `Bloom`
- **One-line blurb** (shown as a tooltip): "A plucked string in front of a loud amp: held notes bloom into feedback on a harmonic"

## The sound
The sound of a guitarist holding a note in front of a cranked amp. The note is plucked, starts to fade, and then a harmonic swells up out of it and sings, steady and endless, until the string is muted.
- **The harmonic it blooms into:** the octave is the classic; the fifth above the octave (3rd harmonic) wails; the fundamental just sustains forever. Harmonic picks one, or Auto lets the distance to the amp decide, as in a real room.
- **Character:** clean and glassy at low Drive, then thick and singing at high Drive.
- **What it's for:** sustained leads, ambient swells, drones, and post-rock walls of chords.
- **Must never sound like:** a runaway screech or a click loop. However the knobs are set, the feedback settles at Bloom level and stays there.

## How it works
- **The string:** a plucked delay-line string, as in Strand (`pluck.md`): a noise/pulse burst shaped by Pick and Position, a fractional delay (Thiran all-pass) so it is in tune, and a loss filter whose loop gain `g` comes from Sustain (T60).
- **The amp:** the string's output → Drive (gain into `tanh`) → Tone (a one-pole low-pass, the speaker) → the voice output. This is what you hear.
- **The loop back to the string:** the amp's output → a delay of `Distance / 343 m/s` (the air between speaker and string) → a band-pass → the coupling gain `c` → the AGC → added into the string's delay line. A DC blocker sits in the loop.
- **Choosing the harmonic:**
  - **Harmonic H (1 to 8):** the band-pass is centred on `H × f0` (Q 6). The engine trims the loop delay to the whole number of periods of `H × f0` nearest the Distance delay (at least one), minus the Tone filter's phase lag at that frequency, so the loop is exactly in phase at `H × f0` and that harmonic wins.
  - **Auto:** no band-pass and no trimming. Every harmonic sees the real loop phase `2π · n f0 · delay` plus the Tone filter's; the one nearest a whole cycle, weighted by the string's response, wins. Moving Distance changes which harmonic blooms, as when a player walks toward the amp.
- **Gain means the threshold:** per render call the engine sets `c` so that the small-signal loop gain at the bloom harmonic is exactly Gain: `c = Gain · (1 − g_H) / (amp gain · band-pass gain)`, where `1/(1 − g_H)` is the string's resonant gain at that harmonic. Below 1 the note decays (a little longer); above 1 it blooms; higher blooms faster.
- **Onset:** the coupling fades in over Onset seconds after the pluck (raised cosine), so the pluck is heard first and the bloom follows.
- **It never runs away.** Three bounds, each enough on its own:
  - the amp's `tanh` bounds what is fed back to ±1;
  - the AGC: an envelope follower on the feedback (10 ms attack, 300 ms release) turns the coupling down whenever the amp output is above the target `0.7 × Bloom level`, so the loop gain falls to exactly 1 at that level;
  - what is written into the string's delay line is soft-clipped to ±2.
- **Sway:** a slow, seeded random drift of the loop delay (up to ±3 % at Sway 1, about 0.3 Hz). The bloom wavers like a player who can't keep still. Pitch is not affected; only which harmonic is favoured, and how strongly.
- **Mute:** on release, the string's loop gain drops to a T60 of Mute seconds and the coupling fades to 0 over the same time, so the feedback dies with the string.
- **Delay sizes:** the string for the lowest note (MIDI 24), the loop for 10 m (29 ms) plus the Sway margin, both sized in `reset` at the sample rate.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | pick | Pick | 0–1 | 0.5 | % | linear | how hard and bright the pluck is; harder notes are brighter still |
| 2 | position | Position | 0.05–0.5 | 0.15 | | linear | where the string is plucked: near the bridge is thin, the middle is round |
| 3 | sustain | Sustain | 0.5–20 | 4 | s | log | how long the string rings on its own (T60) |
| 4 | drive | Drive | 0–1 | 0.4 | % | linear | how hard the amp is pushed: clean to thick |
| 5 | tone | Tone | 500–10000 | 3500 | Hz | log | the speaker's brightness |
| 6 | gain | Feedback | 0–2 | 1.3 | × | linear | loop gain at the bloom harmonic; above 1 the note blooms |
| 7 | distance | Distance | 0.3–10 | 2 | m | log | how far the string is from the amp |
| 8 | harmonic | Harmonic | Auto, 1, 2, 3, 4, 5, 6, 8 | 2 | | choice | which harmonic blooms; Auto lets the distance decide |
| 9 | onset | Onset | 0.05–5 | 1 | s | log | how long after the pluck the feedback comes in |
| 10 | level | Bloom level | 0–1 | 0.5 | % | linear | how loud the feedback settles |
| 11 | sway | Sway | 0–1 | 0.2 | % | linear | the bloom wavers, as if the player moves |
| 12 | mute | Mute | 0.01–1 | 0.1 | s | log | how fast a released note and its feedback stop |

## Per-voice behaviour
- **Note start:** the string is cleared and plucked; the loop delay and AGC are cleared; Onset starts. Sway is seeded from the slot and note.
- **Note release:** the engine reacts: the string mutes and the coupling fades over Mute (see above). The part's amp envelope applies on top.
- **Velocity:** harder notes pluck brighter (as Strand). The bloom's level doesn't follow velocity: Bloom level sets it.
- **Pitch:** follows the keyboard. The string length and the trimmed loop delay follow `ctx.note` per call, ramped. Bends and glides keep blooming on the same harmonic. Legato moves (no `start`, D12) re-tune the string without a new pluck, so the bloom carries over to the new note.
- **Each voice has its own amp.** Chords bloom note by note, with no intermodulation between them. This keeps voices independent (no cross-voice order effects).
- If Position cancels the chosen harmonic (Position = 1/H), that harmonic can't bloom. The Harmonic knob's tooltip says so.

## Polyphony and CPU
- **Typical use:** 1 to 6 voices (leads, chords).
- **Budget:** a string, a loop delay, two one-poles, a band-pass, a `tanh` and an envelope follower per voice. 8 voices under 3 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Hold Note | Drive 0.6, Harmonic 2, Feedback 1.4, Onset 0.8 s: the classic octave bloom | riff |
| Fifth Wail | Harmonic 3, Drive 0.8, Feedback 1.6, Sway 0.4 | riff |
| Amp Wall | Auto, Distance 1.5 m, Drive 0.9, Sway 0.5, chords into feedback | chords |
| Clean Swell | Drive 0.15, Tone 6 kHz, Harmonic 1, Onset 2.5 s, reverb send | drone |
| Walk Up | Auto, LFO 1 (0.05 Hz) → Distance: the bloom moves between harmonics as the player walks | drone |

**New phrase `riff`:** a short picked riff in A minor pentatonic (eighths at 110 BPM), then the last note (A3) held for 5 s, with a small bend up at 3 s.

## Tests that prove it works
- **Pitch:** Feedback 0, note 57: 220 Hz ±1 cent (the string's fractional delay).
- **No feedback, plain decay:** Feedback 0, Sustain 2 s: the note falls 60 dB in 2 s ±15 %.
- **Below threshold:** Feedback 0.8, Harmonic 2, Onset 0.05 s: the level at 2 f0 at 5 s is below its level at 0.5 s.
- **Blooms on the chosen harmonic:** Feedback 1.5, Onset 0.2 s, note 45 (110 Hz): after 3 s the strongest peak is at 2 f0 ±3 cents for Harmonic 2, and at 3 f0 ±3 cents for Harmonic 3, at least 20 dB above f0.
- **Auto follows distance:** Auto, note 45, Tone 10 kHz, a loop delay of 1.5 periods of f0 (Distance 4.68 m): f0 and 3 f0 are in anti-phase and 2 f0 in phase, so after 3 s the strongest peak is at 220 Hz ±3 cents.
- **Never runs away:** Feedback 2, Drive 1, Sway 1, every Harmonic, Distance 0.3, 1, 3 and 10 m, held 30 s: every sample is finite and |x| ≤ 2. The RMS over the last 5 s is within ±1.5 dB of the level Bloom level predicts.
- **Bloom level:** the settled RMS at Bloom level 0.25 is 6 dB ±1 dB below the RMS at 0.5.
- **Onset:** Feedback 1.5, Onset 2 s: the bloom harmonic at 1 s is at least 15 dB below its level at 4 s.
- **Mute:** with the amp release set to 5 s (so the engine is what's measured) and Mute 0.1 s, a blooming note falls 60 dB within 0.12 s of release, and does not come back.
- **No clicks:** a full-range jump of Distance between render calls has no step above the click threshold (the delay read is ramped).
- **Determinism:** two renders of the same phrase, Sway 1 included, are sample-identical.
- **Stability:** every macro at 0 and at 1 stays finite and under 0 dBFS for 10 s.

## Open questions
- Should the part share one amp (one loop for all voices), so chords intermodulate like a real guitar rig? It's possible (the engine owns all voices), but it needs a fixed render order rule, since voices render one at a time per chunk. Not in the first build.
- Should the bloom harmonic be set per key range (a "harmonic map"), so low notes bloom on the octave and high notes on the fundamental?
