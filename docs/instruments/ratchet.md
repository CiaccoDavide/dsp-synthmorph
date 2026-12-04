# Instrument: Ratchet

## Identity
- **Engine id** (lowercase, stable, never renamed): `ratchet`
- **Display name** (short, for chips): `Ratchet`
- **One-line blurb** (shown as a tooltip): "Pitch becomes rhythm: each note ticks at its own rate, and chords become polyrhythms"

## The sound
Each note is a stream of short, pitched ticks. The tick rate is the note's frequency divided down by a number of octaves, so pitch and tempo are the same thing at different speeds.
- **Low rates:** a chord becomes a polyrhythm. A fifth (3:2) ticks three against two; a major third (5:4) five against four. Equal-tempered intervals are a hair off the pure ratios, so the rhythms slowly phase against each other, like tape loops drifting apart. Snap locks them to the pure ratio.
- **Middle rates:** buzzing, flapping, motor-like.
- **Audio rates:** the ticks fuse into a tone at the note's pitch. The accent pattern then becomes part of the waveform, so it shows up as sub-harmonics.
- **Accents:** each stream walks through a Euclidean pattern (Hits spread over Steps), so even one held note grooves.
- **What it's for:** generative rhythms from held chords, percussive arps, "rhythm to tone" sweeps, glitchy basses.
- **Must never sound like:** a plain arpeggiator or a tempo-synced gate. There is no tempo in the engine: the rhythm comes from the pitch.

## How it works
- **Tick rate** per voice: r = `note_hz(note)` / 2^Divide. With Snap above 0, each note's rate is pulled toward the nearest simple ratio (from a `const` list with numerators and denominators up to 8) of the lowest held note's rate, in log units.
- **Tick clock:** a phase accumulator at r. Each wrap is a tick, and its exact fractional position inside the sample is kept. The step counter advances once per tick.
- **Euclidean accents:** step i (after Rotate) is a hit when ⌊i × Hits / Steps⌋ ≠ ⌊(i − 1) × Hits / Steps⌋. That's the Euclidean (Bjorklund) pattern up to rotation. Hits get full level. Other ticks get 1 − Rests (Rests 1 leaves silent gaps).
- **Swing** delays every odd tick by Swing × the tick period. **Humanize** adds a seeded random offset (up to ±10 % of the period) and a level change (up to −6 dB) per tick.
- **Grains:** each tick excites a per-voice two-pole resonator tuned to the note + Grain pitch, with a ring time of Ring. One resonator per voice means overlapping grains cost nothing extra.
  - **Click:** a 2-sample raised-cosine impulse, placed at the tick's fractional position, so audio-rate ticks don't jitter.
  - **Noise:** a 1 ms burst of seeded noise.
  - **Chirp:** an impulse, and the resonator's pitch starts 2 octaves high and falls to its target over 8 ms (a small kick-drum drop).
- **Shared downbeat (Lock):** with Lock on Shared, every voice counts its ticks from one engine-wide origin, so streams line up and their polyrhythm repeats predictably. The origin resets when a note starts with no other key of the part held. It works without a clock:
  - each voice keeps the number of samples it has rendered since the origin;
  - `start` is only called at event times, when every sounding voice has rendered up to the same sample (the part renders each voice over the whole block, and the synth splits blocks at events, D7);
  - so a new voice copies the count from any voice still held and starts its phase from there.
  - Free mode starts each stream on its own note-on (its first tick is the note-on sample).
- **Output:** the resonator through a one-pole low-pass (Tone). Width pans ticks alternately left and right by step. Then `soft_limit`.
- **Determinism:** Humanize and noise are seeded from the slot and the note.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | divide | Divide | 0–10 | 6 | oct | linear | how many octaves below the note the ticks run: 0 is a tone, 6 is a rhythm |
| 2 | snap | Snap | 0–1 | 0 | % | linear | pulls each note's rate to a pure ratio of the lowest note, so the polyrhythm stops drifting |
| 3 | lock | Lock | Free, Shared | Shared | | choice | Shared: every note's ticks count from the same downbeat |
| 4 | steps | Steps | 1–16 | 8 | | int | the length of the accent pattern |
| 5 | hits | Hits | 1–16 | 5 | | int | how many accents are spread evenly over the steps |
| 6 | rotate | Rotate | 0–15 | 0 | | int | shifts where the pattern starts |
| 7 | rests | Rests | 0–1 | 1 | % | linear | how quiet the unaccented ticks are: 1 leaves them silent |
| 8 | swing | Swing | 0–0.5 | 0 | % | linear | delays every other tick |
| 9 | humanize | Humanize | 0–1 | 0 | % | linear | random timing and level per tick |
| 10 | grain | Grain | Click, Noise, Chirp | Click | | choice | what each tick is made of |
| 11 | gpitch | Grain pitch | −24–24 | 0 | st | linear | the pitch each tick rings at, relative to the note |
| 12 | ring | Ring | 1–1000 | 60 | ms | log | how long each tick rings: dry clicks to bell-like pings |
| 13 | tone | Tone | 200–16000 | 8000 | Hz | log | a low-pass on the ticks |
| 14 | width | Width | 0–1 | 0.4 | % | linear | throws alternate ticks left and right |

