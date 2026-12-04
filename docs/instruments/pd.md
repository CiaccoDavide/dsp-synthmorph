# Instrument: Kink

## Identity
- **Engine id** (lowercase, stable, never renamed): `pd`
- **Display name** (short, for chips): `Kink`
- **One-line blurb** (shown as a tooltip): "Phase distortion: bent cosines and resonant waves that open and close like a filter, on two lines"

## The sound
Mid-1980s phase distortion, in the spirit of the Casio CZ-101 and CZ-1000. A cosine read with a bent phase turns into a saw, a square or a resonant "filter sweep", and the amount of bending (DCW) moves over the note like a filter envelope.
- **Character:** clean, bright and a little hollow. The resonant waves give a synthetic "wah" without a filter. Two lines detuned against each other give fat brass and strings.
- **What it's for:** basses, brass, electric-piano-like keys, resonant sweeps and metallic bells with the ring modulator.
- **Must never sound like:** aliasing grit on high notes at full DCW, a click at the start of every cycle on the resonant waves, or a DC thump.

## How it works
- **A line** is one phase-distortion oscillator:
  - a phase φ in cycles drives `cos(2π·φ′)`, where φ′ is φ bent by a piecewise-linear transfer;
  - DCW sets how far it bends: at DCW 0 every non-resonant wave is a pure cosine.
- **Eight waveforms:**
  1. **Saw:** the knee of φ′ moves from 0.5 towards 0, so the cosine's first half is squeezed.
  2. **Square:** φ′ holds flat at the top and bottom of the cosine.
  3. **Pulse:** as Square, with the flat part at one end only.
  4. **Double sine:** φ′ runs the first half twice, mirrored.
  5. **Saw-pulse:** Saw for the first half-cycle, Pulse for the second.
  6. **Reso 1:** a cosine at m × f0 under a falling saw window (`1 − φ`). DCW raises m from 1 to 16, so the peak sweeps up like a resonant low-pass.
  7. **Reso 2:** the same under a triangle window.
  8. **Reso 3:** the same under a trapezoid window.
- **Alternating waves:** each line has a second wave (or None). With one set, the line plays wave a on even cycles and wave b on odd cycles, as the original does. The period doubles, which adds a sub-octave colour.
- **Two lines** per voice:
  - line 2 has its own waves and DCW, an Octave offset and a fine Detune;
  - Mix balances them;
  - Ring blends the sum towards line 1 × line 2 (the ring modulator).
- **The DCW envelope:** one engine envelope (`crate::envelope::Envelope`, ADSR) scales both lines' DCW. It's started in `start` and released in `release`. This is the CZ's main gesture: a bright attack that closes, or a slow swell that opens. It's shared, like Opal's modulator envelope (D6).
- **DCW = knob × envelope × velocity term × key term,** clamped 0..1 and ramped across each render call.
- **Antialiasing:**
  - the knee of φ′ is never narrower than 2 samples at the current pitch, so high notes get a softer bend;
  - the resonant cosine's frequency is capped at 0.45 × the sample rate;
  - the window's step at each cycle start is smoothed with `dsp::blep::blep`.
- **Output:** a one-pole DC blocker at 10 Hz (the resonant waves are not zero-mean), then `dsp::soft_limit`.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | wave1 | Wave 1 | Saw, Square, Pulse, Double, Saw-pulse, Reso 1, Reso 2, Reso 3 | Saw | | choice | line 1's waveform |
| 2 | wave1b | Wave 1b | None, Saw, Square, Pulse, Double, Saw-pulse, Reso 1, Reso 2, Reso 3 | None | | choice | a second wave line 1 plays on every other cycle |
| 3 | dcw1 | DCW 1 | 0–1 | 0.6 | % | linear | how far line 1's wave is bent: sine to full shape |
| 4 | wave2 | Wave 2 | Saw … Reso 3 | Square | | choice | line 2's waveform |
| 5 | wave2b | Wave 2b | None, Saw … Reso 3 | None | | choice | line 2's alternate wave |
| 6 | dcw2 | DCW 2 | 0–1 | 0.4 | % | linear | how far line 2's wave is bent |
| 7 | mix | Lines | 0–1 | 0 | % | linear | line 1 alone (0), both (0.5), line 2 alone (1) |
| 8 | octave | Octave 2 | −1–1 | 0 | oct | int | line 2 an octave down, at the note, or an octave up |
| 9 | detune | Detune | −50–50 | 0 | ct | linear | line 2 fine tuning: thickness and beating |
| 10 | ring | Ring | 0–1 | 0 | % | linear | blends the lines towards line 1 × line 2: metallic |
| 11 | dattack | DCW attack | 0.001–5 | 0.001 | s | log | how fast the bend opens at note start |
| 12 | ddecay | DCW decay | 0.01–10 | 0.5 | s | log | how fast it falls to the sustain |
| 13 | dsustain | DCW sustain | 0–1 | 0.4 | % | linear | the bend held while the key is down |
| 14 | drelease | DCW release | 0.01–5 | 0.3 | s | log | how fast it closes after key-up |
| 15 | dcwkey | DCW key | 0–1 | 0.3 | % | linear | high notes get less bend, so they stay sweet |
| 16 | veldcw | Vel → DCW | 0–1 | 0.5 | % | linear | harder notes bend further (brighter) |

