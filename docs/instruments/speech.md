# Instrument: Lexi

## Identity
- **Engine id** (lowercase, stable, never renamed): `speech`
- **Display name** (short, for chips): `Lexi`
- **One-line blurb** (shown as a tooltip): "A talking chip: speaks a handful of words through an LPC lattice filter, at the pitch you play"

## The sound
The late-1970s talking-toy voice, in the spirit of the 1978 Speak & Spell: LPC speech at an 8 kHz rate, buzzy and robotic, with coarse frames you can hear stepping. Each note speaks a word at the note's pitch, so a melody sings words.
- **What it's for:** robot vocals, spoken hooks, "one, two, three, four" count-ins, glitchy leads and pitched vocal stabs.
- **Must never sound like:** a modern text-to-speech voice, a vocoder, or harsh, clipping fricatives. Its roughness is its character, but the words should be recognisable.

## How it works
- **Frames:** speech is a sequence of frames, 25 ms each (40 frames per second). Each frame holds 6 numbers: F1, F2 and F3 (formant frequencies), energy (0–15), voiced or not, and a pitch offset in half-semitones (the word's intonation).
- **Words:** a small `const` table of about 200 frames for 10 words: **Ah, Ooh, One, Two, Three, Four, Hello, Yes, No, Morph**. Under 2 KB. The frames are written by hand from published average formant values (Peterson & Barney for vowels, standard values for nasals and fricatives), not copied from any product's ROM.
- **Frame to filter:** at each frame boundary, the engine turns the frame into a 10-pole filter: F1–F3 from the frame, F4 and F5 fixed (3300 and 3750 Hz), each scaled by Size, with fixed bandwidths. The pole pairs above the internal Nyquist are dropped. The resulting polynomial is converted to 10 reflection coefficients (the step-down recursion). This is a few hundred operations per voice per frame, with no allocation.
- **Interpolation:** reflection coefficients, energy and pitch are interpolated across each frame in 8 steps, as the original chips did. Interpolating reflection coefficients keeps the filter stable.
- **Source:**
  - **Voiced** frames use a periodic excitation at the note's pitch (plus the frame's pitch offset × Intonation): Chirp (a short, decaying sine sweep, the classic toy buzz, built procedurally), Pulse (an impulse train) or Saw. Hiss mixes noise in.
  - **Unvoiced** frames use white noise (xorshift).
