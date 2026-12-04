# Instrument: Hammer

## Identity
- **Engine id** (lowercase, stable, never renamed): `piano`
- **Display name** (short, for chips): `Hammer`
- **One-line blurb** (shown as a tooltip): "An acoustic piano from partials: felt hammers, stiff strings in pairs and threes, soundboard and pedal shimmer"

## The sound
The acoustic piano, grand or upright, built from its physics rather than from samples. This is modal/additive modelling, in the spirit of physically modelled pianos.
- **Character:**
  - a hammer that gets brighter, not just louder, as you play harder;
  - stretched, slightly inharmonic overtones that make a low note sound like a piano and not an organ;
  - two or three strings per note that beat gently and give the fast-then-slow "double decay";
  - a woody knock from the soundboard;
  - a soft halo of sympathetic strings.
- **What it's for:** chords, ballads, classical and jazz voicings, and split bass-and-chords playing.
- **Must never sound like:** a static sample loop, a sine organ with a fade, or perfectly harmonic and perfectly in tune (it reads as electronic).

## How it works
- **Additive partials per string.** Each partial is a decaying complex rotator: two multiplies and a decay per sample, with no filter. The rotation and decay coefficients are recomputed per render call from `ctx.note`, so bend works.
- **Inharmonicity:** partial n of a string sits at n · f1 · √((1 + B·n²) / (1 + B)), so partial 1 is exactly at the note.
  - B comes from a `const` table of about 10 points across the keyboard (from about 0.0002 in the bass to about 0.02 in the top octave), interpolated;
  - the table differs for Grand and Upright (the shorter upright strings are stiffer);
  - Stiffness scales B.
- **Partial count:** up to 40 per string, stopping below 0.45 × the sample rate. A partial whose level falls below −90 dB is skipped from then on.
- **Strings per note:** 1 below note 32, 2 from 32 to 46, and 3 from 47 up, as on a real piano.
  - Unison detunes them symmetrically (±Unison/2 for two, −U, 0, +U for three).
  - The extra strings carry partials 1 to 12 only: that's where the beating is heard, and it keeps the cost down.
- **Double decay:** on multi-string notes each partial's envelope is a sum of a fast decay (the "prompt sound", about 85 % of the energy) and a slow one (the "aftersound"). This stands in for the strings' coupling at the bridge. Single-string notes decay at one rate.
- **Decay times:** T60 per key from a `const` table, about 25 s at note 21, 10 s at 60, 3 s at 84 and 1 s at 100. Higher partials die faster (T60 / (1 + 0.02·n²)). Decay scales them all.
- **The hammer:**
  - **amplitude** of partial n = |sin(π·n/8)| / n (the strike point at 1/8 of the string) × a 2-pole low-pass in n;
  - **brightness:** the low-pass sits at f1 × (3 + 30 × h), where h = Hardness × (1 − Vel→bright + Vel→bright × velocity), so harder hits reach higher partials;
  - **contact:** the partials fade in over a raised-cosine contact time of 4 ms (soft) to 1 ms (hard). That's the hammer's contact, and it prevents a click.
- **Stretch tuning:** a smooth curve in cents applied to f1 per key, 0 at note 69. At Stretch 1 it's about −15 ct at note 24 and +25 ct at note 100, a typical tuner's stretch.
- **Dampers:** notes up to 88 have dampers. On `release`, every partial switches to the Damper T60. Notes 89 and up have no dampers and ring on, as on a real piano.
- **Soundboard:**
  - **knock:** a 30 ms burst of filtered noise at note start, scaled by velocity;
  - **body:** three `dsp::Svf` band-pass peaks (Grand about 100, 250 and 600 Hz; Upright about 140, 330 and 800 Hz), applied to the knock and mixed with the strings by Soundboard.
