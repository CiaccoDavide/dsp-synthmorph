# Instrument: Cicada

## Identity
- **Engine id** (lowercase, stable, never renamed): `cicada`
- **Display name** (short, for chips): `Cicada`
- **One-line blurb** (shown as a tooltip): "Insect song: clicking tymbals or a scraping file through a resonant body, in a chorus of callers"

## The sound
How a cicada sings: a ribbed membrane (the tymbal) buckles in and out, each buckle a burst of tiny clicks, and the hollow body rings at one pitch. A cricket or katydid instead scrapes a file of teeth with a scraper (stridulation). Here the body rings at the note's pitch, and the click rate is tied to the note, so the song is playable:
- **Low notes:** slow ticking and rattles, a clockwork insect.
- **Middle and high notes:** a buzz with a clear pitch, from reedy to piercing.
- **Phrases:** each caller sings in calls that rise and fall (the buzz speeds up and swells, then fades), with rests between.
- **Chorus:** up to 8 callers per note, slightly out of step, which turns one insect into a summer field.
- **What it's for:** textures, rhythmic drones, nature-like beds, odd leads and percussive sequences.
- **Must never sound like:** a plain pulse wave, or a looped sample. The calls breathe, and a chorus never lines up exactly.

## How it works
- **Per caller:**
  - **Pulse train:** buckles at the rate `f0 / Divide` (Divide is an integer, so the buzz is harmonically locked to the body), times the phrase's rate curve and the caller's own offset.
  - **Each buckle** is Ribs clicks, 0.4 ms apart, each half as loud as the one before.
  - **Each click** is a 4-sample Hann pulse placed at its fractional time (linear split across two neighbouring sample positions), so timing is exact and the click has little energy above a quarter of the sample rate.
  - **Jitter** moves each buckle by a seeded random amount, up to ±20 % of the buckle period at Jitter 1.
- **Stridulate mode** replaces the tymbal: each tooth is one click, at a tooth rate of `f0 / Divide`. The scraper moves back and forth at Stroke Hz; within each stroke the tooth rate bends up and then down by ±Sweep × 40 %, so each stroke is a chirp.
- **The body:** the callers' clicks, summed, pass through a 2-pole resonator (`dsp::svf`, band-pass) at the note's pitch with Q = Body. Click crossfades the raw clicks in beside the body's output, for snap (at 1, only the raw clicks).
- **Phrases (no tempo):** each caller has a phrase phase that advances at `1 / Phrase` per second.
  - For the first `1 − Rest` of each phrase, the call is a raised-sine swell `s` (0 → 1 → 0). Loudness is `s`, and the pulse rate is multiplied by `1 + Rise × (s − 0.5)`: at Rise 1, 0.5× at the call's edges, 1× at half height and 1.5× at the peak.
  - For the rest of the phrase, the caller is silent.
  - At Rise 0 and Rest 0 the call is a steady buzz.
