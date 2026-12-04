# Instrument: Orbit

## Identity
- **Engine id** (lowercase, stable, never renamed): `orbit`
- **Display name** (short, for chips): `Orbit`
- **One-line blurb** (shown as a tooltip): "A chaotic attractor tamed to the note: from pure tones to living, unstable noise"

## The sound
An oscillator that is a dynamical system. It runs a strange attractor (Lorenz, Rössler or a double-scroll circuit) time-scaled so its orbit cycles at about the note's frequency, then gently pulls it toward a clean periodic orbit.
- **Range:** with Order high it's a stable, pitched, harmonically rich tone (like an oscillator with an unusual waveform). Lowering Order lets the orbit wander: the pitch stays recognisable but the timbre flickers, growls and breaks into noisy bursts, never repeating the same way twice.
- **What it's for:** basses with grit, unstable leads, sound design, drones that never loop.
- **Must never sound like:** a blowing-up filter (it must stay bounded at every setting), or unpitched noise when Order is high.

## How it works
- **The attractor state** (x, y, z) per voice is integrated with a fixed-step RK2 (midpoint) at the sample rate. The time step is set from the note, `dt = k × f0 / sample_rate`, where *k* is the attractor's natural period constant. Each attractor's constant is measured once and stored as a `const`.
- **Systems** (choice):
  - **Lorenz:** σ, ρ, β. Chaos sets ρ between about 20 and 28.
  - **Rössler:** a, b, c. Chaos sets c between about 4 and 9; the period-doubling route is clearly audible.
  - **Double scroll** (Chua-style): a piecewise-linear diode. Chaos sets α.
- **Order:** a pitch-lock force. Each step, the state is nudged toward a phase reference. A phasor at f0 drives a weak coupling term `Order × (reference − x)`, a forced oscillator. High Order locks the orbit to f0 (periodic). Low Order lets it run free (chaotic, with a drifting pitch).
- **Output:** a mix of x, y and z (Output, through a choice of the projection angle), DC-blocked and band-limited:
  - a one-pole high-pass at 10 Hz;
  - a low-pass (Tone) to tame the integration's high-frequency content, with 2× internal oversampling on high notes.
- **Bounds:** the state is soft-clamped to the system's known box. A NaN or out-of-box state resets the voice's state to its start point (and a test proves this never triggers in normal use).

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | system | System | Lorenz, Rössler, Double scroll | Rössler | | choice | which chaotic system runs |
| 2 | chaos | Chaos | 0–1 | 0.3 | % | linear | the system's main parameter: simple orbit to full chaos |
| 3 | order | Order | 0–1 | 0.7 | % | linear | how hard the orbit is locked to the note: stable to wild |
| 4 | output | Output | X, Y, Z, XY, XZ | X | | choice | which part of the orbit you hear: different waveforms |
| 5 | tone | Tone | 200–16000 | 6000 | Hz | log | a low-pass on the output |
| 6 | drive | Drive | 0–1 | 0.2 | % | linear | soft saturation |
| 7 | rate | Speed | 0.25–4 | 1 | × | log | runs the attractor faster or slower relative to the note: shifts the pitch centre |
| 8 | jitter | Kick | 0–1 | 0.2 | % | linear | how hard each note start pushes the state off its orbit |

## Per-voice behaviour
- **Note start:** the state is set to a point on the attractor (from a `const` table of 8 start points, chosen by the slot), then kicked by Kick × a velocity-scaled offset. The note's attack is a burst of chaos that settles if Order is high.
- **Note release:** nothing.
- **Velocity:** besides loudness, it scales the start kick: hard notes start more chaotic.
- **Pitch:** the time step follows `ctx.note`, so the pitch centre follows the keyboard. Locked (high Order), it sits at f0 × Speed. Free, it drifts around it.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices; mostly mono for basses and leads.
- **Budget:** an RK2 step costs two derivative evaluations per sample, plus 2× oversampling above 2 kHz. 8 voices under 4 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Strange Bass | Rössler, chaos 0.4, order 0.8, Mono: a gritty, alive bass | bass |
| Butterfly Lead | Lorenz, order 0.5, drive: an unstable, vocal lead | lead |
| Circuit Drone | Double scroll, order 0.2, a slow LFO → Chaos | drone (shared) |
| Period Doubling | Rössler, Env 1 → Chaos: each note splits into sub-harmonics as it holds | chords |

## Tests that prove it works
- **Locked pitch:** with Order 1 and Chaos 0 (periodic regime), note 57 measures 220 Hz ±5 cents for every system, X output.
- **Order matters:** at Chaos 0.8, the spectral flatness of the output (a noisiness measure) is at least 2× higher with Order 0 than with Order 1.
- **Period doubling:** Rössler at the doubling setting puts a sub-harmonic at f0/2 at least 20 dB above its level at Chaos 0.
- **Bounded:** every system, at every corner of Chaos, Order, Speed and Drive (0 and 1), runs 10 s without NaN or inf. The output stays below 0 dBFS and the reset-on-escape path never fires (a counter in a test build).
- **DC:** the mean of 2 s of output is under −60 dBFS (the DC blocker works on Lorenz's z).
- **Sample rate:** the same note at 44.1, 48 and 96 kHz measures the same locked pitch ±5 cents.
- **Determinism:** the same phrase renders identically twice.

## Open questions
- Should Order lock to f0 or to f0 × Speed? The first keeps the pitch stable while Speed changes the timbre; the second keeps the system's shape.
- Are three systems enough, or should a fourth (Duffing, a driven pendulum) replace Output?
