# Instrument: Swarm

## Identity
- **Engine id** (lowercase, stable, never renamed): `swarm`
- **Display name** (short, for chips): `Swarm`
- **One-line blurb** (shown as a tooltip): "A flock of oscillators per note that scatter, gather and circle the pitch"

## The sound
Each note is a flock of 12 small oscillators ("birds") that move in pitch and stereo position under simple flocking rules (cohesion, separation, alignment), like a murmuration of starlings.
- **Calm:** tight on the note, a rich, chorused unison.
- **Scattered:** a cloud of detuned tones that slowly fold back onto the note. A swelling, breathing cluster.
- **Excited:** the birds chase each other, giving vibrato-like swirls and beating.
- **What it's for:** pads, drones, swells, cinematic textures and evolving leads.
- **Must never sound like:** a static supersaw. The motion must be audible but organic, never a regular LFO.

## How it works
- **Each voice holds 12 birds.** Each bird has:
  - a pitch offset (cents) and a pitch velocity;
  - a pan position and a pan velocity;
  - an oscillator phase.
- **Flocking at control rate:** the birds update once per render call (32 samples) with a boids rule in 2-D (pitch × pan):
  - **Cohesion:** a pull toward the flock's centre, which is itself pulled toward 0 cents (the note) by Gravity;
  - **Separation:** a push away from birds closer than Spacing;
  - **Alignment:** steering toward the neighbours' average velocity;
  - **Wander:** a small random force from per-bird xorshift noise, set by Energy;
  - **Damping:** velocities are damped, and capped by Speed max.
  With 12 birds this is 144 pair checks per voice per call. That's cheap.
- **At note start the flock is scattered** by Scatter: random offsets up to ±Scatter cents and random pans. It then settles under Gravity, giving the "swarm folding onto the note" swell.
- **Oscillator per bird:** a polyBLEP saw, a triangle or a sine (Shape). Its pitch is the note plus the bird's offset, ramped across the call. Its pan is the bird's x, ramped across the call.
- **Output:** the sum, scaled by 1/√12, through `soft_limit`.
- **Determinism:** the noise seed comes from the voice slot and note, so renders are reproducible (needed for tests and demos).

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | shape | Shape | Saw, Triangle, Sine | Saw | | choice | each bird's waveform |
| 2 | birds | Birds | 2–12 | 8 | | int | how many oscillators fly per note |
| 3 | scatter | Scatter | 0–1200 | 300 | ct | linear | how widely the flock is spread when a note starts |
| 4 | gravity | Gravity | 0–1 | 0.4 | % | linear | how strongly the flock is pulled back to the note |
| 5 | cohesion | Cohesion | 0–1 | 0.5 | % | linear | how much the birds stay together |
| 6 | separation | Separation | 0–1 | 0.3 | % | linear | how much the birds avoid each other: the minimum detune |
| 7 | alignment | Alignment | 0–1 | 0.3 | % | linear | how much the birds move together, in swirls |
| 8 | energy | Energy | 0–1 | 0.2 | % | linear | random restlessness: calm to agitated |
| 9 | speed | Speed max | 1–2000 | 200 | ct/s | log | the fastest a bird can move in pitch |
| 10 | width | Width | 0–1 | 0.7 | % | linear | how far the flock spreads in stereo |
| 11 | tone | Tone | 200–16000 | 8000 | Hz | log | a gentle low-pass on the flock |

## Per-voice behaviour
- **Note start:** the flock is seeded and scattered (Scatter), and its phases are randomised (no unison phase-cancellation thump).
- **Note release:** optionally the flock scatters again on release ("dispersal"). Open question.
- **Velocity:** loudness only (part); presets route velocity to Scatter or Energy in the matrix for dynamic swells.
- **Pitch:** the flock centre follows `ctx.note`. Glide and bend move the whole flock, which keeps its shape.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices for pads.
- **Budget:** 12 BLEP oscillators per voice plus the flock update. About 6× Analog's oscillator cost per voice. 8 voices under 8 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Murmuration | Saws, wide scatter folding onto the note over 2 s, chorus send | chords |
| Hive Lead | 6 birds, high energy, low scatter: an agitated, buzzing lead | lead |
| Calm Choir | Triangles, high cohesion, low energy: a smooth ensemble | chords |
| Starling Drone | 12 sines, energy 0.6, very slow attack, reverb send | new: `drone` (two long held notes) |

**New phrase `drone`:** two notes, a fifth apart, each held for 6 s, so the flock's motion is visible in the spectrogram.

## Tests that prove it works
- **Converges:** with Gravity 1, Energy 0 and Scatter 1200 ct, the flock's centre is within 5 cents of the note 2 s after the start. The FFT peak measures the note ±5 cents.
- **Starts scattered:** in the first 50 ms, energy at more than 6 semitones from the note is at least 20 dB above its level at 2 s.
- **Separation:** with Separation 1 and Energy 0, the steady-state spread of birds is at least the Spacing in cents (from the engine's internal state through a test hook, or the spectrum's width).
- **Energy:** at Energy 0 and after convergence, pitch deviation is under 1 cent. At Energy 1, the flock keeps moving (the spread's standard deviation over 2 s is above 10 cents).
- **Speed max:** no bird's pitch changes faster than Speed max (internal state check).
- **Stereo:** Width 0 gives L == R. Width 1 gives a stereo correlation below 0.9 for a held note.
- **Determinism:** two renders of the same phrase are sample-identical.
- **Stability:** every macro at 0 and at 1 stays finite and below 0 dBFS for 10 s.

## Open questions
- Should release scatter the flock (a "dispersal" exit)? It would cost one macro.
- Should flocks of different notes interact (birds attracted to neighbouring notes)? That's cross-voice; possible since the engine owns all voices, but complex.
