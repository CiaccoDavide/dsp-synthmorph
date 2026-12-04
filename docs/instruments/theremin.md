# Instrument: Ether

## Identity
- **Engine id** (lowercase, stable, never renamed): `theremin`
- **Display name** (short, for chips): `Ether`
- **One-line blurb** (shown as a tooltip): "Theremin and ondes-style leads: a pure, singing tone with a hand's swoop, wide vibrato and resonant speakers"

## The sound
The two early electronic solo instruments, in the spirit of the theremin and the ondes Martenot:
- the theremin's pure, slightly hollow, vocal tone from beating oscillators, with its swooping, overshooting pitch and wide vibrato (1950s sci-fi, Clara Rockmore's classical playing);
- the ondes' timbre stops (sine, hollow, bowed, nasal) and its special loudspeakers: a set of sympathetic strings, a metal gong, and springs.

It's for solo leads, eerie lines and slow melodies over pads. It's monophonic at heart, but it works in Poly for chords. It must never sound like a plain sine preset with an LFO on it: the hand's lag and overshoot and the delayed, growing vibrato are what make it human.

## How it works
- **Tone (Wave):**
  - **Theremin:** the difference tone of two beating oscillators, modelled as a sine passed through a gentle, slightly asymmetric curve that adds a weak 2nd and 3rd harmonic. Warmth adds a tube-like asymmetric saturation (mostly even harmonics).
  - **Sine:** the ondes' pure wave.
  - **Hollow:** odd harmonics only (a soft square, polyBLEP).
  - **Bowed:** a soft, narrow pulse, bright and string-like (polyBLEP).
  - **Nasal:** a saw through a narrow band-pass at 3 × f0: thin and reedy.
