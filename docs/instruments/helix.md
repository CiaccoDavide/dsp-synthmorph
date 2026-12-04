# Instrument: Helix

## Identity
- **Engine id** (lowercase, stable, never renamed): `helix`
- **Display name** (short, for chips): `Helix`
- **One-line blurb** (shown as a tooltip): "Tones that spin around your head: left and right drift in phase, with a guard so mono never cancels"

## The sound
An instrument about the stereo field. Each note is a left and a right oscillator at the same pitch whose phase difference keeps turning. On headphones the tone circles slowly around the head, or beats inside it like a binaural beat. On a vectorscope it draws a Lissajous ellipse that opens into a circle, closes into a line, and flips.
- **Slow Twist** (0.05–0.5 Hz): a tone that orbits, a pad that breathes from side to side.
- **Fast Twist** (2–20 Hz): a stereo beat, a shimmering wobble that isn't a tremolo, because each ear alone stays steady.
- **Several strands** spinning at different rates on different harmonics make a texture that never repeats.
- **What it's for:** pads, drones, ambient beds, headphone pieces and sound design.
- **Must never sound like:** a chorus or an auto-pan. Each ear's level stays steady; only the relation between the ears moves. And it must never vanish in mono: the Guard is what makes it safe for real mixes.

## How it works
- **One strand** is a pair of oscillators sharing a centre phase `φ` (the note) and a twist angle `θ`:
  - `L = w(φ + θ/2)`, `R = w(φ − θ/2)`, where `w` is the wave (sine, triangle or saw, polyBLEP for the last two).
  - `θ` turns at the Twist rate. Turning it is the same as L sitting `Twist/2` Hz above the note and R `Twist/2` Hz below, so on headphones you hear a binaural beat at the Twist rate.
  - Because `θ` offsets the whole waveform, a saw's n-th harmonic turns n times faster: bright waves spin faster at the top.
- **Motion:**
  - **Spin:** `θ` grows forever (`θ += 2π · twist / sr` per sample): a full rotation, through anti-phase, again and again.
  - **Swing:** `θ = π · sin(2π · twist · t)`: the image swings to anti-phase and back without turning round.
- **Direction:** Clockwise (`+θ`), Counter (`−θ`), or Alternate (strand *j* turns the other way from strand *j − 1*).
- **Strands:** 1 to 6 pairs per note. Strand *j* sits on a harmonic from the Harmonics choice (Unison 1,1,1…; Octaves 1,2,4,8…; Harmonics 1,2,3,4…; Odd 1,3,5,7…), at level `j^(−tilt)`, and turns at `Twist × ratio^(j−1)`. A ratio of 1.5 gives polyrhythmic spins that line up only rarely.
- **Twist track:** the twist rate is multiplied by `(f0 / 261.6)^track`, so high notes can spin faster.
- **The mono guard,** in mid/side, per sample, after summing the strands:
  - `M = (L + R)/2`, `S = (L − R)/2`;
  - `M' = M + Guard · S`, `S' = Width · S`;
  - out: `L = M' + S'`, `R = M' − S'`, scaled by `1 / max(1, Guard + Width)` so neither side gets louder than the unguarded pair.
  - For a sine strand, `M = cos φ · cos(θ/2)` and `S = −sin φ · sin(θ/2)`, so the mono sum's amplitude is `√(cos²(θ/2) + Guard² · sin²(θ/2))`. It never falls below Guard, it's smooth (no sign flips), and at Guard 0 it is the unguarded pair. It works for every harmonic of every wave, because it is a linear matrix.
