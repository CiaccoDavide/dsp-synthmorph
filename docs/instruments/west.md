# Instrument: Fold

## Identity
- **Engine id** (lowercase, stable, never renamed): `west`
- **Display name** (short, for chips): `Fold`
- **One-line blurb** (shown as a tooltip): "West-coast synthesis: a complex oscillator, a wavefolder and a low-pass gate that pings"

## The sound
The west-coast way of making sound, in the spirit of the Buchla complex oscillator and low-pass gate: no subtractive filter sweep, but a simple wave folded into rich, shifting harmonics, then struck through a vactrol gate that closes softly, like a marimba or a wooden drum made of electricity.
- **What it's for:** plucky sequences, "bongo" pings, woody basses, bell-like FM tones, and slowly evolving folded drones.
- **Must never sound like:** a harsh, aliasing digital folder on high notes, a gate with a linear, plastic decay, or an ordinary low-pass filter sweep.

## How it works
- **The modulator:** an oscillator at Mod ratio × the note (with Mod fine in cents), wave chosen by Mod shape (sine, or polyBLEP triangle, saw and square).
- **The carrier:** a sine-to-triangle oscillator (Shape) at the note. The modulator reaches it three ways, mixed together:
  - **FM:** through-zero linear phase modulation (index up to 4π radians), so the pitch never drifts with depth;
  - **AM:** the carrier's amplitude × (1 + AM × modulator), up to ring-like at 1;
  - **Mod → fold:** the modulator moves the fold amount, the classic "timbre modulation" of a complex oscillator.
- **The wavefolder:** `sin(π/2 × g × (x + Symmetry))`, where g goes from 1 (Fold 0: a clean pass-through for a sine) to 10 (Fold 1: many folds). Symmetry offsets the input, which brings in even harmonics. The DC this creates is removed after the folder.
- **Antialiasing:** the folder uses first-order antiderivative antialiasing (ADAA), and the oscillators, the folder and the gate's input run at 2× the sample rate, decimated with a halfband filter. The buffers are sized in `reset` from `max_block`.
- **The low-pass gate:** one control signal, the vactrol, drives a 2-pole low-pass (`dsp::Svf`) and a VCA together:
  - **cutoff** = 20 Hz × 2^(10 × v) (so 20 Hz to about 20 kHz); **gain** = v^1.5;
  - **LPG mode** picks Both (the classic), Filter (cutoff only) or Gate (gain only);
  - **Resonance** adds a little emphasis to the low-pass (up to Q 2, never self-oscillating).
- **The vactrol:** an asymmetric, nonlinear one-pole. It charges fast (about 3 ms) and discharges over Decay, and its discharge slows as it falls (the time constant grows to 3× near zero), giving the long, soft tail of a real vactrol.
- **The ping:** at note start a 5 ms pulse of height Strike (scaled by Vel → strike × velocity) charges the vactrol.
  - **Ping:** the gate then closes on its own, whatever the key does.
  - **Hold:** the gate stays at Strike while the key is held, and the vactrol discharges from key-up.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | ratio | Mod ratio | 0.25, 0.5, 1, 1.5, 2, 3, 4, 5, 7 | 1 | × | choice | the modulator's pitch as a multiple of the note |
| 2 | modfine | Mod fine | −100–100 | 0 | ct | linear | detunes the modulator: slow beating and drift |
| 3 | modshape | Mod shape | Sine, Triangle, Saw, Square | Sine | | choice | the modulator's wave |
| 4 | fm | FM | 0–1 | 0.2 | % | linear | how much the modulator bends the carrier's phase: bells and clangs |
| 5 | am | AM | 0–1 | 0 | % | linear | how much the modulator pulses the carrier's level |
| 6 | shape | Shape | 0–1 | 0 | % | linear | the carrier: sine to triangle |
| 7 | fold | Fold | 0–1 | 0.3 | % | linear | how many times the wave folds over: from pure to bright and buzzy |
| 8 | symmetry | Symmetry | −1–1 | 0 | | linear | tilts the folds: adds even harmonics |
| 9 | modfold | Mod → fold | 0–1 | 0 | % | linear | the modulator moves the fold: a growling, shifting timbre |
| 10 | lpgmode | LPG mode | Both, Filter, Gate | Both | | choice | does the gate close the tone, the level, or both |
| 11 | decay | Decay | 0.05–5 | 0.6 | s | log | how long the gate takes to close |
| 12 | ping | Ping | Ping, Hold | Ping | | choice | strike and close at once, or stay open while the key is held |
| 13 | strike | Strike | 0–1 | 0.8 | % | linear | how far a note opens the gate |
| 14 | velstrike | Vel → strike | 0–1 | 0.6 | % | linear | harder hits open the gate further: louder and brighter |
| 15 | reso | Resonance | 0–1 | 0 | % | linear | a little emphasis at the gate's cutoff |

