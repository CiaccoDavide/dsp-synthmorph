# Instrument: Velvet

## Identity
- **Engine id** (lowercase, stable, never renamed): `strings`
- **Display name** (short, for chips): `Velvet`
- **One-line blurb** (shown as a tooltip): "A 1970s string machine: violin, viola and cello registers through a shimmering ensemble"

## The sound
The divide-down ensemble strings of the 1970s, in the spirit of the ARP Solina String Ensemble, as heard on Jean-Michel Jarre's "Oxygène", Pink Floyd's "Shine On You Crazy Diamond" and a lot of disco and new wave.
- **Character:** a buzzy, slightly nasal saw and pulse tone, completely static on its own, made lush and wide by a three-phase chorus that wobbles slowly and shivers quickly at the same time.
- **What it's for:** pads, swelling chords and slow string lines. Cello on its own makes a soft, dark bass.
- **Must never sound like:** a realistic orchestra, a plain detuned supersaw, or a chorus with a seasick pitch wobble you can clearly hear as vibrato.

## How it works
- **One master phase per voice.** The real machine divides one top-octave clock down to every key, so all footages of a note are phase-locked. Here each voice keeps a single phase at the 16′ rate, and the 8′ registers read it at double speed. The registers never beat against each other; only the ensemble makes movement.
- **Three registers, mixed:**
  - **Violin:** an 8′ polyBLEP saw (`dsp::blep::saw`) through a fixed high-shelf lift around 3 kHz, bright and thin;
  - **Viola:** an 8′ polyBLEP pulse at 35 % width (`dsp::blep::pulse`) through a fixed band-pass around 1.2 kHz, nasal and middy;
  - **Cello:** a 16′ polyBLEP saw through a fixed low-pass at about 6 × f0 (capped at 2 kHz), dark and round.
- **Body:** two fixed `dsp::Svf` band-pass peaks (about 450 Hz and 2.5 kHz), mixed in by Body, for a cheap "string section" formant.
- **Tone:** an `Svf` low-pass (12 dB/oct) on the sum.
- **Ensemble, per voice:** a delay line up to 15 ms long, sized in `reset`. Three taps, 120° apart, each swept by the sum of a slow sine (0.6 Hz, ±2.5 ms) and a fast sine (6.5 Hz, ±0.3 ms), as on the classic three-phase BBD ensemble. Speed scales both rates. Ensemble sets the sweep depth and the wet mix. Tap 1 goes left, tap 3 right and tap 2 to both; Width narrows that to mono.
- **LFO phase:** each voice's ensemble LFOs start at the same fixed phase at note start. Notes of a chord played together move together, like one ensemble; later notes drift against them, which only thickens the sound.
- **Output:** `dsp::soft_limit`.
- **Not in the engine:** the machine's single shared "crescendo" and "sustain" sliders. The part's amp attack and release do that, per voice.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | violin | Violin | 0–1 | 0.8 | % | linear | level of the bright 8′ saw register |
| 2 | viola | Viola | 0–1 | 0.4 | % | linear | level of the nasal 8′ pulse register |
| 3 | cello | Cello | 0–1 | 0.5 | % | linear | level of the dark 16′ register, an octave down |
| 4 | tone | Tone | 500–16000 | 7000 | Hz | log | output low-pass: dark to bright |
| 5 | body | Body | 0–1 | 0.3 | % | linear | two fixed formant peaks, a "section" colour |
| 6 | ensemble | Ensemble | 0–1 | 0.7 | % | linear | chorus depth and mix: 0 is the raw, static machine |
| 7 | speed | Speed | 0.25–4 | 1 | × | log | scales both chorus rates (0.6 Hz and 6.5 Hz at 1) |
| 8 | width | Width | 0–1 | 0.8 | % | linear | how far apart the chorus taps sit in stereo |
| 9 | velbright | Vel → bright | 0–1 | 0 | % | linear | harder notes open Tone (the original had no velocity) |

