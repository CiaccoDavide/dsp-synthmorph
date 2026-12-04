# Instrument: Rust

## Identity
- **Engine id** (lowercase, stable, never renamed): `rust`
- **Display name** (short, for chips): `Rust`
- **One-line blurb** (shown as a tooltip): "One cycle on a tape loop that wears out as you hold: clean, then warm, then ruined"

## The sound
Each note writes one cycle of a clean waveform onto a tiny tape loop and plays it round and round. Every pass wears the tape a little:
- the treble fades;
- the oxide saturates;
- dropouts eat holes in it;
- hiss builds up;
- the previous layer prints through;
- the transport starts to wow and flutter.

A held note ages from a crisp oscillator into a warm, wobbly, then broken and hissy tone. Fresh is a record head that rewrites part of the clean cycle on every pass: with it up, the note settles at a chosen age instead of rotting away.
- **What it's for:** lo-fi keys and pads, nostalgic leads, basses that sour as they hold, and decaying drones.
- **Must never sound like:** a static "lo-fi" filter preset. The change over time is the point, and it must be audible on every held note.

## How it works
- **The loop is exactly one period long.** At note start the loop length is P = round(sample_rate / f0) samples, at most 2048.
  - The source cycle is written into it once, with `dsp::blep` for Saw, Square and Pulse at dt = 2 / P (half the table's bandwidth, so the loop keeps headroom for legato up an octave). Sine and Triangle are written directly.
  - Because the table is one period at the sample rate, it can't hold anything above Nyquist, so the start pitch never aliases.
- **Playback:** a read head moves at speed f0 × P / sample_rate samples per sample, so glide and bend play the tape faster or slower. It reads with 4-point cubic interpolation.
- **Wow and flutter:**
  - **Wow:** a slow random walk at about 0.7 Hz, up to ±40 cents × Wow × age;
  - **Flutter:** two incommensurate sines (9.3 and 13.7 Hz) plus jitter, up to ±12 cents × Flutter × age.
- **Wear per pass, by write-after-read:** as the head passes each table point, the point is replaced by its degraded value. The work is spread along the loop and there's no seam.
  - **Wear amount:** each pass wears by `w = P / (sample_rate × Life)`. That's the period over Life, so aging takes the same time in seconds on every note.
  - **Dull:** a one-pole low-pass along the tape, `x[i] ← x[i] + Dull × w × k × (x[i−1] − x[i])`.
  - **Drive:** `x ← mix(x, tanh(1.5 x) / tanh(1.5), Drive × w × k)`.
  - **Dropouts:** with probability Dropouts × w per pass, a dropout starts at the head. It is a raised-cosine dip of 4 to P/4 samples, down 3 to 20 dB, permanently printed into the tape.
  - **Print:** `x[i] ← x[i] + Print × w × k × (x[i + P/2] − x[i])`: the layer half a loop away bleeds in.
  - **Hiss:** `x[i] += Hiss × w × k × noise`, then a small leak `x[i] ×= 1 − 0.2 w`, so the noise reaches a steady level instead of a random walk.
  - **The constant:** *k* scales "one Life" to full ruin. It is fitted once by a test-only helper and stored as a `const`.
- **Fresh:** after the wear, `x[i] ← mix(x[i], clean[i], r)` with `r = min(1, 4 w × Fresh / (1 − Fresh))`. The clean cycle is kept in a second table.
  - Wear and Fresh reach a balance: the higher Fresh, the younger the note stays.
  - Fresh 1 gives r = 1: every pass is rewritten clean, so the note never ages.
- **Age:** a per-voice value from 0 to 1, `age += w × (1 − age) − r × age` per pass. It sets the wow and flutter depth, so the transport wobbles more as the tape wears.
- **Bounds:** every point is soft-clipped to ±1.5 after its wear, so the table stays bounded at any setting.
- **Width:** a second read head for the right channel, offset by Width × P/4 on the loop, with its own flutter phase. Width 0 is one head (L == R).
- **Tape stop:** after release, the read speed falls to 0 along a quadratic curve over Stop seconds. Stop 0 is off.
- **Output:** a one-pole Tone low-pass, then `soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | shape | Shape | Sine, Triangle, Saw, Square, Pulse | Saw | | choice | the clean cycle written to the tape |
| 2 | life | Life | 0.5–60 | 8 | s | log | how long a held note takes to wear out |
| 3 | fresh | Fresh | 0–1 | 0.2 | % | linear | how much clean signal is rewritten each pass: keeps the note young |
| 4 | dull | Dull | 0–1 | 0.6 | % | linear | how much treble the tape loses as it wears |
| 5 | drive | Drive | 0–1 | 0.4 | % | linear | how much the tape saturates as it wears |
| 6 | dropouts | Dropouts | 0–1 | 0.3 | % | linear | how often the tape loses patches of oxide |
| 7 | print | Print | 0–1 | 0.2 | % | linear | how much of the loop bleeds into itself |
| 8 | hiss | Hiss | 0–1 | 0.3 | % | linear | how much noise builds up with each pass |
| 9 | wow | Wow | 0–1 | 0.4 | % | linear | slow pitch drift that grows with age |
| 10 | flutter | Flutter | 0–1 | 0.3 | % | linear | fast pitch wobble that grows with age |
| 11 | width | Width | 0–1 | 0.3 | % | linear | a second head for the right channel: stereo |
| 12 | stop | Stop | 0–2 | 0 | s | linear | after release, the tape slows to a halt over this time (0 is off) |
| 13 | tone | Tone | 200–16000 | 10000 | Hz | log | a gentle low-pass on the output |

## Per-voice behaviour
- **Note start:** a fresh tape. The loop length is set from the note, the clean cycle is written, age is 0, and the noise seeds come from the slot and note. Velocity sets the write level from 0.6 to 1.0, so hard notes saturate sooner.
- **Note release:** if Stop > 0, the tape slows to a halt (the pitch falls) under the part's amp release. Otherwise, nothing.
- **Velocity:** besides loudness, the write level (see above).
- **Pitch:** follows `ctx.note` through the read speed. The loop length is fixed at the start, so a legato line keeps wearing the same tape.
- **Legato:** the voice moves without `start`: same tape, same age, different speed. Up to an octave above the start note stays alias-free (the source was written at half bandwidth). Higher moves may alias, and Tone helps.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices.
- **Budget:** per sample, two cubic reads and one write-after-read with a few multiply-adds. 8 voices under 2 % of one M2 core.
- **Memory:** two tables of 2048 floats per slot (`SLOTS × 2 × 2048`), sized in `reset`.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Old Cassette | Saw, Life 8 s, Fresh 0.3, Wow 0.5, Hiss 0.3: keys that warm and wobble | chords |
| Melting Lead | Triangle, Life 3 s, Legato, Stop 0.6 s: a lead that sags as it holds and dies with a tape stop | lead |
| Dub Plate | Square, Drive 0.8, Fresh 0.6, Mono: a saturated bass that settles young | bass |
| Burial | Saw, Life 20 s, Fresh 0, every wear high, reverb send: a drone that ends in ruins | drone |
| Tape Bells | Sine, Life 1.5 s, Dropouts 0.8, Print 0.5: short notes that crumble | arp |

## Tests that prove it works
- **Clean at the start:** Saw on note 57 measures 220 Hz ±3 cents over the first 100 ms. Its 2nd harmonic is −6 dB ±1 dB from the fundamental.
- **It wears:** with Dull 1, Life 2 s and Fresh 0, the energy above 4 × f0 falls at least 20 dB from 0.1 s to 4 s. The pitch stays within ±5 cents (Wow 0, Flutter 0).
- **Life is in seconds, on every note:**
  - doubling Life doubles the time for the energy above 4 × f0 to fall 10 dB (±15 %);
  - notes 45 and 69 take the same time (±15 %).
- **Fresh 1 keeps it young:** every wear at 1, Fresh 1: the spectrum at 5 s is within 0.5 dB of the spectrum at 0.1 s (harmonics 1 to 8).
- **Fresh balances:** at Fresh 0.5, the harmonic levels at 6 s and at 8 s differ by under 1 dB.
- **Periodic without noise:** Hiss 0, Dropouts 0, Wow 0, Flutter 0: the autocorrelation at lag P is above 0.999 at 5 s.
- **No seam:** Sine, every wear at 1 except Dropouts and Hiss: the largest step between samples stays under 1.2 × the clean sine's largest step (2π f0 / sample_rate).
- **Wow grows with age:** with Wow 1, the pitch track (20 ms windows) spans under 2 cents in the first 100 ms and over 20 cents at full age.
- **Tape stop:** Stop 1 s: 0.5 s after release, the pitch is below 0.7 × f0. With Stop 0 it is unchanged ±3 cents.
- **Width:** Width 0 gives L == R. Width 1 gives L ≠ R once flutter is audible.
- **Bounded:** every macro at 0 and at 1, Life 0.5 s, for 30 s: no NaN, and the peak stays below 0 dBFS.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- Should a legato move rewrite the loop at the new length (a fresh tape per note, but a click risk), or keep the old tape (as specified)?
- Should the dropouts fall at random places (as specified), or be seeded per note so the same key always ruins the same way?