## Per-voice behaviour
- **Note start:** the resonator is cleared and the step counter set from the origin (Shared) or to 0 (Free). In Free mode the first tick lands on the note-on sample.
- **Note release:** the ticks keep coming while the part's amp envelope releases. Presets use a short release for tight rhythms.
- **Velocity:** loudness only (from the part). Presets route Velocity to Ring or Grain pitch.
- **Pitch:** the rate and the grain pitch both follow `ctx.note` per render call. Bend and glide speed the rhythm up and slow it down, and the phase stays continuous, so there are no double ticks. In Shared mode, a Legato move keeps the voice's count (D12).
- **Cross-voice state:** the held keys (as a slot mask), the lowest held note (for Snap) and the shared origin. They're updated in `start` and `release`. A slot that is restarted, or that hasn't rendered up to the current sample, is dropped from the mask, so stolen voices don't leak.

## Polyphony and CPU
- **Typical use:** 3 to 6 voices (chords as polyrhythms).
- **Budget:** a phase accumulator, one two-pole resonator, and a one-pole per voice. 16 voices under 1 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Clockwork | Divide 6, Click, Ring 30 ms, Steps 8 Hits 5, Shared | chords |
| Phase Drift | Divide 7, Snap 0, Steps 1, long Ring: a held fifth drifts in and out of 3:2 | drone (shared) |
| Rhythm to Tone | Env 1 → Divide (−1): every note starts as a rhythm and speeds up into a tone | lead |
| Gear Bass | Divide 0, Steps 8 Hits 3, Chirp, Mono: the pattern becomes sub-harmonic growl | bass |
| Tick Arp | Divide 5, Noise, Steps 16 Hits 7, Swing 0.2, Free | arp |

## Tests that prove it works
- **First tick:** in Free mode, the first tick's peak is within 2 samples of the note-on sample.
- **Rate:** note 57, Divide 6, Steps 1, at 48 kHz: tick onsets at k × 13 963.6 samples ±1 sample, k = 0..10.
- **Tone:** Divide 0, Steps 1, Grain pitch 0: the FFT peak is the note's pitch ±5 cents (note 57 and note 96).
- **Fractional timing:** note 96 at Divide 0 (a period of 45.87 samples): the spectrum between harmonics is at least 50 dB below the fundamental. Ticks rounded to whole samples would fail this.
- **Euclid:** Steps 8, Hits 3, Rotate 0, Rests 1: sounding ticks are steps {0, 3, 6} of each bar of 8, and the others are at least 60 dB down. Steps 8, Hits 5 gives {0, 2, 4, 5, 7} up to the test's pinned rotation.
- **Sub-harmonics:** Divide 0, Steps 8, Hits 3: a line at f0 / 8 at least −30 dB relative to f0. With Steps 1 it is below −80 dB.
- **Shared downbeat:** note B starts 1.0 s after note A, both held. With Lock Shared, B's ticks fall at n × T_B from A's start ±1 sample. With Free, they fall from B's start. After all keys are up, the next note resets the origin.
- **Snap:** notes 57 and 64 at Divide 6. With Snap 1 their tick counts over 20 s are in 3:2 exactly, and the drift between coincident ticks is under 1 sample. With Snap 0 the rate ratio is 1.4983 ±0.0005.
- **Swing:** Swing 0.25: odd ticks are late by 0.25 × the period ±1 sample.
- **Humanize:** at 0, the onset jitter is 0 samples. At 1, the standard deviation of the onsets is at least 2 % of the period, and the same seed gives the same onsets.
- **Continuous sweep:** sweeping Divide from 6 to 0 over 2 s gives no two ticks closer than 0.5 × the shortest period in the sweep.
- **Stable:** Ring 1000 ms, Divide 0, note 127, Grain pitch +24 (the resonator is clamped below 0.45 × the sample rate): 10 s finite and below 0 dBFS.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- In Shared mode a new note waits for its next tick on the shared grid, so its attack can be late by up to one period. Should it also tick on its own note-on?
- Should Snap pick ratios relative to the lowest held note (as now) or to a fixed reference (C)? The first follows the chord, the second keeps a stable pulse across chord changes.
