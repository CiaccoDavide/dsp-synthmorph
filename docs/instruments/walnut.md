# Instrument: Walnut

## Identity
- **Engine id** (lowercase, stable, never renamed): `walnut`
- **Display name** (short, for chips): `Walnut`
- **One-line blurb** (shown as a tooltip): "A three-oscillator 1970s monosynth made polyphonic: a driven transistor ladder, curved contours, and voices that drift like real circuits"

## The sound
The classic three-oscillator monosynth of 1970, in the spirit of the Minimoog Model D, with a voice card for every note.
- **Character:** fat, warm and slightly unstable:
  - three oscillators that never quite lock, so they beat slowly;
  - a 24 dB transistor ladder that rounds off and growls when the mixer is pushed;
  - resonance that thins the bass and sings into a sine at the top;
  - snappy contours with the curve of a charging capacitor.
- **Played polyphonically,** each note gets its own voice card with its own tolerances. Chords "breathe" the way a real polysynth's do: no two voices are identical, and none is perfectly in tune.
- **What it's for:** basses, leads, brass, pads, and the funk and prog sounds of the 1970s, now also as chords.
- **Must never sound like:** Analog (Synthmorph's clean, linear reference); a perfect, static digital VA where every voice is a clone; or a "vintage" effect of wow and noise laid on top.

**How it differs from Analog (`analog`):** three oscillators with the original's six shapes; free-running oscillators; a nonlinear ladder, oversampled and driven by the mixer; the original's contour shape; and per-voice-card tolerances. Analog stays the clean, cheaper all-rounder.

## Making it sound analogue: the strategy
The analogue sound comes from many small, specific deviations, each modelled where it happens in the circuit. A noise or wobble layer on top doesn't do it. Every one of them is scaled by **Age**: 0 is a perfectly calibrated, idealised instrument; the default 0.5 is a well-kept one; 1 is a tired one.

| What | Why it's audible | Model |
|---|---|---|
| **Free-running oscillators** | every note starts at a different phase, so attacks vary and stacks never phase-lock | phases are never reset at note start; each voice card's three phases keep running between notes |
| **Slow pitch drift** | the slow beating of two "unison" oscillators; chords breathing | each oscillator has a 1/f-like random walk (two smoothed random walks, 0.05 Hz and 0.7 Hz), ±3 cents at Age 0.5 |
| **Pitch jitter** | a hint of life in a held tone | 0.05 cent of white phase noise a sample, low-passed at 2 kHz |
| **Tracking error** | high notes go slightly sharp or flat, and the oscillators drift apart in the top octaves | each oscillator has a seeded scale error of ±0.15 %/octave × Age, relative to C3, plus an offset of ±2 cents |
| **Real wave shapes** | the original's saw isn't a straight line, and its pulse isn't flat | the saw's ramp has a slight exponential curvature (the capacitor charging), a flyback of about 1 µs (smoothed by BLEP) and AC coupling: a one-pole high-pass per oscillator (1 Hz as built, D98; first drafted at 8 Hz), so the pulses tilt and droop. The shark tooth is a triangle and a saw summed through the original's ratio. Narrow and wide pulses are at about 10 % and 30 % |
| **The mixer drives the ladder** | the famous growl when every level is up | the mixer sum goes into the ladder's input differential pair (`tanh`) at a gain set by Drive. At the top of Drive, the output feeds back into the mixer (the "headphone loop" trick), one sample late through a coupling capacitor |
| **A nonlinear ladder** | resonance that compresses, gets grainy, loses bass and self-oscillates into a sine | a ZDF transistor ladder with `tanh` at the input and in each stage, solved by one Newton step from the previous state, **run 2× oversampled** (`dsp::halfband`). Resonance up to self-oscillation (Emphasis 1). The bass loss is kept; it is authentic |
| **Component mismatch** | each voice card sounds a little different | each card has seeded tolerances, scaled by Age: cutoff ±4 %, the four stages' capacitors ±2 %, resonance ±3 %, contour times ±6 %, osc level ±0.5 dB |
| **Capacitor contours** | the snap and the slight bow of the attack and decay | an RC envelope: the attack aims at 1.5 and stops at 1 (a convex curve); decay and release are exponential. The release equals the decay, as on the original with its "Decay" switch on |
| **A noise floor and bleed** | an idle oscillator is never quite silent | at Age above 0, the oscillators bleed through the mixer at −70 dB when their levels are at 0, and the VCA leaks at −80 dB. Both are fixed small values: a texture you can't hear but can measure |

**Voice cards:**
- **Count:** the engine has 8 cards. Each note takes the next card in rotation (the engine's own round-robin, independent of the part's slot), so a repeated note moves across cards, as on a polysynth with cyclic assignment.
- **What a card holds:** its oscillator phases and drift states, which persist between notes, and its tolerances.
- **Seeding:** tolerances are seeded per card from a fixed seed, so a preset always sounds the same instrument.
- **Polyphony:** with 8 cards a chord of 9+ notes shares a card between two notes. The note takes the card's tolerances, and its phases are fresh. That matches the part's 32-voice limit; the cards only colour the sound.

## How it works (signal flow, per voice)
```
osc 1 ┐
osc 2 ┼→ mixer (levels, Drive, loop) → input pair (tanh) → ladder 24 dB (2×, nonlinear) → out
osc 3 ┘                                              ↑ cutoff: knob + contour + keytrack
(osc 3 = noise when Wave 3 is Noise)
```
- **Oscillators:** polyBLEP and BLAMP, as in Analog. The curvature is a smooth polynomial term on the phase, so it adds no aliasing.
  - **Osc 1** plays the note. **Osc 2 and 3** are tuned by Tune 2 and Tune 3 (±24 st, continuous; Shift-drag for cents, as on Analog).
  - **Waves:** osc 1 and 2 have Triangle, Shark, Saw, Square, Wide and Narrow; osc 3 has Triangle, Reverse saw, Saw, Square, Wide, Narrow and **Noise** (pink).
- **Filter keytrack:** 0, ⅓, ⅔ or 1 octave per octave, as the original's two switches, relative to C3.
- **Filter contour:** Attack, Decay and Sustain (the original's ADS); release equals decay. Contour is the amount, from 0 to 4 octaves up.
- **The amp:** the part's ADSR, as for every engine (D6). Presets that want the original's loudness contour set A, D, S and R so that R = D.
- **Glide, mono, legato and bend:** the part's, so a classic mono lead is a preset with Mono and Glide.
- **Output:** a VCA stage with a slight `tanh` at its input. At Drive 0 and the default levels, one voice peaks around −6 dBFS. `dsp::soft_limit` at the end.

## Controls (macros, 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | wave1 | Wave 1 | Tri, Shark, Saw, Square, Wide, Narrow | Saw | | choice | oscillator 1's wave |
| 2 | wave2 | Wave 2 | Tri, Shark, Saw, Square, Wide, Narrow | Saw | | choice | oscillator 2's wave |
| 3 | wave3 | Wave 3 | Tri, Rev saw, Saw, Square, Wide, Narrow, Noise | Saw | | choice | oscillator 3's wave, or noise |
| 4 | tune2 | Tune 2 | −24–24 | 0.08 | st | linear | oscillator 2's pitch from oscillator 1 |
| 5 | tune3 | Tune 3 | −24–24 | −12 | st | linear | oscillator 3's pitch from oscillator 1 |
| 6 | lvl2 | Osc 2 | 0–1 | 0.8 | % | linear | oscillator 2's level |
| 7 | lvl3 | Osc 3 | 0–1 | 0.6 | % | linear | oscillator 3's level, or the noise's |
| 8 | drive | Drive | 0–1 | 0.4 | % | linear | the mixer level into the filter (oscillator 1 included): clean to growling; the top quarter closes the feedback loop |
| 9 | cutoff | Cutoff | 20–20000 | 1500 | Hz | log | the ladder's cutoff |
| 10 | emphasis | Emphasis | 0–1 | 0.2 | % | linear | resonance; sings into a sine at the top and thins the bass on the way |
| 11 | contour | Contour | 0–4 | 2 | oct | linear | how far the filter contour opens the cutoff |
| 12 | fattack | F.Attack | 0.001–10 | 0.005 | s | log | filter contour attack |
| 13 | fdecay | F.Decay | 0.005–20 | 0.4 | s | log | filter contour decay, and its release |
| 14 | fsustain | F.Sustain | 0–1 | 0.3 | % | linear | filter contour level while held |
| 15 | keytrack | Keytrack | 0, ⅓, ⅔, 1 | ⅔ | | choice | how the cutoff follows the keyboard |
| 16 | age | Age | 0–1 | 0.5 | % | linear | how far from ideal the circuits are: drift, tolerances, curves and bleed |

Osc 1's level is implied: it is always full, and Drive sets the overall mixer level. That keeps the budget at 16 with Age on the card, a deliberate choice (see open question 1).

## Per-voice behaviour
- **Note start:** the next voice card in rotation. The oscillators keep running (no phase reset). The filter contour restarts from its current level, as an analogue envelope retriggers, so there is no step. The ladder's state carries over within a card.
- **Note release:** the filter contour releases at F.Decay; the part's amp releases.
- **Velocity:** loudness only (the part). The original had no velocity; velocity → cutoff is a matrix route if wanted.
- **Pitch:** follows the keyboard, plus the card's drift and tracking error (none at Age 0).

## Polyphony and CPU
Up to 32 voices. Budget: 32 voices at Drive 1 and Emphasis 0.8 under 12 % of one M2 core at 48 kHz. The 2× ladder dominates: about 4 `tanh` (rational approximation) and one Newton step at 96 kHz per voice.

## Presets to ship (6)
| Name | Description | Demo phrase |
|---|---|---|
| Walnut Bass | 3 saws, Osc 3 −12, Drive 0.6, short contour, Keytrack 0, Mono | bass |
| Thumb Funk | square + narrow, Emphasis 0.5, snappy contour, Mono with glide | funk |
| Singing Lead | Emphasis 0.9, Keytrack 1, Contour 1, Mono legato with glide: the lead that whistles | lead |
| Brass Section | 3 saws detuned, F.Attack 0.12, Contour 2.5, poly | chords |
| Velvet Poly | tri + shark, Cutoff 900, Age 0.7, slow attack, poly: the chords breathe | swell |
| Overdriven Organ | squares at 0, +12 and +19, Drive 1 (the loop), Emphasis 0.1, poly | comp |

Check the names against the existing presets at build time (the Cicada lesson).

## Tests that prove it works
- **Pitch:** at Age 0, note 69 measures 440 Hz ±1 cent on every wave of osc 1, and Tune 2 = 7 puts osc 2 at a fifth ±1 cent.
- **Age:**
  - at 0, all 8 cards are identical: the same spectrum and pitch;
  - at 0.5, the pitches across cards spread 1–8 cents, and the cutoffs differ (the centroid spreads);
  - at 1, everything stays within ±20 cents.
- **Drift:** at Age 0.5, two oscillators at Tune 2 = 0 beat at a rate that changes over 10 s (not constant). The drift's power sits mostly below 1 Hz.
- **Free running:** the phase at the start of two consecutive notes on the same card differs (from the waveform's zero crossing), and a 1 ms amp attack shows no click.
- **Tracking error:** at Age 1, osc 1 and osc 2 at Tune 0 differ more at note 96 than at note 48.
- **Wave shapes:**
  - the Shark's harmonic ratio matches its tri + saw recipe ±1 dB;
  - Narrow and Wide's notches sit at the harmonics for 10 % and 30 % ±1;
  - a 40 Hz square at Age 0.5 has a plateau that droops (AC coupling) by 3–15 %.
- **Aliasing:** a saw at 3951 Hz keeps its aliases at −70 dB or lower; the ladder at Drive 1 and Emphasis 0.9 on a 2 kHz saw keeps them at −60 dB or lower (the 2× oversampling).
- **Ladder:**
  - its slope is −24 dB/oct ±3 above the cutoff, at Emphasis 0 and Drive 0;
  - at Emphasis 1 with no input it self-oscillates at the cutoff ±3 %, as a near sine (THD under 5 %);
  - at Emphasis 0.9, 100 Hz sits 4–10 dB down against Emphasis 0 (the bass loss is kept);
  - Drive compresses: +12 dB in gives under +6 dB out at Drive 1;
  - the 3rd harmonic of a low-passed tone rises with Drive.
- **Loop:** Drive 1 against 0.75 adds energy below the note (the loop's intermodulation) and stays finite with every level at 1.
- **Contours:**
  - the attack reaches 63 % in 30–45 % of the attack time (the convex RC);
  - the decay is exponential (a linear dB slope ±1 dB);
  - the release equals the decay;
  - a retrigger in mid-decay starts from the current level (no step).
- **Keytrack:** ⅓, ⅔ and 1 move the cutoff 4, 8 and 12 semitones per octave ±0.5 (measured on the self-oscillation).
- **Cards:** a repeated note moves across cards (successive notes measure different pitches at Age 0.5), and a chord of 9 shares a card without NaN or clicks.
- **Determinism:** the same render twice is bit-identical; 1-, 7- and 32-sample calls agree ±1e-5 (the drift runs on absolute time, not call counts).
- **The standard ones:** level, release, NaN at the macro ends, denormals, no_alloc and far_notes; the perf budget.

## Open questions (answered: the recommended answers were taken, D98)
1. **The 16-knob budget:** the original's panel has more than 16 controls. *Recommended:*
   - Osc 1's level is implied by Drive;
   - the noise is Wave 3's 7th choice;
   - the release equals the decay;
   - the oscillators' ranges come from Tune 2 and 3 and the part's transpose;
   - the original's mod wheel routing (osc 3 or noise to the pitch or the filter) goes in the modulation matrix;
   - Age gets its own knob.
   **Alternative:** drop Age and fix it at 0.5, then give osc 1 a level.
2. **Audio-rate "Osc 3 → filter" modulation** (the original's Filter Modulation switch at audio rate): the matrix only has LFOs and envelopes. *Recommended: not now.* A matrix source "engine osc" would be a new hook; note it as a later idea.
3. **An engine-side loudness contour** (an RC curve on the amp too)? *Recommended: no.* The part owns the amp (D6); the presets set R = D. Revisit if the part's envelope sounds wrong next to the RC filter contour.
4. **Shared power-supply sag** (pitch drooping slightly when many voices play)? *Recommended: no.* It can't be heard in tests, and it would be a cross-voice engine (D35).
5. **Name:** Walnut, after the wooden case. *Recommended: yes.*