## Per-voice behaviour
- **Note start:** the master phase starts at a value hashed from the note (the real oscillators run all the time), so repeats don't sound identical. The delay line is cleared, and the ensemble LFOs restart at their fixed phase.
- **Note release:** nothing in the engine. The part's amp release is the machine's Sustain slider; presets use 0.5 to 3 s.
- **Velocity:** loudness through the part. Timbre only through Vel → bright: Tone × 2^(3 × depth × (velocity − 0.5)), so the default knob is off.
- **Pitch:** follows the keyboard, with bend. No detune inside a voice; the movement comes only from the ensemble.

## Polyphony and CPU
- **Typical use:** 8 to 16 voices: big chords with long releases.
- **Budget:** 3 polyBLEP oscillators, 4 small filters and a 3-tap delay per voice. 16 voices under 4 % of one M2 core at 48 kHz.
- **Memory:** a 15 ms delay line per slot: 40 × 1440 samples at 96 kHz, under 250 KB per part.

## Presets to ship (4–6)
| Name | Description | Demo phrase |
|---|---|---|
| Velvet Ensemble | Violin and cello, full ensemble, attack 0.3 s, release 1.5 s: the classic sound | chords |
| Slow Swell | Viola and cello, dark Tone, attack 1.5 s, release 3 s | drone |
| Bright Section | Violin and viola, Body up, Tone open, faster attack | chords |
| Cello Bass | Cello only, Tone 1.5 kHz, Ensemble 0.3, Mono with a short glide | bass |
| Solo Viola | Viola only, narrow Width, LFO 1 → Pitch (5 Hz, ±10 ct) for a soloist's vibrato | lead |

`drone` is a planned phrase (Swarm, Hollow and Orbit). If Velvet is built first, it adds it: two notes a fifth apart, each held 6 s.

## Tests that prove it works
- **Pitch:** Violin alone, Ensemble 0: note 69 measures 440 Hz ±1 cent.
- **Cello octave:** Cello alone, Ensemble 0: the strongest component of note 69 is at 220 Hz ±1 cent, and nothing above −60 dB sits below it.
- **Phase lock:** Violin and Cello together, Ensemble 0: the output repeats exactly at the 16′ period (the autocorrelation at lag 1/220 s is above 0.99 over 1 s). Nothing beats.
- **Registers differ:** for note 57 alone, Violin, Viola and Cello each give a distinct spectrum (pairwise correlation of the magnitude spectra below 0.95).
- **Ensemble moves:** on a held note 57, the level of the 4th harmonic, measured in 20 ms frames over 4 s, swings by at least 3 dB at Ensemble 0.7, and by under 0.3 dB at Ensemble 0.
- **Speed:** the swing's dominant rate is 0.6 Hz ±10 % at Speed 1 and 1.2 Hz ±10 % at Speed 2.
- **No audible vibrato:** at Ensemble 1, the fundamental's pitch deviation (FFT peak tracked in 100 ms frames) stays under ±8 cents.
- **Width:** at Width 1 the L/R correlation of a held note is below 0.8; at Width 0 it's above 0.999.
- **Tone:** Tone at 1 kHz puts the 10th harmonic of note 57 at least 20 dB below where Tone at 16 kHz puts it.
- **Aliasing:** all three registers at 1, note 96: every component below f0/2 is at least 60 dB down.
- **Level and stability:** every register, Body and Ensemble at 1, one voice stays below 0 dBFS and finite. The delay line is not resized when `no_alloc` changes the sample rate.

## Open questions
- Should the ensemble be truly shared across voices, as on the real machine (one chorus on the summed output)? The engine has no clock of its own across voices, and its LFOs can't stay coherent for notes started at different times. The master chorus already exists for a global wash; a per-part insert would be its own plan.
- Add a Contrabass (32′) or a Horn register? Either is one more macro.
- Should Viola's pulse width be a knob (PWM through the matrix would then animate it)?
