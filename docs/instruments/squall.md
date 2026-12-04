# Instrument: Squall

## Identity
- **Engine id** (lowercase, stable, never renamed): `squall`
- **Display name** (short, for chips): `Squall`
- **One-line blurb** (shown as a tooltip): "Pitched weather: each note is a small storm of rain, howling wind and far thunder"

## The sound
Each note is a little storm tuned to the key you play.
- **Rain:** drops patter as short, ringing pings on the note's harmonics, like rain on a tin roof that happens to be in tune.
- **Wind:** a resonant whistle howls at the note. Gusts swell it and bend it.
- **Thunder:** a low rumble rolls in now and then, an octave below.
- **Intensity** is the storm's strength, from a light shower to a gale. Gust sets how restless it is. The three element levels set the mix.
- **What it's for:** atmospheric pads, eerie leads, ambient beds, sound-design hits and "weather in a key".
- **Must never sound like:** plain white noise or an untuned sound effect. A held note must always say its pitch.

## How it works
- **Rain:**
  - **Timing:** drops arrive as a Poisson stream at Drops × Intensity per second. Intervals are drawn from an exponential distribution with a seeded xorshift.
  - **The drop:** each one is an impulse into one of 8 two-pole resonators per voice (a drop pool). Its pitch is f0 × k, with harmonic k drawn from 1 to Harmonics, weighted 1/k. Its ring time is Drop ring.
  - **Detail:** its pan is random within Width, and its level is random from −12 to 0 dB.
  - **A full pool:** the quietest resonator is reused.
- **Wind:**
  - white noise into an SVF band-pass at f0 (`dsp::svf`), with its resonance from Howl;
  - the centre bends by up to ±Bend cents with the gust;
  - the level follows the gust as well.
- **The gust:** a slow, smoothed random walk per voice. A new random target is drawn at Gust rate and followed through two one-poles, so it's smooth and never a regular LFO.
  - Its depth is Gust.
  - Intensity raises its floor: a gale never fully calms.
- **Thunder:**
  - **The sound:** brown noise (leaky-integrated white) through a resonant low-pass at f0 / 2.
  - **Strikes:** they arrive at Rumble × Intensity per second. Each one is a swell (a 0.3 to 1 s attack, then a 1 to 4 s decay, drawn at random) that also opens the low-pass a little.
  - **Between strikes:** a faint, steady rumble remains, at Intensity × −24 dB.
- **Mix:** Rain, Wind and Thunder levels, then a one-pole Tone low-pass, then `soft_limit`.
- **Determinism:** every random stream is seeded from the slot and note.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | intensity | Intensity | 0–1 | 0.5 | % | linear | the storm's strength: more drops, stronger wind, more thunder |
| 2 | rain | Rain | 0–1 | 0.7 | % | linear | level of the raindrops |
| 3 | wind | Wind | 0–1 | 0.6 | % | linear | level of the howling wind |
| 4 | thunder | Thunder | 0–1 | 0.3 | % | linear | level of the low rumble |
| 5 | drops | Drops | 1–400 | 40 | /s | log | how many drops fall per second at full intensity |
| 6 | ring | Drop ring | 2–200 | 25 | ms | log | how long each drop rings |
| 7 | harmonics | Harmonics | 1–16 | 6 | | int | how high above the note the drops can land |
| 8 | howl | Howl | 0–1 | 0.6 | % | linear | how sharply the wind whistles at the note |
| 9 | gust | Gust | 0–1 | 0.5 | % | linear | how much the wind and rain swell and drop |
| 10 | gust_rate | Gust rate | 0.05–4 | 0.4 | Hz | log | how quickly gusts come and go |
| 11 | bend | Bend | 0–200 | 30 | ct | linear | how far gusts bend the wind's pitch |
| 12 | rumble | Rumble | 0.02–1 | 0.15 | /s | log | how often thunder rolls at full intensity |
| 13 | width | Width | 0–1 | 0.7 | % | linear | how far drops and wind spread in stereo |
| 14 | tone | Tone | 300–16000 | 9000 | Hz | log | a gentle low-pass on the storm |

## Per-voice behaviour
- **Note start:**
  - the gust starts at a seeded random point;
  - the first drop falls on the note's first sample, so every note has an attack;
  - the thunder is quiet until its first strike, unless velocity is above 0.8: then a strike starts at once (a hard note brings a thunderclap).
- **Note release:** nothing. The storm continues under the part's release.
- **Velocity:** besides loudness, a velocity above 0.8 starts a thunder strike. Presets route velocity to Intensity in the matrix.
- **Pitch:** the drops, the wind whistle and the thunder low-pass all follow `ctx.note`. Bend and glide move the whole storm.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices for pads; mono for leads.
- **Budget:** per voice, 8 drop resonators, one SVF, one resonant low-pass, 3 noise sources and the gust walk. 8 voices under 4 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Monsoon | Rain and wind balanced, Intensity 0.7, slow attack, reverb send: a warm, wet pad | chords |
| Howl | Wind only, Howl 0.9, Gust 0.7, Bend 60 ct, Legato: a ghostly whistling lead | lead |
| Tin Roof | Rain only, Drop ring 60 ms, Harmonics 3, Drops 120: a pitched patter, plucky | arp |
| Far Front | Thunder 0.8, Rumble 0.3, low Tone: a rolling, distant drone | drone |
| Gale Bass | Thunder and wind, Harmonics 1, Mono: a growling bass that breathes | bass |

## Tests that prove it works
- **The wind is pitched:** with Rain 0, Thunder 0, Howl 1, Gust 0 and Bend 0, note 57's FFT peak is at 220 Hz ±10 cents, and the band 210 to 230 Hz holds ≥ 30 % of the energy from 100 Hz to 2 kHz.
- **The drops are pitched:**
  - **The pool:** with Rain only and Harmonics 8, every drop the test hook logs sits at f0 × k for an integer k from 1 to 8, ±0.1 %.
  - **The output:** with Harmonics 1, the FFT peak is at f0 ±10 cents.
- **The drop rate:** Drops 50, Intensity 1: the count over 10 s is 500 ±10 %. Intensity 0.5 halves it ±10 %. The counts at 44.1 kHz and 96 kHz agree within 10 %.
- **The first drop:** the first nonzero sample of a note is sample 0 or 1 of that note.
- **The gust moves:**
  - **Gust 0:** the wind-only RMS (50 ms windows, over 1 to 6 s) varies by less than 1 dB (standard deviation).
  - **Gust 1:** it varies by more than 4 dB.
  - **Not an LFO:** with Gust 1, the autocorrelation of the envelope has no peak above 0.5 at any lag from 0.5 to 5 s.
- **Bend:** with Gust 1 and Bend 100 ct, the wind's pitch track (100 ms windows) spans at least 60 cents. With Bend 0, it spans under 5 cents.
- **Thunder sits low:** with Thunder only, ≥ 80 % of the energy is below f0.
- **A hard note thunders:** velocity 1 puts at least 10 dB more energy below f0 in the first 1.5 s than velocity 0.5 does.
- **Stereo:** Width 0 gives L == R. Width 1 gives an L/R correlation below 0.8 (Rain only).
- **Bounded:** every macro at 0 and at 1 (Howl 1, Drops 400, Intensity 1) runs 10 s with no NaN and stays below 0 dBFS.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- Should release do something weather-like, such as the wind falling first and the rain last ("the storm passes")? It would cost one macro.
- Should the drop harmonics be weighted 1/k, or by a Brightness macro?