**Ratio choice list:** 0.25, 0.5, 1, 1.5, 2, 3, 4, 5, 7. The fifths (1.5) and sevenths give the clangy, west-coast bells.

## Per-voice behaviour
- **Note start:** both oscillator phases reset to 0 (a repeatable strike), the vactrol starts from its current charge on a fresh voice (0), and the ping fires. Since the gate opens from closed, the start never clicks.
- **Note release:** in Hold, `release` starts the vactrol's discharge. In Ping, `release` does nothing: the gate closes on its own. The part's amp envelope must not cut the ping, so presets use attack 0, sustain 1 and a release of at least 2 × Decay (an engine can't tell the part it has finished; see open questions).
- **Legato moves (D12):** no new ping. The oscillators glide; the gate goes on closing (Ping) or stays open (Hold). Mono presets in Hold mode make a slurred, west-coast lead.
- **Velocity:** besides loudness, Vel → strike opens the gate further on hard notes, which makes them brighter as well as louder (in Both and Filter modes).
- **Pitch:** follows the keyboard; the modulator follows at its ratio.

## Polyphony and CPU
- **Typical use:** 4 to 12 voices.
- **Budget:** two oscillators, a folder with ADAA, a 2-pole filter and a halfband decimator per voice, all at 2×. Costlier than Analog per voice. Aim for 12 voices under 5 % of one M2 core at 48 kHz.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Bongo Ping | Ping, Decay 0.25 s, Fold 0.4, FM ratio 1.5: the classic struck gate | new: `steps` |
| Folded Bass | Hold, Mono, Fold 0.6, Symmetry 0.3, Mod ratio 0.5, LPG Both | bass |
| Clang Bell | Ping, ratio 7 with Mod fine 30 ct, FM 0.6, Decay 2 s: inharmonic and bell-like | arp |
| Growl Lead | Hold, Legato, Mod → fold 0.7, ratio 2, LFO 1 → Fold | lead |
| Wood Drone | Hold, slow attack on the part, ratio 0.5, Mod fine 7 ct, Fold 0.5, reverb send | chords |

**New phrase `steps`:** an 8-step pattern at 100 BPM over a minor pentatonic, every step a different velocity (40 to 127), short gates, and two rests, looped twice, so the gate's ping and its velocity response are visible step by step.

## Tests that prove it works
- **Pitch:** FM 0, Fold 0, Shape 0, note 69: 440 Hz ±1 cent, and the 2nd and 3rd harmonics below −50 dB (a clean sine).
- **Folding:** the spectral centroid at Fold 1 is at least 4× the centroid at Fold 0.2 (note 48, LPG fully open in Hold).
- **Symmetry:** Symmetry 0 with a sine: even harmonics at least 40 dB below the fundamental. Symmetry 0.5: the 2nd harmonic within 20 dB of the fundamental.
- **FM sidebands:** Fold 0, ratio 2, FM 0.3: a peak at 3 × f0 within 1 dB of the level the Bessel function J1 predicts for the index.
- **Aliasing:** note 96, Fold 1, FM 0: every component that is not a harmonic of f0 is at least 50 dB below the strongest harmonic.
- **The ping:** in Ping mode, the level peaks within 10 ms of the start, and falls 40 dB within 4 × Decay ±25 %.
- **The vactrol tail:** the time from −20 dB to −40 dB is at least 1.5× the time from the peak to −20 dB (not a plain exponential).
- **LPG modes:** in Both, the centroid 50 ms in is at least 2× the centroid 400 ms in (Decay 0.6 s). In Gate, the two centroids are within 10 %. In Filter, the level 400 ms in is within 6 dB of the level 50 ms in for harmonics under 200 Hz.
- **Hold:** the level stays within 1 dB for 1 s while the key is held, and falls after key-up.
- **Velocity:** Vel → strike 1: velocity 0.3 peaks at least 6 dB below velocity 1 at the engine's output (before the part's own velocity scaling) and has a lower centroid.
- **Clean start:** 16 fast repeats on one note: no step above the standard click threshold.

## Open questions
- **One-shots:** in Ping mode a voice keeps its slot until the part's release ends, though the gate closed long ago. Kit raised the same question (an `Instrument::finished` call). Decide once for both.
- Should the modulator have its own free-running pitch (a fixed-frequency mode, not tracking the key)? It would take one more macro.
- Is 2× oversampling enough at Fold 1 above note 100, or is a 4× option worth the CPU?