- **Chorus:** caller 0 starts its phrase at phase 0 exactly. Callers 1 to 7 get seeded offsets: their pulse rate (±Spread %), pan (±Width), and phrase start phase (uniform). They share the voice's body, so the chorus stays on the note's pitch. Seeds come from the slot, the note and the caller number.
- **Stereo:** each caller is panned (equal power) before the body. There's one body per side per voice: two resonators.
- **Output:** the body outputs, normalised by `1/√callers` and by the body's peak gain (so Body doesn't change the level much), then `soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | mode | Mode | Tymbal, Stridulate | Tymbal | | choice | clicking membrane (cicada) or scraping file (cricket) |
| 2 | divide | Divide | 2–64 | 16 | | int | how many body cycles per click: low is a buzz, high is ticking |
| 3 | ribs | Ribs | 1–8 | 3 | | int | clicks per buckle (Tymbal) |
| 4 | body | Body | 1–100 | 20 | Q | log | how sharply the body rings at the note |
| 5 | click | Click | 0–1 | 0.15 | % | linear | raw click mixed in, for snap |
| 6 | callers | Chorus | 1–8 | 1 | | int | how many insects sing each note |
| 7 | spread | Spread | 0–20 | 3 | % | linear | how far apart the callers' rates are |
| 8 | width | Width | 0–1 | 0.6 | % | linear | how far apart the callers are in stereo |
| 9 | phrase | Phrase | 0.1–10 | 1.5 | s | log | how long one call is, rest included |
| 10 | rise | Rise | 0–1 | 0.5 | % | linear | how much each call speeds up and swells |
| 11 | rest | Rest | 0–0.9 | 0.2 | % | linear | the silent part of each phrase |
| 12 | stroke | Stroke | 1–30 | 6 | Hz | log | how fast the scraper moves (Stridulate) |
| 13 | sweep | Sweep | 0–1 | 0.5 | % | linear | how much each stroke bends the tooth rate (Stridulate) |
| 14 | jitter | Jitter | 0–1 | 0.1 | % | linear | how unevenly the clicks are timed |

## Per-voice behaviour
- **Note start:** the body is cleared; caller 0's first click lands on the note's first sample; the other callers are seeded.
- **Note release:** nothing. The callers keep singing while the part's amp envelope fades them.
- **Velocity:** loudness only (part). Presets route velocity to Click (harder is snappier).
- **Pitch:** the body and the click rate both follow `ctx.note`, per render call. Bends bend the body and the buzz together. Glide sounds like a cicada winding up.

## Polyphony and CPU
- **Typical use:** 1 to 8 voices.
- **Budget:** up to 8 pulse generators (cheap: they're silent between clicks) and two resonators per voice. 8 voices × 8 callers under 3 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Summer Field | Tymbal, Chorus 8, Spread 6 %, Phrase 3 s, Rise 0.7, Width 1 | drone |
| Night Cricket | Stridulate, Stroke 4 Hz, Sweep 0.6, Body 40, Divide 8 | lead |
| Clockwork | Tymbal, Divide 48, Ribs 2, Click 0.6, Rest 0: ticking that follows the notes | arp |
| Rattle Bass | Tymbal, Divide 12, Ribs 5, Body 8, Rise 0, Rest 0 | bass |
| Cicada Choir | Tymbal, Chorus 4, Phrase 6 s, Rise 0.9, Rest 0.3, slow attack, reverb send | chords |

## Tests that prove it works
- **Click rate:** Tymbal, Ribs 1, Click 1, Body 1, Chorus 1, Rise 0, Rest 0, Jitter 0, Divide 16, note 69: the onsets are 16/440 s apart (1745.45 samples at 48 kHz) ±1 sample.
- **Body pitch:** the same with Body 50 and Divide 4: the FFT peak is at 440 Hz ±5 cents, and the pulse-train harmonics sit at multiples of 110 Hz.
- **Exact start:** caller 0's first click peaks within 2 samples of the note's first sample (the Hann pulse's centre).
- **Ribs:** the click-rate settings with Ribs 3: each buckle shows 3 onsets within 1.2 ms, each 6 ±1 dB quieter than the one before.
- **Phrase and rest:** Phrase 1 s, Rest 0.5, Chorus 1: the RMS envelope (10 ms frames) is more than 40 dB below its peak for 45–55 % of each second, and repeats every 1 s ±2 %.
- **Rise:** Rise 1, Rest 0, Phrase 2 s: the click rate at the swell's peak is 1.5× ±5 % the rate where the swell is at half height. At Rise 0 the two rates are equal ±1 %.
- **Stridulate:** Stroke 5 Hz, Sweep 1: the tooth rate rises and falls 5 times a second (period 0.2 s ±5 %), spanning at least ±30 % around its mean.
- **Chorus:** Chorus 1 is periodic (the normalised autocorrelation at the buckle period is above 0.95). Chorus 8 with Spread 5 % is not (below 0.6).
- **Width:** Width 0 gives L == R. Chorus 8 with Width 1 gives an L/R correlation below 0.8.
- **Jitter:** at 0, inter-onset intervals are constant ±1 sample. At 1, their standard deviation is above 5 % of the mean.
- **No aliasing:** note 108 with Divide 2 has no peak above −70 dB below f0, other than the pulse-train harmonics at multiples of f0/2.
- **Determinism:** two renders of the same phrase are sample-identical.
- **Stability:** every macro at 0 and at 1 stays finite and under 0 dBFS for 10 s.

## Open questions
- Should callers of different notes answer each other (one call starting when another ends)? It would be cross-voice state, with the same render-order care as Just.
- Should there be a second body resonance (an octave or a twelfth up), as real cicada bodies have? It would cost one macro.
