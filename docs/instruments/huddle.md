# Instrument: Huddle

## Identity
- **Engine id** (lowercase, stable, never renamed): `huddle`
- **Display name** (short, for chips): `Huddle`
- **One-line blurb** (shown as a tooltip): "Oscillators that start apart and pull each other into one tone, like fireflies falling into step"

## The sound
Each note is a group of oscillators that start at different pitches around the note and pull on each other's phase (the Kuramoto model of synchronisation, the maths of fireflies flashing together and clapping crowds finding a beat).
- **At the start:** a noisy, beating cluster.
- **As they pull together:** the beating slows, the cluster narrows, and the oscillators snap into one locked, loud, clean tone.
- **Sync sets the journey:**
  - **below half:** they never lock, and the cluster keeps beating forever (how much depends on the knob);
  - **above half:** they always lock, and the knob sets how quickly.
- **What it's for:** pads that resolve, swelling leads, basses with a fat detuned attack that cleans up, and drones that gather.
- **Must never sound like:** a supersaw with a detune fade. The pull-in is non-linear: the cluster first clumps into groups, then the groups merge, and the lock is sudden.

## How it works
- **Each voice has N oscillators** (Oscillators, 2 to 16).
  - **Natural frequencies:** f0 × 2^(c_i / 1200), with the offsets c_i spaced evenly across ±Spread cents.
  - **Jitter:** each offset moves by up to ±Jitter × half a step (seeded), and the offsets are then re-centred so their mean is exactly 0 cents.
  - **Why it matters:** the locked frequency of a Kuramoto group is the mean natural frequency, so the lock lands exactly on the note.
- **Phase dynamics,** integrated per sample with the mean field (O(N)):
  `dθ_i/dt = 2π ω_i + K · r · sin(ψ − θ_i) + noise_i`,
  where `r e^{iψ} = (1/N) Σ e^{iθ_j}` is the order parameter. r is 0 for a scattered cluster and 1 for a perfect lock.
- **The coupling K is set from Sync** relative to the lock threshold K_L of this spacing. K_L is proportional to the spread in Hz; a `const` factor per N is measured once by a test-only helper (as Orbit does for its periods).
  - **Sync from 0 to 0.5:** K = 2 × Sync × 0.95 × K_L. The group never fully locks, and the beating gets slower and patchier as Sync rises.
  - **Sync from 0.5 to 1:** K = K_L + c / T, with the lock time T falling from 10 s to 50 ms on a log scale. The excess c / T is in absolute Hz, so the lock time in seconds is the same on every note.
- **Start phases** (Start):
  - **Scattered:** random (a noisy start);
  - **Together:** all at 0. They begin in phase, drift apart as their frequencies differ, then pull back in. A "bloom and gather".
- **Noise:** phase noise per oscillator at Noise × 0.2 × K. It keeps a locked tone alive. At high values it fights the lock and leaves a shimmer.
- **Let go:** on release, K falls by Let go × 100 % over 50 ms, so the group drifts apart under the part's release.
- **Waveforms** (Shape): sine, triangle, or `dsp::blep` saw or pulse. The dt for each is its instantaneous frequency.
- **Level:** the sum is N × r times one oscillator when locked, and about √N when scattered.
  - **Swell 1** keeps that natural rise: locking gets louder, about 9 dB at N = 8.
  - **Swell 0** divides by a smoothed `max(r, 1/√N) × N`, so the loudness stays even.
