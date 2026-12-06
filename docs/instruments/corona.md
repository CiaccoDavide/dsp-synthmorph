# Instrument: Corona

## Identity
- **Engine id** (lowercase, stable, never renamed): `corona`
- **Display name** (short, for chips): `Corona`
- **One-line blurb** (shown as a tooltip): "A drone machine: five drifting oscillators a note, a chaotic siren or a melodic pair, through a rough, buzzing filter"

## The sound
The analog ambient drone machines of the 2020s, in the spirit of the Elta Music Solar 42N (and the Solar 50 and 42F before it).
- **What the hardware is:** six drone voices, plus two melodic VCOs under touch plates, mixed through a dual Polivoks-style filter, a stereo distortion and cartridge effects.
- **The drone voices are the instrument:**
  - **Four "classic" drones** have five oscillators each. Every oscillator has its own tuning knob, so they drift, beat and stack into microtonal clusters. One knob per voice transposes all five, and turned the other way it makes them frequency-modulate each other.
  - **Two noise drones** are built from two Schmitt-trigger oscillators. A low square clocks or modulates an audio square (FM and AM), with white noise or a sample-and-hold for random pitches. They "descend into chaotic sirens, squirts and streams of beeps".
- **Character:** thick, slowly moving, never quite in tune; from fog (soft, low-passed, beating fifths) to focus (resonant band-pass, distortion, cross-FM grit).
- **What it's for:** held drones, ambient beds, slowly evolving textures, and noisy sci-fi bleeps over them.
- **Must never sound like:** a clean supersaw pad, a static perfectly tuned organ, or a polite filter. Its instability is the point; it must still stay musical at the defaults.

Sources:
- the Perfect Circuit 42N review;
- the Perfect Circuit product page;
- Gearnews on the Solar 42.

No manual was found: the sources disagree on the voice numbering, and nothing gives LFO rates or the cartridge effects' list.

Corona's name, presets and panel are Synthmorph's own. Nothing on the card copies the hardware's panel, name or logo.

## What maps where
Synthmorph plays notes on parts, so the hardware's fixed bank of voices becomes "a note is a drone voice":

