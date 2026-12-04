# Instrument: Drip

## Identity
- **Engine id** (lowercase, stable, never renamed): `drip`
- **Display name** (short, for chips): `Drip`
- **One-line blurb** (shown as a tooltip): "Water drops and bubbles tuned to the note: from a single drip to a babbling brook"

## The sound
Each note is a stream of droplets. Each one is a tiny bubble that rings with a rising "plink", the Minnaert resonance of a bubble caught under the surface.
- **Range:** with the rate low it's a single tuned drip in a cave. With it high, many drops of different sizes overlap into a babbling, gurgling brook that still sits on the note.
- **The pool:** a deep pool adds a ringing body tuned to the note under the drops.
- **What it's for:** tuned percussion, arps and plucks, liquid pads, ambient beds, and playful basses.
- **Must never sound like:** a sine blip without the chirp, or untuned noise. Every drop must plink upward, and the stream must say its pitch.

## How it works
- **The drop model** (after van den Doel's bubble model): each drop is
  `a · e^(−d t) · sin(2π ∫ f(t) dt)`, with
  `f(t) = f_b · (1 + ξ d t)`.
  - **f_b:** the bubble's pitch;
  - **d:** its damping, `d = Damp × (0.13 f_b + 0.0072 f_b^1.5)` per second, so small (high) bubbles die faster, as real ones do;
  - **ξ:** the rise, from Chirp (0 to 0.5).
  - **Centring the pitch:** f_b is placed so the pitch at the drop's half-life (t = ln 2 / d) equals the drawn pitch. The ear hears the drop on the note even though it rises.
  - **The drop's start:** the sine starts at phase 0 and its envelope rises over 8 samples, so drops never click.
- **Drop pitches** (Pitches and Spread):
  - **Free:** a seeded Gaussian in cents around the note, with Spread as its standard deviation (clamped to ±2.5 × Spread);
  - **Note:** all drops on the note;
  - **Octaves, Fifths, Harmonics:** drawn as for Free, then snapped to the nearest octave of the note, the nearest octave or fifth, or the nearest harmonic (1 to 8) of f0.
- **Timing:** drops arrive at Rate per second. The interval is `mean × ((1 − Regular) × Exp(1) + Regular)`: Poisson at 0, a steady tap at 1.
- **The drop pool:** 16 drops per voice. When it's full, the quietest one is replaced.
  - **Drop levels:** random from −9 to 0 dB.
  - **Level normalisation:** each drop is scaled by `1 / √(1 + Rate × ring time)`, so a brook isn't 20 dB louder than a single drip.
- **Splash:** an optional 1 to 3 ms band-passed noise click at each drop's start (the impact on the surface), at Splash level.
- **The pool body:**
  - **The modes:** three two-pole resonators at 1, 2 and 3 × f0. Every drop feeds them at its level.
  - **Pool sets two things:** the body's mix (0 to 0.7), and its ring time (T60 from 0.1 to 3 s).
  - **Pool 0** is dry drops only.
- **Stereo:** each drop is panned at random within ±Width. The pool body sits in the centre.
- **Output:** a one-pole Tone low-pass, then `soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | rate | Rate | 0.5–400 | 6 | /s | log | how many drops fall per second |
| 2 | regular | Regular | 0–1 | 0.2 | % | linear | random drops, or a steady drip |
| 3 | spread | Spread | 0–1200 | 150 | ct | linear | how far drop sizes stray from the note |
| 4 | pitches | Pitches | Free, Note, Octaves, Fifths, Harmonics | Free | | choice | which pitches the drops may land on |
| 5 | chirp | Chirp | 0–1 | 0.5 | % | linear | how far each drop's pitch rises as it rings |
| 6 | damp | Damp | 0.25–4 | 1 | × | log | how quickly each drop dies: lower rings longer |
| 7 | pool | Pool | 0–1 | 0.3 | % | linear | depth of the pool: a ringing body tuned to the note |
| 8 | splash | Splash | 0–1 | 0.1 | % | linear | the click of each drop hitting the surface |
| 9 | width | Width | 0–1 | 0.6 | % | linear | how far drops scatter in stereo |
| 10 | tone | Tone | 200–16000 | 12000 | Hz | log | a gentle low-pass on the output |

## Per-voice behaviour
- **Note start:**
  - the first drop starts on the note's first sample, always at the note's pitch (not snapped or spread), so the attack is in tune;
  - if velocity is above 0.6, up to 3 more drops (by velocity) fall within the first 30 ms: a hard note splashes;
  - the timing and pitch streams are seeded from the slot and note;
  - the pool resonators are cleared.
- **Note release:** no new drops after release. The drops already ringing and the pool body die away under the part's release. A tap that's turned off.
- **Velocity:** besides loudness, the extra splash drops at note start.
- **Pitch:** drop pitches are drawn relative to `ctx.note` at each drop's start. Drops already ringing keep their pitch, and the pool body follows the note. Bend and glide move new drops and the pool.
- **Legato:** the voice moves without `start`. The stream continues, with new drops at the new note. There's no attack drop, which suits a flowing brook.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices.
- **Budget:** up to 16 drops per voice (an exponential and a phase accumulator each), 3 resonators and a noise click. 8 voices at Rate 400 under 4 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Cave Drip | Rate 1.5, Regular 0.8, Spread 0, Pool 0.6, reverb send: one tuned drip at a time | arp |
| Brook | Rate 120, Spread 400 ct, Pitches Fifths, Width 1: a babbling, in-key stream | chords |
| Plink Keys | Rate 0.5, Pitches Note, Chirp 0.7, Damp 0.6: a liquid pluck that sounds once per note | lead |
| Bubble Bass | Rate 30, Spread 80 ct, Pool 0.9, Mono, low Tone: a gurgling, round bass | bass |
| Kettle | Rate 300, Spread 1200 ct, Harmonics, Pool 0.4: a rolling boil on the chord | drone |

## Tests that prove it works
- **One drop on the note:** Rate 0.5, Regular 1, Spread 0, Chirp 0, Pool 0, Splash 0. The drop on note 69 measures 440 Hz ±5 cents.
- **The first sample:** the first drop starts on sample 0 of the note (the test hook logs the start sample), and the first 8 samples rise smoothly (no step above 0.05).
- **Chirp rises:**
  - **Rising:** with Chirp 1, the zero-crossing pitch of a single drop rises monotonically over its first half-life.
  - **Centred:** the pitch at the half-life is f0 ±10 cents.
  - **Range:** the pitch at 3 half-lives is above 1.05 × the pitch at the start.
- **Small drops die faster:** the half-life of a drop on note 84 is shorter than on note 60, and the ratio is the model's (from d) ±15 %.
- **Rate:**
  - **Regular 0, Rate 50:** 500 ±10 % drops over 10 s.
  - **Regular 1:** every interval is 20 ms ±1 sample.
  - **Sample rate:** the counts at 44.1 kHz and 96 kHz agree within 10 %.
- **Pitches:**
  - **Free, Spread 600 ct:** the logged drop pitches have a standard deviation of 600 cents ±15 %.
  - **Octaves:** every drop is at f0 × 2^k ±1 cent.
  - **Harmonics:** every drop is at f0 × k (k from 1 to 8) ±1 cent.
- **Pool:** after a single drop, the T60 at f0 is over 1 s with Pool 1, and under 0.2 s with Pool 0.
- **Level across rates:** the RMS at Rate 400 is within 6 dB of the RMS at Rate 20. The peak stays below 0 dBFS.
- **No drops after release:** no drop start is logged after the release sample.
- **Stereo:** Width 0 gives L == R. Width 1 gives an L/R correlation below 0.8 at Rate 50.
- **Bounded:** every macro at 0 and at 1, for 10 s: no NaN, and the peak stays below 0 dBFS.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- Should release keep dripping for a while (a tap that drips after it's closed)? It would need its own release time, since the engine can't stretch the part's envelope.
- Should the pool body be shared by all voices (one pool for the whole part, fed by every note)? It's possible, since the engine owns all voices, but it would make Sympathy-style cross-voice ordering questions part of this engine too.