- **Stereo:** oscillator i is panned at a fixed position across ±Width. As they lock, the stereo image collapses to the centre.
- **Output:** a one-pole Tone low-pass, then `soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | shape | Shape | Sine, Triangle, Saw, Pulse | Saw | | choice | each oscillator's waveform |
| 2 | count | Oscillators | 2–16 | 8 | | int | how many oscillators huddle per note |
| 3 | spread | Spread | 1–1200 | 150 | ct | log | how far apart they start in pitch |
| 4 | sync | Sync | 0–1 | 0.7 | % | linear | below half they keep beating; above half they lock, faster as you turn it up |
| 5 | start | Start | Scattered, Together | Scattered | | choice | random start phases, or all in step |
| 6 | jitter | Jitter | 0–1 | 0.3 | % | linear | how unevenly they are spread: an even comb or a random cluster |
| 7 | noise | Noise | 0–1 | 0.1 | % | linear | restlessness that keeps the lock alive or breaks it |
| 8 | let_go | Let go | 0–1 | 0 | % | linear | how much they drift apart once the key is released |
| 9 | swell | Swell | 0–1 | 0.5 | % | linear | how much louder the tone gets as it locks |
| 10 | width | Width | 0–1 | 0.6 | % | linear | how far the oscillators spread in stereo before they lock |
| 11 | tone | Tone | 200–16000 | 8000 | Hz | log | a gentle low-pass on the output |

## Per-voice behaviour
- **Note start:** offsets laid out and jittered from the slot and note seed, phases set by Start, and K computed from Sync and the note.
- **Note release:** Let go weakens the coupling (see above). With Let go 0, nothing.
- **Velocity:** loudness only (part). Presets route velocity to Spread in the matrix: hard notes start wider and take longer to gather.
- **Pitch:** the natural frequencies are ratios of `ctx.note`. Glide and bend move the whole group, which keeps its lock.
- **Legato:** the voice moves without `start`. A locked group stays locked and slides to the new note: a clean legato line that started from a cluster.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices for pads; mono for leads and basses.
- **Budget:** per sample and oscillator, one sin/cos pair for the mean field (a fast polynomial), the phase update and one waveform. 16 oscillators × 8 voices under 6 % of one M2 core. If it's over, update the mean field every 4 samples and check the lock tests still pass.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Gathering | 8 saws, Spread 300 ct, Sync 0.7 (locks in about 1.5 s), Swell 0.8 | chords |
| Fireflies | 16 sines, Spread 1200 ct, Sync 0.55 (about 6 s), Together, reverb send | drone |
| Restless | 6 saws, Sync 0.35: never locks, a beating, breathing cluster | chords |
| Snap Lead | 5 pulses, Sync 0.95 (about 80 ms), Legato, Let go 0.5 | lead |
| Huddle Bass | 4 saws, Spread 60 ct, Sync 0.9, Mono: a wide attack that tightens | bass |

## Tests that prove it works
- **Lands on the note:** Sync 1, 8 sines, Spread 100 ct, note 57. After the lock, the FFT peak is at 220 Hz ±1 cent, and ≥ 95 % of the energy between 200 and 240 Hz is within ±2 Hz of 220.
- **Locks (test hook on r):**
  - **Sync 1:** r ≥ 0.99 within the lock time T ±25 %.
  - **Sync 0.75:** the same check with its own T.
  - **Below half:** at Sync 0.25 over 10 s, r never stays above 0.9 for more than 100 ms, and its standard deviation is above 0.05 (it keeps beating).
- **Lock time is in seconds, on every note:** at Sync 0.75, notes 45 and 81 lock within ±20 % of each other.
- **Free at Sync 0:**
  - **Setup:** 4 sines, Spread 1200 ct, Jitter 0.
  - **Check:** the spectrum shows 4 peaks at −1200, −400, +400 and +1200 cents, each ±5 cents.
- **Sudden lock:** at Sync 0.7, the time r takes to go from 0.5 to 0.95 is under a third of the time from the note start to r = 0.5.
- **Start:** Together gives r ≥ 0.99 at sample 0. Scattered gives r ≤ 0.5 in the first 5 ms (8 oscillators).
- **Swell:** with 8 oscillators, Swell 1's locked level is ≥ 6 dB above the first 50 ms. Swell 0's is within 2 dB of it.
- **Let go:** Let go 1, Sync 1: 500 ms after release, r ≤ 0.7.
- **Stereo:** Width 0 gives L == R. With Width 1, the L/R correlation over the first 100 ms is below 0.8, and after the lock above 0.95.
- **Bounded:** every macro at 0 and at 1, for 10 s: no NaN, and the peak stays below 0 dBFS.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- Should Sync be one knob (as specified), or two: a "Beat" amount and a "Lock time" in seconds, with a mode switch? Two are more explicit, but one of them would always do nothing.
- Should held notes in a chord pull on each other (cross-voice Kuramoto)? It's possible, since the engine owns all voices, but it would bend the chord's tuning. Not in this version.