## Per-voice behaviour
- **Note start:** both line phases reset to 0 (repeatable attacks, and the alternating-wave counter starts on wave a). The DCW envelope starts from 0.
- **Note release:** `release` releases the DCW envelope.
- **Velocity:** loudness through the part. Timbre through Vel → DCW: DCW × (1 − depth + depth × velocity).
- **Pitch:** follows the keyboard, with bend. The knee limit and the resonance cap are recomputed per render call from `ctx.note`.
- **Key term:** DCW × (1 − DCW key × max(0, note − 48) / 60), so it's full below C3 and falls towards the top.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices (the original had 8, or 4 with two lines).
- **Budget:** 2 phase-distorted cosines (a table lookup or a polynomial cosine each), an envelope and a DC blocker per voice. Cheaper than Analog; 16 voices under 3 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Kink Bass | Saw, DCW decay 0.25 s, sustain 0.1, Mono: a plucky, round bass | bass |
| Phase Brass | Saw on both lines, Detune 8 ct, DCW attack 0.08 s, sustain 0.7 | chords |
| Reso Sweep | Reso 2 on line 1, DCW attack 1.5 s, slow release: a filter sweep with no filter | chords |
| Alternate Keys | Square with Double as the alternate, short DCW decay: a hollow, organ-ish keys sound | arp |
| Ring Bell | Reso 3 and Saw, Octave 2 at +1, Ring 0.8, DCW decay 1 s: a metallic bell | lead |

## Tests that prove it works
- **Pitch:** Saw, DCW 0.6, Lines 0: note 69 measures 440 Hz ±1 cent.
- **DCW 0 is a sine:** Saw, Square and Pulse at DCW 0 (envelope sustain 1) keep every harmonic above the 1st below −60 dB.
- **DCW bends:** for Saw, the 2nd-harmonic-to-fundamental ratio rises monotonically with DCW in 5 steps from 0 to 1, by at least 30 dB in total.
- **Resonance sweeps:** for Reso 1 on note 45, the strongest harmonic is the 1st or 2nd at DCW 0.1 and at least the 10th at DCW 1.
- **No cycle clicks:** the Reso waves at DCW 1 on note 45 show no step above the click threshold at the cycle boundaries.
- **No DC:** every wave at DCW 1 has less than −60 dB of energy below 10 Hz.
- **Alternating waves:** Saw with Pulse as Wave 1b on note 69 puts a component at 220 Hz (f0 / 2) above −30 dB. With None, there is nothing at 220 Hz above −80 dB.
- **Ring:** both lines Saw at DCW 0 (cosines), Octave 2 +1, Ring 1: components at f0 and 3 × f0 within 1 dB of each other, and 2 × f0 at least 40 dB below them.
- **Detune:** Lines 0.5, Detune 10 ct, DCW 0: the level beats at 2.55 Hz ±10 % on note 69.
- **DCW envelope:** the spectral centroid 20 ms in is at least an octave above the centroid 1.5 s in, with DCW decay 0.3 s and sustain 0.
- **Key and velocity:** with DCW key 1, note 96's 2nd-to-1st harmonic ratio is at least 10 dB below note 48's. With Vel → DCW 1, the centroid at velocity 1 is at least half an octave above velocity 0.3.
- **Aliasing:** Saw and Reso 1 at DCW 1, note 84 (1047 Hz), DCW key 0: every component below f0 is at least 50 dB down.
- **Stability:** every macro at 0 and at 1 stays finite and below 0 dBFS.

## Open questions
- The CZ had 8-stage envelopes for pitch, DCW and DCA on each line. Here there is one DCW envelope for both lines, and the part's amp envelope. Is that enough, or should line 2 get its own DCW decay? That would need dropping a macro: the engine is at 16.
- Add the CZ's noise modulation (line 2 replaced by noise-modulated phase)? It would need a choice value appended to Wave 2, which is allowed later.
- Should Octave 2 offer a fifth (+7 st) as well? Changing an Int range later breaks stored values, so decide before the build.