- **Resonance (pedal shimmer):** 8 extra quiet rotators per voice. They sit at the struck note's partials 1 to 8, but tuned as the strings an octave, a twelfth and two octaves below would place them (their own B and stretch), so they're a few cents off. They start at −24 dB × Resonance, decay twice as slowly as the strings, and are damped with the note. This imitates open strings answering the note.
- **Tone:** an `Svf` low-pass on the output (the lid). Then `dsp::soft_limit`.
- **Stereo:** low notes lean left and high notes right (±0.3, the player's view), a fixed pan per voice from the key. The part's pan is on top.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | model | Piano | Grand, Upright | Grand | | choice | string stiffness, decay and soundboard of a grand or an upright |
| 2 | hardness | Hardness | 0–1 | 0.5 | % | linear | the felt: soft and round to hard and bright |
| 3 | velbright | Vel → bright | 0–1 | 0.7 | % | linear | how much harder playing brightens the tone |
| 4 | stiffness | Stiffness | 0–2 | 1 | × | linear | string inharmonicity: 0 is perfectly harmonic, 2 is clangy |
| 5 | unison | Unison | 0–20 | 1 | ct | linear | detune between the strings of a note: gentle beating up to honky-tonk |
| 6 | decay | Decay | 0.3–3 | 1 | × | log | scales how long notes ring while held |
| 7 | release | Damper | 0.02–1 | 0.08 | s | log | how fast the damper stops a note after key-up |
| 8 | board | Soundboard | 0–1 | 0.5 | % | linear | the woody knock and body at each note's start |
| 9 | resonance | Resonance | 0–1 | 0.3 | % | linear | the shimmer of open strings answering the note |
| 10 | stretch | Stretch | 0–1 | 0.5 | % | linear | stretched tuning: low notes flat, high notes sharp |
| 11 | tone | Tone | 1000–16000 | 9000 | Hz | log | the lid: dark to open |

## Per-voice behaviour
- **Note start:** every rotator restarts from zero and the hammer contact ramp starts. The body filters keep their state, so repeated notes overlap.
- **Note release:** `release` switches the strings and the resonance rotators to the Damper decay, except on notes 89 and up. The part's amp envelope uses sustain 1 and a release of about 3 s, so the engine's dampers shape the end, and undamped top notes still ring.
- **The sustain pedal** is the part's (D12): a note released under the pedal gets `release` only at pedal-up, so the dampers act on pedal-up, as on a piano.
- **Velocity:** central. It sets the hammer brightness (through Vel → bright), the contact time and the knock level. The part's velocity sets the loudness on top.
- **Pitch:** follows the keyboard, stretched by Stretch. Bend moves every partial.

## Polyphony and CPU
- **Typical use:** 16 to 32 voices; pedalled playing uses all 32.
- **Budget:** the most expensive classic engine. Up to 72 rotators per voice in the 3-string range (40 + 2 × 12 + 8), fewer at the top. Aim for 32 voices under 15 % of one M2 core at 48 kHz. The −90 dB cut-off and the 12-partial limit on extra strings are what make that possible.
- **Constraint:** the engine can't tell the part a voice has finished (see Kit). Undamped top notes and long pedalled tails hold their slot for the part's 3 s release; the part steals the oldest when all 32 are busy.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Concert Grand | Grand, defaults, Resonance 0.4: the reference sound | dynamics |
| Bright Grand | Hardness 0.75, Tone open, Soundboard 0.6: a pop and rock piano | chords |
| Upright | Upright, Hardness 0.45, Tone 6 kHz, shorter Decay | new: `pedal` |
| Felt Piano | Hardness 0.1, Vel → bright 0.3, Tone 2.5 kHz, Resonance 0.6: the soft, intimate felt sound | new: `pedal` |
| Honky Keys | Upright, Unison 14 ct, Stretch 0.3: the saloon honky-tonk | split |

**New phrase `pedal`:** a slow left-hand arpeggio with a melody above. The sustain pedal is pressed after each chord and lifted and pressed again at each chord change, 2 s per chord, so the dampers, the double decay and the shimmer are heard.

## Tests that prove it works
- **Pitch:** Stretch 0, Unison 0: partial 1 of note 69 measures 440 Hz ±1 cent (measured 200 ms in). Notes 21 and 108 are within ±1 cent too.
- **Inharmonicity:** Stiffness 1, note 36: partials 1 to 10 sit at n · f1 · √((1 + B·n²) / (1 + B)) ±3 cents with the table's B. At Stiffness 0, they sit within ±2 cents of n · f1.
- **Stretch:** at Stretch 1, note 100 is at least 15 cents sharp, note 24 at least 10 cents flat, and note 69 within ±1 cent.
- **Strike point:** note 48: partial 8 is at least 15 dB below the mean of partials 7 and 9.
- **Velocity brightens:** at Vel → bright 0.7, the spectral centroid of note 60 at velocity 1 is at least an octave above velocity 0.3, after level normalisation.
- **Double decay:** note 60, Unison 1: the fundamental falls at least twice as fast (in dB/s) over 0–0.5 s as over 2–4 s. On note 28 (one string), the two rates are within ±25 %.
- **Beating:** note 60, partial 6 over 0.5–3 s, after removing an exponential fit: ripple under 1 dB at Unison 0, over 3 dB at Unison 3.
- **Keyboard decay:** the T60 of note 84 is at most a third of note 36's.
- **Damper:** note 60 released at 1 s falls 60 dB within Damper × 6.9 ±30 %. Note 96 released at 1 s drops less than 10 dB in the next 0.5 s.
- **Pedal:** a note released under the sustain pedal drops less than 10 dB over 0.5 s, then falls as with the damper after pedal-up.
- **Soundboard:** Soundboard 1 against 0, on note 84: at least 10 dB more energy in 80–700 Hz in the first 40 ms, and within 3 dB after 300 ms.
- **Resonance:** Resonance 1 against 0, on note 48: at least 6 dB more energy 4 s into a held note, all of it within ±40 cents of the note's partials.
- **Onset:** the first non-zero sample is the note's start sample, and the max step at velocity 1 stays under the click threshold.
- **Stability:** a 10-note cluster at velocity 1 with every macro at its ends stays finite and below 0 dBFS.

## Open questions
- **Real pedal resonance** (every undamped string ringing while the pedal is down, even for notes not played) needs the engine to know the pedal. `VoiceCtx` has no pedal state. Add `sustain: bool` to `VoiceCtx` (an API change, a new decision), or keep the per-note shimmer described here?
- **Half-pedalling** (CC 64 between 0 and 127): the part treats the pedal as on or off. Same question as Tine.
- **A re-struck key:** the part steals a voice still sounding on the same key (a 3 ms kill fade) and starts a new one, so the old ring is cut. A real hammer re-strikes strings that are still moving, adding to their energy. Is the cut audible enough to need an engine hook (for example, carrying the old partials' state into the new voice in `start`)? Listen to repeated notes under the pedal.
- Should the engine free undamped voices early once they fall below −90 dB? That's the same "engine says finished" question raised for Kit.
- Add an una corda (soft pedal, CC 67)? The part has no CC 67 today.