- **Lattice filter:** a 10-stage all-pole lattice driven by the reflection coefficients, scaled by the frame's energy.
- **Internal rate:** the source and lattice run at Rate (8 kHz by default), with a phase accumulator against the host rate. The output is held between internal samples and passed through a 2-pole low-pass (`dsp::Svf`) at 0.45 × Rate, like the toy's output filter.
- **Crunch:** quantizes the reflection coefficients to Crunch bits (clamped to ±(1 − 2^−bits), so the lattice stays stable) and the output to the same number of bits.
- **Playback:** the word is read from Start at Speed (frames per second × Speed). At its end, End decides: Hold (keep the last voiced frame), Silence, or Loop (back to Start).
- **Mode:**
  - **Fixed:** every note speaks Word.
  - **Cycle:** each note speaks the next word, from Word through Count words, then wraps. The counter is engine-wide (one engine instance owns all the part's voices), advanced in `start`, and reset when the Word, Mode or Count macro changes.
  - **Key:** the key's place in the octave picks the word (C = Ah, C♯ = Ooh, … A = Morph; A♯ and B repeat Ah and Ooh).
- **Output:** `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | word | Word | Ah, Ooh, One, Two, Three, Four, Hello, Yes, No, Morph | Hello | | choice | the word each note speaks |
| 2 | mode | Mode | Fixed, Cycle, Key | Fixed | | choice | one word, the next word on each note, or a word per key |
| 3 | count | Count | 2–10 | 4 | | int | how many words Cycle steps through before it wraps |
| 4 | speed | Speed | 0.25–4 | 1 | × | log | how fast the word is spoken, without changing its pitch |
| 5 | start | Start | 0–1 | 0 | % | linear | where in the word to start; route an LFO to scrub it |
| 6 | end | End | Hold, Silence, Loop | Hold | | choice | what happens when the word is over |
| 7 | intonation | Intonation | 0–1 | 0.5 | % | linear | the word's own pitch contour: 0 is a monotone on the note |
| 8 | source | Source | Chirp, Pulse, Saw | Chirp | | choice | the buzz the voice is made from |
| 9 | hiss | Hiss | 0–1 | 0.1 | % | linear | breath noise mixed into voiced sounds |
| 10 | size | Size | 0.7–1.4 | 1 | × | log | scales every formant: below 1 is a bigger, darker voice |
| 11 | rate | Rate | 4000–24000 | 8000 | Hz | log | the internal sample rate: 8 kHz is the classic toy |
| 12 | crunch | Crunch | 4–16 | 10 | | int | bits for the filter and the output: lower is rougher |

## Per-voice behaviour
- **Note start:** the frame reader goes to Start, the lattice state is cleared, the source phase resets and the noise is seeded from the slot. In Cycle mode the engine-wide counter picks this note's word and advances.
- **Note release:** nothing in the engine. The word keeps playing while the part's amp envelope fades it. With End on Silence, a voice still holds its slot until key-up and the part's release.
- **Velocity:** loudness only. A Velocity → Hiss or → Size route gives harder notes a different voice.
- **Pitch:** the voiced source follows `ctx.note` plus the word's contour × Intonation. The formants don't follow the note: that keeps it a voice. Notes above about Rate / 4 lose harmonics; that's part of the sound.

## Polyphony and CPU
- **Typical use:** Mono for spoken lines; 4 to 8 voices for chords of words.
- **Budget:** a 10-stage lattice at 8 kHz is tiny. 16 voices at Rate 24 kHz under 2 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Count In | Cycle from One, Count 4, Intonation 0.7, Mono | new: `count` |
| Robot Hello | Hello, Pulse source, Intonation 0, Crunch 6 | lead |
| Ooh Machine | Ooh, End Loop, Saw, Hiss 0.2, slow attack, poly | chords |
| Speak Keys | Key mode, short words on each key, Rate 8 kHz | arp |
| Morph Scrub | Morph, Speed 0.25, LFO 1 → Start: a frozen, scrubbed word | drone |

**New phrase `count`:** 8 detached quarter notes at 120 BPM on a simple four-note tune played twice, so Cycle mode speaks "one, two, three, four" twice.

## Tests that prove it works
- **Pitch:** Ah, End Hold, Intonation 0, Rate 16 kHz: note 57 measures 220 Hz ±2 cents after the first 200 ms.
- **Formants:** on the held Ah, the spectral envelope (LPC or cepstral smoothing) has peaks within 10 % of the frame's F1 and F2. They stay within 10 % on notes 48 and 60 (formants don't follow the key).
- **Size:** Size 1.2 raises F1 and F2 by 20 % ±4 %.
- **Lattice stable:** every frame of every word, and every interpolated step, at every Size and every Crunch value, gives reflection coefficients with |k| < 1 (a unit test over the table, no audio).
- **Word length:** Two at Speed 1 lasts its frame count × 25 ms ±1 frame (energy above −40 dB). At Speed 2 it lasts half as long ±1 frame.
- **Unvoiced:** in Yes at Rate 16 kHz, the "s" frames have their spectral centroid above 3 kHz and a spectral flatness at least 5× that of the vowel frames.
- **Cycle:** with Cycle from One and Count 4, eight notes speak One, Two, Three, Four, One, … Each note correlates above 0.95 with a Fixed render of that word.
- **Key mode:** key 62 (D) speaks One; key 74 speaks One an octave up.
- **End:** Silence gives exact zeros after the word; Loop restarts within one frame of the end; Hold keeps the level within 3 dB for 2 s.
- **Rate:** at Rate 8000, energy above 4.5 kHz is at least 40 dB under the energy below 4 kHz.
- **Crunch:** at Crunch 4 the output takes at most 16 distinct values per internal sample.
- **Stability:** every macro at 0 and 1, on every word, stays finite and below 0 dBFS.

## Open questions
- Cycle resets only when its macros change. Should it also restart after a pause? The engine has no clock, and a held-key count (as Glyph uses) would restart on every detached note.
- Are these 10 words the right ones? More words cost only table space, but the Word choice list is append-only.
- Should consonant onsets (the "t" of Two) be sharper than the 25 ms frame allows, with a per-frame burst flag?
