# Changelog

All notable changes to Synthmorph. Parameter ids are append-only, so projects and presets saved by an earlier version load in a later one.

## Unreleased

- **Opal**, a four-operator FM engine: eight algorithms, feedback on operator 4, fine tuning on operators 2 to 4, one envelope for the modulators (M.Decay, M.Sustain), a decay for the carriers other than operator 1 (C.Decay), and a fixed-frequency mode for operator 4. Six presets: Glass EP, Tubular Bell, FM Slap Bass, Marimba, Crystal Pad and Metal Clang.
- **Strand**, a plucked-string engine (a waveguide tuned exactly on every key): Pick, Position, Hardness (velocity adds to it), Damping, Sustain, Mute, Stiffness, a guitar-like Body and a second, detuned string (Detune). Six presets: Nylon, Steel Pick, Harp, Koto, Muted Bass and Kalimba.
- **Prism**, an additive engine of up to 64 partials: Tilt, Odd/Even, Stretch, a sliding comb (Comb, Density, Shift), a fixed formant, a brightness decay (B.Decay), per-partial drift and odd/even spread. Five presets: Hollow Reed, Glass Bells, Comb Sweep, Shimmer Pad and Spectral Pluck.
- **Glyph**, an engine that draws on the spectrogram: each note plays one of 50 built-in pictures (A–Z, 0–9 and 14 shapes) as 16 sines, in Fixed, Spell (a word, a letter per note) or Key mode. Four presets: Spell Synthmorph, Heartbeat, Star Arp and Pixel Rain, and a new demo phrase, `spell`.
- **Drawbar**, a tonewheel organ: nine drawbars (16' to 1', −3 dB a step), single-trigger percussion (2nd or 3rd, Fast or Slow), key click, scanner vibrato and chorus (V1–V3, C1–C3), leakage and drive. Five presets: Full Organ, Jazz Perc, Rock Organ, Flute and Gospel Bass, and a new demo phrase, `comp`.
- **Squelch**, an acid bassline engine: a saw or uneven square into a diode-style filter with squealing but bounded resonance, a decay-only filter envelope, accents (level, brightness and a sweep that climbs over consecutive accents) and slides in Legato mode. Four presets: Acid Line, Square Acid, Rubber Bass and Acid Scream, and a new demo phrase, `acid`. Engines now see the velocity as played (before the part's curve) and a part sample clock.
- **Kit**, an analog-style drum machine: one drum per key on the General MIDI map (kick, rim, snare, clap, three toms, closed and open hats with a choke, cymbal and cowbell), each with its own envelopes, and Vel to tone. Drums end on their own and free their voices. Four presets: Boom Kit, House Kit, Electro Kit and Sub Kick, and a new `beat` demo phrase.
- **Hollow**, a modal objects engine: up to 24 resonant modes, struck by a mallet, bowed (a friction model that sustains) or blown (breath tuned to the note). Material morphs wood, glass and metal; Size, Hardness, Position, Bow pressure, Breath, Decay, Release damp, Inharmonic and Modes shape it. Five presets: Wood Marimba, Glass Bowl, Bowed Metal, Steel Flute and Gong Hit, and two new demo phrases, `hits` and `drone`.
- **Swarm**, a flock of up to 12 oscillators per note flying in pitch and pan under boids rules: Scatter, Gravity, Cohesion, Separation, Alignment, Energy, Speed max, Width, Tone and Dispersal (key-up scatters the flock again). Five presets: Murmuration, Hive Lead, Calm Choir, Starling Drone and Dispersal Pad.
- **Orbit**, a chaotic attractor oscillator: Lorenz, Rössler or a double scroll run at the note's pitch, with Order locking it to the note (forced entrainment), Chaos, five Output projections, Tone, Drive, Speed and Kick. Four presets: Strange Bass, Butterfly Lead, Circuit Drone and Period Doubling.
- **Velvet**, a 1970s string machine: Violin (a bright saw), Viola (a nasal pulse with its own width) and Cello (a dark saw an octave down) locked to one phase, Body, Tone and Vel bright, and a three-phase ensemble chorus per note (Ensemble, Speed, Width). Five presets: Velvet Ensemble, Slow Swell, Bright Section, Cello Bass and Solo Viola.
- **Scan**, a wavetable engine: two oscillators scanning six procedural tables of 32 waves (Classic, Pulse, Sync, Formant, Harmonic, Fold), Smooth or Step, with Detune, Offset, its own Bank 2, a sine Sub and a resonant ladder (Cutoff, Reso, Keytrack, Vel cutoff). The tables are mipmapped up to 1024 harmonics and built once per process. Five presets: Scan Pad, Vowel Bass, Digital Bells, Sync Lead and Fold Sweep.
- **Kink**, a phase distortion engine: eight waves (Saw, Square, Pulse, Double, Saw-pulse and three resonant waves) bent by DCW on two lines, each with an alternate wave for odd cycles, plus Interval 2 (octaves and fifths), Detune, Ring and a DCW envelope with DCW key and Vel DCW. The bend stays band-limited on every key. Five presets: Kink Bass, Phase Brass, Reso Sweep, Alternate Keys and Ring Bell.
- **Compass**, a vector synthesis engine: four band-limited waves (or noise) at the points of a diamond, blended by an X/Y position that can travel a path during the note (Circle, Eight, Diamond, N to S, W to E, Wander), Once, Loop or Bounce, from a Phase. Interval and Detune tune the pairs; a low-pass with Vel cutoff follows. Five presets: Compass Pad, Vowel Drift, Sweep Bass, Spinning Glass and Wander Keys.
- **Hammer**, an acoustic piano from partials: one to three stiff strings a note with stretched overtones, a felt hammer whose brightness follows Hardness and velocity, the fast-then-slow double decay, Unison beating, dampers up to E7, a soundboard knock, open strings that answer (louder with the pedal down) and a tuner's Stretch. A key struck again while it rings adds to the ring. Five presets: Concert Grand, Bright Grand, Upright, Felt Piano and Honky Keys, and a new demo phrase, `pedal`.
- **The soft pedal (CC 67)** reaches the engines, and so does the sustain pedal's state (`VoiceCtx::soft` and `sustain`): Hammer uses both.
- Rock Organ and Flute are 1 dB quieter, so held chords under the pedal stay below full scale.
- **Every engine has its own look on the Engine card**: the classic designs recall their instruments (colours, materials, knob caps), and the new ideas draw a live backdrop from the note that's playing (Prism's partials, Glyph's picture, Chorale's formants, Hollow's modes, Swarm's birds, Orbit's trail).
- **Knob values shrink to fit** under their knob, like the names.
- **Engines can end their own voices** (`Instrument::finished`, D34), and the engine context carries the key as played (`VoiceCtx::key`).
- **Long knob names shrink to fit** instead of running into their neighbours.
- **Tine**, an electric piano: a hammer strikes four modal resonators (tines with a bell, or reeds) heard through a lopsided pickup that barks on loud notes, with a damper on key-up and pedal-up. Five presets: Suitcase, Bell Keys, Barking Tines, Reed Piano and Soft Reed (the tremolos are LFO 1 in the Mod matrix).
- **Chorale**, a singing formant voice: a glottal pulse with breath through five formants (male, female and child), vowels that morph, eight built-in words each note walks, Ensemble (three singers a note), a delayed vibrato and Humanise. Five presets: Aah Choir, Ooh Pad, Talking Bass, Soprano Lead and Robot Speech.
- **The Engine card picks its engine from a dropdown** instead of a row of chips, which no longer fit.
- **Flat velocity curve:** the part's Velocity knob gains a fourth choice that plays every note at full velocity (loudness, engines and the Velocity mod source alike). The Drawbar presets use it.

## 1.0.0 (2026-12-04)

The first release.

- **8 parts**, each with its own MIDI channel (or omni), engine, up to 32 voices, amp envelope, level, pan and bend range. Poly, Mono and Legato, glide, velocity curves, transpose, key and velocity ranges (splits and layers), mute and solo, MPE.
- **Engines:** **Analog** (two band-limited oscillators, sub, noise, a 12 dB state-variable filter or a 24 dB ladder, with its own envelope) and **Sine** (a sine with a touch of harmonics).
- **Modulation** per part: 2 envelopes, 2 LFOs (free or synced) and an 8-slot matrix to the macros, level, pan, pitch and the amp envelope's times.
- **Effects:** chorus, a stereo delay (synced, ping-pong) and an FDN reverb, with a send from every part and a chain order you choose.
- **Expression:** mod wheel, channel and poly aftertouch, CC 74, sustain, and CLAP/VST3 note expressions (tuning, pressure, brightness). Concert pitch from 415 to 466 Hz.
- **The UI:** the live spectrogram at the centre (three palettes, coloured by part on request), a Parts mixer, Play / Mod / FX views, an on-screen keyboard and computer keys, tooltips on every knob.
- **Presets:** 17 factory presets with a sample each: Init, 7 on Sine, 7 on Analog and 2 that mix them. Four are multis with splits or layers (Wide Layer, Split Bass + Keys, Bass + Pad, Velocity Keys). User multis and part presets are saved as JSON.
- **Formats:** CLAP and VST3 instruments, a standalone app, and a live app for any output device and MIDI input.
- **Hosts:** every parameter's value can be typed in the host as it is shown ("250ms", "L50", "C4"). Passes clap-validator and pluginval (strictness 8).
- **Docs:** the README, the gallery of every preset × phrase (`docs/SAMPLES.md`) and the PDF manual (`docs/Synthmorph-Manual.pdf`).
