# Instrument: Shard

## Identity
- **Engine id** (lowercase, stable, never renamed): `shard`
- **Display name** (short, for chips): `Shard`
- **One-line blurb** (shown as a tooltip): "A pitched glitch: an oscillator cut into cycle-sized shards and replayed out of order"

## The sound
Each note records a short, evolving oscillator into a buffer, then plays it back in pieces: slices repeat, reverse, skip ahead, stutter or drop out, chosen by chance. Bits and sample-rate reduction grind the result.
- **Cuts on cycle boundaries:** every cut falls on a whole cycle of the note, so however broken the rhythm is, the note stays in tune.
- **Range:** with the probabilities low, it's a looping timbre sweep. With them high, it's a stuttering, skittering, broken-machine line, still clearly in key.
- **What it's for:** glitch leads and arps, IDM textures, broken basses, chiptune-like chords.
- **Must never sound like:** a random noise burst or a detuned mess. The pitch must survive every setting except a free crush rate.

## How it works
- **A virtual buffer, not a recording:**
  - **The source is stateless:** it is a pure function of (cycle index c, phase φ) at the note's pitch, so "recording it and reading it back" means evaluating that function at the read position.
  - **What it saves:** no audio memory per voice. Reverse playback is the source run with φ going 1 → 0.
  - **Bend:** it moves the buffer's pitch too, so the glitch stays in tune under bend.
- **The source (Wave),** with the timbre moving across the buffer by m = Morph × (c / cycles in the buffer):
  - **Saw-Square:** `dsp::blep` saw crossfading to square as m rises;
  - **Pulse:** a `dsp::blep` pulse whose width sweeps from 50 % to 8 %;
  - **Fold:** a sine through a wavefolder with its gain going from 1 to 6;
  - **Sync:** a hard-synced saw whose slave ratio goes from 1 to 4.
- **The buffer:** Length ms, rounded to a whole number of cycles at the start note.
- **Slices:** Slice ms, rounded to a whole number of cycles (at least 1).
- **At each slice boundary,** one seeded draw picks what happens next:
  - **Repeat:** play the same slice again;
  - **Reverse:** play the next slice backwards;
  - **Skip:** jump over one slice;
  - **Stutter:** play the first 1, 2 or 3 cycles of the next slice 2 to 4 times, fitting the slice length;
  - **Gap:** silence for the slice;
  - **otherwise:** play the next slice forward.
  The playhead wraps at the end of the buffer. If the five probabilities add up to more than 1, they are scaled down to sum to 1.
- **Splices:** every splice is at a cycle boundary, where forward and reversed playback meet the same value, so the joins are continuous. Edge adds a raised-cosine crossfade (0 to 5 ms) for the timbre and gap steps.
- **Order of processing:** slicer → Tone (one-pole low-pass) → Crush → `soft_limit`.
- **Crush:** Bits quantises to 2^Bits levels. Rate is a sample-and-hold.
  - **Rate lock Key:** Rate is rounded to the nearest whole multiple of f0, so the aliases fold back onto the note's harmonics and the crush stays in tune.
  - **Rate lock Free:** the rate is used as set (inharmonic, on purpose).
- **Stereo:** the right channel has its own decision stream. Width is the chance (0 to 1) that the right side makes its own choice at a boundary rather than copying the left one. Both sides keep the same slice grid.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | wave | Wave | Saw-Square, Pulse, Fold, Sync | Saw-Square | | choice | the oscillator that gets cut up |
| 2 | morph | Morph | 0–1 | 0.6 | % | linear | how much the timbre changes along the buffer |
| 3 | length | Length | 20–2000 | 400 | ms | log | how long the buffer is before it loops |
| 4 | slice | Slice | 2–250 | 40 | ms | log | how long each shard is (rounded to whole cycles) |
| 5 | repeat | Repeat | 0–1 | 0.2 | % | linear | the chance a shard plays again |
| 6 | reverse | Reverse | 0–1 | 0.15 | % | linear | the chance a shard plays backwards |
| 7 | skip | Skip | 0–1 | 0.1 | % | linear | the chance the playhead jumps a shard |
| 8 | stutter | Stutter | 0–1 | 0.15 | % | linear | the chance a shard breaks into quick repeats |
| 9 | gap | Gap | 0–1 | 0.05 | % | linear | the chance a shard is silent |
| 10 | edge | Edge | 0–5 | 0.5 | ms | linear | a short crossfade at each cut: hard to smooth |
| 11 | bits | Bits | 2–16 | 16 | | int | bit depth: lower is grittier |
| 12 | rate | Rate | 400–48000 | 48000 | Hz | log | sample rate of the crusher: lower is grittier |
| 13 | rate_lock | Rate lock | Key, Free | Key | | choice | Key keeps the crush in tune with the note |
| 14 | width | Width | 0–1 | 0.3 | % | linear | how often left and right glitch differently |
| 15 | tone | Tone | 200–16000 | 12000 | Hz | log | a gentle low-pass before the crusher |

