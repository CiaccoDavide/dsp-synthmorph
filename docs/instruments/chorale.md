# Instrument: Chorale

## Identity
- **Engine id** (lowercase, stable, never renamed): `chorale`
- **Display name** (short, for chips): `Chorale`
- **One-line blurb** (shown as a tooltip): "A synthetic voice that sings vowels and walks through a word on every note"

## The sound
A choir-like synthetic singer.
- **The source:** a glottal pulse with breath, shaped by five formant filters into vowels (a, e, i, o, u, plus "oo" and "mm").
- **The twist:** each note can walk through a sequence of vowels over its life (a "word", for example "o → a → i"), at a set speed, or morph between two vowels by key or velocity. A held chord becomes a choir singing a syllable.
- **What it's for:** choir pads, vocal leads, "talking" basses and robot voices.
- **Must never sound like:** a vocoder (no carrier/modulator), a buzzy saw through a static filter, or harsh sibilance.

## How it works
- **Glottal source:** a band-limited glottal pulse (the Liljencrants–Fant shape approximated with polyBLEP-corrected segments). Its "open quotient" sets the brightness (Tension).
  - **Breath:** noise gated by the pulse, mixed by Breath.
  - **Vibrato:** a per-voice slow vibrato with a natural onset delay, plus pitch jitter (small random wobble) for realism.
- **Formants:** 5 parallel band-pass resonators (`dsp::Svf` BP). Each vowel gives 5 frequencies, bandwidths and levels, from a `const` table for a male, female and child voice (Voice choice).
  - **Size:** scales every formant frequency (0.8 to 1.25), so the vocal tract is shorter or longer.
  - **Smooth motion:** formant frequencies are interpolated in log-frequency and ramped per render call.
- **Vowel path:** Vowel picks the start vowel. Word (choice) picks a sequence such as "a", "a-o", "o-a-i", "u-a", "i-e-a-o-u" or "mm-a". Word time is how long each step takes. A note walks its word once and then holds the last vowel.
- **Ensemble:** with Ensemble > 0, each voice renders 3 slightly detuned and delayed singers (shared formants, separate sources). One note is then a small section.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | voice | Voice | Male, Female, Child | Female | | choice | the formant set |
| 2 | vowel | Vowel | 0–6 (a, e, i, o, u, oo, mm) | a | | linear | the vowel, morphing smoothly between neighbours |
| 3 | word | Word | 0–7 | 0 (none) | | choice | a vowel sequence each note sings |
| 4 | wordtime | Word time | 0.05–2 | 0.3 | s | log | how long each step of the word takes |
| 5 | size | Size | 0.8–1.25 | 1 | × | log | vocal tract size: bigger is darker and larger |
| 6 | tension | Tension | 0–1 | 0.5 | % | linear | the glottal pulse: soft and breathy to pressed and bright |
| 7 | breath | Breath | 0–1 | 0.15 | % | linear | air noise in the voice |
| 8 | vibrato | Vibrato | 0–100 | 25 | ct | linear | vibrato depth |
| 9 | vibrate | Vib rate | 3–8 | 5.5 | Hz | linear | vibrato speed |
| 10 | vibdelay | Vib delay | 0–1.5 | 0.4 | s | linear | how long before the vibrato starts on a note |
| 11 | ensemble | Ensemble | 0–1 | 0 | % | linear | from one singer to a small section per note |
| 12 | jitter | Humanise | 0–1 | 0.3 | % | linear | small random pitch and timing variation |

## Per-voice behaviour
- **Note start:**
  - the glottal phase is randomised per singer;
  - the vibrato restarts with its delay;
  - the vowel path starts at its first vowel;
  - the jitter noise is seeded from the slot.
- **Note release:** nothing in the engine. The part's amp envelope fades the vowel it's on.
- **Velocity:** besides loudness, it raises Tension a little (louder singing is brighter), a fixed internal amount.
- **Pitch:** the source follows `ctx.note`. The formants don't follow the note: that's what makes it a voice.

## Polyphony and CPU
- **Typical use:** 8 voices for choirs; Ensemble triples the source cost.
- **Budget:** 3 sources and 5 SVFs per voice. 8 voices with Ensemble under 5 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Aah Choir | Female, vowel a, ensemble 0.6, slow attack, reverb send | chords |
| Ooh Pad | Male, vowel oo, ensemble 0.8, low tension: a soft, dark choir | chords |
| Talking Bass | Male, word "u-a", short word time, Mono | bass |
| Soprano Lead | Female, vowel a→i word, vibrato 40 ct with a delay | lead |
| Robot Speech | Child, word "i-e-a-o-u", 0.1 s word time, no vibrato, no jitter | arp |

## Tests that prove it works
- **Pitch:** vowel "a", no vibrato, no jitter: note 57 measures 220 Hz ±2 cents.
- **Formants:** for vowel "a" on the male voice, the spectral envelope (LPC or smoothed FFT) shows peaks within 8 % of the table's F1 and F2. Same for "i", whose F2 is above 2 kHz.
- **Formants don't follow the key:** notes 48 and 60 on "a" put F1 at the same frequency ±8 %.
- **Vowel morph:** halfway between "a" and "i", F2 lies between the two vowels' F2 values.
- **Word walk:** with word "a-i" and Word time 0.3 s, F2 at 100 ms is near "a" and at 500 ms near "i".
- **Vibrato delay:** with Vib delay 0.4 s, pitch deviation in the first 300 ms is under 3 cents and between 1 and 2 s it's at least half the Vibrato depth.
- **Size:** Size 1.2 raises F1 and F2 by 20 % ±3 %.
- **Stability:** every macro at 0 and 1 stays finite and below 0 dBFS. The SVF band-passes at maximum resonance stay bounded.

## Open questions
- Should consonants (short noise bursts: "s", "t", "k") be part of a word? They would make it speak, but they risk harshness.
- Are the 8 built-in words the right ones? Users can't type a word without a text field (a UI change).