- **Start angle:** `θ` at note start is Start degrees. **Fan** adds `Fan × 137.5° × n` to each new note's start, where *n* counts notes started on this part (engine-wide, updated in `start`). Notes of a chord start at golden-angle offsets, so they don't spin in lockstep. `start` runs between render chunks, so the count doesn't depend on render order.
- **No tempo:** Twist is in hertz. For tempo-locked motion, route a synced LFO to Twist (the matrix has the tempo, the engine doesn't).
- **Output:** the strand sum normalised by `1/√(Σ level_j²)`, then the guard, then `soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | twist | Twist | 0.01–20 | 0.5 | Hz | log | how fast left and right turn against each other |
| 2 | motion | Motion | Spin, Swing | Spin | | choice | turn all the way round, or swing to the far side and back |
| 3 | direction | Direction | Clockwise, Counter, Alternate | Clockwise | | choice | which way it turns; Alternate turns every other strand backwards |
| 4 | strands | Strands | 1–6 | 1 | | int | how many spinning pairs per note |
| 5 | harmonics | Harmonics | Unison, Octaves, Harmonics, Odd | Octaves | | choice | which harmonics the strands sit on |
| 6 | ratio | Twist ratio | 0.25–4 | 1.5 | × | log | each strand turns this much faster than the one before |
| 7 | tilt | Tilt | 0–2 | 1 | | linear | how much quieter each higher strand is |
| 8 | wave | Wave | Sine, Triangle, Saw | Sine | | choice | the oscillator shape |
| 9 | width | Width | 0–1 | 1 | % | linear | how much of the spin reaches the stereo field (0 = mono) |
| 10 | guard | Guard | 0–1 | 0.3 | % | linear | the least the mono sum can fall to: keeps it alive in mono |
| 11 | start | Start | 0–360 | 0 | ° | linear | the angle every note starts at |
| 12 | fan | Fan | 0–1 | 0 | % | linear | each new note starts further round, so chords don't spin together |
| 13 | track | Twist track | 0–1 | 0 | % | linear | higher notes spin faster |

## Per-voice behaviour
- **Note start:** `φ` resets to 0 and `θ` to Start (plus Fan's offset), so the attack is repeatable.
- **Note release:** nothing. The part's amp envelope ends the note while the spin continues.
- **Velocity:** loudness only (part). Presets may route velocity to Width.
- **Pitch:** follows the keyboard. Twist is in hertz, so the spin rate is the same across the keyboard unless Twist track is up.

## Polyphony and CPU
- **Typical use:** 4 to 8 voices.
- **Budget:** at most 12 oscillators per voice plus a 2×2 matrix per sample. 8 voices × 6 strands under 4 % of one M2 core.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Orbit Pad | 3 strands on octaves, Twist 0.2 Hz, ratio 1.5, Guard 0.4, Fan 1, slow attack | chords |
| Binaural Drone | 1 sine strand, Twist 4 Hz, Guard 0.5, reverb send | drone |
| Helix Lead | Saw, 2 strands in unison, Alternate, Twist 1.5 Hz, Guard 0.6 | lead |
| Pendulum | Swing, 2 strands on harmonics, Twist 0.3 Hz, Width 0.8 | chords |
| Spiral Stair | 6 strands on odd harmonics, Tilt 1.4, Twist 0.1 Hz, ratio 2, Twist track 0.5 | arp |

## Tests that prove it works
- **Pitch:** Width 0, 1 sine strand, note 69: 440 Hz ±1 cent.
- **Twist is a binaural offset:** Spin, Clockwise, Twist 2 Hz, Guard 0, note 69: over 10 s, L's FFT peak is at 441 Hz and R's at 439 Hz, each ±0.05 Hz. Counter swaps them.
- **Mono sum, unguarded:** Guard 0, Width 1, 1 sine strand, Twist 1 Hz: the mono sum `(L + R)/2`, in 10 ms RMS frames over 4 s, dips at least 40 dB below its maximum once per second (±2 %).
- **Mono sum, guarded:** the same with Guard 0.3 and with Guard 0.6: the mono envelope's minimum over 4 s is within 20·log10(Guard) −0.5 dB of its maximum, and never below. With Guard 1 the mono envelope is flat within 0.5 dB.
- **Guard keeps the spin:** at Guard 0.6, L and R still drift apart: their phase difference (from the cross-spectrum at f0, 100 ms frames) covers more than 300° over one Twist period.
- **Swing never turns round:** Swing, Twist 0.5 Hz: the L/R phase difference stays within ±180° and returns to 0 every 2 s ±2 %.
- **Width 0:** L == R exactly, at any Guard.
- **Level:** at Guard 1 and Width 1, neither channel's peak is above the Guard 0 peak (+0.1 dB).
- **Saw harmonics spin faster:** Saw, Twist 1 Hz: the 2nd harmonic's L/R phase difference turns at 2 Hz ±2 %.
- **Strands:** Octaves, 3 strands, Tilt 1: peaks at f0, 2 f0 and 4 f0, at 0, −6.0 and −9.5 dB ±0.5 dB.
- **Fan:** a 3-note chord started in one block with Fan 1: the notes' start angles (from the first 10 ms of L and R) differ by 137.5° ±1°. With Fan 0 they are equal.
- **No clicks:** a full-range jump of Twist, or a switch of Direction, has no step above the click threshold (`θ` is integrated, never reset).
- **Determinism:** two renders of the same phrase are sample-identical.
- **Stability:** every macro at 0 and at 1 stays finite and under 0 dBFS for 10 s.

## Open questions
- Should a strand be able to play different frequencies in L and R (2:1, 3:2), for true Lissajous figures? The guard then has little to do (different frequencies never cancel), but pitch gets ambiguous.
- Should Fan's counter reset when the part has been silent, so a played chord always fans the same way? Today it depends on how many notes came before (still deterministic for a given phrase).