## Per-voice behaviour
- **Note start:**
  - the playhead is at cycle 0, forward;
  - the slice and buffer sizes are fixed in cycles from the start note;
  - the decision stream is seeded from the slot and note;
  - the first slice always plays forward, so every note starts on its attack.
- **Note release:** nothing. The glitching continues under the part's release.
- **Velocity:** loudness only (part). Presets route velocity to Stutter or Bits in the matrix.
- **Pitch:** follows `ctx.note`. The slice grid is counted in cycles, so bends and glides change the slice timing with the pitch: the glitch rhythm bends too.
- **Legato:** the voice moves without `start`. The playhead and the decision stream continue, and only the pitch changes.

## Polyphony and CPU
- **Typical use:** 1 to 6 voices; mostly mono for leads and basses.
- **Budget:** one or two oscillator evaluations per sample (two during an Edge crossfade), plus the crush. 8 voices under 2 % of one M2 core. There is no buffer memory.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Glass Shatter | Fold, Slice 15 ms, Stutter 0.5, Reverse 0.3: a skittering arp | arp |
| Broken Lead | Saw-Square, Legato, Repeat 0.3, Reverse 0.2, Bits 10 | lead |
| Chip Choir | Pulse, low probabilities, Bits 6, Rate 8 kHz on Key: crunchy, in-tune chords | chords |
| Skip Bass | Sync, Skip 0.4, Gap 0.2, Mono: a bass that trips over itself | bass |
| Data Rain | Fold, Length 2 s, Morph 1, Width 1, every probability 0.2, reverb send | drone |

## Tests that prove it works
- **Clean when calm:** all probabilities 0, Morph 0, Bits 16, Rate 48000, Saw-Square: note 57 measures 220 Hz ±3 cents. Harmonics 2 to 5 are within 0.5 dB of a plain `blep` saw's.
- **Cuts on cycles:** with every probability at 0.3, every splice the test hook logs is on a whole cycle: its position is a multiple of the period ±1 sample.
- **Stays in tune:** every probability at 0.3, Morph 1, Bits 6, Rate 7000 Hz, Rate lock Key. At least 90 % of the energy from 100 Hz to 10 kHz is within ±3 % of a harmonic of f0.
- **Free crush leaves the key:** the same, with Rate lock Free. Under 70 % of the energy is within ±3 % of a harmonic, so the lock is what keeps it in tune.
- **Reverse:** Reverse 1, everything else 0, Saw-Square at Morph 0: the output correlates with an inverted saw at > 0.95.
- **Repeat:** Repeat 1 with Morph 1: the output repeats every slice (the autocorrelation at the slice length is > 0.99).
- **The probabilities are honest:** over 4000 boundaries, each action's share is within ±3 percentage points of its knob (with the knobs summing to under 1).
- **Smooth joins:**
  - **Edge 1 ms:** the largest step between samples at Gap boundaries is under 0.1.
  - **Sine-like source** (Fold at gain 1, Morph 0, Reverse 0.5): no step is larger than 1.2 × a clean sine's largest step.
- **Bits:** with Bits 4, the output takes at most 16 distinct values.
- **Rate:** at Rate 1000 Hz (Free), the output changes value at most 1000 times per second (±1).
- **Stereo:** Width 0 gives L == R. Width 1 gives L ≠ R within 1 s.
- **Bounded:** every macro at 0 and at 1, for 10 s: no NaN, and the peak stays below 0 dBFS.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- Should Slice be in milliseconds (as specified: the rhythm feels the same across the keyboard), or in cycles (the rhythm follows pitch, like an oscillator)?
- A real recording of a live input (another part, the audio input) would be a different engine. Not here.