| Hardware | Synthmorph |
|---|---|
| a drone voice, gated by its button | one note, held (the part's amp envelope is the gate) |
| the voice's transpose knob | the key played |
| its five tuning knobs | Tune 2–5 (oscillator 1 sits on the key) |
| oscillator waveforms | Wave, one morph for every Drone and Melodic oscillator |
| the same knob turned past centre (cross-FM) | FM |
| the noise drones | Voice = Siren |
| drift, light on the photoresistor | Drift |
| dual Polivoks filter (LP / BP) | Cutoff, Resonance, Peak, per voice |
| stereo distortion with a blend knob | Drive, per voice |
| mixer level and pan | the part's Level and Pan |
| LFOs, joystick, 5-step sequencer | the part's modulation matrix and LFOs (D26) |
| touch plates, arpeggiator, scales | the keyboard, and other engines on other parts |
| two melodic VCOs | Voice = Melodic: A on the key, B at Tune 2, a sub an octave under A |
| effect cartridges | the master Chorus, Delay and Reverb |

## How it works
**Drone (Voice = Drone).**
- **Five oscillators** per voice (`dsp::blep`), shaped by Wave: oscillator 1 at the note, oscillators 2–5 at the note plus Tune n semitones. The tuning is continuous, so cents-wide clusters are as easy as fifths.
- **Drift:**
  - each oscillator has its own slow random walk: smoothstep legs of 2–8 s to seeded targets, up to ±25 cents at Drift 1;
  - a shared, slower sway (legs of 6–20 s) moves the whole voice by up to ±8 cents;
  - the phases start at seeded random values, so a voice never opens with a phase-aligned spike.
- **FM:** oscillator n's last output bends oscillator n+1's pitch (5 back to 1) exponentially, by up to ±2 octaves at FM 1. The increment is clamped to 0.45 cycle a sample.
- **Mix:** the five at equal level, normalised by √5, with fixed slight pans (0, −0.3, +0.3, −0.15, +0.15).

**Wave.** Every Drone and Melodic oscillator morphs from triangle (0) to saw (1) to square (2, at 0.7) to a pulse narrowing to 10 % (3), all band-limited.

**Melodic (Voice = Melodic).** Oscillator A at the note, oscillator B at Tune 2, both shaped by Wave and wandering with Drift. FM bends A's pitch by B. A square sub-oscillator an octave under A is mixed at a fixed −6 dB. Mono.

**Siren (Voice = Siren).**
- **A clock square** at Clock Hz (0.1–40, log) and **a tone square** at the note, both polyBLEP.
- **Bend:** the clock sweeps the tone's pitch by ±Bend × 2 octaves, through a one-pole slew of a few ms so it chirps rather than steps.
- **Chop:** the clock gates the tone's level (AM), from 0 (no gating) to 1 (fully off on the low half).
- **Random:** at each rising clock edge, a sample-and-hold of seeded noise adds a random pitch offset of up to ±Random × 2 octaves. It also mixes white noise into the tone's frequency (grit) at Random × 0.3. At Random 1, Bend 1 and Clock 20 it is a stream of random beeps.
- **Level and stereo:** the tone is a square at 0.8, mono and centred.

**Shared, per voice, after the source.**
- **Filter:** a 12 dB state-variable filter (the TPT form) whose band-pass state saturates at ±4 (`tanh`), for the Polivoks' rough, buzzy resonance. Peak blends its low-pass and band-pass outputs.
  - **Damping:** falls from Butterworth at Resonance 0 to a Q of 100 and then to −0.09 at 1, where the filter sings at its cutoff over a full drone and stays bounded.
  - **Bass:** a state-variable low-pass keeps the bass under resonance, as the hardware's revision does, so no makeup is needed.
- **Drive:** a fixed +18 dB into an asymmetric `tanh`, blended with the dry signal by Drive and level-matched (−3 dB at most between Drive 0 and 1 on the default drone). Per side.
- **Output:** ×0.42 into a ceiling (linear to 0.7, then a tanh knee to 1). One voice peaks around −8 to −11 dBFS at the part's default level.

## Controls (macros, 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | voice | Voice | Drone / Siren / Melodic | Drone | | choice | five drifting oscillators, the clocked chaos box, or two tracked oscillators with a sub |
| 2 | wave | Wave | Tri, Saw, Square, Pulse | Saw | | morph | every Drone and Melodic oscillator's shape |
| 3 | tune2 | Tune 2 | −24–24 | −12 | st | linear | oscillator 2's pitch from the note (Drone); oscillator B's (Melodic) |
| 4 | tune3 | Tune 3 | −24–24 | 7 | st | linear | oscillator 3's pitch from the note (Drone) |
| 5 | tune4 | Tune 4 | −24–24 | 12 | st | linear | oscillator 4's pitch from the note (Drone) |
| 6 | tune5 | Tune 5 | −24–24 | 19 | st | linear | oscillator 5's pitch from the note (Drone) |
| 7 | drift | Drift | 0–1 | 0.3 | % | linear | each oscillator wanders slowly on its own, and the voice sways (Drone, Melodic) |
| 8 | fm | FM | 0–1 | 0 | % | linear | oscillators bend each other's pitch: a ring in Drone, B into A in Melodic |
| 9 | clock | Clock | 0.1–40 | 4 | Hz | log | Siren: the rate of the square that drives the tone |
| 10 | bend | Bend | 0–1 | 0.3 | % | linear | Siren: each clock half bends the tone up or down by Bend octaves |
| 11 | chop | Chop | 0–1 | 0 | % | linear | Siren: the clock cuts the tone on and off |
| 12 | random | Random | 0–1 | 0 | % | linear | Siren: a random pitch on each tick (±2 octaves at full), and noise in the tone |
| 13 | cutoff | Cutoff | 40–16000 | 2500 | Hz | log | the filter's frequency |
| 14 | reso | Resonance | 0–1 | 0.2 | % | linear | the filter's peak, rough and buzzy; sings on its own at the top |
| 15 | peak | Peak | 0–1 | 0 | % | linear | low-pass (0) to band-pass (1) |
| 16 | drive | Drive | 0–1 | 0 | % | linear | blends in a hard, lopsided distortion |

The Drone and Melodic knobs do nothing in Siren, and the Siren ones nothing in Drone or Melodic; each tooltip says which voice a knob belongs to.

## Per-voice behaviour
- **Note start:** the Voice kind is read here and kept for the note. The oscillator phases start at seeded random values, and the drift walks at random targets. The Siren clock starts at the top of its high half, so the first sample is the tone. The seed comes from the engine's note count and the key, so a render is deterministic.
- **Note release:** no engine reaction; the part's amp release fades it.
- **Velocity:** loudness only (the part).
- **Pitch:** follows the keyboard: oscillator 1, oscillator A and the Siren tone are at the note. The Clock is absolute Hz and doesn't track.

## Polyphony and CPU
Drones are held in twos and threes. Measured (D92): 8 voices at the defaults cost about 4.6 % of one core at 48 kHz, and 6 % at FM 1, Resonance 0.8 and Drive 1 (five band-limited oscillators, two filters and the drive each). The spec's 3 % was not met; Corona sits in the middle of the engines' table.

## Presets to ship (6)
| Name | Description | Demo phrase |
|---|---|---|
| Morning Field | Default fifths stack, Drift 0.4, soft low-pass: the "fog" drone | drone |
| Cluster Hum | Tune 2–5 at −0.15, +0.1, +0.2, +12.05: a beating microtonal cluster, Peak 0.3 | drone |
| Copper Sky | FM 0.5, band-pass Peak 1, Resonance 0.7, Drive 0.6: the "focus" end | drone |
| Shortwave | Siren, Clock 9, Bend 0.6, Random 0.7, Chop 0.3: streams of random beeps | drone |
| Low Siren | Siren, Clock 0.4, Bend 0.8, Resonance 0.5, low notes: a slow wailing siren | bass |
| Sun Lead | Melodic, Wave between saw and square, B 8 cents up, Resonance 0.45, Mono with glide | lead |

## Tests that prove it works
- **Pitch:** Tune 2–5 and Drift at 0 put the peak at 440 Hz ±1 cent for note 69. Tune n = 7 puts a peak at 440 × 2^(7/12) ±1 cent.
- **Microtonal:** Tune 2 at 0.1 st beats against oscillator 1 at 440 × (2^(0.1/12) − 1) ≈ 2.55 Hz ±5 % (envelope period).
- **Drift:** at 0, the pitch spread over 4 s is under 0.5 cent. At 1, over 16 s, it wanders (spread over 5 cents) but stays within ±35 cents, and moves slowly: under 12 cents per quarter second.
- **Wave:** the triangle has no 2nd harmonic and its 3rd at −19 dB; the saw's 2nd and 3rd are at −6 and −9.5 dB; the square has no 2nd; the 10 % pulse has a null at its 10th.
- **Melodic:** A plays the note, the sub sits an octave down 3 dB under it, and FM puts a sideband near A + B more than 30 dB up.
- **FM:** FM 1 adds energy between the harmonics (spectral flatness up by 2× over FM 0) and stays finite at note 120.
- **Siren clock:** with Chop 1, the level envelope's period is 1 / Clock ±2 % at 2 Hz and at 20 Hz.
- **Chop:** at Chop 1, the low half is more than 40 dB below the high half.
- **Bend:** the tone's pitch alternates between two values 2 × Bend octaves apart (±5 %).
- **Random:** at Random 1, eight consecutive ticks give at least 6 distinct pitches; two renders of the same note are bit-identical.
- **Filter slope:** about 12 dB/oct: white noise through the low-pass at 1 kHz has the 4 kHz band 20–28 dB below the 500 Hz band.
- **Band-pass:** Peak 1 makes the 1 kHz band at least 15 dB above the 250 Hz and 4 kHz bands.
- **Bass kept:** at Cutoff 2 kHz, the 60 Hz level changes by under 2 dB from Resonance 0 to Resonance 0.9.
- **Self-oscillation:** Resonance 1 with no input after a note sustains a tone near Cutoff ±5 %, bounded below 0 dBFS.
- **Drive:** Drive 1 raises the 3rd harmonic of a sine-like low-passed drone by at least 12 dB, with the level within 3 dB of Drive 0.
- **First sample:** the note starts on the exact sample (non-zero output within the first sample after the amp attack starts).
- **Render-call independence:** 1-, 7- and 32-sample calls give the same output ±1e-6.
- **Aliasing:** Drone at note 108, FM 0: the aliases sit below −50 dB under the fundamental.
- **The standard ones:** level, release, NaN at every macro's ends, denormals, no_alloc, far_notes.

## Decided (D92)
1. **Name:** Corona.
2. **The melodic VCOs:** in, as Voice = Melodic. To fit 16 knobs, the sub-oscillator is fixed at −6 dB and the pulse width rides on Wave.
3. **Filter:** per note.
4. **Effects:** the master effects, through the presets' sends.
5. **Wave:** one morph knob for every Drone and Melodic oscillator.
