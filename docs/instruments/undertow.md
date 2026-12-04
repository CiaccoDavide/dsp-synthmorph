# Instrument: Undertow

## Identity
- **Engine id** (lowercase, stable, never renamed): `undertow`
- **Display name** (short, for chips): `Undertow`
- **One-line blurb** (shown as a tooltip): "Pitched surf: every note is a wave that swells, breaks into foam and drags back"

## The sound
Each held note is a sea that sings at the note's pitch. Waves roll in one after another, each with its own life:
- **Swell:** a dark, low rush that grows, with the pitch faintly inside it.
- **Crest:** the wave peaks. The rush turns bright and the pitch rings out clearly, like wind across a tuned pipe.
- **Foam:** the wave breaks into a hiss of fine, high crackle, scattered left and right.
- **Backwash:** the water drags back over the pebbles: a falling hiss with the pitch sinking a little, then calm before the next swell.
- **What it's for:** pads and drones that breathe on their own, cinematic swells, airy leads (short waves, starting at the crest), and textures under a mix.
- **Must never sound like:** a filtered-noise pad with an LFO on the cutoff. Each wave must have the four phases, waves must differ a little from each other, and the pitch must stay clear at the crest.

## How it works
- **Exciter:** white noise (xorshift per voice, two decorrelated streams for left and right).
- **Wave clock:** each voice runs a wave phase φ from 0 to 1 over one Wave period. A new wave starts when φ wraps. With Variance above 0, each new wave draws its own period (±30 % at Variance 1) and height (−12 dB at most) from the voice's seed.
- **The wave shape** (from φ, Steepness and the wave's height):
  - **Height** h(φ) rises from the Calm level to the wave's height over the swell, peaks at the crest point, and falls through foam and backwash. The crest point sits at φ = 0.35 + 0.4 × Steepness: low Steepness is a gentle, symmetric roll; high Steepness is a long rise and a sudden crash.
  - **Foam** is an envelope that starts at the crest and lasts 15 % of the period.
  - **Backwash** is an envelope over the rest of the wave.
  - h is smoothed by a 10 ms one-pole so phase changes never step.
- **Signal flow per voice:**
  1. Noise × h through a low-pass state-variable filter. Its cutoff moves geometrically from Swell bright (at the Calm level) to Crest bright (at full height).
  2. That rush feeds 1 to 3 comb filters in parallel (Voicing), tuned to the note and its chosen intervals: fractional delay with linear interpolation, and a one-pole low-pass in the loop that follows the same cutoff. The comb feedback is Pitch × h, so the pitch rings out most at the crest.
  3. **Foam:** sparse random impulses (density and level from Foam × the foam envelope) through a 3 kHz high-pass, added after the combs and panned by Width.
  4. **Backwash:** noise × Backwash × the backwash envelope through a band-pass that falls from 2 kHz to 500 Hz across the phase. During the backwash, the comb pitch sinks by up to Drag cents and comes back by the next swell.
  5. The sum through a 10 Hz DC blocker and `soft_limit`.
- **Stagger:** each voice's first wave starts at a phase offset of Stagger × a value seeded from the note (0..0.5 of a period), so the notes of a chord break at different times. Stagger 0 makes them break together.
- **Delay memory:** each comb line is sized in `reset` for 20 Hz at the sample rate. Notes below 20 Hz tune their combs an octave up.
- **Determinism:** noise, wave variance and stagger are seeded from the slot and the note.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | period | Wave period | 0.5–20 | 6 | s | log | how long one wave takes, swell to calm |
| 2 | steep | Steepness | 0–1 | 0.5 | % | linear | gentle rolling swell, or a long rise and a sudden crash |
| 3 | start | Start at | 0–1 | 0 | % | linear | where in the wave a note begins: 0 is the swell, about 0.55 is the crest |
| 4 | variance | Variance | 0–1 | 0.3 | % | linear | how much each wave's length and height differ from the last |
| 5 | stagger | Stagger | 0–1 | 0.5 | % | linear | how far apart the notes of a chord break |
| 6 | pitch | Pitch | 0–1 | 0.85 | % | linear | how clearly the surf sings the note: just noise, or a ringing tone |
| 7 | voicing | Voicing | Root, Octave, Fifth, Triad | Root | | choice | which notes the surf rings at: the root, or the root with an octave, a fifth or a major triad |
| 8 | crest | Crest bright | 500–16000 | 7000 | Hz | log | how bright the wave is at its peak |
| 9 | swell | Swell bright | 80–4000 | 400 | Hz | log | how dark the wave is when calm |
| 10 | foam | Foam | 0–1 | 0.4 | % | linear | how much fine spray hisses when the wave breaks |
| 11 | backwash | Backwash | 0–1 | 0.4 | % | linear | how loud the water dragging back is |
| 12 | drag | Drag | 0–100 | 20 | ct | linear | how far the pitch sinks while the water drags back |
| 13 | calm | Calm level | 0–1 | 0.1 | % | linear | how loud the sea is between waves: 0 is silence |
| 14 | width | Width | 0–1 | 0.6 | % | linear | how far the spray and rush spread in stereo |

## Per-voice behaviour
- **Note start:** the wave phase starts at Start at, plus the voice's stagger offset. The comb lines are cleared (a voice slot may have played another note). The first wave's variance is drawn here.
- **Note release:** if the wave is before its backwash, it moves to the backwash's start, with h smoothed over 50 ms, and no new wave starts. So a released note ends with a receding hiss. Presets set the part's Release to at least a quarter of the Wave period so the backwash is heard. Once the backwash is below −90 dB, the engine reports the voice finished (D34).
- **Velocity:** loudness only (from the part). Presets route Velocity to Crest bright or Foam in the matrix.
- **Pitch:** the combs follow `ctx.note` per render call, ramped across the call. Glide and bend move the pitch inside the surf. Legato moves a voice without restarting its wave (D12).

## Polyphony and CPU
- **Typical use:** 4 to 8 voices for pads and drones; 1 to 4 for leads.
- **Budget:** per voice, 2 noise streams, one SVF, up to 3 interpolated combs, a high-pass and a band-pass. 16 voices with Triad under 4 % of one M2 core.
- **Memory:** 3 comb lines × 2 channels × (sample rate / 20) per slot: about 1.4 MB at 96 kHz for 40 slots, allocated in `reset`.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Shoreline | 7 s waves, Root, Pitch 0.9, Variance 0.4, reverb send | drone (shared) |
| Night Swell | 3 s waves, Triad, Stagger 1, long release: each chord note breaks on its own | chords |
| Spray Lead | 0.8 s waves, Start at the crest, Steepness 0.8, Foam 0.7, Mono | lead |
| Breaker Bass | 0.6 s waves, Start at the crest, Octave, Pitch 0.95, Calm 0 | bass |
| Tide Pool | 0.5 s waves, Fifth, Variance 0.8, Width 1: a glittering, rhythmic shimmer | arp |

## Tests that prove it works
- **Pitch:** Pitch 0.98, Root, note 57: over a 200 ms window around the crest, the FFT peak is 220 Hz ±5 cents. The same at 44.1, 48 and 96 kHz.
- **Wave period:** Period 4 s, Variance 0, Stagger 0, a 30 s held note: the autocorrelation of the 20 ms RMS envelope peaks at 4.00 s ±1 %.
- **Crest is bright:** Crest 8000 Hz, Swell 300 Hz: the spectral centroid in a 100 ms window at the crest is at least 4× the centroid in the middle of the swell.
- **Pitch control:** with Pitch 0, the f0 peak is less than 6 dB above the mean of the bins ±1 semitone around it. With Pitch 0.98, it is at least 20 dB above.
- **Foam:** the energy above 4 kHz in the foam window is at least 12 dB higher with Foam 1 than with Foam 0.
- **Drag:** Drag 50: the comb pitch measured in the backwash window is 50 ±10 cents below the crest pitch.
- **Start at:** Start 0.55 (the crest at Steepness 0.5): the level in the first 50 ms is at least 20 dB above Start 0.
- **Variance:** at 0, successive waves' RMS envelopes correlate above 0.99. At 1, the standard deviation of 10 wave lengths is at least 10 % of the period.
- **Stagger:** at 0, two notes of a chord reach their crests on the same sample (internal phase check). At 1, their crests are at least 0.1 period apart for 9 of 10 note pairs.
- **Release:** a note released at the swell (Period 4 s, part release 2 s): energy above 3 kHz falls by 30 dB within 1.5 s, and the max sample step after the release stays under the click threshold.
- **No clicks:** across 5 waves at Steepness 1 and Calm 0, the max step between samples stays under the click threshold.
- **Stable:** every voicing, Pitch 1, every note 0–127, Variance 1: 10 s finite and below 0 dBFS.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- Should waves of different notes interact (a big wave on one note swamping its neighbours)? It's cross-voice and possible, but it's a second instrument.
- Is "release jumps to backwash" right, or should the current wave always finish? The second is more natural but makes short notes much longer.