- **Octave:** mixes in the same wave an octave up (the ondes' octave stop).
- **Air:** band-passed noise riding on the tone, like breath or valve hiss.
- **Fixed formant:** one `dsp::Svf` band-pass at Formant Hz, mixed by Formant level. It doesn't follow the note, so the tone has a body, like a speaker cabinet or a singer's mouth.
- **Pitch path (the hand):** the engine follows `ctx.note` (which already has the part's glide and bend) through a second-order "hand" response. Hand 0 follows exactly; at 1 it lags and overshoots a jump by up to about 50 cents, then settles in about 0.3 s. This sits on top of the part's glide, which remains the slide time.
- **Scoop:** at note start the pitch begins Scoop cents below the note and rises into it through the same hand response.
- **Vibrato:** a sine at Vib rate with Vib depth in cents. It fades in over Vib delay after the note start, and its rate drifts by ±5 % (a slow random walk) like a real hand. It stays engine-side because the matrix has no delayed fade-in (D26: no "via").
- **Speaker (Diffuser),** after the tone, mixed by Diffuser mix:
  - **Direct:** none.
  - **Springs:** three dispersive all-pass chains with feedback, delays 25–45 ms: a drippy spring halo.
  - **Gong:** 8 high-Q band-passes at fixed inharmonic ratios (a metal plate's modes) driven by the tone: a ringing, clangy halo that doesn't follow the note.
  - **Palm:** 12 comb resonators tuned chromatically from C3 to B3, each feeding back with a 4 s T60: strings that ring in sympathy with the notes played.
- **Output:** `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | wave | Wave | Theremin, Sine, Hollow, Bowed, Nasal | Theremin | | choice | the tone |
| 2 | warmth | Warmth | 0–1 | 0.3 | % | linear | tube-like saturation: from pure to thick |
| 3 | octave | Octave | 0–1 | 0 | % | linear | adds the tone an octave up |
| 4 | air | Air | 0–1 | 0.05 | % | linear | breathy noise on the tone |
| 5 | formant | Formant | 300–3000 | 1000 | Hz | log | where the fixed body resonance sits |
| 6 | formantamt | Body | 0–1 | 0.3 | % | linear | how strong the body resonance is |
| 7 | hand | Hand | 0–1 | 0.3 | % | linear | how the pitch lands: 0 is exact, 1 lags and overshoots |
| 8 | scoop | Scoop | 0–200 | 30 | ct | linear | each note slides up into pitch from this far below |
| 9 | vibrato | Vibrato | 0–200 | 35 | ct | linear | vibrato depth, once it has faded in |
| 10 | vibrate | Vib rate | 3–9 | 6 | Hz | linear | vibrato speed |
| 11 | vibdelay | Vib delay | 0–2 | 0.4 | s | linear | how long the vibrato takes to fade in |
| 12 | diffuser | Speaker | Direct, Springs, Gong, Palm | Direct | | choice | the resonant speaker the tone plays through |
| 13 | diffmix | Speaker mix | 0–1 | 0.3 | % | linear | how much of the speaker you hear |

## Per-voice behaviour
- **Note start:** the tone's phase resets to 0. The hand starts Scoop cents below the note, the vibrato restarts at depth 0 with its delay, and the speaker's resonators keep their state if the slot was in use (a new note into a ringing Palm stays smooth).
- **Legato moves (D12):** no `start`, so no scoop and no vibrato restart: the hand carries the pitch to the new note, overshoot included. This is the theremin's main gesture; presets use Legato with a short part glide.
- **Note release:** nothing in the engine. The speaker's ring is cut by the part's amp release, so Gong and Palm presets use a long part release (see open questions).
- **Velocity:** loudness only. Theremins have no velocity; presets use a soft velocity curve. Pressure → Level and Wheel → Vibrato are good preset routes.
- **Pitch:** follows the keyboard through the hand response. The formant and the speaker's resonances don't follow it.

## Polyphony and CPU
- **Typical use:** 1 voice (Legato). Up to 8 for chords.
- **Budget:** one oscillator, a few SVFs and, at most, 12 combs (Palm) per voice. 1 voice with Palm under 1 %, 8 voices with Palm under 5 % of one M2 core.
- **Memory:** Springs and Palm need per-voice delay lines, sized in `reset` (Palm: 12 × one period of C3; Springs: 3 × 45 ms).

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Theremin | Theremin wave, Hand 0.5, vibrato 40 ct after 0.5 s, Legato with 80 ms glide | new: `swoop` |
| Space Signal | Theremin, Warmth 0.6, vibrato 120 ct at 7 Hz, Springs 0.4: the 1950s flying saucer | swoop |
| Ondes Palm | Sine with Octave 0.2, Palm 0.5, release 2.5 s | lead |
| Gong Ondes | Hollow, Gong 0.6, release 3 s | lead |
| Nasal Ondes | Nasal, Body 0.5 at 1.4 kHz, Pressure → Level route | lead |

**New phrase `swoop`:** a slow legato melody with overlapping notes and wide leaps (an octave, a sixth), each long note held 1.5 s, so the hand's overshoot and the delayed vibrato are both heard.

## Tests that prove it works
- **Pitch:** Sine, Hand 0, Scoop 0, Vibrato 0: notes 45, 69 and 93 measure their pitch ±1 cent.
- **Theremin tone:** Theremin wave, Warmth 0: the 2nd and 3rd harmonics are between −40 and −20 dB. At Warmth 1, the 2nd harmonic rises by at least 10 dB.
- **Fixed formant:** Bowed, Formant 1500 Hz, Body 1: the spectral envelope peaks within 10 % of 1500 Hz on both note 48 and note 72.
- **Hand:** a legato move of +12 semitones with the part's glide at 0. At Hand 0 the pitch is within 5 cents of the target 10 ms later. At Hand 1 it overshoots by 20 to 60 cents and is within 5 cents by 400 ms.
- **Scoop:** Scoop 100 ct, Hand 0.3: the pitch at 5 ms is 70 to 100 cents low, and within 3 cents at 300 ms.
- **Vibrato delay:** Vib delay 0.5 s, Vibrato 50 ct: the pitch deviation over the first 300 ms is under 5 cents, and between 1 and 2 s at least 35 cents peak.
- **Gong:** Gong at mix 1 adds spectral peaks at its 8 mode frequencies (within 2 %), at the same frequencies on notes 60 and 67.
- **Palm:** Sine, Palm mix 1: after a legato move from note 60 to note 62, the 261.6 Hz component 100 ms later is at least 20 dB above the same measurement with Direct (the C strings still ring).
- **Direct is bypass:** Direct at mix 1 is bit-identical to mix 0.
- **Stability:** every Wave × Speaker at mix 1, Warmth 1 and Octave 1 over 10 s stays finite and below 0 dBFS.

## Open questions
- The speakers' ring is cut by the part's amp release, as with Kit's one-shots. Long releases work, but they also stretch the dry tone. Would an engine-side "tail" (the voice keeps sounding until the speaker is quiet) be worth an engine-API change?
- Should the ondes' ribbon and its finger "intensity key" be modelled (a separate volume key), or is Pressure → Level enough?
- Is Palm better as a part-wide resonator (all voices into one string set)? With per-voice combs, two voices don't share sympathetic strings.
