<!-- Generated from docs/manual/manual.html by scripts/manual_md.py: edit the HTML, not this file. -->

# Synthmorph Owner's Manual

8-part synthesizer · VST3 · CLAP · Live app

![](manual/media/play.png)

Version 1.0.0 · macOS arm64 · x86_64

## Contents

1. [**Getting started**](#chapter-1): What Synthmorph is, installing, the live app, the screen at a glance
2. [**Parts**](#chapter-2): The eight parts, the mixer, voices, splits and layers
3. [**Engines**](#chapter-3): How engines work, the index of all 53, then each engine and its knobs
4. [**Modulation**](#chapter-4): Envelopes, LFOs, the matrix
5. [**Effects**](#chapter-5): Sends, the chain order, chorus, delay and reverb
6. [**Presets**](#chapter-6): Multi and part presets, the factory sounds, the file format
7. [**MIDI**](#chapter-7): Channels, controllers, MPE, note expressions, using it in a DAW
8. [**Appendix**](#chapter-8): Specifications, troubleshooting, performance, parameter list

### About this manual

This manual covers both ways to run Synthmorph: the **plug-in** (VST3 and CLAP) inside a DAW, and the standalone **live app**. They share the same engine, the same screen and the same presets. Where they differ, the text says so.

- Names of on-screen controls are printed in **bold**, for example **Cutoff** or **Panic**.
- Numbers in black circles refer to the picture of the screen on [page 6](#panel).
- Ranges are followed by the default in brackets, for example *0.2–20 s (2 s)*.
- The tables of engine knobs, factory presets and parameters are generated from the code, so they always match the version on the cover.

> **Memo:** The pictures show the plug-in window. The live app adds a footer with the output device picker; everything above it is identical.

<a id="chapter-1"></a>

## 1. Getting started: Eight instruments, one picture

Synthmorph is a multi-timbral synthesizer: eight parts, each on its own MIDI channel with its own instrument engine, mixed to stereo through a small effects rack. The live spectrogram of what you play sits at the centre of the window.

Play one part from a keyboard, layer several on the same keys, split the keyboard between a bass and a pad, or drive each part from its own track in a DAW. Every part has its own envelopes, LFOs and modulation matrix, and sends to the master chorus, delay and reverb. The spectrogram can colour each frequency by the part that is loudest there, so you can see which part makes which sound.

### Main features

- **8 parts:** Each with a MIDI channel (or omni), an engine, up to 32 voices, an amp envelope, level, pan and a bend range.
- **Splits and layers:** Key and velocity ranges and transpose per part. Two parts on one channel make a layer; ranges side by side make a split.
- **53 engines:** Classic instruments rebuilt from their circuits and physics (subtractive and FM synths, a modelled grand piano, electric pianos, organs, a string machine, a drum machine, plucked, bowed and blown instruments) and new ones that exist only here: flocks, chaos, cellular automata, weather, glitches and pictures on the spectrogram. Each has its own look on the Engine card.
- **Clean voices:** Sample-accurate notes, click-free voice stealing, Poly, Mono and Legato with glide, the sustain pedal.
- **Modulation:** Two envelopes, two LFOs (free or synced) and an 8-slot matrix per part, to any engine knob, level, pan, pitch or envelope time.
- **Effects:** Chorus, a synced stereo delay and a reverb, with a send from every part and an order you choose.
- **Expressive:** Mod wheel, aftertouch, CC 74, MPE and the CLAP/VST3 per-note expressions. Concert pitch from 415 to 466 Hz.
- **The spectrogram:** Three palettes and a hover readout; the **Parts** chip colours it by part.
- **Presets:** 542 factory presets, each with a sample, your own as plain JSON files, and part presets that load one sound into one part.
- **Real-time safe:** The audio thread never allocates, locks or waits. Tests check it in every debug build.

<a id="install"></a>

### Important notes

> **Protect your hearing:** A filter at full **Reso**, a delay at 95% **Feedback** and a 20-second reverb can all ring much louder, or much longer, than the note that started them. Start with a low monitoring level. **Panic** in the top right corner stops every note at once.

> **Latency:** Synthmorph adds no latency of its own: a note starts on the exact sample it was played. Your audio interface and buffer size add their own delay. Bluetooth headphones add 150–250 ms that no software can remove, so play through wired headphones or an audio interface.

> **CPU:** One Analog voice costs about 0.3% of real time on an Apple M2 Pro at 512 samples. Eight parts of 16 Analog voices each use about a quarter of one core. See [page 187](#perf).

### What's in the package

| Item | Where it goes |
|---|---|
| Synthmorph.vst3 | `~/Library/Audio/Plug-Ins/VST3` |
| Synthmorph.clap | `~/Library/Audio/Plug-Ins/CLAP` |
| Synthmorph.app | The standalone plug-in window, for any folder |
| synthmorph_live | The live app: run it from the project folder or copy it anywhere |
| Your presets | `~/Library/Application Support/Synthmorph/Presets` (part presets in `Parts/`) |

### Build and install the plug-ins

You need Rust (stable), from `rustup.rs`. Cargo fetches everything else.

```
git clone https://github.com/CiaccoDavide/dsp-synthmorph.git
cd dsp-synthmorph
cargo xtask bundle-universal synthmorph --release
./scripts/install-macos.sh
```

*The bundles are built for both Apple Silicon and Intel. The install script moves any previous version into a dated backup folder first. Then rescan the plug-ins in your DAW.*

<a id="live"></a>

### The live app

The live app plays Synthmorph without a DAW: from any MIDI keyboard, the computer keyboard or the keys on screen, through any output device.

```
cargo run --release -p synthmorph_live          # default output, every MIDI input
cargo run --release -p synthmorph_live -- --list   # list the output devices
cargo run --release -p synthmorph_live -- \
  --output "Headphones" --midi "Keystation" --period 256
```

| Option | What it does |
|---|---|
| --output NAME | The output device. Names can be partial and ignore case. |
| --midi NAME | Listen only to MIDI ports whose name contains NAME. Without it, every port is opened. |
| --no-midi | Open no MIDI port: play from the computer keys and the screen only. |
| --sample-rate HZ | Ask the device for this rate (the device's own by default). |
| --period FRAMES | The buffer size. Smaller is quicker to respond; too small and the sound breaks up. |

The footer has the output picker and a re-scan button (**↻**), then the device's rate and buffer. The app remembers your last sound, part and view and restores them when it starts.

### DAW compatibility

| DAW | Format | Notes |
|---|---|---|
| Ableton Live | VST3 | Turn on *Settings → Plug-Ins → Use VST3 Plug-In User Folder*, then **Rescan**. Synthmorph is an instrument. |
| Bitwig Studio, Reaper, Studio One, FL Studio | CLAP or VST3 | CLAP carries the per-note expressions best. |
| Cubase, Nuendo | VST3 |  |
| Logic Pro, GarageBand | — | Not yet: these need Audio Units. |

### First sound in four steps

1. Load Synthmorph on an instrument track, or start the live app.
2. Play. With **Init** you hear part 1, a plain sine, on every MIDI channel. No MIDI keyboard? Use the computer keys <kbd>A</kbd> to <kbd>K</kbd>.
3. Step through the factory presets with **‹** and **›** in the header. **Bass + Pad** splits the keyboard at C4; **Velocity Keys** changes sound when you play harder.
4. Click the **Parts** chip above the spectrogram to colour it by part.

<a id="panel"></a>

### The screen at a glance

![](manual/media/play.png)

*Bass + Pad, playing the split phrase, with the spectrogram coloured by part: the bass in violet (part 1), the pad in cyan (part 2) and the bell in amber (part 3).*

1. **Preset bar:** The preset's name and menu, **‹** **›** to step through presets, and **Save**. Chapter 6.
2. **Panic:** Stops every note at once and lets go of held keys. , beside it, gives every part that is on a random engine and sound.
3. **Spectrogram:** The output, low notes at the bottom, time running left to right. Hover over it to read the frequency and level.
4. **Display chips:** **Parts** colours each frequency by its loudest part. **Magma**, **Aurora** and **Ember** are the palettes.
5. **Parts:** The mixer: one row per part. Click a row to edit that part below. Chapter 2.
6. **Play · Mod · FX:** Switch the cards below between playing, modulation and effects.
7. **Engine:** The selected part's engine and its knobs, in the engine's own look. Chapter 3.
8. **Voice:** The amp envelope, polyphony, play mode, glide, velocity and transpose.
9. **Part:** Level, pan, MIDI channel, bend range and MPE.
10. **Range:** The keys and velocities the part plays: splits and layers.
11. **Master:** The output level and the concert pitch (**Tune**).
12. **Keyboard:** Click to play the selected part; keys held on any part light in its colour.

### Knobs

- **Drag** up or down to turn a knob. Hold <kbd>Shift</kbd> for fine steps.
- **Double-click** a knob to reset it to its default.
- **Hover** over a knob to read what it does.
- Every knob is a host parameter: a DAW can automate it, and it is saved with the project.
- The **dice** in the Engine and Voice titles set that card's knobs at random. **Randomize** in the header does it for every part that is on, with its modulation and effects. Channels, levels and key ranges stay.

### Play without a keyboard

![](manual/media/keyboard.png)

| Keys | What they do |
|---|---|
| A W S E D F T G Y H U J K | Play C to the next C, white and black keys, like a piano row. |
| Z / X | Move the computer keys down or up an octave. |
| 1 – 8 | Select a part for the cards below. |
| Click a key on screen | Play it on the selected part's channel. |
| Shift-click a key | Hold the note until you Shift-click it again: useful for setting up a sound with both hands free. |

Notes from MIDI, the host and the computer keys all light up on the on-screen keys, in the colour of the part that plays them. **Panic** also lets go of notes held with Shift.

### Three views

The chips above the cards switch what the bottom row shows. The **Engine** card stays in Play and Mod, so the knobs you modulate stay in view.

| View | Cards |
|---|---|
| Play | Engine, Voice, Part, Range, Master |
| Mod | Engine, Envelopes, LFOs, Matrix (chapter 4) |
| FX | Sends, the three effects in their chain order, Master (chapter 5) |

The view, the selected part, the palette and the Parts chip are saved with the project.

<a id="chapter-2"></a>

## 2. Parts: Eight instruments in one

A part is one instrument: an engine with its voices, envelopes and modulation, listening to one MIDI channel. Eight parts play at once and are mixed to stereo.

![](manual/media/parts.png)

#### The Parts card is a mixer

Each row is one part, from left to right:

- the **power dot**: a part that is off plays nothing and costs nothing;
- its **number** and **engine**;
- its **channel** (*omni* listens to all 16);
- **M**ute and **S**olo;
- a **level fader** with the peak meter inside it;
- the number of **voices** sounding.

Click a row to select the part: the cards below then edit it, in its colour.

### Mute and solo

**M** silences a part with a short fade; its voices keep running underneath, so unmuting brings back notes that are still held. **S** solos a part: while any part is soloed, only soloed parts are heard. Solo adds up, so you can solo two parts. <kbd>Cmd</kbd>-click (or <kbd>Ctrl</kbd>-click) **S** to solo only that part. Mute wins over solo.

### Copy, paste and part presets

Right-click a row for **Copy part**, **Paste part**, **Load part preset** and **Save part as**. Pasting or loading brings the sound (engine, knobs, envelopes, modulation, sends) and keeps where the part sits in the rack: its power, channel, key and velocity ranges, mute and solo. So you can paste a bass sound into a part that is already split to the low keys.

> **Memo:** The level fader and the **Level** knob on the Part card are the same parameter. Double-click the fader to reset it.

### Voice (Play view)

![](manual/media/voice.png)

How each note starts, sustains and ends, and how notes follow one another. The amp envelope belongs to the part, so it works the same on every engine.

| Knob | Range (default) | What it does |
|---|---|---|
| Attack | 1 ms – 10 s (5 ms) | The time to reach full level. |
| Decay | 10 ms – 20 s (300 ms) | The time to fall to the sustain level. |
| Sustain | 0–100% (70%) | The level held while the key is down. |
| Release | 5 ms – 20 s (300 ms) | The time to fade out after the key is let go. Decay and release fall 60 dB in the set time. |
| Voices | 1–32 (16) | The most notes the part plays at once. Past it, the oldest released note (or else the oldest held one) is taken over, without a click. |
| Mode | Poly · Mono · Legato | **Mono**: one note at a time; the newest key plays, and letting it go returns to the one still held. **Legato**: like Mono, but a note played while another is held changes pitch without restarting the envelope. |
| Glide | Off – 10 s (Off) | The time to slide from the last note to the new one. Poly glides from the last note played. |
| Glide on | Always · Legato | **Legato** glides only while another key is held, so detached notes land straight on pitch. |
| Velocity | Soft · Linear · Hard · Flat | How playing harder makes the note louder. **Soft** gets loud early; **Hard** needs a firm touch; **Flat** plays every note at full velocity, like an organ. |
| Transpose | ±24 st (0) | Shifts the part's notes. Key ranges still look at the key you pressed. |

### Part (Play view)

![](manual/media/part.png)

Where the part sits in the mix and which MIDI it hears.

| Knob | Range (default) | What it does |
|---|---|---|
| Level | −48 to +6 dB (−6 dB) | The part's volume, before its sends. |
| Pan | L100 – R100 (C) | Left to right, at equal loudness. |
| Channel | Omni · 1–16 (Omni) | The MIDI channel the part listens to. |
| Bend | 0–24 st (2 st) | How far the pitch-bend wheel bends. |
| MPE | Off · On | MIDI Polyphonic Expression: each note on its own channel, with its own bend and pressure. See chapter 7. |
| MPE bend | 0–96 st (48 st) | The bend range of each MPE note. |

### Range (Play view)

![](manual/media/range.png)

**Key low** and **Key high** are the keys the part plays (C−1 to G9, before transpose). **Vel low** and **Vel high** are the velocities, 1–127. A note plays on every part whose channel and ranges it falls in.

### Splits and layers

![](manual/media/diagram-1.svg)

- **Layer:** two parts on the same channel with overlapping ranges both play every note. Detune or pan them apart for width (**Wide Layer**).
- **Split:** give two parts ranges side by side, such as Key high B3 on one and Key low C4 on the other (**Split Bass + Keys**, **Bass + Pad**).
- **Velocity layer:** split the velocities instead: soft notes on one part, hard notes on another (**Velocity Keys**).
- **Separate channels:** set each part to its own channel and play them from separate DAW tracks or keyboard zones.

A held note always ends, even if you change the ranges while it sounds: note-offs, the sustain pedal and controllers reach every part on the channel.

> **Memo:** A range whose low end is above its high end holds nothing: the part stays silent.

### Master (Play and FX views)

![](manual/media/master.png)

**Master** is the output level of the whole synth (−48 to +6 dB, default −6 dB), after the effects. **Tune** is the frequency of A4 for every part (415–466 Hz, default 440 Hz): 415 Hz for baroque pitch, 432 or 442 Hz to match other instruments.

<a id="chapter-3"></a>

<a id="engine-sine"></a>

## 3. Engines: The instruments

An engine is the instrument a part plays: it makes the raw sound of each voice. The part does the rest (amp envelope, velocity, level, pan, glide, pitch bend and modulation), so those work the same on every engine.

- Choose a part's engine from the dropdown at the top of the **Engine** card; hover over an engine in the list to read what it is. The card's title names the part and its engine, for example *1 · Analog*.
- Switching engines never cuts a note that is still ringing: it finishes on the engine it started on.
- Each engine names up to 16 knobs. The card shows only the knobs the engine uses, six to a row, and the matrix names them the same way.
- Engine knobs are saved in presets by name, so a preset keeps working when an engine gains knobs in a later version.
- Each engine draws its card in its own look. The classic instruments recall the colours, materials and knobs of the originals; the new ones show a live picture of what the engine is doing behind the knobs: its partials, its flock, its orbit.

### Sine

![](manual/media/engine-sine.png)

A sine wave with a touch of harmonics: the simplest engine, and the default. Soft organs, flutes, sub basses and clean layers. Route the mod wheel, pressure or brightness to **Tone** in the matrix to play its colour.

| Knob | Range (default) | What it does |
|---|---|---|
| Tone | 0% – 100%<br>(0%) | Adds 2nd and 3rd harmonics: from a pure sine to a soft organ. Route the wheel or pressure here in the Mod matrix |
| Fine | -50.0ct – 50.0ct<br>(0.00ct) | Fine tuning, in cents |

### All the engines

Every engine, in the order of the Engine card's dropdown, with the page where it is described. The same line is the engine's tooltip in the dropdown.

| Engine | What it is | Page |
|---|---|---|
| Sine | A pure sine, with a touch of 2nd and 3rd harmonic on Tone | [page 11](#engine-sine) |
| Analog | Two oscillators, sub and noise into a resonant filter with its own envelope | [page 14](#engine-analog) |
| Opal | Four-operator FM: bells, electric pianos, glassy pads and punchy basses | [page 16](#engine-fm) |
| Strand | A plucked string: guitar, harp, koto and kalimba-like tones from a delay-line model | [page 18](#engine-pluck) |
| Prism | Additive: 64 partials shaped by tilt, odd/even, a sweeping comb and stretch | [page 20](#engine-prism) |
| Glyph | Draws pictures on the spectrogram: each note plays a small image as sound | [page 22](#engine-glyph) |
| Drawbar | A tonewheel organ: nine drawbars, percussion, key click and scanner vibrato | [page 24](#engine-organ) |
| Squelch | A one-oscillator bassline synth with a screaming resonant filter, accent and slide | [page 26](#engine-acid) |
| Chorale | A synthetic voice that sings vowels and walks through a word on every note | [page 28](#engine-chorale) |
| Tine | An electric piano: struck tines or reeds, with bell, bark and pickup tone | [page 30](#engine-epiano) |
| Kit | Analog-style drum machine: kick, snare, toms, hats, clap and cowbell, one per key | [page 32](#engine-drums) |
| Hollow | Struck, bowed or blown objects whose material morphs from wood to glass to metal | [page 34](#engine-hollow) |
| Swarm | A flock of oscillators per note that scatter, gather and circle the pitch | [page 36](#engine-swarm) |
| Orbit | A chaotic attractor tamed to the note: from pure tones to living, unstable noise | [page 38](#engine-orbit) |
| Velvet | A 1970s string machine: violin, viola and cello registers through a shimmering ensemble | [page 40](#engine-strings) |
| Scan | A wavetable synth: scan through built-in tables of waves, then a resonant filter | [page 42](#engine-wavetable) |
| Kink | Phase distortion: bent cosines and resonant waves that open and close like a filter, on two lines | [page 44](#engine-pd) |
| Compass | Vector synthesis: four waves at the points of a compass, blended by a position that travels during the note | [page 46](#engine-vector) |
| Hammer | An acoustic piano from partials: felt hammers, stiff strings in pairs and threes, soundboard and pedal shimmer | [page 48](#engine-piano) |
| Snap | A struck-string keyboard with pickups: bright funk clav, muted plucks and a thump on key-up | [page 50](#engine-clav) |
| Quill | A harpsichord: plucked strings with 8' and 4' registers, lute and buff stops, and the jack's thump on key-up | [page 52](#engine-harpsi) |
| Vibe | Struck metal bars: vibraphone with tube resonators and motor tremolo, and glockenspiel | [page 54](#engine-vibes) |
| Breath | Physical-model wind: flute, clarinet and pan pipe that you blow, with breath noise and overblowing | [page 56](#engine-wind) |
| Bow | A bowed string, violin to double bass: bow pressure, position and speed on a waveguide string with a wooden body | [page 58](#engine-bowed) |
| Fold | West-coast synthesis: a complex oscillator, a wavefolder and a low-pass gate that pings | [page 60](#engine-west) |
| Rip | Hard-sync leads and basses: a slave oscillator reset by the master, swept by its own envelope, with ring mod | [page 62](#engine-sync) |
| Grain | Granular synthesis: clouds of tiny pitched grains read from built-in evolving sounds | [page 64](#engine-granular) |
| Pixel | An 8-bit sound chip: stepped pulse, triangle and noise, ring and sync, fast arpeggios and sweeps | [page 66](#engine-chip) |
| Lexi | A talking chip: speaks a handful of words through an LPC lattice filter, at the pitch you play | [page 68](#engine-speech) |
| Ether | Theremin and ondes-style leads: a pure, singing tone with a hand's swoop, wide vibrato and resonant speakers | [page 70](#engine-theremin) |
| Jawari | A sitar: a buzzing-bridge string with sympathetic strings tuned to a raga, made for slides | [page 72](#engine-sitar) |
| Bellows | Free reeds: accordion, harmonica and harmonium, with musette tuning, register switches and bellows pressure | [page 74](#engine-reed) |
| Undertow | Pitched surf: every note is a wave that swells, breaks into foam and drags back | [page 76](#engine-undertow) |
| Fern | Fractal waveforms: a shape made of smaller copies of itself, down to the finest detail | [page 78](#engine-fern) |
| Ratchet | Pitch becomes rhythm: each note ticks at its own rate, and chords become polyrhythms | [page 80](#engine-ratchet) |
| Bounce | Every note drops balls onto a tuned surface: bounces that speed up and settle | [page 82](#engine-bounce) |
| Life | A cellular automaton plays the partials: watch its pattern grow on the spectrogram | [page 84](#engine-life) |
| Mesh | A small vibrating sheet, struck or rubbed: from drumhead to sheet metal | [page 86](#engine-mesh) |
| Sympathy | Resonator notes that ring each other: chords bloom on shared harmonics, clashes buzz | [page 88](#engine-sympathy) |
| Squall | Pitched weather: each note is a small storm of rain, howling wind and far thunder | [page 90](#engine-squall) |
| Rust | One cycle on a tape loop that wears out as you hold: clean, then warm, then ruined | [page 92](#engine-rust) |
| Huddle | Oscillators that start apart and pull each other into one tone, like fireflies falling into step | [page 94](#engine-huddle) |
| Shard | A pitched glitch: an oscillator cut into cycle-sized shards and replayed out of order | [page 96](#engine-shard) |
| Drip | Water drops and bubbles tuned to the note: from a single drip to a babbling brook | [page 98](#engine-drip) |
| Haze | Harmonics made of filtered noise: one knob goes from pure tone to breath to wind | [page 100](#engine-haze) |
| Spiral | Partials placed by number series: primes, Fibonacci, golden ratio, square roots, and morphs between them | [page 102](#engine-spiral) |
| Helix | Tones that spin around your head: left and right drift in phase, with a guard so mono never cancels | [page 104](#engine-helix) |
| Bloom | A plucked string in front of a loud amp: held notes bloom into feedback on a harmonic | [page 106](#engine-bloom) |
| Just | Adaptive just intonation: held notes glide into pure ratios with each other, so chords stop beating | [page 108](#engine-just) |
| Cicada | Insect song: clicking tymbals or a scraping file through a resonant body, in a chorus of callers | [page 110](#engine-cicada) |
| Corona | A drone machine: five drifting oscillators a note, a chaotic siren or a melodic pair, through a rough, buzzing filter | [page 112](#engine-corona) |
| Ivory | A physically modelled acoustic piano: felt hammers on real strings, a soundboard, dampers, pedals and the whole instrument resonating | [page 114](#engine-ivory) |
| Walnut | A three-oscillator 1970s monosynth made polyphonic: a driven transistor ladder, curved contours, and voices that drift like real circuits | [page 116](#engine-walnut) |

<a id="engine-analog"></a>

### Analog

A classic subtractive synthesizer, per voice: two oscillators, a sub and noise are mixed and shaped by a resonant filter with its own envelope. Basses, leads, pads, brass and plucks.

![](manual/media/engine-analog.png)

![](manual/media/diagram-2.svg)

- **Oscillators** play Saw, Square (with **PW**, pulse width) or Triangle, band-limited so high notes stay clean. **Detune** sets oscillator 2 against oscillator 1, ±24 semitones: small values beat and thicken; ±12 adds an octave. Hold <kbd>Shift</kbd> while dragging for cents.
- **Filter** chooses the 12 dB state-variable low-pass, band-pass or high-pass, or the 24 dB ladder low-pass (the default). **Cutoff** is where the filter starts to cut, for a note at C4.
- **Reso** stops just short of self-oscillation, so the filter whistles but never runs away.
- **Env amt** moves the cutoff by up to ±8 octaves with the filter envelope (**F.Attack** to **F.Release**). **Keytrack** at 100% moves the cutoff an octave for every octave you play.

### Analog knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave 1 | Saw – Triangle<br>(Saw) | Oscillator 1's waveform: saw, square (shaped by PW) or triangle |
| Wave 2 | Saw – Triangle<br>(Saw) | Oscillator 2's waveform: saw, square (shaped by PW) or triangle |
| PW | 5% – 95%<br>(50%) | Pulse width of the square waves: 50% is hollow, narrow is thin and nasal |
| Detune | -24.0st – 24.0st<br>(0.07st) | Oscillator 2's pitch against oscillator 1, in semitones. Small values beat and thicken; Shift-drag for cents |
| Mix | 0% – 100%<br>(50%) | The balance of the oscillators: 0% is only oscillator 1, 100% only oscillator 2 |
| Sub | 0% – 100%<br>(0%) | A square wave an octave below oscillator 1 |
| Noise | 0% – 100%<br>(0%) | White noise into the filter: breath, air and percussion |
| Filter | LP 12 – LP 24<br>(LP 24) | LP 12, BP and HP are a 12 dB state-variable filter; LP 24 is a steeper ladder |
| Cutoff | 20.0Hz – 20000Hz<br>(3000Hz) | Where the filter starts to cut, at C4 (key tracking moves it with the note) |
| Reso | 0% – 100%<br>(15%) | Resonance: a peak at the cutoff, up to a whistle |
| Env amt | -8.00oct – 8.00oct<br>(2.00oct) | How far the filter envelope moves the cutoff, in octaves (negative closes it) |
| Keytrack | 0% – 100%<br>(50%) | How much the cutoff follows the note: 100% keeps the tone the same on every key |
| F.Attack | 1ms – 10.0s<br>(5ms) | Filter envelope attack |
| F.Decay | 10ms – 20.0s<br>(400ms) | Filter envelope decay, to the sustain level |
| F.Sustain | 0% – 100%<br>(30%) | Filter envelope level while the key is held |
| F.Release | 5ms – 20.0s<br>(300ms) | Filter envelope release, after the key is let go |

> **TIP:** For a fat bass, set **Wave 2** to Square, **Detune** to −12 and raise **Sub**. For a pluck, set **F.Sustain** to 0 and turn up **Env amt**: the filter snaps shut after every note.

<a id="engine-fm"></a>

### Opal

Four-operator FM. Four sine operators modulate each other's phase in one of eight algorithms: the bright, glassy sound of 1980s digital synths. Electric pianos, bells, mallets, slap basses and metallic hits.

![](manual/media/engine-fm.png)

- **Algorithm** chooses which operators modulate which. 1 is one stack (4 › 3 › 2 › 1), 5 is two pairs, 8 is four sines side by side. A modulator's **Level** is its brightness; a carrier's is its loudness. Operator 1 is always heard.
- **Ratio** sets each operator's frequency as a multiple of the note. Whole numbers sound harmonic; 1.41, 2.82 and 3.5 sound like bells. **Fine 2** to **Fine 4** detune operators by up to ±50 cents for beating and shimmer.
- **M.Decay** and **M.Sustain** are the modulators' shared envelope: the bright attack that dulls to the tail. M.Decay also sets how fast they fade after key-up.
- **C.Decay** fades the carriers other than operator 1, so a bell's upper partial dies before its body. At the top of its range it holds.
- **Feedback** lets operator 4 modulate itself: a sine, then a saw-like buzz, then noise. **Op 4 fixed** takes operator 4 off the keyboard: it plays Ratio 4 × 400 Hz on every key, for drum-like, metallic FM.

> **TIP:** Route **Velocity** to a modulator's **Level** in the matrix: harder notes come out brighter, as on the classic FM pianos.

### Opal knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Algorithm | 1 – 8<br>(1) | Which operators modulate which: 1 is one stack 4>3>2>1, 5 two pairs, 8 four sines side by side |
| Ratio 1 | 0.5× – 16×<br>(1×) | Operator 1's frequency as a multiple of the note |
| Ratio 2 | 0.5× – 16×<br>(1×) | Operator 2's frequency as a multiple of the note |
| Ratio 3 | 0.5× – 16×<br>(2×) | Operator 3's frequency as a multiple of the note |
| Ratio 4 | 0.5× – 16×<br>(1×) | Operator 4's frequency as a multiple of the note (with Op 4 fixed: a multiple of 400 Hz) |
| Level 2 | 0% – 100%<br>(50%) | Operator 2's output: brightness when it modulates, loudness when it's heard |
| Level 3 | 0% – 100%<br>(50%) | Operator 3's output: brightness when it modulates, loudness when it's heard |
| Level 4 | 0% – 100%<br>(30%) | Operator 4's output: brightness when it modulates, loudness when it's heard |
| Feedback | 0% – 100%<br>(0%) | Operator 4 modulates itself: from a sine to a saw-like buzz to noise |
| Fine 2 | -50.0ct – 50.0ct<br>(0.00ct) | Operator 2's fine tuning, in cents: small values beat and shimmer |
| Fine 3 | -50.0ct – 50.0ct<br>(0.00ct) | Operator 3's fine tuning, in cents |
| Fine 4 | -50.0ct – 50.0ct<br>(0.00ct) | Operator 4's fine tuning, in cents |
| M.Decay | 10ms – 10.0s<br>(600ms) | How fast the modulators fade after the attack (and after key-up): the bright attack dulls to the tail |
| M.Sustain | 0% – 100%<br>(30%) | The modulators' level while the key is held: how bright the tail stays |
| C.Decay | 50ms – 30.0s<br>(30.0s) | How fast the carriers other than operator 1 die away (at the top they hold): bell partials that fade before the body |
| Op 4 fixed | Off – On<br>(Off) | Operator 4 leaves the keyboard and plays Ratio 4 x 400 Hz on every key: metallic, drum-like FM |

<a id="engine-pluck"></a>

### Strand

A plucked string. Each note plucks a model string tuned exactly to the key, which then rings and fades on its own, its high harmonics first. Nylon and steel guitars, harp, koto, muted bass and kalimba.

![](manual/media/engine-pluck.png)

- **Pick** is what plucks the string: a scratchy noise burst at 0, a soft round pulse at 100%. **Hardness** sets how bright the pluck is; harder notes are brighter still.
- **Position** is where the string is plucked. Near the bridge (low values) is bright and thin; the middle (0.5) is round and hollow, missing every other harmonic.
- **Sustain** is how long a held note rings. **Damping** makes the high harmonics die faster than the fundamental. **Mute** is how fast the string stops when you let go, like a finger lifted onto it.
- **Stiffness** pulls the overtones sharp, from a soft string to a metallic, bell-like tine. **Body** adds a wooden box that warms the low end.
- **Detune** doubles the string with a second one a few cents sharp, like the paired strings of a 12-string guitar. It is read when the note starts.

> **TIP:** The string fades on its own, so keep the part's **Sustain** at 100% and its **Release** a little longer than **Mute**. For a strum, play the notes of a chord a few milliseconds apart.

### Strand knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Pick | 0% – 100%<br>(30%) | What plucks the string: a scratchy noise burst (0) to a soft, round pulse (1) |
| Position | 0.05 – 0.50<br>(0.15) | Where the string is plucked: near the bridge (low) is bright and thin, the middle (0.5) is round and hollow |
| Hardness | 0% – 100%<br>(50%) | How bright the pluck is; harder notes (velocity) are brighter still |
| Damping | 0% – 100%<br>(40%) | How much faster the high harmonics die than the fundamental: 0 rings bright, 1 is dull |
| Sustain | 100ms – 20.0s<br>(3.00s) | How long a held note rings: the time its fundamental takes to fall 60 dB |
| Mute | 10ms – 1.00s<br>(80ms) | How fast a released note is muted, like a finger lifted onto the string |
| Stiffness | 0% – 100%<br>(0%) | Pulls the overtones sharp: from a soft string to a metallic, bell-like tine |
| Body | 0% – 100%<br>(30%) | The wooden box: resonances around 100, 220 and 420 Hz that warm the low end |
| Detune | 0.00ct – 10.0ct<br>(0.00ct) | Doubles the string with a second one this many cents sharp: a 12-string or koto course (set before the note) |

<a id="engine-prism"></a>

### Prism

Additive synthesis, made to be watched. Each note is up to 64 sine partials, and every knob moves partials you can see on the spectrogram. Reeds, bells, phaser-like sweeps, shimmering pads and plucks.

![](manual/media/engine-prism.png)

- **Partials** sets how many sound. **Tilt** is the slope of the spectrum: 0 is buzzy, 1 saw-like, higher is dark. **Odd/Even** keeps only the odd partials (hollow, like a clarinet) or only the even ones.
- **Stretch** spreads the partials apart for bells, or squeezes them for gongs.
- The comb cuts notches into the partials: **Comb** is how deep, **Density** how many per octave, and **Shift** slides them. Route an LFO to Shift for a phaser-like sweep.
- **Formant** and **Fmt amt** add a fixed resonance peak that stays put across the keyboard, like an instrument's body.
- **B.Decay** closes the upper partials during the note, down to the fundamental: short times make plucks. **Drift** and **Drift rate** let each partial wander in pitch, and **Spread** sends odd partials left and even ones right.

> **TIP:** Route **Velocity** to **Tilt** with a negative amount in the matrix: harder notes come out brighter.

### Prism knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Partials | 1 – 64<br>(32) | How many partials sound (those above the top of hearing are left out) |
| Tilt | 0.00 – 3.00<br>(1.00) | The slope of the spectrum: 0 is buzzy, 1 saw-like, 2 and up dark |
| Odd/Even | -1.00 – 1.00<br>(0.00) | Odd partials only (-1, hollow like a clarinet), both (0), or even only (+1) |
| Stretch | -0.10 – 0.10<br>(0.00) | Spreads the partials apart (above 0, bell-like) or squeezes them (below 0, gong-like) |
| Comb | 0% – 100%<br>(0%) | How deep the comb's notches cut into the partials |
| Density | 0.50/oct – 8.00/oct<br>(2.00/oct) | How many comb notches per octave |
| Shift | 0.00 – 1.00<br>(0.00) | Slides the notches through the partials: route an LFO here for a phaser-like sweep |
| Formant | 200Hz – 5000Hz<br>(1200Hz) | Where the fixed resonance peak sits: the same on every note, like a body |
| Fmt amt | 0% – 100%<br>(0%) | How strong the formant peak is (up to +12 dB) |
| B.Decay | 50ms – 20.0s<br>(20.0s) | How long the upper partials take to close down to the fundamental during the note (short is a pluck; at the top they hold) |
| Drift | 0.00ct – 30.0ct<br>(0.00ct) | Each partial wanders this many cents in pitch: shimmer |
| Drift rate | 0.05Hz – 5.00Hz<br>(0.50Hz) | How fast the partials wander |
| Spread | 0% – 100%<br>(0%) | Odd partials to the left, even to the right (the fundamental stays centred) |

<a id="engine-glyph"></a>

### Glyph

Notes that draw. Each note plays a small picture as sound, and the picture appears on the spectrogram, its bottom row at the note's pitch. Letters, digits and shapes: a showpiece, and a strange, chirping voice.

![](manual/media/engine-glyph.png)

- **Mode** chooses how a note picks its picture. **Fixed** plays **Glyph**. **Spell** plays the next letter of **Word** at each note: play legato, and lift every key to start the word again. **Key** gives each key in the octave its own picture, counting from Glyph.
- **Speed** is how fast the picture is read, in columns per second. **Row step** is the pitch between its 16 rows: the picture's height. **Loop** repeats it while the key is held.
- **Smear** blurs the edges between columns. **Normalise** keeps busy columns from being louder than sparse ones, **Tilt** softens the high rows, and **Shimmer** detunes each row a little for a blurry picture.

> **TIP:** Pictures read best when they are not too low: below C3 the spectrogram has less room per semitone. Raise **Row step** to make the picture taller.

### Glyph knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Mode | Fixed – Key<br>(Fixed) | How a note picks its picture: Fixed (Glyph), Spell (the next letter of Word) or Key (the key's place in the octave, from Glyph on) |
| Glyph | A – Slope<br>(A) | Which picture: a letter, a digit or a shape |
| Word | SYNTHMORPH – LOVE<br>(SYNTHMORPH) | The word Spell mode spells, a letter a note; lift every key to start it again |
| Speed | 2.00/s – 200/s<br>(20.0/s) | How fast the picture is read, in columns per second |
| Row step | 0.50st – 3.00st<br>(1.00st) | The pitch between pixel rows, in semitones: the picture's height |
| Smear | 1ms – 50ms<br>(8ms) | The cross-fade between columns: sharp edges or a blurred picture |
| Loop | Once – Loop<br>(Once) | Play the picture once, or repeat it while the key is held |
| Normalise | 0% – 100%<br>(100%) | Evens out columns with many lit pixels, so they are no louder than sparse ones |
| Tilt | 0% – 100%<br>(30%) | Quietens the higher rows: a softer, less shrill picture |
| Shimmer | 0.00ct – 20.0ct<br>(0.00ct) | Detunes each row a little at random: a blurry, chorused picture |

<a id="engine-organ"></a>

### Drawbar

A tonewheel organ, in the spirit of the one heard in jazz, gospel, soul and rock. From a soft, flute-like 8' to a full, buzzing "every drawbar out", with the percussion, key click and vibrato that give it life.

![](manual/media/engine-organ.png)

- The nine **drawbars**, **16'** to **1'**, each add one sine: an octave below, a fifth, the note, then the harmonics above it. Each step down from 8 is 3 dB quieter, and 0 is off. A registration reads as nine digits: **888 000 000** is the first three out.
- **Perc** adds a decaying 2nd or 3rd harmonic to the first key of a phrase only: it strikes when no other key is held, so play detached to hear it. **Decay** is Fast or Slow. Turning it on lowers the drawbars 3 dB, as on the original.
- **Click** is the key contact noise. **Vibrato** is the scanner: V1 to V3 bend the pitch, C1 to C3 mix the bent sound with the dry one for a chorus. **Drive** is a tube-like overdrive and **Leakage** the faint hum of the other tonewheels.

> **TIP:** Organs don't respond to how hard you play: the Drawbar presets set the part's **Velocity** to **Flat**, so every note plays at full level.

### Drawbar knobs

| Knob | Range (default) | What it does |
|---|---|---|
| 16' | 0 – 8<br>(8) | The sub-octave drawbar: an octave below the note |
| 5⅓' | 0 – 8<br>(8) | A fifth above the note, an octave down |
| 8' | 0 – 8<br>(8) | The note itself |
| 4' | 0 – 8<br>(0) | An octave above the note |
| 2⅔' | 0 – 8<br>(0) | An octave and a fifth above |
| 2' | 0 – 8<br>(0) | Two octaves above |
| 1⅗' | 0 – 8<br>(0) | Two octaves and a major third above |
| 1⅓' | 0 – 8<br>(0) | Two octaves and a fifth above |
| 1' | 0 – 8<br>(0) | Three octaves above |
| Perc | Off – 3rd<br>(Off) | A decaying 2nd or 3rd harmonic on the first key of a phrase (not while another key is held); lowers the drawbars 3 dB |
| Decay | Fast – Slow<br>(Fast) | How long the percussion rings: Fast (about 0.3 s) or Slow (about 1 s) |
| Click | 0% – 100%<br>(40%) | Key contact noise at each note start |
| Vibrato | Off – C3<br>(Off) | Scanner vibrato (V1 to V3, deeper each) or chorus (C1 to C3, vibrato mixed with the dry sound) |
| Drive | 0% – 100%<br>(10%) | Tube-like overdrive: warmth at first, then a growl |
| Leakage | 0% – 100%<br>(30%) | Crosstalk from the other tonewheels: a faint hum of every drawbar |

<a id="engine-acid"></a>

### Squelch

The rubbery, squelchy acid bassline: one oscillator into a resonant filter that sings and "wows" on accented notes, with notes that slide into each other. Made for one-voice lines played from a sequencer or a keyboard.

![](manual/media/engine-acid.png)

- **Wave** is a saw or a rounder, slightly uneven square. **Cutoff** and **Reso** set the filter; at full resonance it squeals but never drowns the note. Each note opens the filter by **Env mod**, and it closes again over **Decay**.
- Notes played at or above **Accent at** are accented: louder, brighter for a moment, and each one pushes the filter a little higher than the last (the "wow"), falling back over about a second. **Accent** sets how much.
- **Drive** saturates after the filter; **Keytrack** lets the cutoff follow the note; **Tune** shifts it by semitones.

> **TIP:** For slides, set the part's **Mode** to **Legato**, **Glide** to about 60 ms and **Glide on** to **Legato**, then hold a note into the next. The Squelch presets do, and set **Velocity** to **Flat** so only accents change the level.

### Squelch knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave | Saw – Square<br>(Saw) | The oscillator: a saw, or a rounder, slightly uneven square |
| Tune | -12.0st – 12.0st<br>(0.00st) | Coarse tuning, in semitones |
| Cutoff | 40.0Hz – 8000Hz<br>(400Hz) | Where the filter starts, before the envelope opens it |
| Reso | 0% – 100%<br>(60%) | The squeal: the filter rings at its cutoff |
| Env mod | 0% – 100%<br>(50%) | How far each note opens the filter (up to 5 octaves) |
| Decay | 50ms – 3.00s<br>(400ms) | How fast the filter closes again after each note |
| Accent | 0% – 100%<br>(60%) | How much accented notes jump in level, brightness and sweep (play at or above Accent at) |
| Accent at | 1 – 127<br>(100) | The velocity at or above which a note is accented |
| Drive | 0% – 100%<br>(20%) | Saturation after the filter |
| Keytrack | 0% – 100%<br>(25%) | How much the cutoff follows the note |

<a id="engine-chorale"></a>

### Chorale

A synthetic singer: a voice source shaped by five formants into vowels. The formants stay put while the pitch moves, which is what makes it sound like a voice. Hold a chord and a choir sings it.

![](manual/media/engine-chorale.png)

- **Voice** picks a male, female or child singer. **Vowel** morphs through a, e, i, o, u, oo and mm. **Size** makes the vocal tract larger and darker, or smaller and brighter.
- **Word** makes every note sing a vowel sequence, such as o-a-i, once, then hold the last vowel; **Word time** is how long each step takes. With Word on none, the note holds Vowel.
- **Tension** goes from soft and breathy to pressed and bright (playing harder adds a little); **Breath** adds air. **Vibrato**, **Vib rate** and **Vib delay** shape the vibrato, which comes in after the delay. **Ensemble** turns each note into three singers; **Humanise** adds small random wobbles.

> **TIP:** For a talking bass, pick a short Word such as u-a with a short Word time and play in Mono: every note says it.

### Chorale knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Voice | Male – Child<br>(Female) | The singer: a male, female or child voice (the formant set) |
| Vowel | a – mm<br>(a) | The vowel: a, e, i, o, u, oo, mm, morphing smoothly between neighbours (when Word is none) |
| Word | none – oo-a<br>(none) | A vowel sequence each note sings, once, then holding the last vowel |
| Word time | 50ms – 2.00s<br>(300ms) | How long each step of the word takes |
| Size | 0.80× – 1.25×<br>(1.00×) | The vocal tract's size: bigger is darker and larger |
| Tension | 0% – 100%<br>(50%) | The voice's push: soft and breathy to pressed and bright |
| Breath | 0% – 100%<br>(15%) | Air noise in the voice |
| Vibrato | 0.00ct – 100ct<br>(25.0ct) | Vibrato depth, in cents |
| Vib rate | 3.00Hz – 8.00Hz<br>(5.50Hz) | Vibrato speed |
| Vib delay | 0ms – 1.50s<br>(400ms) | How long a note waits before its vibrato starts |
| Ensemble | 0% – 100%<br>(0%) | From one singer to a small section on every note |
| Humanise | 0% – 100%<br>(30%) | Small random wobbles in pitch and vibrato timing |

<a id="engine-epiano"></a>

### Tine

An electric piano. A hammer strikes a tine or a reed, and a pickup hears it. Play softly for a round, mellow tone; play hard and the bell rings out and the pickup barks.

![](manual/media/engine-epiano.png)

- **Model** picks tines (bell-like, in the spirit of the classic suitcase piano) or reeds (nasal and reedy). **Hardness** is the hammer: harder means a brighter attack, more so on loud notes.
- **Bell** is the bright ring at the start of a tine note. **Bark** is the growl of the pickup on loud notes; soft notes stay clean. **Pickup** moves it off-centre for more 2nd harmonic.
- **Decay** is how long notes ring while held (high notes ring shorter); **Damper** is how fast they stop when you let go, or when you lift the sustain pedal. **Beating** adds a slow beat; **Tone** darkens it.

> **Tremolo:** Tine has no tremolo knob: route LFO 1 (Global mode) to **Pan** for a stereo tremolo, or to **Level** for the reed's, in the Mod matrix. Suitcase and Reed Piano do this already.

### Tine knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Model | Tine – Reed<br>(Tine) | Rhodes-like tines or Wurlitzer-like reeds |
| Hardness | 0% – 100%<br>(50%) | How hard the hammer is: a brighter attack, more so on hard notes |
| Bell | 0% – 100%<br>(40%) | The bright, bell-like ring at the start of a tine note |
| Bark | 0% – 100%<br>(40%) | The growl: the pickup overdrives on loud notes |
| Pickup | -1.00 – 1.00<br>(0.20) | Pickup position: centred is hollow, off-centre adds the 2nd harmonic |
| Decay | 0.20× – 3.00×<br>(1.00×) | How long notes ring while held |
| Damper | 20ms – 1.00s<br>(120ms) | How fast the damper stops a note after key-up (or pedal-up) |
| Beating | 0.00ct – 10.0ct<br>(2.00ct) | Detunes the upper modes against the fundamental: a slow beat |
| Tone | 500Hz – 12000Hz<br>(5000Hz) | A gentle low-pass, like the instrument's tone control |

<a id="engine-drums"></a>

### Kit

An analog-style drum machine: every key plays a drum, on the General MIDI drum map that drum pads and DAW drum editors use. Each drum has its own envelopes, so it rings for as long as its knob says, however briefly you press the key.

| Key | Drum | Key | Drum |
|---|---|---|---|
| C2 (36) | Kick | F#2 (42) | Closed hat |
| C#2 (37) | Rim | A#2 (46) | Open hat |
| D2 (38) | Snare | F2, A2, C3 | Low, mid and high tom |
| D#2 (39) | Clap | C#3 (49) | Cymbal |
| G#3 (56) | Cowbell | other keys | the same map, an octave or two away |

![](manual/media/engine-drums.png)

- A closed hat cuts an open hat that is still ringing, as on the classic machines.
- **Tone** darkens or brightens the whole kit; **Vel to tone** makes harder hits brighter and punchier, not just louder.

> **TIP:** Keep the part's **Release** long: it is only a gate, and a short one cuts the drums when you let go of the key. Each drum frees its voice on its own when it ends.

### Kit knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Kick tune | 30.0Hz – 100Hz<br>(50.0Hz) | The kick's pitch, once its sweep has settled |
| Kick decay | 50ms – 3.00s<br>(500ms) | From a short punch to a long 808 boom |
| Kick punch | 0% – 100%<br>(50%) | How far the kick's pitch sweeps down, and its click |
| Kick drive | 0% – 100%<br>(20%) | Saturation on the kick |
| Snare tune | 120Hz – 400Hz<br>(180Hz) | The pitch of the snare's body |
| Snappy | 0% – 100%<br>(60%) | How loud the snare's wires (the noise) are |
| Snare decay | 50ms – 1.00s<br>(200ms) | How long the snare rings |
| Tom tune | 0.50× – 2.00×<br>(1.00×) | Tunes the three toms together |
| Tom decay | 50ms – 2.00s<br>(400ms) | How long the toms ring |
| Hat tone | 0.50× – 2.00×<br>(1.00×) | The metallic pitch of the hats and the cymbal |
| Closed hat | 10ms – 300ms<br>(50ms) | How long the closed hat rings |
| Open hat | 100ms – 2.00s<br>(500ms) | How long the open hat rings, until a closed hat cuts it |
| Cymbal | 300ms – 5.00s<br>(1.50s) | How long the cymbal rings |
| Clap | 50ms – 1.00s<br>(250ms) | The length of the clap's tail |
| Tone | 0% – 100%<br>(50%) | The whole kit, from dark to bright |
| Vel to tone | 0% – 100%<br>(50%) | Harder hits are brighter and punchier, not just louder |

<a id="engine-hollow"></a>

### Hollow

An object that rings: a bar, a bowl, a plate or a bell, built from up to 24 resonant modes. You choose what it is made of and how it is played, and Material morphs smoothly from wood through glass to metal, so you can sweep it while a note sounds.

![](manual/media/engine-hollow.png)

- **Exciter:** **Strike** hits it with a mallet (**Hardness** from a soft thud to a click), **Bow** rubs it and keeps it singing for as long as you hold the key (**Bow pressure** from airy to scratchy), and **Blow** breathes on it (**Breath** adds the air you hear).
- **Material:** wood rings briefly with few overtones, glass longer and purer, metal longest, with high, clashing partials. **Inharmonic** pushes them further, toward a gong.
- **Size** makes it bigger, longer and deeper; **Position** moves where it is played: the edge is bright, the centre hollow.
- **Release damp** sets how much letting go of the key stops the ringing; at 0 it rings on.

> **TIP:** Route a slow LFO to **Material** on a bowed note, as the Bowed Metal preset does: the object changes under the bow without a click.

### Hollow knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Exciter | Strike – Blow<br>(Strike) | How the object is played: struck, bowed or blown |
| Material | 0.00 – 1.00<br>(0.30) | Wood, glass or metal, and everything between: which partials ring, and how long |
| Size | 0% – 100%<br>(50%) | Small, short and bright to big, long and deep |
| Hardness | 0% – 100%<br>(50%) | The mallet: a soft thud to a bright click |
| Position | 0.00 – 1.00<br>(0.30) | Where it is struck or bowed: the edge is bright, the centre hollow |
| Bow pressure | 0% – 100%<br>(50%) | The bow: light and airy to scratchy and loud |
| Breath | 0% – 100%<br>(30%) | Blown: how much air you hear against the tone |
| Decay | 0.10× – 10.0×<br>(1.00×) | Scales how long every mode rings |
| Release damp | 0% – 100%<br>(50%) | How much letting go of the key stops the ringing |
| Inharmonic | 0% – 100%<br>(0%) | Pushes the modes further from harmonic, toward a gong |
| Modes | 4 – 24<br>(16) | How many modes ring: fewer is simpler, and cheaper |

<a id="engine-swarm"></a>

### Swarm

Every note is a flock of small oscillators, the birds, that fly around its pitch and across the stereo field like a murmuration of starlings. Each note starts scattered and folds onto its pitch; how tightly, and how restlessly, is up to you.

![](manual/media/engine-swarm.png)

- **Scatter** spreads the flock when a note starts; **Gravity** pulls it back to the note, and **Cohesion** keeps the birds together. High Scatter with low Gravity is a slow swell from a cluster to a chord.
- **Separation** keeps the birds a few cents apart: a richer, chorused unison. **Alignment** makes them move together, in swirls.
- **Energy** makes them restless, from a calm ensemble to an agitated buzz; **Speed max** limits how fast any bird can move.
- **Dispersal** scatters the flock again when you let go of the key, so a released chord blooms into a cloud as it fades. Give the part a long Release to hear it.

> **TIP:** Route Velocity to **Scatter** in the Mod matrix, as Murmuration does: harder notes start wider and take longer to settle.

### Swarm knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Shape | Saw – Sine<br>(Saw) | Each bird's waveform |
| Birds | 2 – 12<br>(8) | How many oscillators fly per note |
| Scatter | 0.00ct – 1200ct<br>(300ct) | How widely the flock is spread when a note starts |
| Gravity | 0% – 100%<br>(40%) | How strongly the flock is pulled back to the note |
| Cohesion | 0% – 100%<br>(50%) | How much the birds stay together |
| Separation | 0% – 100%<br>(30%) | How much the birds avoid each other: the smallest detune between them |
| Alignment | 0% – 100%<br>(30%) | How much the birds move together, in swirls |
| Energy | 0% – 100%<br>(20%) | Random restlessness: calm to agitated |
| Speed max | 1.00ct/s – 2000ct/s<br>(200ct/s) | The fastest a bird can move in pitch |
| Width | 0% – 100%<br>(70%) | How far the flock spreads in stereo |
| Tone | 200Hz – 16000Hz<br>(8000Hz) | A gentle low-pass on the flock |
| Dispersal | 0% – 100%<br>(0%) | Letting go of the key scatters the flock again as it fades |

<a id="engine-orbit"></a>

### Orbit

An oscillator that is a chaotic system: the same equations that model weather and electronic circuits, run fast enough to sing at the note's pitch. Held firmly it is a pitched tone with an unusual waveform; let go, it flickers, growls and breaks into bursts that never repeat.

![](manual/media/engine-orbit.png)

- **System:** **Lorenz** (two wings, vocal and unstable), **Rössler** (one loop that splits into sub-harmonics as Chaos rises) or **Double scroll** (a circuit's two scrolls, buzzy and raw).
- **Order** locks the orbit to the note: high is in tune and stable, low lets it run free, its pitch wandering. **Chaos** takes it from a simple orbit to full chaos.
- **Output** picks which part of the orbit you hear (X, Y, Z or a mix): five waveforms per system. On Lorenz, Z sounds an octave up.
- **Speed** runs the attractor faster or slower against the note: the pitch stays, the timbre changes. **Kick** knocks each note off its orbit at the start, harder with velocity: a burst of chaos that settles if Order is high.

> **TIP:** Route Env 1 to **Chaos** on Rössler with Order around 0.3, as Period Doubling does: each held note splits into sub-harmonics as it holds.

### Orbit knobs

| Knob | Range (default) | What it does |
|---|---|---|
| System | Lorenz – Double scroll<br>(Rössler) | Which chaotic system runs |
| Chaos | 0% – 100%<br>(30%) | The system's main parameter: a simple orbit to full chaos |
| Order | 0% – 100%<br>(70%) | How hard the orbit is locked to the note: wild to stable |
| Output | X – XZ<br>(X) | Which part of the orbit you hear: different waveforms |
| Tone | 200Hz – 16000Hz<br>(6000Hz) | A low-pass on the output |
| Drive | 0% – 100%<br>(20%) | Soft saturation |
| Speed | 0.25× – 4.00×<br>(1.00×) | Runs the attractor faster or slower against the note: a different timbre, the same pitch |
| Kick | 0% – 100%<br>(20%) | How hard each note start pushes the state off its orbit |

<a id="engine-strings"></a>

### Velvet

A 1970s string machine: the lush, synthetic string section of disco, progressive rock and early synth pop. Three registers, Violin, Viola and Cello, are locked to one phase, so on their own they never move. All the shimmer comes from the ensemble chorus on every note, which also spreads the sound wide in stereo.

![](manual/media/engine-strings.png)

- **Violin**, **Viola** and **Cello** are the levels of the three registers: a bright saw, a nasal pulse, and a dark saw an octave down. Mix them like drawbars. **Viola PW** is the width of the Viola pulse; route an LFO to it in the Mod matrix for a moving shimmer.
- **Tone** is a low-pass on the output, from dark to bright. **Body** adds two fixed resonance peaks for a string-section colour. The original machine ignored velocity: **Vel bright** lets harder notes open Tone, and is off by default.
- **Ensemble** is the chorus's depth and mix: at 0 you hear the raw, static machine. **Speed** scales its two rates (a slow 0.6 Hz swirl and a fast 6.5 Hz shimmer at 1×), and **Width** sets how far apart its three taps sit in stereo.
- The registers hold steady while the key is down, so the part's envelope shapes each note: a slow **Attack** and a long **Release** give the classic swell, as Slow Swell does.

> **TIP:** The Cello register sounds an octave below the key. For a bass, use it alone and transpose the part up 12, as Cello Bass does: it plays in Mono with a short glide.

### Velvet knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Violin | 0% – 100%<br>(80%) | The bright 8′ saw register |
| Viola | 0% – 100%<br>(40%) | The nasal 8′ pulse register |
| Cello | 0% – 100%<br>(50%) | The dark 16′ register, an octave down |
| Tone | 500Hz – 16000Hz<br>(7000Hz) | The output low-pass: dark to bright |
| Body | 0% – 100%<br>(30%) | Two fixed formant peaks, for a string-section colour |
| Ensemble | 0% – 100%<br>(70%) | The chorus's depth and mix: 0 is the raw, static machine |
| Speed | 0.25× – 4.00×<br>(1.00×) | Scales both chorus rates (0.6 Hz and 6.5 Hz at 1) |
| Width | 0% – 100%<br>(80%) | How far apart the chorus taps sit in stereo |
| Vel bright | 0% – 100%<br>(0%) | Velocity to brightness: harder notes open Tone (the original had no velocity) |
| Viola PW | 10% – 50%<br>(35%) | The Viola pulse's width: route an LFO here for a PWM shimmer |

<a id="engine-wavetable"></a>

### Scan

A wavetable synth. Two oscillators read from six built-in tables of 32 waves, and Position chooses the wave, so moving it changes the timbre while a note plays. A resonant 24 dB filter follows. Pads, evolving keys, vocal basses, digital bells and leads. The tables are band-limited on every key, so high notes stay clean.

![](manual/media/engine-wavetable.png)

- **Bank** chooses the table: Classic, Pulse, Sync, Formant, Harmonic or Fold. **Position** is where in the table you are, and so which wave you hear. It moves only when something moves it: route an envelope, an LFO or Velocity to it in the Mod matrix.
- **Scan** sets how Position moves through the table: Smooth blends neighbouring waves, Step jumps from wave to wave (at the end of a cycle, so it never clicks).
- **Osc 2** is the balance from oscillator 1 alone to oscillator 2 alone. **Detune** tunes oscillator 2 up to 50 cents above the first, **Offset** makes it read the table a little away from Position, and **Bank 2** gives it its own table (or the Same). **Sub** adds a sine an octave below.
- **Cutoff** and **Reso** set the 24 dB low-pass, for a note at C4. **Keytrack** at 100% moves the cutoff an octave for every octave you play; **Vel cutoff** lets harder notes open the filter by up to 3 octaves.

> **TIP:** Scan Pad routes a slow Env 1 to **Position** on the Classic bank: each chord turns from a sine toward a saw as you hold it.

### Scan knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Bank | Classic – Fold<br>(Classic) | Which table of 32 waves to scan |
| Position | 0% – 100%<br>(0%) | Where in the table: the wave's shape. Route an envelope or LFO here to sweep it |
| Scan | Smooth – Step<br>(Smooth) | Smooth blends between waves; Step jumps from wave to wave |
| Osc 2 | 0% – 100%<br>(0%) | The balance from oscillator 1 alone to oscillator 2 alone |
| Detune | 0.00ct – 50.0ct<br>(7.00ct) | Oscillator 2's tuning above oscillator 1 |
| Offset | -0.50 – 0.50<br>(0.00) | Oscillator 2 reads the table this far from Position |
| Sub | 0% – 100%<br>(0%) | A sine an octave below |
| Cutoff | 20.0Hz – 20000Hz<br>(12000Hz) | The filter's cutoff, at C4 |
| Reso | 0% – 100%<br>(10%) | The filter's resonance |
| Keytrack | 0% – 100%<br>(50%) | How much the cutoff follows the note: 100% is an octave per octave, from C4 |
| Vel cutoff | 0% – 100%<br>(30%) | Velocity to cutoff: harder notes open the filter, up to 3 octaves |
| Bank 2 | Same – Fold<br>(Same) | Oscillator 2's own table, or the Same as oscillator 1 |

<a id="engine-pd"></a>

### Kink

Phase distortion, the digital sound of the mid-1980s. A cosine read with a bent phase turns into a saw, a square, a pulse, or a resonant peak that sweeps like a filter, with no filter at all. Two lines, each with its own wave and an envelope that opens and closes the bend. Basses, brass, hollow keys and metallic bells.

![](manual/media/engine-pd.png)

- **Wave 1** and **Wave 2** choose each line's wave: Saw, Square, Pulse, Double, Saw-pulse, or Reso 1 to Reso 3, where a resonant peak climbs as the wave bends. **Wave 1b** and **Wave 2b** add a second wave the line plays on every other cycle (None is off): a sub-octave colour.
- **DCW 1** and **DCW 2** set how far each line bends: a pure sine at 0, the full shape at 100%. DCW is Kink's filter cutoff.
- The DCW envelope moves both lines' bend over the note: **DCW attack**, **DCW decay**, **DCW sustain** and **DCW release**. **DCW key** bends high notes less, so they stay sweet; **Vel DCW** bends harder notes further, so they are brighter.
- **Lines** goes from line 1 alone (0) through both (50%) to line 2 alone (100%). **Interval 2** puts line 2 at −1 oct, 0, +5th, +1 oct or +1 oct 5th; **Detune** fine-tunes it for thickness and beating. **Ring** blends the lines toward line 1 × line 2: metallic.

> **TIP:** Reso Sweep is a filter sweep with no filter: Reso 2 with a 1.5 s **DCW attack**, so the peak climbs slowly over every chord.

### Kink knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave 1 | Saw – Reso 3<br>(Saw) | Line 1's waveform |
| Wave 1b | None – Reso 3<br>(None) | A second wave line 1 plays on every other cycle: a sub-octave colour |
| DCW 1 | 0% – 100%<br>(60%) | How far line 1's wave is bent: a sine at 0, the full shape at 100% |
| Wave 2 | Saw – Reso 3<br>(Square) | Line 2's waveform |
| Wave 2b | None – Reso 3<br>(None) | Line 2's alternate wave, on every other cycle |
| DCW 2 | 0% – 100%<br>(40%) | How far line 2's wave is bent |
| Lines | 0% – 100%<br>(0%) | Line 1 alone (0), both (50%), line 2 alone (100%) |
| Interval 2 | -1 oct – +1 oct 5th<br>(0) | Line 2 an octave down, at the note, a fifth up, an octave up, or an octave and a fifth up |
| Detune | -50.0ct – 50.0ct<br>(0.00ct) | Line 2's fine tuning: thickness and beating |
| Ring | 0% – 100%<br>(0%) | Blends the lines toward line 1 × line 2: metallic |
| DCW attack | 1ms – 5.00s<br>(1ms) | How fast the bend opens at note start |
| DCW decay | 10ms – 10.0s<br>(500ms) | How fast the bend falls to the sustain |
| DCW sustain | 0% – 100%<br>(40%) | The bend held while the key is down |
| DCW release | 10ms – 5.00s<br>(300ms) | How fast the bend closes after key-up |
| DCW key | 0% – 100%<br>(30%) | High notes get less bend, so they stay sweet |
| Vel DCW | 0% – 100%<br>(50%) | Velocity to DCW: harder notes bend further, brighter |

<a id="engine-vector"></a>

### Compass

Vector synthesis: four waves sit at the points of a compass, and a position between them sets the blend. The position can travel a path while the note holds, so one held chord slowly turns from one sound into another. Evolving pads, talking vowels, sweeping basses and rhythmic shimmers.

![](manual/media/engine-vector.png)

- **North**, **East**, **South** and **West** each choose a wave: Sine, Triangle, Saw, Square, Pulse, Organ, Reed, Vowel A, Vowel E, Vowel O, Bright, Noise, or Off. East and West play **Interval** semitones from the note; **Detune** pulls North from South and East from West, for beating and width.
- **X** (West to East) and **Y** (South to North) set the position. At a corner you hear that wave alone; in the middle, all four at once. Unlike waves sound a little quieter in the middle.
- **Path** is the shape the position travels during the note: Hold (it stays put), Circle, Eight, Diamond, N to S, W to E or Wander (a random road that never repeats). **Path time** is one trip, **Size** how far it reaches from X and Y, and **Phase** where along it each note starts.
- **Loop** says what happens at the end of a trip: stop (Once), start again (Loop) or come back (Bounce); Wander ignores it. **Cutoff** and **Reso** set a low-pass after the blend, and **Vel cutoff** lets harder notes open it by up to 3 octaves.

> **TIP:** Path time is in seconds. To follow the tempo instead, route a synced Global LFO to **X** or **Y** in the Mod matrix.

### Compass knobs

| Knob | Range (default) | What it does |
|---|---|---|
| North | Off – Noise<br>(Saw) | The wave at the top corner |
| East | Off – Noise<br>(Vowel A) | The wave at the right corner (plays at Interval) |
| South | Off – Noise<br>(Organ) | The wave at the bottom corner |
| West | Off – Noise<br>(Bright) | The wave at the left corner (plays at Interval) |
| Interval | -24st – 24st<br>(12st) | East and West play this many semitones from the note |
| Detune | 0.00ct – 25.0ct<br>(5.00ct) | Pulls North from South and East from West: beating and width |
| X | -1.00 – 1.00<br>(0.00) | The position, West to East. Route an LFO or envelope here to move it |
| Y | -1.00 – 1.00<br>(0.00) | The position, South to North |
| Path | Hold – Wander<br>(Hold) | The shape the position travels during the note |
| Path time | 50ms – 30.0s<br>(4.00s) | How long one trip along the path takes |
| Size | 0% – 100%<br>(100%) | How far the path reaches from X and Y |
| Loop | Once – Bounce<br>(Loop) | At the path's end: stop (Once), start again (Loop) or come back (Bounce). Wander never repeats |
| Cutoff | 50.0Hz – 20000Hz<br>(10000Hz) | The low-pass filter's cutoff |
| Reso | 0% – 100%<br>(10%) | The low-pass filter's resonance |
| Vel cutoff | 0% – 100%<br>(30%) | Velocity to cutoff: harder notes open the filter, up to 3 octaves |
| Phase | 0% – 100%<br>(0%) | Where along the path each note starts: offset two layers on the same path |

<a id="engine-piano"></a>

### Hammer

An acoustic piano, grand or upright, built from its physics: stiff strings in ones, twos and threes, a felt hammer that brightens as you play harder, dampers, a soundboard knock and a halo of open strings that answer, louder with the sustain pedal down. Ballads, pop and rock, honky-tonk and quiet felt piano. It is the light piano, for big layers and many parts; **Ivory** ([page 114](#engine-ivory)) is the full physical model.

![](manual/media/engine-piano.png)

- **Piano** chooses a Grand or an Upright (stiffer strings, shorter notes, a smaller body). **Hardness** is the hammer's felt, from soft and round to hard and bright; **Vel bright** is how much harder playing brightens the tone.
- **Stiffness** pulls the overtones sharp: 0 is perfectly harmonic, 2 is clangy. **Unison** detunes a note's two or three strings, from a gentle beat to honky-tonk. **Stretch** is a tuner's stretch: low notes a little flat, high notes sharp.
- **Decay** scales how long notes ring while held: fast at first, then slow, as on a real piano. **Damper** is how fast a note stops after key-up (or pedal-up); the top notes have no dampers and ring on.
- **Soundboard** is the woody knock and body at each note's start. **Resonance** is the open strings answering the note, louder with the sustain pedal down. **Tone** is the lid, from dark to open.

> **TIP:** Hold the soft pedal (CC 67) for a quieter, rounder note: the hammer strikes one string fewer, and softer. A key struck again while it still rings adds to the ring instead of cutting it.

### Hammer knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Piano | Grand – Upright<br>(Grand) | A grand, or an upright: stiffer strings, shorter notes, a smaller body |
| Hardness | 0% – 100%<br>(50%) | The hammer's felt: soft and round to hard and bright |
| Vel bright | 0% – 100%<br>(70%) | How much harder playing brightens the tone |
| Stiffness | 0.00x – 2.00x<br>(1.00x) | The strings' stiffness: 0 is perfectly harmonic, 2 is clangy |
| Unison | 0.00ct – 20.0ct<br>(1.00ct) | Detune between a note's strings: gentle beating up to honky-tonk |
| Decay | 0.30x – 3.00x<br>(1.00x) | How long notes ring while held |
| Damper | 20ms – 1.00s<br>(80ms) | How fast the damper stops a note after key-up (notes above E6 have none) |
| Soundboard | 0% – 100%<br>(50%) | The woody knock and body at each note's start |
| Resonance | 0% – 100%<br>(30%) | The open strings answering the note; louder with the sustain pedal down |
| Stretch | 0% – 100%<br>(50%) | A tuner's stretch: low notes a little flat, high notes sharp |
| Tone | 1000Hz – 16000Hz<br>(9000Hz) | The lid: dark to open |

<a id="engine-clav"></a>

### Snap

A struck-string keyboard with pickups: the bright, percussive keyboard of funk. A metal tangent strikes the string, pickups read it, and at key-up a yarn damper stops it with a dull thump that is part of the groove. Funk rhythm parts, muted plucks, clipped basslines and wah riffs.

![](manual/media/engine-clav.png)

- **Pickup** chooses what you hear: Upper (bright), Lower (round), Both (full) or Thin (the two out of phase: hollow, with less low end). **Tone** is the four tone switches, from dark (Soft) through Medium and Treble to cutting (Bright).
- **Hardness** is how sharp the strike is; harder notes are sharper still. **Sustain** is how long a held note rings with Mute at 0. **Mute** lowers a felt strip onto the strings, from a ringing note to a short, dead pluck.
- At key-up, **Damp** sets how fast the yarn stops the string, and **Thump** how loud its dull knock is. Play short, choppy notes and the thump becomes part of the rhythm.
- **Drive** is amp grit: a small amp pushed a little, or a lot. **Wah** is the wah pedal, from heel (350 Hz) to toe (2.45 kHz), and **Wah amt** is how much of it you hear: at 0 it is off.

> **TIP:** Auto Wah Clav routes Env 1 to **Wah** for an auto-wah that opens on every note, and the Wheel to Wah as the pedal.

### Snap knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Pickup | Upper – Thin<br>(Upper) | Which pickup you hear: bright (Upper), round (Lower), full (Both) or hollow (Thin, out of phase) |
| Tone | Soft – Bright<br>(Treble) | The tone switches, from dark (Soft) to cutting (Bright) |
| Mute | 0% – 100%<br>(0%) | The felt strip: from a ringing string to a short, dead pluck |
| Sustain | 300ms – 8.00s<br>(2.50s) | How long a held note rings with Mute at 0: the time it takes to fall 60 dB |
| Hardness | 0% – 100%<br>(60%) | How sharp the tangent's strike is; harder notes (velocity) are sharper still |
| Thump | 0% – 100%<br>(50%) | The dull knock when a key is let go |
| Damp | 10ms – 300ms<br>(40ms) | How fast the yarn stops a released note |
| Drive | 0% – 100%<br>(20%) | Amp grit: a small amp pushed a little, or a lot |
| Wah | 0% – 100%<br>(50%) | The wah pedal, heel (350 Hz) to toe (2.45 kHz). Route the wheel or an envelope here |
| Wah amt | 0% – 100%<br>(0%) | How much wah: 0 is off |

<a id="engine-harpsi"></a>

### Quill

A harpsichord. Each key plucks up to three strings, their jacks one after another, so every note has the instrument's crisp, layered attack, and every key-up gives the small tock of the jack falling back. Baroque continuo and counterpoint, and the bright harpsichord of 1960s pop records.

![](manual/media/engine-harpsi.png)

- **Registers** chooses which strings each key plucks: 8', 8' + 8', 4', 8' + 4' or 8' + 8' + 4'. The 4' sounds an octave up; **4' level** sets it against the 8's. **Spread** detunes the choirs, from in tune to a wide shimmer; **Stagger** is the gap between their plucks.
- **Quill** is the plectrum: soft leather (dark) to hard quill (bright). **Pluck noise** is its scratch as it passes the string. **Lute** moves the pluck toward the end of the string, thin and nasal; **Buff** puts felt on the strings, duller and shorter, like pizzicato.
- **Sustain** is how long a held note rings at middle C (half as long two octaves up), and **Bright decay** how fast the high harmonics fade against the fundamental. **Damper** is how fast key-up silences the strings, **Jack thump** the tock it makes, and **Soundboard** the wooden case ringing.
- A real harpsichord has no dynamics, so the Quill presets set the part's **Velocity** to **Flat**. **Touch** lets velocity brighten the pluck, if you want it.

> **TIP:** For the pop-record sound, try Sixties Pop: 8' + 4' with a hard quill, the choirs 6 cents apart and a little chorus.

### Quill knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Registers | 8' – 8' + 8' + 4'<br>(8' + 8') | Which strings each key plucks: one or two 8' choirs, the 4' an octave up, or all three |
| 4' level | 0% – 100%<br>(60%) | How loud the octave string is against the 8' strings |
| Spread | 0.00ct – 10.0ct<br>(2.50ct) | Detune between the choirs: from dead in tune to a wide shimmer |
| Quill | 0% – 100%<br>(60%) | The plectrum: soft leather (dark) to hard quill (bright) |
| Pluck noise | 0% – 100%<br>(30%) | The scratch of the quill passing the string |
| Lute | 0% – 100%<br>(0%) | Moves the pluck toward the end of the string: thin and nasal |
| Buff | 0% – 100%<br>(0%) | Felt on the strings: duller and shorter, like pizzicato |
| Sustain | 500ms – 30.0s<br>(8.00s) | How long a held note rings at middle C (half as long two octaves up) |
| Bright decay | 0% – 100%<br>(35%) | How fast the high harmonics fade against the fundamental |
| Damper | 20ms – 500ms<br>(80ms) | How fast key-up silences the strings |
| Jack thump | 0% – 100%<br>(40%) | The "tock" of the jack falling back on key-up |
| Stagger | 0.00ms – 12.0ms<br>(3.00ms) | The gap between the registers' plucks |
| Soundboard | 0% – 100%<br>(50%) | The wooden case and soundboard resonance |
| Touch | 0% – 100%<br>(0%) | How much velocity brightens the pluck (a real harpsichord: none) |

<a id="engine-vibes"></a>

### Vibe

Struck metal bars: a vibraphone and a glockenspiel. The vibraphone's bars ring long over tube resonators, and a motor turning in the tubes gives the slow, pulsing tremolo of the jazz ballad. The glockenspiel's steel bars are bright and bell-like. Ballads, bebop lines, music boxes and sparkle on top of a mix.

![](manual/media/engine-vibes.png)

- **Bar** chooses Vibes (tuned aluminium with tubes) or Glock (a bright steel bar, with no tube). **Mallet** goes from soft yarn (round) to hard plastic (bright), and **Vel mallet** makes harder hits brighter, not just louder. **Click** is the mallet's contact sound.
- **Strike** is where the bar is hit: the edge is full, the centre hollow, with fewer overtones. **Overtones** sets the upper partials against the fundamental. **Ring** is how long a held note rings at middle C, half as long two octaves up.
- **Tube** is the resonator under each Vibes bar: a warmer, longer fundamental (it does nothing on Glock). **Motor** is the tremolo's speed and **Depth** how deep it goes. Each note has its own motor, and **Spread** makes their speeds differ, so chords shimmer. At 0 the motor spins down smoothly.
- **Damper** is how fast key-up stops the bar. Hold the sustain pedal and the bars ring on, as on the real instrument.

> **TIP:** The Glockenspiel and Celesta Box presets set the part's **Transpose** to +12: glockenspiel parts sound an octave above where they are written.

### Vibe knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Bar | Vibes – Glock<br>(Vibes) | Which bar: tuned aluminium with tubes (Vibes), or a bright steel bell bar (Glock) |
| Mallet | 0% – 100%<br>(40%) | Soft yarn (round) to hard plastic (bright) |
| Vel mallet | 0% – 100%<br>(50%) | Harder hits get brighter, not just louder |
| Strike | 0.00 – 1.00<br>(0.20) | Where the bar is hit: the edge (full) to the centre (hollow, fewer overtones) |
| Click | 0% – 100%<br>(20%) | The mallet's contact sound |
| Overtones | 0% – 100%<br>(50%) | The upper partials against the fundamental |
| Ring | 300ms – 20.0s<br>(6.00s) | How long a held note rings at middle C (half as long two octaves up) |
| Tube | 0% – 100%<br>(60%) | The resonator tube under each Vibes bar: a warmer, longer fundamental |
| Motor | 0.00Hz – 10.0Hz<br>(0.00Hz) | Tremolo speed; 0 spins the motor down to a stop |
| Depth | 0% – 100%<br>(50%) | How deep the motor's tremolo is |
| Spread | 0% – 100%<br>(30%) | How much each note's motor speed differs from the others |
| Damper | 30ms – 2.00s<br>(150ms) | How fast key-up stops the bar (the sustain pedal holds it) |

<a id="engine-wind"></a>

### Breath

Blown instruments: a flute, a clarinet and a pan pipe, modelled as pipes you blow into. A note has to be blown into life: too little breath gives only air, the tone builds up with a chiff from the tongue, and pushing harder makes it crack up to the next register. Solo lines, breathy wooden flutes and airy pads.

![](manual/media/engine-wind.png)

- **Model** chooses the Flute, the Clarinet or the Pan pipe, from the next note on. **Breath** is how hard you blow: too little gives only air, a lot gets loud and bright. **Blow-in** and **Blow-off** are how fast the breath rises when a note starts and stops after key-up.
- **Air** is the breath noise in the tone, and **Tongue** the chiff at the start of each note (harder notes chiff more). **Lip** goes from focused to breathy (on the clarinet, a soft to a stiff reed). **Bore** is the pipe's end: dark and soft to bright and open.
- **Overblow** pushes toward the upper register until the note jumps: the octave on the flute, the twelfth on the clarinet and the pan pipe. On the way the pitch sags a little flat, as on a real pipe.
- Breath has no vibrato of its own: play it through the Mod matrix. Route Pressure to **Breath** and the Wheel to **Overblow** to play it like a wind controller, and an LFO to Breath for a breath vibrato, as Concert Flute does.

> **TIP:** Play legato: with the part's **Mode** on **Legato**, a slurred note changes fingers without being tongued again. The flute and clarinet presets do, and glide 30 ms on slurs only (**Glide on**: **Legato**).

### Breath knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Model | Flute – Pan pipe<br>(Flute) | Which instrument is blown (from the next note) |
| Breath | 0% – 100%<br>(60%) | How hard you blow: too little only gives air, a lot gets loud and bright. Route pressure here |
| Blow-in | 5ms – 1.00s<br>(40ms) | How fast the breath rises when a note starts |
| Blow-off | 10ms – 1.00s<br>(80ms) | How fast the breath stops after key-up |
| Air | 0% – 100%<br>(20%) | Breath noise in the tone |
| Tongue | 0% – 100%<br>(30%) | The chiff at the start of each note; harder notes chiff more |
| Lip | 0% – 100%<br>(50%) | Flute and pan pipe: focused to breathy. Clarinet: soft reed to stiff reed |
| Overblow | 0% – 100%<br>(0%) | Pushes toward the upper register, until the note jumps. Route the wheel here |
| Bore | 0% – 100%<br>(50%) | The pipe's end: dark and soft to bright and open |

<a id="engine-bowed"></a>

### Bow

A bowed string, from violin to double bass. The bow grips and slips on a modelled string, so a note starts rough until the stroke locks in, and when you let go the string rings on once the bow lifts. Solo violin and cello lines, short bass strokes and small string sections.

![](manual/media/engine-bowed.png)

- **Body** chooses the wooden body: Violin, Viola, Cello or Bass (the pitch still follows the key). **Body amount** is how much of it you hear, and **Sympathy** lets the body's four open strings ring along with the notes they share.
- **Pressure** is how hard the bow presses: airy and soft to gritty and scratchy. **Position** is where it plays: near the bridge is glassy, over the fingerboard soft. **Speed** is how fast it moves, louder and brighter. **Rosin** adds the grain of the bow hair.
- **Bow-in** is how fast the bow gets up to speed when a note starts, and **Bite** how much a hard key-press accents it. **Lift** is how fast the bow leaves the string after key-up, and **Ring** how long the string rings on afterwards. **Brightness** goes from dull gut to bright steel.
- Expression comes from the Mod matrix: route the Wheel to **Speed** for swells, Pressure to **Pressure** to dig in, and LFO 1 to Pitch for vibrato. The solo presets already have the vibrato.

> **TIP:** Keep the part's **Release** longer than Lift plus Ring, as the presets do: the string's own ring then ends each note. For a plucked-sounding bass, try Pizz Bass: the shortest Bow-in and Lift, and Bite at full.

### Bow knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Body | Violin – Bass<br>(Violin) | The size of the wooden body (the pitch still follows the key) |
| Pressure | 0% – 100%<br>(50%) | How hard the bow presses: airy and soft to gritty and scratchy. Route pressure here |
| Position | 0.02 – 0.30<br>(0.12) | Where the bow is: near the bridge (glassy) to over the fingerboard (soft) |
| Speed | 0% – 100%<br>(60%) | How fast the bow moves: louder and brighter. Route the wheel here for swells |
| Bow-in | 10ms – 2.00s<br>(80ms) | How fast the bow gets up to speed when a note starts |
| Lift | 10ms – 2.00s<br>(150ms) | How fast the bow slows and leaves the string after key-up |
| Ring | 100ms – 10.0s<br>(1.50s) | How long the string rings once the bow has lifted |
| Brightness | 0% – 100%<br>(50%) | The string's loss: dull gut to bright steel |
| Body amount | 0% – 100%<br>(70%) | How much of the wooden body you hear |
| Rosin | 0% – 100%<br>(20%) | The grainy noise of the bow hair |
| Bite | 0% – 100%<br>(30%) | How much a hard key-press accents the start of the stroke |
| Sympathy | 0% – 100%<br>(20%) | The body's open strings ringing along with the notes they share |

<a id="engine-west"></a>

### Fold

West-coast synthesis: a modulator bends, pulses and folds a carrier, a wavefolder turns a sine bright and buzzy, and a low-pass gate pings with each hit and closes softly, its tail slowing as it falls. Let it ping for percussion that gets brighter the harder you play; hold it open for folded basses, growling leads and drones.

![](manual/media/engine-west.png)

- The modulator: **Mod ratio** sets its pitch as a multiple of the note, from 0.25 to 7. **Mod fine** detunes it for slow beating and drift, and **Mod shape** is Sine, Triangle, Saw or Square. **FM** bends the carrier's phase, for bells and clangs; **AM** pulses its level.
- The folder: **Shape** takes the carrier from a sine to a triangle, and **Fold** folds the wave over on itself, from pure to bright and buzzy. **Symmetry** tilts the folds to add even harmonics. **Mod to fold** lets the modulator move the fold: a growling, shifting timbre.
- The low-pass gate opens a filter and the level together. **LPG mode** chooses whether it closes the tone (Filter), the level (Gate) or Both. **Resonance** adds a little emphasis at its cutoff.
- **Ping** chooses how a note plays the gate. Ping strikes it and lets it close over **Decay**, however long you hold the key, and the note ends on its own. Hold keeps it open while the key is down.
- **Strike** is how far a note opens the gate; **Vel to strike** makes harder hits open it further, so they come out louder and brighter.

> **TIP:** Route LFO 1 to **Fold** in the matrix and turn up **Mod to fold**, as Growl Lead does: in Legato with a little glide, every held note churns and sweeps.

### Fold knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Mod ratio | 0.25 – 7<br>(1) | The modulator's pitch as a multiple of the note |
| Mod fine | -100ct – 100ct<br>(0.00ct) | Detunes the modulator: slow beating and drift |
| Mod shape | Sine – Square<br>(Sine) | The modulator's wave |
| FM | 0% – 100%<br>(20%) | How much the modulator bends the carrier's phase: bells and clangs |
| AM | 0% – 100%<br>(0%) | How much the modulator pulses the carrier's level |
| Shape | 0% – 100%<br>(0%) | The carrier: sine to triangle |
| Fold | 0% – 100%<br>(30%) | How many times the wave folds over: from pure to bright and buzzy |
| Symmetry | -1.00 – 1.00<br>(0.00) | Tilts the folds: adds even harmonics |
| Mod to fold | 0% – 100%<br>(0%) | The modulator moves the fold: a growling, shifting timbre |
| LPG mode | Both – Gate<br>(Both) | Does the gate close the tone, the level, or both |
| Decay | 50ms – 5.00s<br>(600ms) | How long the gate takes to close |
| Ping | Ping – Hold<br>(Ping) | Strike and close at once, or stay open while the key is held |
| Strike | 0% – 100%<br>(80%) | How far a note opens the gate |
| Vel to strike | 0% – 100%<br>(60%) | Harder hits open the gate further: louder and brighter |
| Resonance | 0% – 100%<br>(0%) | A little emphasis at the gate's cutoff |

<a id="engine-sync"></a>

### Rip

Hard sync: a slave oscillator is restarted by a master on every cycle, so the pitch stays on the note while a bright, vocal peak tears down the harmonics as the slave's own sweep falls. Screaming leads, biting basses and brassy stabs, and with ring modulation, metallic bells.

![](manual/media/engine-sync.png)

- **Wave** is the slave, the oscillator you hear: Saw, Pulse (its **Width** sets the pulse's width) or Triangle. **Sync** is how far it sits above the master, in semitones: the higher, the further up the harmonics the peak sits. Every restart is band-limited, so high notes stay clean.
- The sweep pushes Sync further at the start of each note: by **Sweep** semitones (up, or down if negative), rising over **Sweep attack** and falling back over **Sweep decay**. **Vel to sweep** makes harder notes rip further. A legato note keeps the sweep where it is.
- **Master** mixes in the master oscillator for body, its wave chosen by **Master wave** (Saw or Pulse). **Ring** mixes in master × slave: metallic and bell-like. **Sub** adds a square an octave below for bass weight.
- **Tone** is a low-pass that rounds off the top and follows the key a little; **Resonance** adds emphasis at its cutoff. **Drive** saturates: fatter and louder, then gritty.

> **TIP:** Rip has no filter envelope of its own: route Env 1 to **Tone** in the matrix and every note opens and closes as well as rips.

### Rip knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave | Saw – Triangle<br>(Saw) | The slave's wave: the one you hear |
| Width | 0.05 – 0.95<br>(0.50) | The pulse's width |
| Sync | 0.00st – 48.0st<br>(12.0st) | How far the slave sits above the master: where the peak sits in the harmonics |
| Sweep | -48.0st – 48.0st<br>(24.0st) | How far the envelope pushes Sync at the start of a note |
| Sweep attack | 1ms – 2.00s<br>(1ms) | How long the sweep takes to rise |
| Sweep decay | 10ms – 5.00s<br>(400ms) | How long it takes to fall back to Sync |
| Vel to sweep | 0% – 100%<br>(30%) | Harder notes sweep further |
| Master wave | Saw – Pulse<br>(Saw) | The master's wave, for Master and Ring |
| Master | 0% – 100%<br>(0%) | How much of the master oscillator you hear |
| Ring | 0% – 100%<br>(0%) | Master × slave: metallic, bell-like |
| Sub | 0% – 100%<br>(0%) | A square an octave below, for bass weight |
| Tone | 200Hz – 20000Hz<br>(8000Hz) | A low-pass that rounds off the top |
| Resonance | 0% – 100%<br>(10%) | Emphasis at the Tone cutoff |
| Drive | 0% – 100%<br>(0%) | Saturation: fatter and louder, then gritty |

<a id="engine-granular"></a>

### Grain

Granular synthesis: each note is a cloud of up to 24 tiny grains read from one of eight built-in sounds that change along their length. The note's pitch holds wherever the grains read. Shimmering pads, drifting choirs, glittering bell dust, breathy textures and, in Synchronous mode, a buzzy singing voice.

![](manual/media/engine-granular.png)

- **Source** picks the sound: Morph (a sine that turns into a saw), Choir, Bells, Strings, Glass, Organ, Air or Pulse. **Position** is where in it the grains start, so it picks the timbre. **Scan** walks Position along while the note is held, and wraps at the end.
- **Size** is how long each grain lasts and **Density** how many start a second. **Window** is each grain's shape: Smooth, Gauss, Flat, Perc (a fast attack) or Swell (a fast release).
- To loosen the cloud, **Scatter** randomises the time between grains, **Spray** their position and **Jitter** their pitch. **Octaves** is the chance a grain plays an octave up or down, **Reverse** the chance it plays backwards. **Spread** pans each grain at random, from mono to wide.
- **Mode**: Cloud starts grains at Density. Synchronous starts one on every cycle of the note, so the source becomes a formant over the note, and **Formant** moves it up or down while the pitch stays. Short grains make it smoother.

> **TIP:** Route a slow LFO to **Position** in the matrix, as Choir Drift does: the choir's vowels drift while the chord holds.

### Grain knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Source | Morph – Pulse<br>(Morph) | Which built-in sound the grains are read from |
| Position | 0% – 100%<br>(30%) | Where in the source the grains start: picks the timbre |
| Scan | -1.00/s – 1.00/s<br>(0.00/s) | Moves Position while the note is held, in source lengths a second; it wraps |
| Size | 5ms – 500ms<br>(80ms) | How long each grain lasts |
| Density | 1.00Hz – 200Hz<br>(30.0Hz) | Grains started a second (Cloud) |
| Scatter | 0% – 100%<br>(20%) | Random timing between grains: even to irregular |
| Spray | 0% – 100%<br>(10%) | A random position for each grain, up to half the source |
| Jitter | 0.00ct – 100ct<br>(0.00ct) | A random pitch for each grain |
| Octaves | 0% – 100%<br>(0%) | The chance that a grain plays an octave up or down |
| Window | Smooth – Swell<br>(Smooth) | The grain's shape: Hann, Gaussian, flat-top, fast attack or fast release |
| Reverse | 0% – 100%<br>(0%) | The chance that a grain plays backwards |
| Spread | 0% – 100%<br>(50%) | A random pan for each grain: mono to wide |
| Mode | Cloud – Synchronous<br>(Cloud) | Cloud: grains at Density. Synchronous: a grain every cycle of the note, the source as a formant |
| Formant | -24.0st – 24.0st<br>(0.00st) | Synchronous: shifts the grains' content, so the formant moves while the pitch stays |

<a id="engine-chip"></a>

### Pixel

An 8-bit sound chip: thin and hollow pulse leads, the stepped triangle bass, a saw, and noise for drums. Ring and sync for clangy tones, chords played as fast arpeggios, laser and coin sweeps, and a crusher for grit. The grit is chosen: with the crusher off even high notes stay clean and in tune.

![](manual/media/engine-chip.png)

- **Wave** is Pulse, Triangle (the stepped 4-bit kind), Saw or Noise. **Duty** sets the pulse's width, from thin and nasal at 12.5 % to hollow at 50 %; Free hands it to **Width**, where an LFO gives pulse-width modulation. **Noise** is Long (a hiss) or Short (a metallic loop).
- **Ring** multiplies the wave by a second oscillator: bell-like and clangy. **Sync** locks the wave to the note and lets its own pitch tear the timbre. **Mod pitch** sets that second pitch, up to two octaves either side of the note.
- **Arp** plays a chord as a fast arpeggio on one key: Octave, Fifth, Major, Minor, Maj7, Min7, Sus4, Dim or Oct up-down. **Arp rate** is its steps a second.
- **Sweep** starts each note this many semitones away and slides it back over **Sweep time**: lasers, coins and drum drops. **Detune** adds a second copy a few cents up: fatter and chorused.
- The crusher: **Bits** from 16 (clean) down to 2, and **Rate**, a sample-and-hold that gets grittier as it falls (at the top it is off). It works before the part's amp envelope, so a release still fades smoothly.

> **TIP:** Noise Kit splits two Pixel parts at the closed hat's key: Long noise below for the kick, snare and clap, Short noise above for the hats and cymbal, each hit dropping into its pitch with **Sweep**.

### Pixel knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave | Pulse – Noise<br>(Pulse) | The main oscillator's wave |
| Duty | 12.5 % – Free<br>(25 %) | The pulse's width: thin and nasal to hollow, or Free for the Width knob |
| Noise | Long – Short<br>(Long) | Hiss, or a short metallic loop |
| Ring | Off – On<br>(Off) | Multiplies the wave by the mod oscillator: bell-like and clangy |
| Sync | Off – On<br>(Off) | Locks the wave to the note and lets Mod pitch tear its timbre |
| Mod pitch | -24.0st – 24.0st<br>(7.00st) | The mod oscillator's pitch (Ring) or the synced wave's pitch (Sync) |
| Arp | Off – Oct up-down<br>(Off) | Plays a chord as a fast arpeggio on one note |
| Arp rate | 5.00Hz – 60.0Hz<br>(50.0Hz) | Arpeggio steps a second |
| Sweep | -48.0st – 48.0st<br>(0.00st) | A pitch offset at note start that slides back to the note |
| Sweep time | 5ms – 2.00s<br>(150ms) | How long the sweep takes |
| Detune | 0.00ct – 50.0ct<br>(0.00ct) | Adds a second copy this many cents up: fatter, chorused |
| Bits | 2 – 16<br>(8) | Output resolution: 16 is clean, 4 is crunchy |
| Rate | 1000Hz – 48000Hz<br>(48000Hz) | Sample-and-hold rate: lower is grittier; the top is off |
| Width | 0.05 – 0.95<br>(0.50) | The pulse's width when Duty is Free: route an LFO here for PWM |

<a id="engine-speech"></a>

### Lexi

A talking chip in the spirit of the late-1970s learning toys. Each note speaks a word at the pitch you play, through a buzzy filter at a low sample rate, so a melody sings words: robotic and gritty, the sounds stepping every 25 ms. Fourteen words, from Ah and Hello to Synth.

![](manual/media/engine-speech.png)

- **Word** is the word a note speaks: Ah, Ooh, One, Two, Three, Four, Hello, Yes, No, Morph, Go, Stop, Yeah or Synth. **Mode**: Fixed always says Word; Cycle says the next of **Count** words from Word on each note, starting again after a 2 s pause; Key gives each key of the octave its own word.
- **Speed** speaks faster or slower without changing the pitch. **Start** is where in the word it begins: route an LFO here to scrub it. **End** is what happens when the word is over: Hold its last sound, go to Silence, or Loop.
- **Intonation** is the word's own rise and fall in pitch: at 0 it is a monotone on the note. **Source** is the buzz the voice is made from (Chirp, Pulse or Saw), and **Hiss** adds breath. **Size** scales the voice: below 1 is bigger and darker.
- **Rate** is the internal sample rate: 8 kHz is the classic toy, higher is cleaner. **Crunch** is the bits for the filter and the output: lower is rougher.

> **TIP:** Set **Mode** to Cycle, **Word** to One and **Count** to 4, as Count In does: four notes say one, two, three, four, each at its own pitch.

### Lexi knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Word | Ah – Synth<br>(Hello) | The word each note speaks |
| Mode | Fixed – Key<br>(Fixed) | One word, the next word on each note, or a word for each key |
| Count | 2 – 14<br>(4) | How many words Cycle steps through before it starts again |
| Speed | 0.25× – 4.00×<br>(1.00×) | How fast the word is spoken, without changing its pitch |
| Start | 0% – 100%<br>(0%) | Where in the word to start; route an LFO here to scrub it |
| End | Hold – Loop<br>(Hold) | When the word is over: hold its last sound, go quiet, or loop |
| Intonation | 0% – 100%<br>(50%) | The word's own pitch contour: 0 is a monotone on the note |
| Source | Chirp – Saw<br>(Chirp) | The buzz the voice is made from |
| Hiss | 0% – 100%<br>(10%) | Breath noise mixed into the voiced sounds |
| Size | 0.70× – 1.40×<br>(1.00×) | Scales every formant: below 1 is a bigger, darker voice |
| Rate | 4000Hz – 24000Hz<br>(8000Hz) | The internal sample rate: 8 kHz is the classic toy |
| Crunch | 4 – 16<br>(10) | Bits for the filter and the output: lower is rougher |

<a id="engine-theremin"></a>

### Ether

The two early electronic solo instruments, the theremin and the ondes: a pure, singing tone whose pitch lands like a hand. It scoops up into each note, lags and overshoots a leap, and grows a wide vibrato after a moment. Eerie leads, flying-saucer swoops and singing melodies, played through the ondes' speakers.

![](manual/media/engine-theremin.png)

- **Wave** is the tone: Theremin, or the ondes' Sine, Hollow, Bowed and Nasal stops. **Warmth** is tube-like saturation, from pure to thick; **Octave** adds the tone an octave up, and **Air** a breathy hiss. **Formant** and **Body** set a fixed resonance that doesn't follow the note.
- **Hand** is how the pitch lands: at 0 exactly, at 1 it lags, overshoots and settles. **Scoop** slides each note up from this many cents below. The part's Glide still sets how long a slide takes; Hand shapes how it lands.
- **Vibrato** is the vibrato's depth once it has grown in, and **Vib rate** its speed, which wanders a little, like a hand. **Vib delay** is how long it waits after a note starts; it then grows in over the same time.
- **Speaker** is what the tone plays through: Direct, Springs (dripping), Gong (it rings on at its own pitches) or Palm (twelve strings that ring along with what you play). **Speaker mix** is how much of it you hear. A pure Sine barely rings the Gong: use a richer stop.

> **TIP:** Route the mod wheel to **Vibrato**, as the Theremin preset does, to widen it as you play; route Pressure to the part's **Level**, as Nasal Ondes does, to swell each note by pressing harder.

### Ether knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave | Theremin – Nasal<br>(Theremin) | The tone: the theremin's, or one of the ondes' stops |
| Warmth | 0% – 100%<br>(30%) | Tube-like saturation, from pure to thick |
| Octave | 0% – 100%<br>(0%) | Adds the same tone an octave up |
| Air | 0% – 100%<br>(5%) | Breathy hiss on the tone |
| Formant | 300Hz – 3000Hz<br>(1000Hz) | Where the body's resonance sits; it doesn't follow the note |
| Body | 0% – 100%<br>(30%) | How strong the body's resonance is |
| Hand | 0% – 100%<br>(30%) | How the pitch lands: 0 is exact, 1 lags and overshoots, then settles |
| Scoop | 0.00ct – 200ct<br>(30.0ct) | Each note slides up into pitch from this far below |
| Vibrato | 0.00ct – 200ct<br>(35.0ct) | Vibrato depth once it has grown in. Route the wheel here |
| Vib rate | 3.00Hz – 9.00Hz<br>(6.00Hz) | Vibrato speed; it wanders a little, like a hand |
| Vib delay | 0ms – 2.00s<br>(400ms) | The vibrato waits this long after a note starts, then grows in over the same time |
| Speaker | Direct – Palm<br>(Direct) | The speaker the tone plays through: none, springs, a gong, or strings that ring along |
| Speaker mix | 0% – 100%<br>(30%) | How much of the speaker you hear |

<a id="engine-sitar"></a>

### Jawari

The sitar: a bright metal string whose curved bridge makes it buzz, the buzz blooming just after each pluck. Two high drone strings are struck with every note, and eleven sympathetic strings tuned to a raga ring behind the melody. Made for slides: bends and glides pull the ringing string without a new pluck.

![](manual/media/engine-sitar.png)

- **Jawari** is the bridge's buzz: 0 is a plain string, 1 a bright buzz that blooms after the pluck. **Pluck** is how bright the wire plectrum is (harder notes are brighter still), and **Position** where it strikes: near the bridge is thin and bright.
- **Sustain** is how long the main string rings, and **Damping** makes its high partials fade faster than the fundamental. **Mute** is how fast a released note stops; the sympathetic strings ring on. **Body** is the gourd: a warmer, rounder low end.
- The sympathetic strings (the taraf) are tuned to **Raga** on the tonic **Sa**: Bilawal, Yaman, Khamaj, Kafi, Asavari, Bhairavi, Bhairav, Todi, Purvi or Marwa. **Taraf** is how strongly they answer the notes you play, **Taraf decay** how long they ring. **Chikari** is the two high drone strings.
- For meend, the sitar's slides, bend the pitch or play legato with the part's Glide: the ringing string follows without a new pluck, and brightens a little as it is pulled up.

> **TIP:** The Sitar preset plays Yaman on C#, in Legato with a short Glide and a Bend range of 5: hold a note and play the next one to slide into it.

### Jawari knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Jawari | 0% – 100%<br>(60%) | The bridge's buzz: 0 is a plain string, 1 a bright buzz that blooms after the pluck |
| Pluck | 0% – 100%<br>(70%) | How bright the wire plectrum is; harder notes are brighter still |
| Position | 0.03 – 0.30<br>(0.08) | Where the string is struck: near the bridge (low) is thin and bright |
| Damping | 0% – 100%<br>(30%) | How much faster the high partials fade than the fundamental |
| Sustain | 500ms – 20.0s<br>(6.00s) | How long the main string rings: the time it takes to fall 60 dB |
| Mute | 50ms – 3.00s<br>(600ms) | How fast a released note is muted; the sympathetic strings ring on |
| Sa | C – B<br>(C#) | The tonic the sympathetic and drone strings are tuned to |
| Raga | Bilawal – Marwa<br>(Yaman) | The notes the sympathetic strings are tuned to |
| Taraf | 0% – 100%<br>(40%) | How strongly the sympathetic strings answer the notes you play |
| Taraf decay | 1.00s – 15.0s<br>(5.00s) | How long the sympathetic strings ring |
| Chikari | 0% – 100%<br>(15%) | The two high drone strings, struck with every note |
| Body | 0% – 100%<br>(40%) | The gourd's resonance: a warmer, rounder low end |

<a id="engine-reed"></a>

### Bellows

Free reeds: the accordion, the harmonica and the harmonium, from one reed model. Register switches pick which reeds sound, musette reeds beat against each other, and Pressure is the bellows. Musette melodies, tango comping, a bending blues harp, harmonium chords, and the accordion's left-hand bass and chord buttons.

![](manual/media/engine-reed.png)

- **Kind** is Accordion, Harmonica or Harmonium: its reeds and its chamber. **Register** picks which reeds sound, like an accordion's switches: Clarinet, Bassoon, Piccolo, Violin, Musette, Oboe, Organ, Tango, Accordion or Master. **Musette** is how fast the detuned reeds beat against each other, in Hz, the same on every key.
- **Pressure** is the bellows: louder, brighter and a little flatter. Route the mod wheel, velocity or your keyboard's pressure to it in the matrix. **Sag** is how much hard pressure pulls the pitch flat, up to 30 cents.
- **Bright** is the reed's edge, mellow to buzzy. **Speak** is how long a reed takes to start: it starts dark, small and a little flat. **Air** adds breath and valve noise, and **Chamber** is the tone chamber, cupped hands or wooden box. **Wear** detunes each reed at random; **Width** spreads them.
- **Buttons** on Stradella turns each octave of keys into a row of left-hand buttons: below C3 bass notes, then major, minor, seventh and diminished chords. **Reversal** turns the bellows every so many seconds, with a short dip in pressure (below 0.5 s it is off).
- Harmonica: **Harp key** is the harp's key, and **Hole bend** how far hard pressure bends the draw notes that bend on a real harp, up to 3 semitones.

> **TIP:** Musette Waltz splits two Bellows parts: Stradella buttons on the low keys, a musette melody on the high ones. Both have the same **Reversal**, so the bellows dip together.

### Bellows knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Kind | Accordion – Harmonium<br>(Accordion) | Which free-reed instrument: its reeds and its chamber |
| Register | Clarinet – Master<br>(Musette) | Which reeds sound: an octave down, at pitch (one, two or three, beating), an octave up |
| Musette | 0.00Hz – 10.0Hz<br>(5.00Hz) | How fast the detuned reeds waver against each other, the same speed on every key |
| Pressure | 0% – 100%<br>(70%) | The bellows: louder, brighter and a little flatter. Route the wheel or an envelope here |
| Bright | 0% – 100%<br>(50%) | The reed's edge: mellow to buzzy |
| Speak | 5ms – 300ms<br>(30ms) | How long a reed takes to start speaking: it starts dark, small and a little flat |
| Air | 0% – 100%<br>(15%) | Breath and valve noise |
| Chamber | 0% – 100%<br>(40%) | The tone chamber, the cupped hands or the wooden box: drier to deeper |
| Sag | 0% – 100%<br>(30%) | How much hard pressure pulls the pitch flat (up to 30 cents) |
| Wear | 0% – 100%<br>(0%) | Fixed random tuning per reed: from new to old and wobbly, the same every time |
| Width | 0% – 100%<br>(40%) | Spreads the reeds left and right |
| Buttons | Off – Stradella<br>(Off) | Stradella: each octave of keys is a row of left-hand buttons. Below C3 bass notes, then major, minor, seventh and diminished chords |
| Reversal | 0ms – 8.00s<br>(0ms) | The bellows turn every this many seconds, with a short dip in pressure; below 0.5 s is off |
| Harp key | C – B<br>(C) | Harmonica: the harp's key, which sets the holes that bend |
| Hole bend | 0% – 100%<br>(50%) | Harmonica: how far hard pressure bends the draw notes that bend on a real harp (up to 3 semitones) |

<a id="engine-undertow"></a>

### Undertow

Pitched surf: every held note is a sea that sings at its pitch, wave after wave. A dark swell grows, the note rings out at the bright crest, foam hisses as it breaks, and the backwash drags the pitch down a little before the calm. Slow pads, shimmering arpeggios, airy leads and breathy basses.

![](manual/media/engine-undertow.png)

- **Wave period** is how long one wave takes, swell to calm. **Steepness** goes from a gentle rolling swell to a long rise and a sudden crash. **Start at** is where in the wave a note begins: 0 is the swell, about 0.55 the crest.
- **Variance** makes each wave's length and height differ from the last. **Stagger** sets how far apart the notes of a chord break, so a held chord rolls instead of crashing as one.
- **Pitch** is how clearly the surf sings the note, from just noise to a ringing tone. **Voicing** chooses what it rings at: the Root alone, or with an Octave, a Fifth, or a major Triad.
- **Swell bright** is how dark the wave is when calm, **Crest bright** how bright it is at its peak. **Foam** is the spray as it breaks, **Backwash** the water dragging back, and **Drag** how far the pitch sinks then. **Calm level** is the sea between waves (0 is silence); **Width** spreads the spray.
- Let go of a key and the note recedes on its backwash; no new wave starts. Behind the knobs the wave itself rolls, with a dot where the note is.

> **TIP:** For a bass that speaks at once, use a short **Wave period**, **Start at** about 0.55 and **Calm level** at 0, as Breaker Bass does: each note hits at the crest, silent between.

### Undertow knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave period | 500ms – 20.0s<br>(6.00s) | How long one wave takes, swell to calm |
| Steepness | 0% – 100%<br>(50%) | A gentle rolling swell, or a long rise and a sudden crash |
| Start at | 0% – 100%<br>(0%) | Where in the wave a note begins: 0 is the swell, about 0.55 the crest |
| Variance | 0% – 100%<br>(30%) | How much each wave's length and height differ from the last |
| Stagger | 0% – 100%<br>(50%) | How far apart the notes of a chord break |
| Pitch | 0% – 100%<br>(85%) | How clearly the surf sings the note: just noise, or a ringing tone |
| Voicing | Root – Triad<br>(Root) | Which notes the surf rings at: the root, or with an octave, a fifth or a major triad |
| Crest bright | 500Hz – 16000Hz<br>(7000Hz) | How bright the wave is at its peak |
| Swell bright | 80.0Hz – 4000Hz<br>(400Hz) | How dark the wave is when calm |
| Foam | 0% – 100%<br>(40%) | How much fine spray hisses when the wave breaks |
| Backwash | 0% – 100%<br>(40%) | How loud the water dragging back is |
| Drag | 0.00ct – 100ct<br>(20.0ct) | How far the pitch sinks while the water drags back |
| Calm level | 0% – 100%<br>(10%) | How loud the sea is between waves: 0 is silence |
| Width | 0% – 100%<br>(60%) | How far the spray and the rush spread in stereo |

<a id="engine-fern"></a>

### Fern

Fractal waveforms: one cycle is a simple shape made of smaller copies of itself, level after level, so the same family of partials repeats at every scale. Smooth and organ-like at low Depth, a fizzing, crystalline top as it rises, bells at uneven Ratios. It is all additive, so nothing aliases.

![](manual/media/engine-fern.png)

- **Mode**: Fronds stacks copies of the seed's spectrum, each a step higher; Leaf draws the cycle itself from squashed copies of it, as a fern draws its fronds. **Seed** is the simple shape it grows from: Arch, Ramp, Zigzag or Steps. Behind the knobs, the cycle being played is drawn.
- **Depth** is how many levels of smaller copies there are, plain to intricate, and **Roughness** how strong each smaller copy is, smooth to fizzing. Both change the colour more than the level. **Twist** flips every other copy upside down: hollower and more nasal.
- **Ratio** (Fronds) is the step in frequency between copies: 2 and 3 stay harmonic, others ring like bells. **Branches** (Leaf) is how many smaller copies make up the cycle.
- **Zoom** in Fronds slides the copies upward; in Leaf it blends toward one more level of detail. **Unfurl** is how long the detail takes to grow in at the start of a note.
- **Tone** softens the highest partials, and **Width** spreads the copies across the stereo field.

> **TIP:** Route a slow saw LFO, in Global mode, to **Zoom**, as Endless Frond does: the fronds slide upward for ever, a rising drone that never arrives.

### Fern knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Mode | Fronds – Leaf<br>(Fronds) | Fronds: stacked copies of a spectrum. Leaf: a cycle drawn from copies of itself |
| Seed | Arch – Steps<br>(Arch) | The simple shape the fractal grows from |
| Depth | 1 – 8<br>(4) | How many levels of smaller copies: plain to intricate |
| Roughness | 0% – 100%<br>(50%) | How strong each smaller copy is: smooth to fizzing |
| Ratio | 1.25x – 4.00x<br>(2.00x) | Fronds: the frequency step between copies. 2 and 3 stay harmonic, others ring like bells |
| Branches | 2 – 5<br>(3) | Leaf: how many smaller copies make up the cycle |
| Twist | 0% – 100%<br>(0%) | Flips every other copy upside down: a hollower, more nasal colour |
| Zoom | 0% – 100%<br>(0%) | Fronds: slides the copies upward (a saw LFO rises for ever). Leaf: blends toward one more level of detail |
| Unfurl | 1ms – 10.0s<br>(1ms) | How long the detail takes to grow in at the start of a note |
| Tone | 500Hz – 20000Hz<br>(16000Hz) | Softens the highest partials |
| Width | 0% – 100%<br>(40%) | Spreads the copies across the stereo field |

<a id="engine-ratchet"></a>

### Ratchet

Pitch becomes rhythm. Every note is a stream of short pitched ticks, running at the note's own frequency divided down by a few octaves. A held fifth ticks three against two, a major third five against four, drifting slowly as tempered intervals do. There is no tempo: chords become polyrhythms, and each stream walks its own accent pattern.

![](manual/media/engine-ratchet.png)

- **Divide** sets how many octaves below the note the ticks run: 6 is a rhythm, 0 is a tone at the note's pitch, with the accent pattern turned into sub-harmonics. **Snap** pulls each note's rate to a pure ratio of the lowest held note, so the polyrhythm stops drifting.
- **Lock:** **Shared** counts every note's ticks from the same downbeat; **Free** counts each from its own note-on. Either way a new note ticks once as it starts, as its attack.
- **Steps**, **Hits** and **Rotate** make the accent pattern: Hits accents spread evenly over Steps, shifted by Rotate, so even one held note grooves. **Rests** sets how quiet the other ticks are (100% leaves them silent). **Swing** delays every other tick; **Humanize** adds random timing and level.
- **Grain** is what each tick is made of: a **Click**, a burst of **Noise** or a falling **Chirp**. **Grain pitch** sets the pitch it rings at, relative to the note, and **Ring** how long it rings: dry clicks to bell-like pings.
- **Tone** is a low-pass on the ticks. **Width** throws alternate ticks left and right.

> **TIP:** Route Env 1 to **Divide** with a negative amount, as Rhythm to Tone does: each note starts as a slow rhythm and speeds up into a tone within half a second.

### Ratchet knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Divide | 0.00oct – 10.0oct<br>(6.00oct) | How many octaves below the note the ticks run: 0 is a tone, 6 is a rhythm |
| Snap | 0% – 100%<br>(0%) | Pulls each note's rate to a pure ratio of the lowest note, so the polyrhythm stops drifting |
| Lock | Free – Shared<br>(Shared) | Shared: every note's ticks count from the same downbeat. Free: each from its own note-on |
| Steps | 1 – 16<br>(8) | The length of the accent pattern |
| Hits | 1 – 16<br>(5) | How many accents are spread evenly over the steps |
| Rotate | 0 – 15<br>(0) | Shifts where the pattern starts |
| Rests | 0% – 100%<br>(100%) | How quiet the unaccented ticks are: 100% leaves them silent |
| Swing | 0% – 50%<br>(0%) | Delays every other tick |
| Humanize | 0% – 100%<br>(0%) | Random timing and level for each tick |
| Grain | Click – Chirp<br>(Click) | What each tick is made of: a click, a burst of noise, or a falling chirp |
| Grain pitch | -24.0st – 24.0st<br>(0.00st) | The pitch each tick rings at, relative to the note |
| Ring | 1ms – 1.00s<br>(60ms) | How long each tick rings: dry clicks to bell-like pings |
| Tone | 200Hz – 16000Hz<br>(8000Hz) | A low-pass on the ticks |
| Width | 0% – 100%<br>(40%) | Throws alternate ticks left and right |

<a id="engine-bounce"></a>

### Bounce

Every note drops balls onto a small tuned surface, and every impact rings it at the note's pitch. The bounces close up and soften like a ping-pong ball coming to rest, each slower hit duller as well as quieter. One ball is a rhythm that speeds up and settles; eight scattered balls are a shower of pings.

![](manual/media/engine-bounce.png)

- **Height**, **Gravity** and **Bounciness** set the rhythm. A higher drop gives longer gaps and harder hits, stronger gravity makes everything faster and harder, and Bounciness sets how much speed survives each bounce: a few bounces, or a long roll-off.
- **Balls** drops up to eight per note, and **Scatter** makes them different, so their rhythms interleave. **Width** sets how far apart they land in stereo.
- **Surface** is what they land on: **Wood**, **Glass**, **Metal** or **Skin**. **Ring** sets how long it rings after each hit. **Hardness** is the ball, from soft rubber (duller) to a hard marble (brighter). **Roll** is the rumble as the ball settles; **Tone** a low-pass on the output.
- **On release:** **Keep bouncing** lets the balls run on after you let go, under the part's Release; **Catch** catches them, and the surface rings out.

> **TIP:** Route Velocity to **Height** in the Mod matrix, as Ping Pong does: harder notes drop the ball from higher, so they hit harder and bounce for longer.

### Bounce knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Height | 0.05m – 4.00m<br>(1.00m) | How high the ball is dropped from: longer gaps and harder hits |
| Gravity | 1.00m/s² – 100m/s²<br>(9.81m/s²) | Stronger gravity makes everything faster and harder |
| Bounciness | 0.30 – 0.98<br>(0.75) | How much speed survives each bounce: a few bounces or a long roll-off |
| Balls | 1 – 8<br>(1) | How many balls drop per note |
| Scatter | 0% – 100%<br>(30%) | How different the balls are, so their rhythms interleave |
| Surface | Wood – Skin<br>(Wood) | What the balls land on |
| Ring | 20ms – 5.00s<br>(400ms) | How long the surface rings after each hit |
| Hardness | 0% – 100%<br>(50%) | A soft rubber ball or a hard marble: duller or brighter hits |
| Roll | 0% – 100%<br>(30%) | How loud the rumble is when the ball settles |
| On release | Keep bouncing – Catch<br>(Keep bouncing) | Catch: letting go of the key catches the balls and the surface rings out |
| Width | 0% – 100%<br>(50%) | How far apart the balls land in stereo |
| Tone | 200Hz – 16000Hz<br>(12000Hz) | A low-pass on the output |

<a id="engine-life"></a>

### Life

A cellular automaton plays the partials. Each note runs a row of up to 32 cells, each a partial that sounds while it lives, and a rule rewrites the row at every step. The spectrogram draws the automaton as it grows: Rule 90 from one cell is a Sierpinski triangle, Rule 30 a shell-like chaos, Rule 184 sliding traffic.

![](manual/media/engine-life.png)

- **Rule** is any of the 256 rules: 90 draws triangles, 30 is chaos, 110 is complex, 184 is traffic. **Rate** sets how many generations per second.
- **Seed** makes the first row: **Single** (one cell), **Key** (from the key and velocity) or **Random** (scattered). The same key and velocity always grow the same pattern. **Cells** sets how many cells, so how many partials; **Edges** lets the row wrap around (**Ring**) or stop at **Walls**.
- **Layout** picks which partial each cell plays: **Harmonic**, **Odd** harmonics, or a **Ladder** of equal steps, **Spacing** apart. **Tilt** makes the higher cells quieter; **Width** spreads neighbouring cells left and right.
- **Fade** sets how fast a cell sounds when it comes alive, **Trail** how long it rings after it dies: short is crisp, long leaves a haze. Cells fade in and out without clicks.
- **Mutation** is the chance, at each step, that one random cell flips. **Revive** On reseeds a row that dies or loops, so the pattern never stops.

> **TIP:** Hold one long note on Sierpinski and watch the spectrogram: Rule 90 from a single cell, on a ladder of whole tones between Walls, draws a Sierpinski triangle.

### Life knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Rule | 0 – 255<br>(90) | The automaton's rule: 90 draws triangles, 30 is chaos, 110 is complex, 184 is traffic |
| Rate | 0.10Hz – 50.0Hz<br>(6.00Hz) | How many generations per second |
| Seed | Single – Random<br>(Single) | How the first row is made: one cell, from the key and velocity, or scattered |
| Cells | 8 – 32<br>(32) | How many cells, so how many partials |
| Edges | Ring – Walls<br>(Ring) | Whether the row wraps around |
| Layout | Harmonic – Ladder<br>(Ladder) | Which partial each cell plays: harmonics, odd harmonics, or a ladder of equal steps |
| Spacing | 0.25st – 12.0st<br>(1.00st) | Ladder: the interval between neighbouring cells |
| Tilt | 0.00 – 2.00<br>(0.70) | How much quieter the higher cells are |
| Fade | 1ms – 500ms<br>(10ms) | How fast a cell sounds when it comes alive |
| Trail | 1ms – 3.00s<br>(40ms) | How long a cell rings after it dies: short is crisp, long leaves a haze |
| Mutation | 0% – 100%<br>(0%) | The chance per step that one random cell flips |
| Revive | Off – On<br>(On) | Reseeds a row that dies or loops, so the pattern never stops |
| Width | 0% – 100%<br>(50%) | Spreads neighbouring cells left and right |

<a id="engine-mesh"></a>

### Mesh

A small vibrating sheet: a grid of masses on springs with clamped edges, tuned so its lowest mode is the note. Strike it or rub it, move where it is hit and where it is heard from, and stiffen it from a drumhead toward a metal plate. It covers toms, mallets, clanging metal and glassy drones.

![](manual/media/engine-mesh.png)

- **Excite:** **Strike** hits it once; **Rub** rubs it for as long as the key is held. **Hardness** is a soft beater or a hard stick (for Rub, a soft cloth or a rough one). **Pitch drop** starts a hard hit sharp and lets it settle, like a tom.
- **Size** sets the nodes per side: few, clear modes or many, dense ones. **Shape** sets the sheet's proportions: **Square**, **Oblong** or **Long**. Both are read when a note starts.
- **Hit point** and **Listen point** run from the centre (0) to near a corner (1). Hitting the centre sounds fewer modes; moving the listening point is like moving a microphone. **Width** listens at two mirrored points, for stereo.
- **Decay** sets how long the fundamental rings, **Damp highs** how much faster the upper modes die: dull skin or bright metal. **Stiffness** spreads the upper modes apart, toward a metal plate. **Warp** makes the tension uneven, for irregular, bell-like modes.

> **TIP:** Route the Wheel to **Listen point** on a rubbed sheet, as Talking Skin does: the bass talks as you move the wheel.

### Mesh knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Size | 4 – 12<br>(8) | Nodes per side: few, clear modes, or many, dense ones (read at note start) |
| Shape | Square – Long<br>(Square) | The sheet's proportions, which space its modes differently (read at note start) |
| Excite | Strike – Rub<br>(Strike) | Hit it once, or rub it for as long as the key is held |
| Hardness | 0% – 100%<br>(50%) | A soft beater or a hard stick; for Rub, a soft cloth or a rough one |
| Hit point | 0% – 100%<br>(40%) | Where it's struck: 0 is the centre (fewer modes), 1 near a corner (all modes) |
| Listen point | 0% – 100%<br>(70%) | Where it's heard from, like moving a microphone |
| Decay | 50ms – 20.0s<br>(1.50s) | How long the fundamental rings |
| Damp highs | 0% – 100%<br>(40%) | How much faster the upper modes die: dull skin or bright metal |
| Stiffness | 0.00 – 0.90<br>(0.00) | From a drumhead to a metal plate: the upper modes spread apart |
| Warp | -1.00 – 1.00<br>(0.00) | Uneven tension: a tighter centre, or tighter edges; irregular, bell-like modes |
| Pitch drop | 0% – 100%<br>(30%) | How far a hard hit starts sharp and settles, like a tom |
| Width | 0% – 100%<br>(50%) | Listens at two mirrored points, for stereo |

<a id="engine-sympathy"></a>

### Sympathy

Every note is a bank of tuned resonators, like a string and its harmonics, plucked, struck or bowed. Notes held together ring each other's matching partials, as a harp's open strings ring along: a fifth or an octave blooms on its shared harmonics as it holds, a second or a tritone beats. A single note is plain.

![](manual/media/engine-sympathy.png)

- **Exciter:** **Pluck**, **Strike** or **Bow**. **Hardness** sets how bright the attack is, and harder playing adds to it.
- **Partials** sets how many harmonics each note has (4 to 16, read at note start). **Decay** is how long the fundamental rings, **Damping** how much faster the high partials die. **Stretch** pulls the partials upward, like a stiff string.
- **Coupling** sets how strongly held notes ring each other, **Reach** how close two partials must be, in cents, to do it. A wide Reach lets clusters ring and beat. **Buzz** adds a sitar-like bridge that turns the beating into a rasp.
- **Damper** sets how fast a note dies once released; the sustain pedal holds everything ringing and coupling, like a piano's. **Tone** is a gentle low-pass, and **Width** spreads odd and even partials across the stereo field.

> **TIP:** Coupling needs notes sounding together. On a part set to Mono, as on Steel Bass, nothing couples, and Sympathy is a clean struck string.

### Sympathy knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Exciter | Pluck – Bow<br>(Pluck) | How each note is set ringing: plucked, struck or bowed |
| Hardness | 0% – 100%<br>(50%) | How bright the attack is; harder playing adds to it |
| Partials | 4 – 16<br>(12) | How many harmonics each note has (read at note start) |
| Decay | 200ms – 20.0s<br>(4.00s) | How long the fundamental rings |
| Damping | 0% – 100%<br>(30%) | How much faster the high partials die |
| Stretch | 0% – 100%<br>(10%) | Stretches the partials upward, like a stiff string |
| Coupling | 0% – 100%<br>(50%) | How strongly held notes ring each other |
| Reach | 1.00ct – 100ct<br>(15.0ct) | How close two partials must be to ring each other |
| Buzz | 0% – 100%<br>(10%) | A sitar-like bridge that makes clashes rasp |
| Damper | 50ms – 5.00s<br>(300ms) | How fast a note dies once released (the sustain pedal holds it) |
| Tone | 200Hz – 16000Hz<br>(9000Hz) | A gentle low-pass on the output |
| Width | 0% – 100%<br>(50%) | Spreads odd and even partials across the stereo field |

<a id="engine-squall"></a>

### Squall

Pitched weather. Every note is a small storm in its key: raindrops ping on the note's harmonics, a wind whistles at the note and bends with the gusts, and thunder rolls an octave below. Balanced, it is a warm, wet pad; taken apart, it is a whistling lead, a pitched patter or a growling bass.

![](manual/media/engine-squall.png)

- **Intensity** takes the storm from a shower to a gale: more drops, stronger wind, more thunder. **Rain**, **Wind** and **Thunder** set the level of each; turn two of them down for rain only, or wind only.
- The rain: **Drops** sets how many fall per second at full intensity, **Drop ring** how long each one rings, and **Harmonics** how high above the note they can land (1 keeps them on the root).
- The wind: **Howl** sets how sharply it whistles at the note. **Gust** sets how much wind and rain swell and drop, **Gust rate** how quickly gusts come and go, and **Bend** how far they bend the wind's pitch.
- **Rumble** sets how often thunder rolls at full intensity. **Width** spreads drops and wind in stereo; **Tone** is a gentle low-pass. When you let go the storm passes: the wind dies first, then the rain thins, and the thunder rolls on under the part's Release.

> **TIP:** Route Velocity to **Intensity** in the Mod matrix, as Monsoon does: harder chords bring a heavier storm.

### Squall knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Intensity | 0% – 100%<br>(50%) | The storm's strength: more drops, stronger wind, more thunder |
| Rain | 0% – 100%<br>(70%) | Level of the raindrops |
| Wind | 0% – 100%<br>(60%) | Level of the howling wind |
| Thunder | 0% – 100%<br>(30%) | Level of the low rumble |
| Drops | 1.00/s – 400/s<br>(40.0/s) | How many drops fall per second at full intensity |
| Drop ring | 2ms – 200ms<br>(25ms) | How long each drop rings |
| Harmonics | 1 – 16<br>(6) | How high above the note the drops can land |
| Howl | 0% – 100%<br>(60%) | How sharply the wind whistles at the note |
| Gust | 0% – 100%<br>(50%) | How much the wind and rain swell and drop |
| Gust rate | 0.05Hz – 4.00Hz<br>(0.40Hz) | How quickly gusts come and go |
| Bend | 0.00ct – 200ct<br>(30.0ct) | How far gusts bend the wind's pitch |
| Rumble | 0.02/s – 1.00/s<br>(0.15/s) | How often thunder rolls at full intensity |
| Width | 0% – 100%<br>(70%) | How far drops and wind spread in stereo |
| Tone | 300Hz – 16000Hz<br>(9000Hz) | A gentle low-pass on the storm |

<a id="engine-rust"></a>

### Rust

Every note writes one clean cycle onto a tiny tape loop and plays it round and round, and every pass wears the tape. The treble fades, the oxide saturates, dropouts eat holes, hiss builds up and the pitch starts to wow and flutter. A held note goes from crisp to warm to ruined, in the same time whatever its pitch.

![](manual/media/engine-rust.png)

- **Shape** is the clean cycle written to the tape: **Sine**, **Triangle**, **Saw**, **Square** or **Pulse** (read at note start). **Life** sets how many seconds a held note takes to wear out. **Fresh** rewrites part of the clean cycle each pass, so the note settles at an age instead.
- What the wear does: **Dull** takes away treble, **Drive** saturates, **Dropouts** loses patches of oxide, **Print** bleeds the loop into itself, and **Hiss** builds up noise with each pass.
- **Wow** is a slow pitch drift and **Flutter** a fast wobble; both grow with age. **Width** adds a second head for the right channel, for stereo. **Tone** is a gentle low-pass.
- **Stop** slows the tape to a halt over this time once you let go, fading as it slows (0 is off). On a Legato part a new note keeps the old tape, at the same age, played faster or slower.

> **TIP:** Melting Lead sets **Stop** to 0.6 s on a Legato part: the triangle lead sags as it holds and dies with a tape stop when you let go.

### Rust knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Shape | Sine – Pulse<br>(Saw) | The clean cycle written to the tape (read at note start) |
| Life | 500ms – 60.0s<br>(8.00s) | How long a held note takes to wear out |
| Fresh | 0% – 100%<br>(20%) | How much clean signal is rewritten each pass: keeps the note young |
| Dull | 0% – 100%<br>(60%) | How much treble the tape loses as it wears |
| Drive | 0% – 100%<br>(40%) | How much the tape saturates as it wears |
| Dropouts | 0% – 100%<br>(30%) | How often the tape loses patches of oxide |
| Print | 0% – 100%<br>(20%) | How much of the loop bleeds into itself |
| Hiss | 0% – 100%<br>(30%) | How much noise builds up with each pass |
| Wow | 0% – 100%<br>(40%) | Slow pitch drift that grows with age |
| Flutter | 0% – 100%<br>(30%) | Fast pitch wobble that grows with age |
| Width | 0% – 100%<br>(30%) | A second head for the right channel: stereo |
| Stop | 0ms – 2.00s<br>(0ms) | After release, the tape slows to a halt over this time (0 is off) |
| Tone | 200Hz – 16000Hz<br>(10000Hz) | A gentle low-pass on the output |

<a id="engine-huddle"></a>

### Huddle

Every note is a group of 2 to 16 oscillators spread around the note that pull on each other's phase, the way fireflies fall into step. They start as a beating cluster, clump into groups, then snap into one clean tone on the note. Each note huddles alone, so a chord stays in tune.

![](manual/media/engine-huddle.png)

- **Sync** is the main knob. Below half the oscillators pull but never lock, and keep beating. Above half they always lock, faster as you turn it up, in a time from 10 s down to 50 ms that is the same on every note. **Swell** makes the tone louder as it locks.
- **Oscillators** sets how many there are per note, **Spread** how far apart they start in pitch, and **Jitter** whether they sit as an even comb or a random cluster. All three are read at note start. **Shape** is each one's waveform: **Sine**, **Triangle**, **Saw** or **Pulse**.
- **Start:** **Scattered** gives them random phases; **Together** starts them all in step, so the note blooms apart before it gathers.
- **Noise** adds a restlessness that keeps the lock alive or breaks it. **Let go** sets how far they drift apart once you release the key. **Width** spreads them in stereo before they lock; **Tone** is a gentle low-pass.

> **TIP:** Route Velocity to **Spread** in the Mod matrix, as Gathering does: harder notes start as a wider cluster before they gather into one tone.

### Huddle knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Shape | Sine – Pulse<br>(Saw) | Each oscillator's waveform |
| Oscillators | 2 – 16<br>(8) | How many oscillators huddle per note (read at note start) |
| Spread | 1.00ct – 1200ct<br>(150ct) | How far apart they start in pitch (read at note start) |
| Sync | 0% – 100%<br>(70%) | Below half they keep beating; above half they lock, faster as you turn it up |
| Start | Scattered – Together<br>(Scattered) | Random start phases, or all in step (read at note start) |
| Jitter | 0% – 100%<br>(30%) | How unevenly they are spread: an even comb or a random cluster (read at note start) |
| Noise | 0% – 100%<br>(10%) | Restlessness that keeps the lock alive or breaks it |
| Let go | 0% – 100%<br>(0%) | How much they drift apart once the key is released |
| Swell | 0% – 100%<br>(50%) | How much louder the tone gets as it locks |
| Width | 0% – 100%<br>(60%) | How far the oscillators spread in stereo before they lock |
| Tone | 200Hz – 16000Hz<br>(8000Hz) | A gentle low-pass on the output |

<a id="engine-shard"></a>

### Shard

A pitched glitch. Every note is a buffer of an oscillator whose timbre changes along it, cut into shards a few milliseconds long, each a whole number of cycles. As it plays, shards repeat, run backwards, skip, stutter or drop out, by chance. Because every cut falls on a cycle, the note stays in tune and the cuts don't click.

![](manual/media/engine-shard.png)

- **Wave** is the oscillator that gets cut up: **Saw-Square**, **Pulse**, **Fold** or **Sync**. **Morph** sets how much its timbre changes along the buffer. **Length** sets how long the buffer is before it loops, **Slice** how long each shard is; both are read at note start.
- **Repeat**, **Reverse**, **Skip**, **Stutter** and **Gap** are the chances that a shard plays again, plays backwards, is jumped, breaks into quick repeats or falls silent. Every note still starts on its attack, playing forward.
- **Edge** puts a short crossfade at each cut, from hard to smooth. **Width** sets how often left and right glitch differently; at 0 the output is mono.
- **Bits** and **Rate** grind it down: lower is grittier. **Rate lock** on **Key** keeps the crush in tune with the note; on **Free** it isn't. **Tone** is a gentle low-pass before the crusher.

> **TIP:** Chip Choir crushes pulses to 6 **Bits** at a **Rate** of 8 kHz with Rate lock on Key: the chords crunch but stay in tune.

### Shard knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave | Saw-Square – Sync<br>(Saw-Square) | The oscillator that gets cut up |
| Morph | 0% – 100%<br>(60%) | How much the timbre changes along the buffer |
| Length | 20.0ms – 2000ms<br>(400ms) | How long the buffer is before it loops (read at note start) |
| Slice | 2.00ms – 250ms<br>(40.0ms) | How long each shard is, rounded to whole cycles (read at note start) |
| Repeat | 0% – 100%<br>(20%) | The chance a shard plays again |
| Reverse | 0% – 100%<br>(15%) | The chance a shard plays backwards |
| Skip | 0% – 100%<br>(10%) | The chance the playhead jumps a shard |
| Stutter | 0% – 100%<br>(15%) | The chance a shard breaks into quick repeats |
| Gap | 0% – 100%<br>(5%) | The chance a shard is silent |
| Edge | 0.00ms – 5.00ms<br>(0.50ms) | A short crossfade at each cut: hard to smooth |
| Bits | 2 – 16<br>(16) | Bit depth: lower is grittier |
| Rate | 400Hz – 48000Hz<br>(48000Hz) | Sample rate of the crusher: lower is grittier |
| Rate lock | Key – Free<br>(Key) | Key keeps the crush in tune with the note |
| Width | 0% – 100%<br>(30%) | How often left and right glitch differently |
| Tone | 200Hz – 16000Hz<br>(12000Hz) | A gentle low-pass before the crusher |

<a id="engine-drip"></a>

### Drip

Water drops and bubbles tuned to the note. Every note is a stream of drops, each a tiny bubble ringing with a rising plink, from a single drip in a cave to a babbling brook. A pool under the drops rings at the note, a splash clicks as each one lands, and a brook stays about as loud as a drip.

![](manual/media/engine-drip.png)

- **Rate** sets how many drops fall a second, from 0.5 to 400. **Regular** runs from random drops to a steady tap. A hard note splashes a few extra drops.
- **Spread** sets how far the drops' pitches stray from the note, and **Pitches** where they may land: **Free**, or snapped to the **Note**, its **Octaves**, its **Fifths** or its **Harmonics**.
- **Chirp** sets how far each drop's pitch rises as it rings, **Damp** how quickly it dies: lower rings longer, so a fast stream shows its pitch instead of reading as noise.
- **Pool** is a pool under the drops, ringing at the note; **Splash** the click of each drop hitting the surface. **Width** scatters the drops in stereo; **Tone** is a gentle low-pass. No new drops fall after you let go: the ringing ones and the pool fade under the part's Release.

> **TIP:** Brook runs 120 drops a second with **Pitches** on Fifths and Damp at 0.4×: a babbling stream on the chord's notes and fifths.

### Drip knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Rate | 0.50/s – 400/s<br>(6.00/s) | How many drops fall a second |
| Regular | 0% – 100%<br>(20%) | Random drops, or a steady drip |
| Spread | 0.00ct – 1200ct<br>(150ct) | How far the drops' pitches stray from the note |
| Pitches | Free – Harmonics<br>(Free) | Which pitches the drops may land on |
| Chirp | 0% – 100%<br>(50%) | How far each drop's pitch rises as it rings |
| Damp | 0.25× – 4.00×<br>(1.00×) | How quickly each drop dies: lower rings longer |
| Pool | 0% – 100%<br>(30%) | A pool under the drops, ringing at the note |
| Splash | 0% – 100%<br>(10%) | The click of each drop hitting the surface |
| Width | 0% – 100%<br>(60%) | How far the drops scatter in stereo |
| Tone | 200Hz – 16000Hz<br>(12000Hz) | A gentle low-pass on the output |

<a id="engine-haze"></a>

### Haze

Every note is a row of narrow bands of noise sitting exactly on its harmonics. Kept narrow, they are pure tones; wider, a living flutter and a breathy flute; wider still, the bands touch and the note turns to coloured wind. One knob crosses the whole way without a jump in loudness: breathy flutes, fog pads, wind and steam.

![](manual/media/engine-haze.png)

- **Bandwidth** is the instrument: at 0 every harmonic is a pure sine, around 30% they flutter and breathe, and at the top they are wind. The note stays at the same loudness all the way.
- **Partials** sets how many harmonics sound (1 to 32), and **Tilt** how fast they fall away, bright to dark. **Odd/Even** keeps only the odd harmonics (hollow), both, or only the even ones.
- The spotlight: **Focus at** picks a harmonic, **Focus width** how many harmonics around it, and **Focus amt** how much they stand out, clear and loud, while the rest stay hazy.
- **Onset haze** adds extra breath at the start of each note, and **Settle** is how long it takes to clear: short for a flute's chiff, long for a slow clearing. **Width** makes the noise in left and right independent, so the sound opens out in stereo.

> **TIP:** Route Velocity to **Bandwidth** in the Mod matrix, as Breath Flute does: harder notes come out breathier.

### Haze knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Bandwidth | 0% – 100%<br>(30%) | Pure tone, then breath, then wind |
| Partials | 1 – 32<br>(16) | How many harmonics |
| Tilt | 0.00 – 3.00<br>(1.00) | The slope of the spectrum: bright to dark |
| Odd/Even | -1.00 – 1.00<br>(0.00) | Odd harmonics only (hollow), both, or even only |
| Focus at | 1.00 – 32.0<br>(1.00) | Which harmonic the spotlight is on |
| Focus width | 0.50 – 16.0<br>(2.00) | How many harmonics the spotlight covers |
| Focus amt | 0% – 100%<br>(0%) | How much the spotlight stands out, clear and loud, from the haze |
| Onset haze | 0% – 100%<br>(0%) | Extra breath at the start of each note |
| Settle | 10ms – 5.00s<br>(300ms) | How long the onset breath takes to clear |
| Width | 0% – 100%<br>(50%) | Stereo: the noise in left and right becomes independent |

<a id="engine-spiral"></a>

### Spiral

An additive engine whose partials sit on a number series instead of the harmonic series. The note is always the lowest partial, so the pitch stays clear while the colour above it changes: hollow primes, open Fibonacci bells, golden gongs and shimmering clusters of square roots. Each partial decays on its own, the higher ones faster, like a struck bell.

![](manual/media/engine-spiral.png)

- **Series A** and **Series B** each choose a series: **Harmonic**, **Prime**, **Fibonacci**, **Golden** (powers of √φ) or **Root** (square roots). **Morph** glides every partial from Series A to Series B.
- **Partials** sets how many partials sound (1 to 32), and **Tilt** the slope of the spectrum, bright to dark. **Fold** drops the partials by octaves until they fit in that many octaves, so primes become a just chord; at 0 it is off.
- **Decay** is how long the lowest partial rings; at its top, 60 s, the note sustains. **Decay tilt** makes the higher partials die faster.
- **Shimmer** detunes each partial a little, opposite ways in left and right. **Spread** sends the odd partials left and the even ones right.

> **TIP:** Set Series A to Harmonic and Series B to Golden, and route LFO 1 to **Morph**, as Series Morph does: an organ that slowly turns into a gong and back.

### Spiral knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Series A | Harmonic – Root<br>(Prime) | The series at Morph 0 |
| Series B | Harmonic – Root<br>(Golden) | The series at Morph 1 |
| Morph | 0% – 100%<br>(0%) | Slides every partial from Series A to Series B |
| Partials | 1 – 32<br>(16) | How many partials |
| Tilt | 0.00 – 3.00<br>(1.00) | The slope of the spectrum: bright to dark |
| Fold | 0oct – 6oct<br>(0oct) | Folds the partials down into this many octaves (0 is off) |
| Decay | 50ms – 60.0s<br>(60.0s) | How long the lowest partial rings (60 sustains) |
| Decay tilt | 0.00 – 2.00<br>(0.50) | How much faster the higher partials die |
| Shimmer | 0.00ct – 20.0ct<br>(0.00ct) | Each partial is detuned a little, opposite in left and right |
| Spread | 0% – 100%<br>(0%) | Odd partials go left, even go right |

<a id="engine-helix"></a>

### Helix

Tones that spin around your head. Each strand is a left and a right oscillator at the note whose phase difference keeps turning: each ear alone hears a steady tone, and together they circle. It is a binaural beat you can play, with a guard so the sound never cancels in mono. Pads, drones and leads that move.

![](manual/media/engine-helix.png)

- **Twist** is how fast left and right turn against each other: the left ear sits Twist/2 Hz above the note and the right as far below. **Twist track** makes higher notes spin faster.
- **Motion:** **Spin** turns all the way round, **Swing** rocks to the far side and back. **Direction:** **Clockwise**, **Counter**, or **Alternate**, which turns every other strand backwards. **Start** is the angle every note starts at.
- **Strands** gives a note up to six spinning pairs, on the **Harmonics** you choose: **Unison**, **Octaves**, **Harmonics** or **Odd**. Each strand turns **Twist ratio** times faster than the one before, and **Tilt** makes each higher strand quieter. **Wave** is Sine, Triangle or Saw.
- **Width** sets how much of the spin reaches the stereo field (0 is mono). **Guard** is the least the mono sum can fall to, so the sound stays alive on one speaker. **Fan** starts each new note further round, so a chord doesn't spin together.

> **TIP:** Listen to Binaural Drone on headphones: one sine strand with **Twist** at 4 Hz and **Guard** at 50%, a binaural beat that stays alive in mono.

### Helix knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Twist | 0.01Hz – 20.0Hz<br>(0.50Hz) | How fast left and right turn against each other |
| Motion | Spin – Swing<br>(Spin) | Turn all the way round, or swing to the far side and back |
| Direction | Clockwise – Alternate<br>(Clockwise) | Which way it turns; Alternate turns every other strand backwards |
| Strands | 1 – 6<br>(1) | How many spinning pairs a note has |
| Harmonics | Unison – Odd<br>(Octaves) | Which harmonics the strands sit on |
| Twist ratio | 0.25× – 4.00×<br>(1.50×) | Each strand turns this much faster than the one before |
| Tilt | 0.00 – 2.00<br>(1.00) | How much quieter each higher strand is |
| Wave | Sine – Saw<br>(Sine) | The oscillator shape |
| Width | 0% – 100%<br>(100%) | How much of the spin reaches the stereo field (0 is mono) |
| Guard | 0% – 100%<br>(30%) | The least the mono sum can fall to: keeps it alive in mono |
| Start | 0.00° – 360°<br>(0.00°) | The angle every note starts at |
| Fan | 0% – 100%<br>(0%) | Each new note starts further round, so chords don't spin together |
| Twist track | 0% – 100%<br>(0%) | Higher notes spin faster |

<a id="engine-bloom"></a>

### Bloom

A plucked string in front of a loud amp. The amp's sound travels back through the air and drives the string, so a held note fades, then a harmonic swells out of it and sings until you let go: the octave, the 3rd harmonic or the fundamental. The bloom always settles at a set level; it never runs away.

![](manual/media/engine-bloom.png)

- The string: **Pick** is how hard and bright the pluck is (harder notes are brighter still), **Position** where it is plucked (near the bridge is thin, the middle is round), and **Sustain** how long it rings on its own.
- The amp: **Drive** pushes it from clean to thick, and **Tone** is the speaker's brightness.
- **Feedback** is the loop gain at the bloom harmonic: below 1 the note just fades, above 1 it blooms, and higher blooms faster. **Onset** is how long after the pluck the feedback comes in, and **Bloom level** how loud it settles.
- **Harmonic** picks which harmonic blooms (1 is the fundamental, 2 the octave), or **Auto**, where **Distance** to the amp decides. A Position of 1/H cancels harmonic H, so it can't bloom.
- **Sway** makes the bloom waver, as if the player moves. **Mute** is how fast a released note and its feedback stop.

> **TIP:** Set Harmonic to Auto and route a slow LFO 1 to **Distance**, as Walk Up does: the player walks toward the amp and back, and the bloom steps between harmonics.

### Bloom knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Pick | 0% – 100%<br>(50%) | How hard and bright the pluck is; harder notes are brighter still |
| Position | 0.05 – 0.50<br>(0.15) | Where the string is plucked: near the bridge is thin, the middle is round |
| Sustain | 500ms – 20.0s<br>(4.00s) | How long the string rings on its own |
| Drive | 0% – 100%<br>(40%) | How hard the amp is pushed: clean to thick |
| Tone | 500Hz – 10000Hz<br>(3500Hz) | The speaker's brightness |
| Feedback | 0.00× – 2.00×<br>(1.30×) | Loop gain at the bloom harmonic: above 1 the note blooms, higher blooms faster |
| Distance | 0.30m – 10.0m<br>(2.00m) | How far the string is from the amp; in Auto it picks the harmonic |
| Harmonic | Auto – 8<br>(2) | Which harmonic blooms; Auto lets the distance decide. A pluck Position of 1/H cancels harmonic H, so it can't bloom |
| Onset | 50ms – 5.00s<br>(1.00s) | How long after the pluck the feedback comes in |
| Bloom level | 0% – 100%<br>(50%) | How loud the feedback settles |
| Sway | 0% – 100%<br>(20%) | The bloom wavers, as if the player moves |
| Mute | 10ms – 1.00s<br>(100ms) | How fast a released note and its feedback stop |

<a id="engine-just"></a>

### Just

A clean oscillator whose chords tune themselves. Hold a chord and every note glides a few cents toward a pure ratio with the others (thirds 14 cents flat, fifths 2 cents sharp), so the beating of equal temperament stops. Choirs, organs and drones that sit perfectly still.

![](manual/media/engine-just.png)

- **Reference** is the note the chord is tuned from: the **Lowest**, the chord's **Root**, or a fixed **Key**, set with the **Key** knob. Every offset is measured from equal temperament, so a progression never drifts.
- **Ratios:** **5-limit**, or **7-limit**, which makes sevenths and tritones bluesier (7/4, 7/5).
- **Strength** goes from equal temperament (0) to fully just (100%). **Retune** is how fast held notes glide into tune: short and the chord is simply in tune, long and you hear it slide. A chord struck all at once starts in tune; a released note leaves the chord at once.
- **Timbre** goes from sine through triangle to saw, and **Tone** is a low-pass on the oscillator.

> **TIP:** To hear the tuning move, set Reference to Lowest and **Retune** to about 1.2 s, as Slow Settle does: each chord slides audibly into tune from its lowest note.

### Just knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Reference | Lowest – Key<br>(Root) | Which note the chord is tuned from: the lowest, the chord's root, or a fixed key |
| Key | C – B<br>(C) | The tonic every note tunes from, with Reference on Key |
| Ratios | 5-limit – 7-limit<br>(5-limit) | 7-limit makes sevenths and tritones bluesier (7/4, 7/5) |
| Strength | 0% – 100%<br>(100%) | Equal temperament (0) to fully just (1) |
| Retune | 5ms – 2.00s<br>(150ms) | How fast held notes glide into tune |
| Timbre | 0% – 100%<br>(50%) | Sine, triangle, saw |
| Tone | 200Hz – 16000Hz<br>(6000Hz) | A low-pass on the oscillator |

<a id="engine-cicada"></a>

### Cicada

Insect song you can play. A membrane buckles in bursts of clicks (a cicada) or a scraper rubs a file of teeth (a cricket), at a rate tied to the note, and a hollow body rings at the note's pitch: low notes tick and rattle, high notes buzz. Up to eight callers per note, slightly out of step, turn one insect into a summer field.

![](manual/media/engine-cicada.png)

- **Mode:** **Tymbal** is the clicking membrane, with **Ribs** clicks per buckle. **Stridulate** is the scraping file: **Stroke** is how fast the scraper moves, and **Sweep** how much each stroke bends the tooth rate, so each stroke is a chirp.
- **Divide** is how many body cycles pass per click: low is a buzz, high is ticking. **Body** sets how sharply the body rings at the note, **Click** mixes in the raw clicks for snap, and **Jitter** times them unevenly.
- **Chorus** is how many insects sing each note. **Spread** sets how far apart their rates are, and **Width** how far apart they stand in stereo.
- Each caller sings in calls: **Phrase** is how long one call is, rest included, **Rise** how much it swells and speeds up, and **Rest** the silent part. Rise and Rest at 0 give a steady buzz.

> **TIP:** Route Velocity to **Click** in the Mod matrix, as Tick Tock does: with Divide high and Rest at 0, the ticking follows the notes and harder notes snap more.

### Cicada knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Mode | Tymbal – Stridulate<br>(Tymbal) | A clicking membrane (cicada) or a scraping file (cricket) |
| Divide | 2 – 64<br>(16) | How many body cycles per click: low is a buzz, high is ticking |
| Ribs | 1 – 8<br>(3) | Clicks per buckle of the membrane (Tymbal) |
| Body | 1.00Q – 100Q<br>(20.0Q) | How sharply the body rings at the note |
| Click | 0% – 100%<br>(15%) | The raw clicks mixed in, for snap |
| Chorus | 1 – 8<br>(1) | How many insects sing each note |
| Spread | 0% – 20%<br>(3%) | How far apart the callers' rates are |
| Width | 0% – 100%<br>(60%) | How far apart the callers are in stereo |
| Phrase | 100ms – 10.0s<br>(1.50s) | How long one call is, rest included |
| Rise | 0% – 100%<br>(50%) | How much each call speeds up and swells |
| Rest | 0% – 90%<br>(20%) | The silent part of each phrase |
| Stroke | 1.00Hz – 30.0Hz<br>(6.00Hz) | How fast the scraper moves (Stridulate) |
| Sweep | 0% – 100%<br>(50%) | How much each stroke bends the tooth rate (Stridulate) |
| Jitter | 0% – 100%<br>(10%) | How unevenly the clicks are timed |

<a id="engine-corona"></a>

### Corona

A drone machine in the spirit of the analog ambient drone boxes. Every note is five oscillators you tune freely against it, each wandering on its own so they beat and breathe; or a little chaos box of wails and beeps; or a melodic pair for leads over the drone. All three go through a rough filter that buzzes and sings.

![](manual/media/engine-corona.png)

- **Voice:** **Drone**, **Siren** or **Melodic**. A note keeps the Voice it started with, so a change affects the next note. Knobs that belong to the other voices change nothing.
- Drone: **Tune 2** to **Tune 5** set four oscillators against the note, up to two octaves either way: stack octaves and fifths, or set them a few cents apart. **Wave** moves from triangle to saw to square to a narrow pulse. **Drift** lets each one wander, and **FM** chains them into grit.
- Siren: a clock square drives the tone. **Clock** is its rate, **Bend** how far each tick bends the pitch, **Chop** cuts the tone on and off, and **Random** gives every tick a random pitch and adds noise: a slow wail to streams of beeps.
- Melodic: two oscillators and a fixed sub, centred. Tune 2 sets oscillator B, FM bends A with B, and Drift and Wave work as in Drone.
- The filter: **Cutoff**, **Resonance** (rough and buzzy, singing on its own at the top) and **Peak**, from low-pass to band-pass. **Drive** blends in a hard, lopsided distortion.

> **TIP:** Set Tune 2 to Tune 5 a few cents from the note and an octave, as Cluster Hum does (−0.15, +0.1, +0.2 and +12.05 st): a slow, rolling beat.

### Corona knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Voice | Drone – Melodic<br>(Drone) | Five drifting oscillators (Drone), a clocked chaos box (Siren), or two tracked oscillators with a sub (Melodic) |
| Wave | Tri – Pulse<br>(Saw) | Triangle to saw to square to a narrow pulse (Drone and Melodic) |
| Tune 2 | -24.0st – 24.0st<br>(-12.0st) | Oscillator 2's pitch from the note (Drone), or oscillator B's (Melodic) |
| Tune 3 | -24.0st – 24.0st<br>(7.00st) | Oscillator 3's pitch from the note (Drone) |
| Tune 4 | -24.0st – 24.0st<br>(12.0st) | Oscillator 4's pitch from the note (Drone) |
| Tune 5 | -24.0st – 24.0st<br>(19.0st) | Oscillator 5's pitch from the note (Drone) |
| Drift | 0% – 100%<br>(30%) | Each oscillator wanders slowly on its own, and the voice sways (Drone and Melodic) |
| FM | 0% – 100%<br>(0%) | Oscillators bend each other's pitch: a ring in Drone, B into A in Melodic |
| Clock | 0.10Hz – 40.0Hz<br>(4.00Hz) | The rate of the square that drives the tone (Siren) |
| Bend | 0% – 100%<br>(30%) | How far each clock tick bends the tone's pitch (Siren) |
| Chop | 0% – 100%<br>(0%) | The clock cuts the tone on and off (Siren) |
| Random | 0% – 100%<br>(0%) | A random pitch on every tick, and noise in the tone (Siren) |
| Cutoff | 40.0Hz – 16000Hz<br>(2500Hz) | The filter's frequency |
| Resonance | 0% – 100%<br>(20%) | The filter's peak: rough and buzzy, singing on its own at the top |
| Peak | 0% – 100%<br>(0%) | Low-pass (0%) to band-pass (100%) |
| Drive | 0% – 100%<br>(0%) | Blends in a hard, lopsided distortion |

<a id="engine-ivory"></a>

### Ivory

A realistic acoustic piano, modelled down to the physics: a concert grand, a parlour grand or an upright. Felt hammers strike stiff strings that beat and fade as real ones do, a soundboard and lid colour them, and the dampers follow the sustain pedal as a real action does. Hammer, the lighter piano, stays for when you need many cheap voices.

![](manual/media/engine-ivory.png)

- **Piano:** **Concert**, **Parlour** or **Upright**. **Mic** is where you listen from: **Player** (the bench), **Close** (inside the lid) or **Audience** (the hall). **Lid:** **Closed** is darker and closer, **Open** brighter and wider, **Half** between.
- How hard you play is the hammer's speed: a faster hammer is louder and brighter, with no filter. Ivory sets its own loudness, so the part's velocity settings don't apply. **Dynamics** sets how wide a range of speeds your velocity covers; **Hammer** is the felt, soft and mellow to hard and bright.
- The sustain pedal is continuous, so half-pedalling damps part way. A released key's damper lands by how fast you let go, slower in the bass. **Damper** sets how fast and firmly it stops a note. Ivory ends its own notes, so the part's Release does nothing.
- **Sustain** scales how long the strings ring. **Unison** is how far a note's two or three strings are out of tune with each other: the beating and the fast-then-slow fade. **Stretch** is the octave stretch a tuner gives a piano.
- **Resonance** is how much the piano rings with itself: held and pedalled strings answer the notes you play. **Soundboard** is how much the body colours and lengthens the sound.
- **Knock** is the metallic bite of loud bass notes. **Mechanics** adds the keybed, damper and pedal noises. **Character** gives each key its own small unevenness, from a perfect machine to a worn piano.

> **TIP:** Press a chord so softly that the hammers don't strike, hold it, and play short notes above: the chord's open strings ring in sympathy. The presets set the part's Voices to 32.

### Ivory knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Piano | Concert – Upright<br>(Concert) | The instrument: a concert grand, a parlour grand or an upright |
| Mic | Player – Audience<br>(Player) | Where you listen from: the bench, inside the lid, or the hall |
| Lid | Closed – Open<br>(Open) | The lid: closed is darker and closer, open is brighter and wider |
| Hammer | 0% – 100%<br>(50%) | The felt: soft and mellow to hard and bright |
| Dynamics | 0% – 100%<br>(60%) | How wide a range of hammer speeds your velocity covers |
| Unison | 0.00× – 3.00×<br>(1.00×) | How far each note's strings are out of tune with each other |
| Stretch | 0.00× – 1.50×<br>(1.00×) | The octave stretch a tuner gives a piano's stiff strings |
| Sustain | 0.50× – 2.00×<br>(1.00×) | Scales how long the strings ring |
| Damper | 0% – 100%<br>(50%) | How fast and firmly the dampers stop a note |
| Resonance | 0% – 100%<br>(50%) | How much the piano rings with itself: open strings and the duplex |
| Soundboard | 0% – 100%<br>(50%) | How much the body colours and lengthens the sound |
| Knock | 0% – 100%<br>(50%) | The metallic bite of loud bass notes |
| Mechanics | 0% – 100%<br>(30%) | Key, damper and pedal noises |
| Character | 0% – 100%<br>(40%) | Key-to-key unevenness: a perfect machine to a worn piano |

<a id="engine-walnut"></a>

### Walnut

The classic three-oscillator monosynth of the 1970s, rebuilt as a polyphonic engine: fat basses, funk, singing leads and brass through a driven four-pole transistor ladder. Each note plays on one of eight voice cards, each with its own small tolerances, so chords breathe as a real polysynth's do. Analog is the clean, flexible one; Walnut costs about three times its CPU.

![](manual/media/engine-walnut.png)

- **Wave 1** and **Wave 2:** **Tri**, **Shark** (shark tooth), **Saw**, **Square**, and the **Wide** and **Narrow** pulses. **Wave 3** has **Rev saw** in place of Shark, and **Noise**. The oscillators run free, so no two attacks are quite alike.
- **Tune 2** and **Tune 3** set oscillators 2 and 3 against oscillator 1, in semitones (Shift-drag for cents): a few cents for a fat unison, −12 for an octave below. **Osc 2** and **Osc 3** are their levels in the mixer; oscillator 1 is always full.
- **Drive** is how hard the mixer drives the filter, from clean to growling. Its top quarter feeds the output back into the mixer, the way the original is overdriven.
- **Cutoff** is set at C3, and **Keytrack** moves it with the keys: 0, 1/3, 2/3 or 1. **Emphasis** is the resonance: it thins the bass as it rises and sings into a sine at the top.
- The filter contour: **Contour** is how far it opens the cutoff, up to 4 octaves. **F.Attack** charges like a capacitor, quick at first; **F.Decay** falls to **F.Sustain** and is also the release after the key. The part's envelope shapes the loudness.
- **Age** is how far the circuits are from ideal: each card's tuning, filter and timing tolerances, slow oscillator drift, drooping low pulses and a little bleed from the other oscillators. At 0 every voice is perfect.

> **TIP:** To play it like the original, set the part's **Release** equal to its **Decay**, as Walnut Bass does (both 0.3 s), and play it in Mono.

### Walnut knobs

| Knob | Range (default) | What it does |
|---|---|---|
| Wave 1 | Tri – Narrow<br>(Saw) | Oscillator 1's wave: triangle, shark tooth, saw, square, or a wide or narrow pulse |
| Wave 2 | Tri – Narrow<br>(Saw) | Oscillator 2's wave: triangle, shark tooth, saw, square, or a wide or narrow pulse |
| Wave 3 | Tri – Noise<br>(Saw) | Oscillator 3's wave (a reverse saw instead of the shark tooth), or pink noise |
| Tune 2 | -24.0st – 24.0st<br>(0.08st) | Oscillator 2's pitch from oscillator 1, in semitones; Shift-drag for cents |
| Tune 3 | -24.0st – 24.0st<br>(-12.0st) | Oscillator 3's pitch from oscillator 1, in semitones; Shift-drag for cents |
| Osc 2 | 0% – 100%<br>(80%) | Oscillator 2's level in the mixer (oscillator 1 is always full) |
| Osc 3 | 0% – 100%<br>(60%) | Oscillator 3's level in the mixer, or the noise's |
| Drive | 0% – 100%<br>(40%) | How hard the mixer drives the filter: clean to growling. The top quarter feeds the output back into the mixer |
| Cutoff | 20.0Hz – 20000Hz<br>(1500Hz) | The ladder filter's cutoff, at C3 (Keytrack moves it with the note) |
| Emphasis | 0% – 100%<br>(20%) | Resonance: thins the bass on the way up and sings into a sine at the top |
| Contour | 0.00oct – 4.00oct<br>(2.00oct) | How far the filter contour opens the cutoff, in octaves |
| F.Attack | 1ms – 10.0s<br>(5ms) | Filter contour attack: a capacitor charging, quick at first |
| F.Decay | 5ms – 20.0s<br>(400ms) | Filter contour decay to the sustain level, and its release after the key |
| F.Sustain | 0% – 100%<br>(30%) | Filter contour level while the key is held |
| Keytrack | 0 – 1<br>(2/3) | How far the cutoff follows the keyboard: none, a third, two thirds or all of it |
| Age | 0% – 100%<br>(50%) | How far the circuits are from ideal: drift, tolerances, wave shapes and bleed. 0 is perfect |

<a id="chapter-4"></a>

<a id="mod"></a>

## 4. Modulation: Sounds that move

Each part has two envelopes, two LFOs and an eight-slot matrix that routes them, and your playing, to the engine's knobs, the level, pan, pitch and the amp envelope's times. Click **Mod** above the cards to see them.

![](manual/media/mod.png)

*Wobble Bass: LFO 1, synced to sixteenths, sweeps Tone; Env 1 drops the pitch into each note; velocity adds Tone.*

### Envelopes (Mod view)

![](manual/media/envelopes.png)

Two envelopes, rows 1 and 2, with **Attack**, **Decay**, **Sustain** and **Release** like the amp envelope. Each note gets its own; they start with the note and release with it. On their own they do nothing: route **Env 1** or **Env 2** somewhere in the matrix.

> **Memo:** Modulation belongs to the part's sound: it travels with part presets, copy and paste.

### LFOs (Mod view)

![](manual/media/lfos.png)

Two low-frequency oscillators, rows 1 and 2, for vibrato, tremolo, wobbles and drift.

| Knob | Range (default) | What it does |
|---|---|---|
| Shape | Sine · Triangle · Saw · Square · S&H | The wave. **S&H** (sample and hold) jumps to a new random value every cycle. |
| Rate | 0.01–50 Hz (2 Hz) | The speed, when **Sync** is Off. |
| Sync | Off · 4 bars … 1/32, T, D | Lock the LFO to the tempo instead: from 4 bars to 1/32 notes, with triplets (T) and dotted values (D). |
| Mode | Voice · Global | **Voice** restarts the LFO with every note, so each note wobbles the same way. **Global** runs one LFO for the whole part, free, across notes. |

The **BPM** field in the LFOs title is the tempo for synced LFOs and the delay. In a DAW the host's tempo wins; the field is for the live app and hosts that send none. Drag it to change it; double-click resets it to 120.

### Matrix (Mod view)

![](manual/media/matrix.png)

Eight routes, one per row: a **source**, a **destination** and an **amount** from −100% to +100%. Click a source or destination to choose it. Drag the amount bar; hold <kbd>Shift</kbd> for fine steps; double-click resets it to 0.

#### Sources

| Source | Value |
|---|---|
| Velocity | How hard the note was played, 0 to 1. |
| Key | The note: 0 at C4, +1 five octaves up, −1 five octaves down. |
| Wheel | The mod wheel (CC 1). |
| Pressure | Aftertouch: channel or per note, whichever is higher. |
| Bright | Brightness: CC 74 or the note's own brightness expression. |
| LFO 1, LFO 2 | The LFOs, −1 to +1. |
| Env 1, Env 2 | The envelopes, 0 to 1. |
| Random | A new random value for each note, −1 to +1. |

#### Destinations

| Destination | At 100% |
|---|---|
| Engine knobs | The full range of the knob, named as on the Engine card. |
| Level | Up to twice as loud, or silent at −100%. |
| Pan | From the centre to one side. |
| Pitch | ±12 semitones. The amount reads in semitones. |
| Attack, Decay, Release | The amp envelope's time ×16 (or ÷16 at −100%). |

### How routes add up

- Routes to the same destination add up. A knob never goes past its own range, however much is routed to it.
- Modulation runs per voice, every 32 samples (0.7 ms at 48 kHz). Level and pan move smoothly, without steps or clicks.
- Modulation moves the sound, not the knobs: what you see is where the knob sits without modulation, and what a DAW automates.

#### Starting points

| Effect | Route |
|---|---|
| Vibrato | LFO 1 (Sine, 5.5 Hz) → Pitch, about +1% (0.12 st) |
| Wheel opens the filter | Wheel → Cutoff, +40% |
| Harder is brighter | Velocity → Cutoff (Analog) or Tone (Sine), +20% |
| Pitch drop into each note | Env 1 (Decay 60 ms, Sustain 0) → Pitch, +50% |
| Notes spread across the stereo field | Key → Pan, +50% |

<a id="chapter-5"></a>

## 5. Effects: Chorus, delay, reverb

A small master rack: a chorus, a stereo delay and a reverb, shared by all parts. Each part decides how much of itself to send to each effect. Click **FX** above the cards to see them.

![](manual/media/fx.png)

*Echo Pluck: the part sends 70% to the delay and 25% to the reverb. The order is Delay, Chorus, Reverb, with the chorus off, so the reverb also hears the echoes.*

### How the rack works

![](manual/media/diagram-3.svg)

- Each effect hears the parts' sends to it, **plus the outputs of the effects before it** in the chain. With Chorus › Delay › Reverb, the reverb also hears the chorus and the echoes.
- The effects are wet only: the dry parts reach the master at their own level, and the effects add to them. **Level** on each effect sets how much of it you hear, and how much it passes on.
- Sends are taken after the part's level, pan and mute: a muted part stops feeding the effects, and its echoes ring out.
- A part that sends nothing is left exactly as it was: not a single sample changes.

### Sends (FX view · per part)

![](manual/media/sends.png)

**Chorus**, **Delay** and **Reverb**: how much of the selected part goes to each effect, 0–100% (0%). Sends belong to the part's sound, so they travel with part presets and copy and paste.

#### The chain order and On

The cards read left to right in chain order. **‹** and **›** in an effect's title move it one place earlier or later. **On** / **Off** switches it; it fades out over 10 ms rather than cutting, and an effect that is off costs nothing. The order is one parameter (**Order**), saved with presets and projects, and automatable.

### Chorus (FX view)

A short delay swept by a slow sine, a quarter cycle apart on the left and right, so the sound widens and shimmers. **Rate** is the sweep's speed (0.05–5 Hz, 0.6 Hz); **Depth** how far it sweeps (50%); **Level** the chorus you hear (50%).

### Delay (FX view)

A stereo echo, up to 4 seconds.

| Knob | Range (default) | What it does |
|---|---|---|
| Time | 10 ms – 4 s (375 ms) | The time between echoes, when Sync is Off. Changing it glides, like tape. |
| Sync | Off · 4 bars … 1/8D | Set the time in notes of the tempo instead. Time is then ignored. |
| Feedback | 0–95% (35%) | How much of each echo comes back as the next one. |
| Damp | 0–100% (30%) | Each repeat is darker than the one before. |
| Ping-pong | Off · On | The echoes bounce from left to right. |
| Level | 0–100% (50%) | The echoes you hear. |

### Reverb (FX view)

A room, from a small booth to a long hall, built from eight feedback delay lines.

| Knob | Range (default) | What it does |
|---|---|---|
| Size | 0–100% (50%) | The size of the room: how far apart the reflections are. |
| Decay | 0.2–20 s (2 s) | The time for the tail to fall 60 dB. |
| Damp | 0–100% (30%) | The highs die away before the lows, like a room with soft walls. |
| Pre-delay | 0–200 ms (10 ms) | A gap before the reverb starts, which keeps the notes clear. |
| Level | 0–100% (50%) | The reverb you hear. |

<a id="chapter-6"></a>

## 6. Presets: Saving sounds

There are two kinds of preset: a **multi** holds the whole synth, all eight parts and the effects; a **part preset** holds one part's sound.

#### The preset menu

- Click the preset name to open the menu: the factory presets, grouped by engine, then yours. It opens at the current preset.
- Each engine's presets sit under its name, in its colour (the accent of its Engine card); the dot before every preset, and before the name in the header, is that colour. Presets that play several engines name them at the right.
- **Save multi** saves the whole synth under a new name. **Save** next to the menu does the same.
- **Open folder** shows your presets in Finder; **Rescan** reads the folder again after you add files.
- Below them, the selected part's actions: **Load into part** (the part presets), **Save part**, and **Init part**, which gives the part a plain sound.
- **‹** and **›** step through the presets in the menu's order.

![](manual/media/menu-crop.png)

### What a preset keeps

- A multi keeps every parameter but the **Tempo** field: loading a preset leaves your BPM alone.
- A part preset, paste and Init part change the part's sound (engine, knobs, envelopes, modulation, sends) and keep its place in the rack: power, channel, key and velocity ranges, mute and solo.
- An amber dot after the preset's name means you changed the sound since loading it. **Save** lights up to keep the change.
- Every factory multi is also a part preset (its parts), in **Load into part**.

### The file format

Presets are small JSON files in `~/Library/Application Support/Synthmorph/Presets` (part presets in `Parts/`). Parameters are stored by id (see the parameter list), and engine knobs by their name in engine units, so presets survive new versions.

```
{ "kind": "multi", "name": "My Pad",
  "params": { "master": -6.0, "p1_attack": 0.6, "p1_send_reverb": 0.5, "reverb_decay": 4.0, ... },
  "macros": [ { "cutoff": 900.0, "detune": 0.15, "filter": 0.0, ... }, ... ] }
```

*Unknown keys are ignored and missing keys take their defaults, so files can be written by hand or by a script.*

### Factory presets

| Preset | Sound | Spectrogram |
|---|---|---|
| Init<br>*Sine* | The starting point: part 1 on the Sine engine, every effect at its default, no sends.<br>Sample: the chords phrase | <img src="media/init-chords.png" width="240"> |
| Soft Organ<br>*Sine* | A sine with its 2nd and 3rd harmonics and a slow swell. Sustains while you hold.<br>Sample: the chords phrase | <img src="media/organ-chords.png" width="240"> |
| Sine Pluck<br>*Sine* | Short and percussive: the note dies away even while you hold it.<br>Sample: the arp phrase | <img src="media/pluck-arp.png" width="240"> |
| Wide Layer<br>*2 parts · Sine + Sine* | Two Sine parts on the same keys, detuned ±7 cents and panned apart. A layer.<br>Sample: the lead phrase | <img src="media/layer-lead.png" width="240"> |
| Glide Lead<br>*Sine* | One voice that slides into every note (Mono, 80 ms glide).<br>Sample: the lead phrase | <img src="media/glide-lead.png" width="240"> |
| Split Bass + Keys<br>*2 parts · Sine + Sine* | A mono bass below C4 and soft keys from C4 up, on one channel. A split.<br>Sample: the split phrase | <img src="media/split-bass-keys.png" width="240"> |
| Wobble Bass<br>*Sine* | A mono bass whose tone wobbles in sixteenths (a synced LFO) and drops into each note; harder notes are brighter.<br>Sample: the bass phrase | <img src="media/wobble-bass.png" width="240"> |
| Chorus Keys<br>*Sine* | Soft sine keys through the chorus, in a small room.<br>Sample: the chords phrase | <img src="media/chorus-keys.png" width="240"> |
| Sub Drop<br>*Sine* | A mono sine boom whose pitch falls an octave into each note (Env 1 to Pitch). Play single low notes.<br>Sample: the hits phrase | <img src="media/sub-drop.png" width="240"> |
| Sine Whistle<br>*Sine* | A pure whistle an octave up, sliding between overlapping notes, with a gentle vibrato.<br>Sample: the lead phrase | <img src="media/sine-whistle.png" width="240"> |
| Tremolo Keys<br>*Sine* | Soft decaying keys pulsing in eighths (a synced LFO on Level); harder notes are brighter.<br>Sample: the pedal phrase | <img src="media/tremolo-keys.png" width="240"> |
| Tin Lullaby<br>*Sine* | Tiny, high plinks an octave up in a dotted-eighth echo, like a wind-up music box.<br>Sample: the nocturne phrase | <img src="media/tin-lullaby.png" width="240"> |
| Robot Chatter<br>*Sine* | Hold a note: its pitch jumps at random in sixteenths and a fast LFO chops it into words.<br>Sample: the drone phrase | <img src="media/robot-chatter.png" width="240"> |
| Velocity Keys<br>*2 parts · Sine + Analog* | A velocity layer: soft notes play sine keys, notes at velocity 90 and up an Analog brass stab.<br>Sample: the dynamics phrase | <img src="media/velocity-keys.png" width="240"> |
| Analog Bass<br>*Analog* | A saw over a square an octave down, plus the sub, through a ladder filter that snaps shut after each note.<br>Sample: the bass phrase | <img src="media/analog-bass.png" width="240"> |
| Saw Lead<br>*Analog* | Two detuned saws, legato with a short glide and a light vibrato.<br>Sample: the lead phrase | <img src="media/saw-lead.png" width="240"> |
| Warm Pad<br>*Analog* | Slow detuned saws through a soft low-pass that opens with the swell and drifts; the notes spread across the stereo field by key.<br>Sample: the chords phrase | <img src="media/warm-pad.png" width="240"> |
| Synth Brass<br>*Analog* | The filter swells open on each chord; harder notes are brighter.<br>Sample: the chords phrase | <img src="media/synth-brass.png" width="240"> |
| Square Pluck<br>*Analog* | A narrow square and a triangle an octave up, plucked by the filter envelope.<br>Sample: the arp phrase | <img src="media/square-pluck.png" width="240"> |
| Echo Pluck<br>*Analog* | A pluck through a dotted-eighth ping-pong delay that feeds the reverb.<br>Sample: the arp phrase | <img src="media/echo-pluck.png" width="240"> |
| Space Pad<br>*Analog* | Slow detuned saws, widened by the chorus, in a long dark hall.<br>Sample: the chords phrase | <img src="media/space-pad.png" width="240"> |
| PWM Strings<br>*Analog* | Two squares whose pulse width an LFO sweeps, chorused: a warm string machine for chords.<br>Sample: the chords phrase | <img src="media/pwm-strings.png" width="240"> |
| Night Wind<br>*Analog* | Noise through a resonant band-pass that drifts and gusts; the key moves it a little. Hold notes.<br>Sample: the drone phrase | <img src="media/night-wind.png" width="240"> |
| Laser Zap<br>*Analog* | A screaming filter that snaps shut while the pitch falls an octave: a zap on every note.<br>Sample: the steps phrase | <img src="media/laser-zap.png" width="240"> |
| Chord Stab<br>*Analog* | Short, bright saw chords that close at once; harder chords are brighter. For off-beat stabs.<br>Sample: the comp phrase | <img src="media/chord-stab.png" width="240"> |
| Noise Snap<br>*Analog* | A noise burst over a falling triangle: a snare-like snap that follows the key.<br>Sample: the beat phrase | <img src="media/noise-snap.png" width="240"> |
| Bass + Pad<br>*3 parts · Analog + Analog + Sine* | A split with a layer: an Analog bass below C4; above it a chorused saw pad and a sine bell an octave up.<br>Sample: the split phrase | <img src="media/bass-pad.png" width="240"> |
| Glass EP<br>*Opal* | The 1980s FM electric piano: a round body pair and a 14:1 tine pair. Harder notes ring the tine.<br>Sample: the dynamics phrase | <img src="media/glass-ep.png" width="240"> |
| Tubular Bell<br>*Opal* | An inharmonic 1 : 3.5 bell whose upper partial fades before the body (C.Decay).<br>Sample: the lead phrase | <img src="media/tubular-bell.png" width="240"> |
| FM Slap Bass<br>*Opal* | A bright, slapped attack that drops to a round low end; Mono.<br>Sample: the bass phrase | <img src="media/fm-slap-bass.png" width="240"> |
| Marimba<br>*Opal* | A 1 : 4 mallet: a short, woody tick over a quickly fading tone.<br>Sample: the arp phrase | <img src="media/marimba.png" width="240"> |
| Crystal Pad<br>*Opal* | Four slightly detuned sines side by side (algorithm 8), slow and wide, through chorus and reverb.<br>Sample: the chords phrase | <img src="media/crystal-pad.png" width="240"> |
| Metal Clang<br>*Opal* | Operator 4 fixed at 1128 Hz over three carriers: the same metallic clang on every key.<br>Sample: the arp phrase | <img src="media/metal-clang.png" width="240"> |
| Opal Horns<br>*Opal* | A 1:1 stack with feedback whose brightness swells in with each chord, with a light vibrato: horns.<br>Sample: the chords phrase | <img src="media/opal-horns.png" width="240"> |
| Teak Block<br>*Opal* | A 1 : 3.5 pair that dies in a quarter second: a hollow wooden block.<br>Sample: the steps phrase | <img src="media/teak-block.png" width="240"> |
| Feedback Lead<br>*Opal* | A buzzy lead an octave down from operator 4 feeding back into a 1:1 stack, gliding between overlapping notes. The mod wheel adds buzz.<br>Sample: the lead phrase | <img src="media/feedback-lead.png" width="240"> |
| Opal Celesta<br>*Opal* | Small, bright bells an octave up whose upper partial fades first.<br>Sample: the cadence phrase | <img src="media/opal-celesta.png" width="240"> |
| Dial Static<br>*Opal* | Full feedback at 16x tears the sound into noise that comes and goes: a radio between stations. Hold notes.<br>Sample: the drone phrase | <img src="media/dial-static.png" width="240"> |
| Nylon<br>*Strand* | A soft pulse plucked over the middle of the string, through the body: a classical guitar.<br>Sample: the arp phrase | <img src="media/nylon.png" width="240"> |
| Steel Pick<br>*Strand* | A noisy pick near the bridge that rings for seconds: an acoustic steel-string guitar.<br>Sample: the chords phrase | <img src="media/steel-pick.png" width="240"> |
| Harp<br>*Strand* | The softest pick, round and long, left to ring after the key is let go; no body.<br>Sample: the arp phrase | <img src="media/harp.png" width="240"> |
| Koto<br>*Strand* | A bright pluck near the bridge, doubled by a second string 6 cents sharp.<br>Sample: the lead phrase | <img src="media/koto.png" width="240"> |
| Muted Bass<br>*Strand* | Short, dark and Mono: a picked, palm-muted bass.<br>Sample: the bass phrase | <img src="media/muted-bass.png" width="240"> |
| Kalimba<br>*Strand* | A stiff, metallic tine: its overtones run sharp (Stiffness), with no body.<br>Sample: the arp phrase | <img src="media/kalimba.png" width="240"> |
| Twelve String<br>*Strand* | A bright, doubled steel course, 8 cents apart and chorused: a twelve-string guitar.<br>Sample: the pedal phrase | <img src="media/twelve-string.png" width="240"> |
| Pizz Strings<br>*Strand* | Short, round plucks through a big body, in a hall: plucked orchestral strings.<br>Sample: the waltz phrase | <img src="media/pizz-strings.png" width="240"> |
| Gut Bass<br>*Strand* | A soft finger over the middle of the string and a deep body: a round upright bass.<br>Sample: the funk phrase | <img src="media/gut-bass.png" width="240"> |
| Bright Dulcimer<br>*Strand* | Hard, bright hammers on doubled strings that ring on after key-up: a hammered dulcimer.<br>Sample: the arp phrase | <img src="media/bright-dulcimer.png" width="240"> |
| Morning Dew<br>*Strand* | Soft, slightly stiff drops an octave up, each panned somewhere new, in a ping-pong echo.<br>Sample: the steps phrase | <img src="media/morning-dew.png" width="240"> |
| Hollow Reed<br>*Prism* | Odd partials only through a fixed formant at 1.5 kHz: a clarinet-like lead. Harder notes are brighter.<br>Sample: the lead phrase | <img src="media/hollow-reed.png" width="240"> |
| Glass Bells<br>*Prism* | Stretched partials, bell-like and inharmonic, whose top closes as each note rings.<br>Sample: the arp phrase | <img src="media/glass-bells.png" width="240"> |
| Comb Sweep<br>*Prism* | A slow LFO slides the comb's notches through a bright pad: a phaser you can watch.<br>Sample: the chords phrase | <img src="media/comb-sweep.png" width="240"> |
| Shimmer Pad<br>*Prism* | 64 partials, each wandering a little in pitch, odd and even spread apart; slow and wide.<br>Sample: the chords phrase | <img src="media/shimmer-pad.png" width="240"> |
| Spectral Pluck<br>*Prism* | A bright spectrum whose upper partials close in 300 ms: a pluck made of partials.<br>Sample: the arp phrase | <img src="media/spectral-pluck.png" width="240"> |
| Even Pipes<br>*Prism* | Mostly even partials through a high formant, in a big room: an airy octave pipe stop.<br>Sample: the chords phrase | <img src="media/even-pipes.png" width="240"> |
| Bronze Gong<br>*Prism* | Squeezed partials that wander and close slowly: a long gong. Play single low notes.<br>Sample: the hits phrase | <img src="media/bronze-gong.png" width="240"> |
| Formant Wah<br>*Prism* | A synced LFO moves the formant through a bright spectrum in eighths: a wah lead, legato.<br>Sample: the riff phrase | <img src="media/formant-wah.png" width="240"> |
| Buzzsaw Bass<br>*Prism* | All 64 partials at once, the top closing fast: a buzzing mono bass. Harder notes are brighter.<br>Sample: the bass phrase | <img src="media/buzzsaw-bass.png" width="240"> |
| Partial Drift<br>*Prism* | Dark partials drifting far apart, odd left and even right, with a comb crawling through them. Hold notes.<br>Sample: the drone phrase | <img src="media/partial-drift.png" width="240"> |
| Spell Synthmorph<br>*Glyph* | Spell mode: each note writes the next letter of SYNTHMORPH on the spectrogram. Play legato; lift every key to start the word again.<br>Sample: the spell phrase | <img src="media/spell-synthmorph.png" width="240"> |
| Heartbeat<br>*Glyph* | A heart drawn again and again while the key is held (Loop).<br>Sample: the lead phrase | <img src="media/heartbeat.png" width="240"> |
| Star Arp<br>*Glyph* | Key mode from the heart on: every key in the octave draws a different shape, read quickly.<br>Sample: the arp phrase | <img src="media/star-arp.png" width="240"> |
| Pixel Rain<br>*Glyph* | A fast, shimmering checkerboard in a long reverb: glittery rain.<br>Sample: the chords phrase | <img src="media/pixel-rain.png" width="240"> |
| Love Letter<br>*Glyph* | Spell mode on LOVE: each note writes the next letter, softly blurred and chorused. Play legato.<br>Sample: the spell phrase | <img src="media/love-letter.png" width="240"> |
| Moon Rise<br>*Glyph* | A crescent moon drawn slowly, tall and blurred, over and over while the key is held, in a long hall.<br>Sample: the drone phrase | <img src="media/moon-rise.png" width="240"> |
| Digit Keys<br>*Glyph* | Key mode from 0: every key in the octave writes its own digit (C is 0, D is 2, G is 7).<br>Sample: the count phrase | <img src="media/digit-keys.png" width="240"> |
| Spiral Loop<br>*Glyph* | A spiral drawn over and over, low and quick, into a dotted echo.<br>Sample: the chords phrase | <img src="media/spiral-loop.png" width="240"> |
| Drawn Bass<br>*Glyph* | A slope read at full speed with the rows packed tight: a buzzing mono bass.<br>Sample: the bass phrase | <img src="media/drawn-bass.png" width="240"> |
| Full Organ<br>*Drawbar* | Drawbars 888 000 000 with chorus and a little drive: the classic jazz and gospel organ.<br>Sample: the chords phrase | <img src="media/full-organ.png" width="240"> |
| Jazz Perc<br>*Drawbar* | 888 000 000 with fast 3rd percussion: it strikes on detached chords, not on tied ones.<br>Sample: the comp phrase | <img src="media/jazz-perc.png" width="240"> |
| Rock Organ<br>*Drawbar* | Every drawbar out, driven hard, with chorus.<br>Sample: the chords phrase | <img src="media/rock-organ.png" width="240"> |
| Flute<br>*Drawbar* | The 8' drawbar alone, with vibrato and no click: soft and pure.<br>Sample: the lead phrase | <img src="media/flute.png" width="240"> |
| Gospel Bass<br>*Drawbar* | 838 000 000 in Mono, for left-hand bass lines.<br>Sample: the bass phrase | <img src="media/gospel-bass.png" width="240"> |
| Chapel Stops<br>*Drawbar* | 608 605 003 with no drive, in a long, high hall: a chapel's stops.<br>Sample: the chords phrase | <img src="media/chapel-stops.png" width="240"> |
| Ballad Perc<br>*Drawbar* | 008 400 000 with slow 2nd percussion and a gentle chorus, for ballad comping.<br>Sample: the cadence phrase | <img src="media/ballad-perc.png" width="240"> |
| Bubble Organ<br>*Drawbar* | 008 804 000, clicky and a little driven, cut short: off-beat bubble chords.<br>Sample: the funk phrase | <img src="media/bubble-organ.png" width="240"> |
| Pipe Whistle<br>*Drawbar* | 000 408 006, only the high drawbars, with deep vibrato and a short glide: a piping whistle.<br>Sample: the riff phrase | <img src="media/pipe-whistle.png" width="240"> |
| Growl Swell<br>*Drawbar* | 888 640 000 with chorus: the mod wheel drives it from warm to a growl.<br>Sample: the swell phrase | <img src="media/growl-swell.png" width="240"> |
| Acid Line<br>*Squelch* | The classic acid line: a saw, high resonance, accents that squeal and slides between overlapping notes.<br>Sample: the acid phrase | <img src="media/acid-line.png" width="240"> |
| Square Acid<br>*Squelch* | The square wave with lower resonance: rounder and darker.<br>Sample: the acid phrase | <img src="media/square-acid.png" width="240"> |
| Rubber Bass<br>*Squelch* | Low resonance, a short decay and no accents: a plain, tight bass.<br>Sample: the bass phrase | <img src="media/rubber-bass.png" width="240"> |
| Acid Scream<br>*Squelch* | Full resonance and drive with strong accents: lead territory.<br>Sample: the acid phrase | <img src="media/acid-scream.png" width="240"> |
| Filter Tide<br>*Squelch* | A bar-long LFO pulls a resonant filter open and shut over held notes.<br>Sample: the drone phrase | <img src="media/filter-tide.png" width="240"> |
| Sub Square<br>*Squelch* | The square, dark and driven, with a short blip of filter: a deep mono bass.<br>Sample: the hits phrase | <img src="media/sub-square.png" width="240"> |
| Acid Rain<br>*Squelch* | Played as chords, each note its own resonant blip, into a dotted-eighth ping-pong echo.<br>Sample: the arp phrase | <img src="media/acid-rain.png" width="240"> |
| Chirp Lead<br>*Squelch* | High resonance, full keytracking and vibrato: a chirping lead that slides between overlapping notes.<br>Sample: the lead phrase | <img src="media/chirp-lead.png" width="240"> |
| Zap Kit<br>*Squelch* | The filter slammed open and shut in 60 ms, ringing: zaps and ticks for drum patterns.<br>Sample: the beat phrase | <img src="media/zap-kit.png" width="240"> |
| Aah Choir<br>*Chorale* | A female choir singing "a", a small section on every note, with reverb.<br>Sample: the chords phrase | <img src="media/aah-choir.png" width="240"> |
| Ooh Pad<br>*Chorale* | A soft, dark male choir on "oo": low tension, a wide ensemble.<br>Sample: the chords phrase | <img src="media/ooh-pad.png" width="240"> |
| Talking Bass<br>*Chorale* | A male voice saying "u-a" on every note of a bass line, in Mono.<br>Sample: the bass phrase | <img src="media/talking-bass.png" width="240"> |
| Soprano Lead<br>*Chorale* | A female lead singing "a-i", the vibrato coming in late.<br>Sample: the lead phrase | <img src="media/soprano-lead.png" width="240"> |
| Robot Speech<br>*Chorale* | A child's voice running through every vowel, with no vibrato or wobble.<br>Sample: the arp phrase | <img src="media/robot-speech.png" width="240"> |
| Monk Drone<br>*Chorale* | A big, dark male section on a low "o", swelling in slowly; hold long notes or fifths.<br>Sample: the drone phrase | <img src="media/monk-drone.png" width="240"> |
| Small Voices<br>*Chorale* | A children's choir that hums, then opens to "a" on every chord; play slow four-part harmony.<br>Sample: the cadence phrase | <img src="media/small-voices.png" width="240"> |
| Hum Pluck<br>*Chorale* | A short hummed "mm", plucked like a string: for arpeggios and fast patterns.<br>Sample: the arp phrase | <img src="media/hum-pluck.png" width="240"> |
| Whisper Pad<br>*Chorale* | A breathy, whispered pad drifting between "a" and "e"; hold soft chords.<br>Sample: the chords phrase | <img src="media/whisper-pad.png" width="240"> |
| Wah Voice<br>*Chorale* | A pressed male voice going "oo-a" on every note, like a wah pedal; play riffs and bend the held notes.<br>Sample: the riff phrase | <img src="media/wah-voice.png" width="240"> |
| Suitcase<br>*Tine* | A tine electric piano with a little bark and a stereo tremolo.<br>Sample: the chords phrase | <img src="media/suitcase.png" width="240"> |
| Bell Keys<br>*Tine* | A glassy tine piano: a bright bell on every note and almost no growl.<br>Sample: the dynamics phrase | <img src="media/bell-keys.png" width="240"> |
| Barking Tines<br>*Tine* | Hard hammers and a lot of bark: soft chords stay round, hard ones growl.<br>Sample: the dynamics phrase | <img src="media/barking-tines.png" width="240"> |
| Reed Piano<br>*Tine* | The reed model, slightly driven, with an amp tremolo.<br>Sample: the chords phrase | <img src="media/reed-piano.png" width="240"> |
| Soft Reed<br>*Tine* | The reed model with soft hammers and a dark tone, for mellow comping.<br>Sample: the arp phrase | <img src="media/soft-reed.png" width="240"> |
| Tine Bass<br>*Tine* | Low tines with growl and little bell, in Mono: a keyboard bass for the left hand.<br>Sample: the bass phrase | <img src="media/tine-bass.png" width="240"> |
| Music Box<br>*Tine* | Tiny chiming tines two octaves up that ring on after you let go: for slow melodies and arpeggios.<br>Sample: the arp phrase | <img src="media/music-box.png" width="240"> |
| Wah Reed<br>*Tine* | A barking reed piano whose tone quacks open on every note: play short, funky stabs.<br>Sample: the funk phrase | <img src="media/wah-reed.png" width="240"> |
| Dream Tines<br>*Tine* | A shimmering, washed-out tine piano that rings long; play slowly and use the sustain pedal.<br>Sample: the pedal phrase | <img src="media/dream-tines.png" width="240"> |
| Round Keys<br>*Tine* | A soft, round tine piano with no growl: for jazz comping behind a soloist.<br>Sample: the comp phrase | <img src="media/round-keys.png" width="240"> |
| Boom Kit<br>*Kit* | A long, low kick, a soft snare and slow hats, for hip-hop.<br>Sample: the beat phrase | <img src="media/boom-kit.png" width="240"> |
| House Kit<br>*Kit* | A short, punchy kick, bright hats and a clap.<br>Sample: the beat phrase | <img src="media/house-kit.png" width="240"> |
| Electro Kit<br>*Kit* | A tight snare, tight hats and higher toms, for electro funk.<br>Sample: the beat phrase | <img src="media/electro-kit.png" width="240"> |
| Sub Kick<br>*Kit* | Only the kick, long and tuned low; the pitch wheel plays its notes.<br>Sample: the beat phrase | <img src="media/sub-kick.png" width="240"> |
| Dusty Kit<br>*Kit* | A dark, dusty kit with a driven kick and dull hats, for lo-fi beats.<br>Sample: the beat phrase | <img src="media/dusty-kit.png" width="240"> |
| Dry Kit<br>*Kit* | Every drum cut as short as it goes, bright and very touch-sensitive: tight and dry.<br>Sample: the beat phrase | <img src="media/dry-kit.png" width="240"> |
| Hall Kit<br>*Kit* | Big, slow drums in a large room: a long snare, deep toms and a washing cymbal.<br>Sample: the beat phrase | <img src="media/hall-kit.png" width="240"> |
| Clank Kit<br>*Kit* | A harsh, metallic kit: a distorted kick, a noisy snare and low, clanging hats.<br>Sample: the beat phrase | <img src="media/clank-kit.png" width="240"> |
| Timbale Kit<br>*Kit* | Everything tuned high and short: the kick a knock, the snare a ringing shell, the toms like hand drums.<br>Sample: the beat phrase | <img src="media/timbale-kit.png" width="240"> |
| Wood Marimba<br>*Hollow* | A small wooden bar struck with a soft mallet.<br>Sample: the arp phrase | <img src="media/wood-marimba.png" width="240"> |
| Glass Bowl<br>*Hollow* | A big glass bowl struck in its centre, ringing long.<br>Sample: the chords phrase | <img src="media/glass-bowl.png" width="240"> |
| Bowed Metal<br>*Hollow* | A bowed metal plate whose material slowly drifts.<br>Sample: the drone phrase | <img src="media/bowed-metal.png" width="240"> |
| Steel Flute<br>*Hollow* | A blown steel tube: metallic and airy.<br>Sample: the lead phrase | <img src="media/steel-flute.png" width="240"> |
| Gong Hit<br>*Hollow* | A big gong, its partials pushed far from harmonic.<br>Sample: the hits phrase | <img src="media/gong-hit.png" width="240"> |
| Thumb Piano<br>*Hollow* | Small plucked metal-wood tongues with a twangy edge: for gentle patterns and arpeggios.<br>Sample: the arp phrase | <img src="media/thumb-piano.png" width="240"> |
| Singing Glass<br>*Hollow* | Glass bowed softly, a pure, singing tone that breathes; hold chords.<br>Sample: the chords phrase | <img src="media/singing-glass.png" width="240"> |
| Wood Pipe<br>*Hollow* | A breathy wooden pipe; play one line, slurring notes into each other.<br>Sample: the breaths phrase | <img src="media/wood-pipe.png" width="240"> |
| Tower Bells<br>*Hollow* | Large church-like bells that ring a long time: play single notes and let them sound.<br>Sample: the hits phrase | <img src="media/tower-bells.png" width="240"> |
| Log Drum<br>*Hollow* | A deep wooden knock with a round pitch: a percussive bass line.<br>Sample: the bass phrase | <img src="media/log-drum.png" width="240"> |
| Murmuration<br>*Swarm* | A wide cloud of saws that folds onto each chord; harder notes scatter wider.<br>Sample: the chords phrase | <img src="media/murmuration.png" width="240"> |
| Hive Lead<br>*Swarm* | A few agitated birds buzzing round the note.<br>Sample: the lead phrase | <img src="media/hive-lead.png" width="240"> |
| Calm Choir<br>*Swarm* | Triangles held close together: a smooth ensemble.<br>Sample: the chords phrase | <img src="media/calm-choir.png" width="240"> |
| Starling Drone<br>*Swarm* | Twelve restless sines swelling in slowly.<br>Sample: the drone phrase | <img src="media/starling-drone.png" width="240"> |
| Dispersal Pad<br>*Swarm* | A dark pad whose chords burst into a cloud when you let go.<br>Sample: the chords phrase | <img src="media/dispersal-pad.png" width="240"> |
| Flock Bass<br>*Swarm* | A thick, slightly detuned saw bass that plucks open on every note; play it in Mono.<br>Sample: the bass phrase | <img src="media/flock-bass.png" width="240"> |
| Homing Pluck<br>*Swarm* | A pluck that starts as a smeared cluster and snaps onto the note: for arpeggios.<br>Sample: the arp phrase | <img src="media/homing-pluck.png" width="240"> |
| Dawn Chorus<br>*Swarm* | High sines that swoop into each note and scatter as you let go, like birds at sunrise; play short notes.<br>Sample: the count phrase | <img src="media/dawn-chorus.png" width="240"> |
| Flutter Strings<br>*Swarm* | A wide, gently fluttering saw ensemble, for chord progressions.<br>Sample: the cadence phrase | <img src="media/flutter-strings.png" width="240"> |
| Locust Rise<br>*Swarm* | A dark cloud that grows brighter and more frantic the longer you hold it: a riser for transitions.<br>Sample: the drone phrase | <img src="media/locust-rise.png" width="240"> |
| Strange Bass<br>*Orbit* | A Rössler orbit with a little chaos: a gritty, alive bass.<br>Sample: the bass phrase | <img src="media/strange-bass.png" width="240"> |
| Butterfly Lead<br>*Orbit* | Lorenz, half tamed and driven: an unstable, vocal lead.<br>Sample: the lead phrase | <img src="media/butterfly-lead.png" width="240"> |
| Circuit Drone<br>*Orbit* | The double scroll barely held, its chaos drifting on a slow LFO.<br>Sample: the drone phrase | <img src="media/circuit-drone.png" width="240"> |
| Period Doubling<br>*Orbit* | Each note splits into sub-harmonics as it holds (Env 1 raises Chaos).<br>Sample: the chords phrase | <img src="media/period-doubling.png" width="240"> |
| Spark Pluck<br>*Orbit* | A short pluck whose attack sparks and crackles before it settles on the note: for arpeggios.<br>Sample: the arp phrase | <img src="media/spark-pluck.png" width="240"> |
| Scroll Bass<br>*Orbit* | A driven, squelchy bass that slides between overlapping notes; accents open it up.<br>Sample: the acid phrase | <img src="media/scroll-bass.png" width="240"> |
| Storm Pad<br>*Orbit* | A dark, rumbling pad that slowly turns turbulent and calm again; hold chords.<br>Sample: the chords phrase | <img src="media/storm-pad.png" width="240"> |
| Static Hits<br>*Orbit* | Short, crackling chaotic blips with only a hint of pitch: percussion for sequences.<br>Sample: the steps phrase | <img src="media/static-hits.png" width="240"> |
| Tame Keys<br>*Orbit* | Clean, organ-like keys when played softly that turn rough and unstable when hit hard.<br>Sample: the dynamics phrase | <img src="media/tame-keys.png" width="240"> |
| Velvet Ensemble<br>*Velvet* | Violin and cello through the full ensemble: the classic string machine.<br>Sample: the chords phrase | <img src="media/velvet-ensemble.png" width="240"> |
| Slow Swell<br>*Velvet* | Viola and cello behind a dark Tone, swelling in and dying away slowly.<br>Sample: the drone phrase | <img src="media/slow-swell.png" width="240"> |
| Bright Section<br>*Velvet* | Violin and viola with Body up and Tone open, a quicker bow.<br>Sample: the chords phrase | <img src="media/bright-section.png" width="240"> |
| Cello Bass<br>*Velvet* | The cello register alone, dark and round, mono with a short glide.<br>Sample: the bass phrase | <img src="media/cello-bass.png" width="240"> |
| Solo Viola<br>*Velvet* | The viola alone, narrow, with a soloist's vibrato from LFO 1.<br>Sample: the lead phrase | <img src="media/solo-viola.png" width="240"> |
| Shimmer Strings<br>*Velvet* | A nasal, shimmering string pad, its pulse width sweeping under a deep chorus; hold chords.<br>Sample: the chords phrase | <img src="media/shimmer-strings.png" width="240"> |
| String Stabs<br>*Velvet* | Short, bright string hits: play rhythmic stabs and chords.<br>Sample: the funk phrase | <img src="media/string-stabs.png" width="240"> |
| Static Strings<br>*Velvet* | The string machine with its chorus off: a flat, buzzy, organ-like tone for comping.<br>Sample: the comp phrase | <img src="media/static-strings.png" width="240"> |
| Pizzicato<br>*Velvet* | Short plucked strings with a woody body: for arpeggios and staccato lines.<br>Sample: the arp phrase | <img src="media/pizzicato.png" width="240"> |
| Tidal Strings<br>*Velvet* | A string pad that slowly brightens and darkens like waves; hold long notes.<br>Sample: the drone phrase | <img src="media/tidal-strings.png" width="240"> |
| Scan Pad<br>*Scan* | Classic swept from sine toward saw by a slow Env 1, Osc 2 a little ahead.<br>Sample: the chords phrase | <img src="media/scan-pad.png" width="240"> |
| Vowel Bass<br>*Scan* | The Formant bank thrown through its vowels on every note, the filter opening with it.<br>Sample: the bass phrase | <img src="media/vowel-bass.png" width="240"> |
| Digital Bells<br>*Scan* | The Harmonic bank in Step mode: harder notes pick brighter waves.<br>Sample: the arp phrase | <img src="media/digital-bells.png" width="240"> |
| Sync Lead<br>*Scan* | The Sync bank swept by a slow LFO, Osc 2 detuned, mono with glide.<br>Sample: the lead phrase | <img src="media/sync-lead.png" width="240"> |
| Fold Sweep<br>*Scan* | The Fold bank breathing on a very slow, free-running LFO.<br>Sample: the drone phrase | <img src="media/fold-sweep.png" width="240"> |
| Fold Growl<br>*Scan* | A growling bass that wobbles in time with the tempo; play it in Mono.<br>Sample: the bass phrase | <img src="media/fold-growl.png" width="240"> |
| Stepped Pulse<br>*Scan* | Pulse waves that change shape at random on every sixteenth: a restless, glitchy arpeggio.<br>Sample: the arp phrase | <img src="media/stepped-pulse.png" width="240"> |
| Vowel Mist<br>*Scan* | A soft, vocal pad whose vowels drift slowly; play slow chord changes.<br>Sample: the cadence phrase | <img src="media/vowel-mist.png" width="240"> |
| Table Organ<br>*Scan* | A steady, organ-like tone with a swirling stereo spin: for comping chords.<br>Sample: the comp phrase | <img src="media/table-organ.png" width="240"> |
| Sync Brass<br>*Scan* | A brassy, biting synth stab that blares on hard notes and stays mellow on soft ones.<br>Sample: the dynamics phrase | <img src="media/sync-brass.png" width="240"> |
| Kink Bass<br>*Kink* | A bent saw that snaps open and closes fast: a round, plucky bass.<br>Sample: the bass phrase | <img src="media/kink-bass.png" width="240"> |
| Phase Brass<br>*Kink* | Two saws 8 cents apart whose bend swells in, then settles: brass.<br>Sample: the chords phrase | <img src="media/phase-brass.png" width="240"> |
| Reso Sweep<br>*Kink* | A resonant wave whose peak climbs slowly: a filter sweep with no filter.<br>Sample: the chords phrase | <img src="media/reso-sweep.png" width="240"> |
| Alternate Keys<br>*Kink* | Square and double sine on alternate cycles: hollow, organ-ish keys.<br>Sample: the arp phrase | <img src="media/alternate-keys.png" width="240"> |
| Ring Bell<br>*Kink* | A resonant wave ring-modulated by a saw an octave up: a metallic bell.<br>Sample: the lead phrase | <img src="media/ring-bell.png" width="240"> |
| Bent Lead<br>*Kink* | A saw-pulse wave whose bend swells in after each note starts, mono with a short glide and a light vibrato.<br>Sample: the lead phrase | <img src="media/bent-lead.png" width="240"> |
| Reso Pluck<br>*Kink* | A resonant wave bent hard and let go at once: a hollow, ringing pluck that brightens as you play harder.<br>Sample: the arp phrase | <img src="media/reso-pluck.png" width="240"> |
| Phase Strings<br>*Kink* | Two detuned saws whose bend opens slowly and breathes with LFO 2: a soft, chorused string pad.<br>Sample: the chords phrase | <img src="media/phase-strings.png" width="240"> |
| Phase Organ<br>*Kink* | Two nearly pure lines an octave and a fifth apart with a click of bend on each key: a chorused organ.<br>Sample: the comp phrase | <img src="media/phase-organ.png" width="240"> |
| Ring Drone<br>*Kink* | Two resonant lines a fifth apart, ring-modulated, their bend and ring moved by slow LFOs: hold notes and let it turn.<br>Sample: the drone phrase | <img src="media/ring-drone.png" width="240"> |
| Compass Pad<br>*Compass* | Saw, vowel, organ and a glassy edge, circled once every 8 seconds.<br>Sample: the drone phrase | <img src="media/compass-pad.png" width="240"> |
| Vowel Drift<br>*Compass* | Three vowels and a reed blended along a figure of eight: one voice changing.<br>Sample: the chords phrase | <img src="media/vowel-drift.png" width="240"> |
| Sweep Bass<br>*Compass* | A saw that sweeps down to a round sine on every note: bright attack, deep body.<br>Sample: the bass phrase | <img src="media/sweep-bass.png" width="240"> |
| Spinning Glass<br>*Compass* | Four bright waves walked round the diamond twice a second: a rhythmic shimmer.<br>Sample: the arp phrase | <img src="media/spinning-glass.png" width="240"> |
| Wander Keys<br>*Compass* | Square, organ, reed and a vowel on a random road, with a light vibrato.<br>Sample: the lead phrase | <img src="media/wander-keys.png" width="240"> |
| Compass Lead<br>*Compass* | Each note starts on a reed and settles toward saw and square while LFO 1 sways it side to side: a mono lead.<br>Sample: the lead phrase | <img src="media/compass-lead.png" width="240"> |
| Dust Storm<br>*Compass* | Noise, two vowels and a sine on a slow random road through a resonant filter: a gusty texture for held notes.<br>Sample: the drone phrase | <img src="media/dust-storm.png" width="240"> |
| Diamond Bass<br>*Compass* | Saw, square, pulse and organ circled fast under a squelchy filter that snaps open on each note; overlap notes to slide.<br>Sample: the acid phrase | <img src="media/diamond-bass.png" width="240"> |
| Tilt Organ<br>*Compass* | Organ, sine and triangle rocked from side to side over a second and a half: a moving, chorused organ.<br>Sample: the comp phrase | <img src="media/tilt-organ.png" width="240"> |
| Compass Brass<br>*Compass* | A bright edge falling to saw once per note while the filter swells: a soft brass section; play harder to open it.<br>Sample: the chords phrase | <img src="media/compass-brass.png" width="240"> |
| Concert Grand<br>*Hammer* | The reference grand: soft notes round, hard ones bright, a halo of open strings.<br>Sample: the dynamics phrase | <img src="media/concert-grand.png" width="240"> |
| Bright Grand<br>*Hammer* | Harder hammers and an open lid: a pop and rock piano that cuts through.<br>Sample: the chords phrase | <img src="media/bright-grand.png" width="240"> |
| Upright<br>*Hammer* | A home upright: stiffer strings, a smaller body, shorter notes.<br>Sample: the pedal phrase | <img src="media/upright.png" width="240"> |
| Felt Piano<br>*Hammer* | Soft felt and a closed lid: the quiet, intimate piano, with a big pedal halo.<br>Sample: the pedal phrase | <img src="media/felt-piano.png" width="240"> |
| Honky Keys<br>*Hammer* | An upright with its strings 14 cents apart: the saloon honky-tonk.<br>Sample: the split phrase | <img src="media/honky-keys.png" width="240"> |
| Mist Piano<br>*Hammer* | A soft grand far back in a big room, its open strings and echoes ringing on: for slow, quiet playing.<br>Sample: the nocturne phrase | <img src="media/mist-piano.png" width="240"> |
| Tack Piano<br>*Hammer* | An upright with hard hammers, stiff, slightly sour strings and short notes: bright and percussive.<br>Sample: the comp phrase | <img src="media/tack-piano.png" width="240"> |
| Wire Bells<br>*Hammer* | The stiffest strings struck hard an octave up: piano notes that ring like bells, with echoes.<br>Sample: the arp phrase | <img src="media/wire-bells.png" width="240"> |
| Rising Keys<br>*Hammer* | A grand with a slow attack that hides the hammer, so chords swell in; chorused, in a big room.<br>Sample: the chords phrase | <img src="media/rising-keys.png" width="240"> |
| Grand Bass<br>*Hammer* | The grand's low strings with a strong body and fast dampers: a piano bass line.<br>Sample: the bass phrase | <img src="media/grand-bass.png" width="240"> |
| Funk Clav<br>*Snap* | The bright upper pickup with a little felt and a firm key-up thump; press harder to bend it sharp.<br>Sample: the funk phrase | <img src="media/funk-clav.png" width="240"> |
| Auto Wah Clav<br>*Snap* | The round pickup through a wah that opens on every note; the wheel is the pedal.<br>Sample: the funk phrase | <img src="media/auto-wah-clav.png" width="240"> |
| Muted Snap<br>*Snap* | The felt strip down and the soft tone switch: short, woody plucks.<br>Sample: the arp phrase | <img src="media/muted-snap.png" width="240"> |
| Clav Bass<br>*Snap* | One voice on the round pickup with a shorter ring, for clipped basslines.<br>Sample: the bass phrase | <img src="media/clav-bass.png" width="240"> |
| Thin Clav<br>*Snap* | Both pickups out of phase and pushed a little: the hollow, cutting rhythm sound.<br>Sample: the chords phrase | <img src="media/thin-clav.png" width="240"> |
| Wah Lead<br>*Snap* | The lower pickup driven, one note at a time, with LFO 1 rocking the wah: a talking lead.<br>Sample: the lead phrase | <img src="media/wah-lead.png" width="240"> |
| Fuzz Snap<br>*Snap* | Both pickups, bright and struck hard, pushed all the way into the amp: a gritty rock clav.<br>Sample: the riff phrase | <img src="media/fuzz-snap.png" width="240"> |
| Open Ring<br>*Snap* | Soft tone, no felt and a long ring: a dark, harp-like keyboard for arpeggios under the pedal.<br>Sample: the pedal phrase | <img src="media/open-ring.png" width="240"> |
| Felt Tap<br>*Snap* | Fully muted and struck hard, with a loud knock on key-up: a dry, echoed tick for rhythm parts.<br>Sample: the steps phrase | <img src="media/felt-tap.png" width="240"> |
| Step Wah<br>*Snap* | The hollow pickups with the wah jumping to a new place every sixteenth: a stuttering funk rhythm.<br>Sample: the funk phrase | <img src="media/step-wah.png" width="240"> |
| Concert Harpsichord<br>*Quill* | Both 8' choirs and the 4', staggered and a little apart, with the case ringing: the full instrument.<br>Sample: the arp phrase | <img src="media/concert-harpsichord.png" width="240"> |
| Single Eight<br>*Quill* | One 8' choir and a clear jack tock: the clean continuo sound.<br>Sample: the chords phrase | <img src="media/single-eight.png" width="240"> |
| Lute Stop<br>*Quill* | One 8' plucked near the end of the string: thin, nasal and buzzy.<br>Sample: the lead phrase | <img src="media/lute-stop.png" width="240"> |
| Buff Pizzicato<br>*Quill* | Both 8' choirs muted by felt: a short, dry pluck.<br>Sample: the bass phrase | <img src="media/buff-pizzicato.png" width="240"> |
| Sixties Pop<br>*Quill* | An 8' and a 4' with a hard quill, wide apart and chorused: the pop-record harpsichord.<br>Sample: the chords phrase | <img src="media/sixties-pop.png" width="240"> |
| Little Spinet<br>*Quill* | The 4' alone played an octave down, with a small case: a thin, bright little harpsichord.<br>Sample: the lead phrase | <img src="media/little-spinet.png" width="240"> |
| Wide Shimmer<br>*Quill* | All three registers far apart and ringing long, chorused and echoed: a shimmering wash for slow chords.<br>Sample: the cadence phrase | <img src="media/wide-shimmer.png" width="240"> |
| Continuo Bass<br>*Quill* | Both 8' choirs nearly in tune with a soft quill and a big case: a full harpsichord bass line.<br>Sample: the bass phrase | <img src="media/continuo-bass.png" width="240"> |
| Quill Scratch<br>*Quill* | A hard quill on half-buffed strings, all scratch and knock: short, percussive notes for rhythm.<br>Sample: the funk phrase | <img src="media/quill-scratch.png" width="240"> |
| Soft Leather<br>*Quill* | Leather plectra that answer the touch: soft notes dark and quiet, hard ones bright and loud.<br>Sample: the dynamics phrase | <img src="media/soft-leather.png" width="240"> |
| Ballad Vibes<br>*Vibe* | Soft yarn mallets, the tubes up and the motor turning: the warm, pulsing jazz-ballad vibraphone.<br>Sample: the chords phrase | <img src="media/ballad-vibes.png" width="240"> |
| Dry Vibes<br>*Vibe* | Harder mallets, the motor off and a quick damper: the dry bebop sound.<br>Sample: the lead phrase | <img src="media/dry-vibes.png" width="240"> |
| Slow Motor<br>*Vibe* | A slow, deep motor with each note pulsing at its own speed, and a long ring.<br>Sample: the chords phrase | <img src="media/slow-motor.png" width="240"> |
| Glockenspiel<br>*Vibe* | Steel bars and hard mallets an octave up: bright, bell-like and sparkling.<br>Sample: the arp phrase | <img src="media/glockenspiel.png" width="240"> |
| Celesta Box<br>*Vibe* | Steel bars with soft mallets, few overtones and a short ring: a music box.<br>Sample: the arp phrase | <img src="media/celesta-box.png" width="240"> |
| Halo Bars<br>*Vibe* | Soft mallets under a slow attack and a long ring, the motor turning: vibes that bloom like a pad.<br>Sample: the chords phrase | <img src="media/halo-bars.png" width="240"> |
| Hollow Bars<br>*Vibe* | Hard mallets on the middle of the bars with little tube and no motor: hollow, knocking tones.<br>Sample: the riff phrase | <img src="media/hollow-bars.png" width="240"> |
| Fast Tremolo<br>*Vibe* | The motor at full speed and depth with every note in step: a fast, pulsing tremolo.<br>Sample: the comp phrase | <img src="media/fast-tremolo.png" width="240"> |
| Low Bars<br>*Vibe* | Low bars with soft mallets, the tubes up and a short ring: a round mallet bass.<br>Sample: the bass phrase | <img src="media/low-bars.png" width="240"> |
| Ice Drops<br>*Vibe* | Steel bars struck hard an octave up, each note thrown to a random place and echoed.<br>Sample: the steps phrase | <img src="media/ice-drops.png" width="240"> |
| Concert Flute<br>*Breath* | A focused flute played legato, with a breath vibrato from LFO 1 and aftertouch on Breath.<br>Sample: the lead phrase | <img src="media/concert-flute.png" width="240"> |
| Low Clarinet<br>*Breath* | The clarinet an octave down, blown firmly: hollow and woody, with odd harmonics.<br>Sample: the lead phrase | <img src="media/low-clarinet.png" width="240"> |
| Pan Pipes<br>*Breath* | A stopped pipe blown anew on every note: a strong chiff, breath noise and a big room.<br>Sample: the breaths phrase | <img src="media/pan-pipes.png" width="240"> |
| Shakuhachi Air<br>*Breath* | A breathy flute an octave down, slow to speak, with lots of air; the wheel overblows it.<br>Sample: the breaths phrase | <img src="media/shakuhachi-air.png" width="240"> |
| Breath Pad<br>*Breath* | Flutes in chords that swell in and fade out slowly, airy and chorused.<br>Sample: the chords phrase | <img src="media/breath-pad.png" width="240"> |
| Jazz Flute<br>*Breath* | A flute blown hard and breathy, with vibrato; press harder (aftertouch) to push it toward overblowing.<br>Sample: the riff phrase | <img src="media/jazz-flute.png" width="240"> |
| Clarinet Choir<br>*Breath* | Clarinets in chords, blown in softly and chorused: a woodwind section for slow harmony.<br>Sample: the cadence phrase | <img src="media/clarinet-choir.png" width="240"> |
| Woody Bass<br>*Breath* | A low clarinet with a stiff reed and a dark bore, tongued hard: a woody, reedy bass line.<br>Sample: the bass phrase | <img src="media/woody-bass.png" width="240"> |
| Chiff Pipes<br>*Breath* | Pan pipes tongued as hard as they go, short and echoed: puffs of pitched air for short notes.<br>Sample: the count phrase | <img src="media/chiff-pipes.png" width="240"> |
| Bottle Blow<br>*Breath* | A pipe blown too softly, so the tone comes and goes in the air with slow LFOs: hold long notes.<br>Sample: the drone phrase | <img src="media/bottle-blow.png" width="240"> |
| Solo Violin<br>*Bow* | A violin played legato near the bridge, with a small vibrato and aftertouch digging the bow in.<br>Sample: the lead phrase | <img src="media/solo-violin.png" width="240"> |
| Cello<br>*Bow* | The cello body, a warmer string and a slower bow; the wheel swells the bow speed.<br>Sample: the bowing phrase | <img src="media/cello.png" width="240"> |
| Pizz Bass<br>*Bow* | The bass body with the shortest bow and a hard bite: a short stroke that rings on like a pizzicato.<br>Sample: the bass phrase | <img src="media/pizz-bass.png" width="240"> |
| Ponticello<br>*Bow* | A heavy bow right at the bridge: glassy, thin and full of high harmonics.<br>Sample: the lead phrase | <img src="media/ponticello.png" width="240"> |
| Muted Violin<br>*Bow* | Con sordino: a light bow over the fingerboard through a lower, darker body.<br>Sample: the lead phrase | <img src="media/muted-violin.png" width="240"> |
| String Quartet<br>*Bow* | Viola bodies in chords, bowed in and lifted slowly with a little rosin, in a room.<br>Sample: the chords phrase | <img src="media/string-quartet.png" width="240"> |
| Tremolo Bows<br>*Bow* | Viola bodies in chords, the bow shaking ten times a second: a nervous string tremolo.<br>Sample: the chords phrase | <img src="media/tremolo-bows.png" width="240"> |
| Arco Bass<br>*Bow* | A bowed double bass, mono, with a quick bow-in and a bite on hard notes.<br>Sample: the bass phrase | <img src="media/arco-bass.png" width="240"> |
| Flautando<br>*Bow* | A light, slow bow over the fingerboard: airy, soft chords. The wheel swells the bow speed.<br>Sample: the swell phrase | <img src="media/flautando.png" width="240"> |
| Col Legno<br>*Bow* | The bow tapped on the string near the bridge: a dry knock with a short ring.<br>Sample: the arp phrase | <img src="media/col-legno.png" width="240"> |
| Grit Drone<br>*Bow* | A heavy, rosiny bow at the bridge that slowly wanders and swells, the open strings ringing along. Hold one or two notes.<br>Sample: the drone phrase | <img src="media/grit-drone.png" width="240"> |
| Bongo Ping<br>*Fold* | A pinged gate on a lightly folded tone, the modulator a fifth up: each hit opens it as far as it is struck.<br>Sample: the steps phrase | <img src="media/bongo-ping.png" width="240"> |
| Folded Bass<br>*Fold* | A mono bass held open, folded and tilted for even harmonics over a modulator an octave down.<br>Sample: the bass phrase | <img src="media/folded-bass.png" width="240"> |
| Clang Bell<br>*Fold* | Deep FM from a modulator at seven times the note and a little sharp, pinged with a long decay.<br>Sample: the arp phrase | <img src="media/clang-bell.png" width="240"> |
| Growl Lead<br>*Fold* | A legato lead whose modulator churns the fold while LFO 1 sweeps it slowly.<br>Sample: the lead phrase | <img src="media/growl-lead.png" width="240"> |
| Wood Drone<br>*Fold* | A slow swell of soft folds over a beating modulator an octave down, in a long reverb.<br>Sample: the chords phrase | <img src="media/wood-drone.png" width="240"> |
| Vactrol Pluck<br>*Fold* | A soft triangle pluck: the gate closes only the tone while the part's envelope lets each note fall away.<br>Sample: the arp phrase | <img src="media/vactrol-pluck.png" width="240"> |
| Folded Pad<br>*Fold* | A slow pad held open, folds breathing in and out over a beating modulator, through the chorus.<br>Sample: the cadence phrase | <img src="media/folded-pad.png" width="240"> |
| Ping Bass<br>*Fold* | A pinged mono bass: each note strikes the gate as hard as it is played, so accents bite.<br>Sample: the acid phrase | <img src="media/ping-bass.png" width="240"> |
| Tin Drum<br>*Fold* | A short, tinny metal hit from deep FM at seven times the note and a resonant gate that snaps shut.<br>Sample: the funk phrase | <img src="media/tin-drum.png" width="240"> |
| Static Garden<br>*Fold* | A restless held texture: a square modulator two octaves down chops and folds the tone while its tuning jumps every sixteenth.<br>Sample: the drone phrase | <img src="media/static-garden.png" width="240"> |
| Hard Sync Lead<br>*Rip* | The classic sync lead: the peak tears down on the first note of each phrase, legato with glide and a touch of drive.<br>Sample: the lead phrase | <img src="media/hard-sync-lead.png" width="240"> |
| Rip Bass<br>*Rip* | A mono bass that rips down an octave and a half on every note, harder with velocity, over a sub square.<br>Sample: the bass phrase | <img src="media/rip-bass.png" width="240"> |
| Rising Sync<br>*Rip* | A pulse whose peak dips at the start of each note and climbs back into it.<br>Sample: the lead phrase | <img src="media/rising-sync.png" width="240"> |
| Brass Stab<br>*Rip* | Poly stabs with a short rip and the master mixed in for body.<br>Sample: the chords phrase | <img src="media/brass-stab.png" width="240"> |
| Ring Mod Bell<br>*Rip* | A triangle synced a twelfth up and ring-modulated by the master: a metallic bell.<br>Sample: the arp phrase | <img src="media/ring-mod-bell.png" width="240"> |
| Slow Tear<br>*Rip* | A pad whose sync peak rises over two seconds and sinks back over three, slowly drifting.<br>Sample: the chords phrase | <img src="media/slow-tear.png" width="240"> |
| Zap Pluck<br>*Rip* | A narrow pulse ripped down three octaves in 80 ms: a zapping pluck for arpeggios.<br>Sample: the arp phrase | <img src="media/zap-pluck.png" width="240"> |
| Bite Keys<br>*Rip* | Keys that stay round when played softly and rip open when hit hard.<br>Sample: the dynamics phrase | <img src="media/bite-keys.png" width="240"> |
| Random Rip<br>*Rip* | A held note whose sync jumps somewhere new every sixteenth: a chattering, stepped timbre over a steady pitch.<br>Sample: the drone phrase | <img src="media/random-rip.png" width="240"> |
| Torn Lead<br>*Rip* | A driven pulse lead with a sub and resonance, legato with glide, a vibrato and a slowly walking sync.<br>Sample: the riff phrase | <img src="media/torn-lead.png" width="240"> |
| Glass Cloud<br>*Grain* | Long glass grains, lightly sprayed and detuned and panned wide: a shimmering pad.<br>Sample: the chords phrase | <img src="media/glass-cloud.png" width="240"> |
| Choir Drift<br>*Grain* | The choir source scanned slowly while LFO 1 walks the vowels, in a long reverb.<br>Sample: the drone phrase | <img src="media/choir-drift.png" width="240"> |
| Bell Dust<br>*Grain* | Sparse, short bell grains at random times and places, some an octave off, through a delay.<br>Sample: the arp phrase | <img src="media/bell-dust.png" width="240"> |
| Morph Pad<br>*Grain* | Env 1 carries each chord's grains from Morph's sine towards its saw.<br>Sample: the chords phrase | <img src="media/morph-pad.png" width="240"> |
| Air Texture<br>*Grain* | Tiny, dense, irregular grains of breath noise, half of them backwards.<br>Sample: the drone phrase | <img src="media/air-texture.png" width="240"> |
| Formant Voice<br>*Grain* | Synchronous grains of the choir: a buzzy singing lead whose vowels LFO 1 walks across notes.<br>Sample: the lead phrase | <img src="media/formant-voice.png" width="240"> |
| Grain Bass<br>*Grain* | Synchronous grains of the pulse source as a mono bass, the formant kicked up at the start of each note.<br>Sample: the bass phrase | <img src="media/grain-bass.png" width="240"> |
| Dusty Organ<br>*Grain* | An organ remade from dense, smooth grains, a little sprayed and detuned: worn and warm.<br>Sample: the comp phrase | <img src="media/dusty-organ.png" width="240"> |
| Frozen Strings<br>*Grain* | Long, swelling string grains, some backwards, scanning slowly: chords that hang in the air.<br>Sample: the chords phrase | <img src="media/frozen-strings.png" width="240"> |
| Tape Stutter<br>*Grain* | Eight long choir grains a second in strict time, half of them backwards: a stuttering tape loop.<br>Sample: the lead phrase | <img src="media/tape-stutter.png" width="240"> |
| Octave Halo<br>*Grain* | Organ grains sprayed wide and detuned, most of them an octave up or down: a slow, shimmering halo.<br>Sample: the drone phrase | <img src="media/octave-halo.png" width="240"> |
| Square Lead<br>*Pixel* | The chip lead: a 25 % pulse doubled 8 cents up, mono, with a light vibrato.<br>Sample: the lead phrase | <img src="media/square-lead.png" width="240"> |
| Triangle Bass<br>*Pixel* | The stepped 4-bit triangle, crushed to 4 bits: a gritty, round bass.<br>Sample: the bass phrase | <img src="media/triangle-bass.png" width="240"> |
| Tracker Chord<br>*Pixel* | One key plays a major chord as a 50 Hz arpeggio on a thin 12.5 % pulse.<br>Sample: the arp phrase | <img src="media/tracker-chord.png" width="240"> |
| Sync Sweep<br>*Pixel* | A synced saw that Env 1 tears open at the start of every note.<br>Sample: the lead phrase | <img src="media/sync-sweep.png" width="240"> |
| Laser Coin<br>*Pixel* | A square that drops two octaves into each note in 80 ms, held at 11 kHz.<br>Sample: the arp phrase | <img src="media/laser-coin.png" width="240"> |
| Noise Kit<br>*2 parts · Pixel + Pixel* | Noise drums split at the closed hat: hiss for the kick, snare and clap, the short metallic loop for the hats and cymbal, each hit dropping into its pitch.<br>Sample: the beat phrase | <img src="media/noise-kit.png" width="240"> |
| Bit Bells<br>*Pixel* | A square ring-modulated a twelfth up: clangy chip bells that ring out.<br>Sample: the cadence phrase | <img src="media/bit-bells.png" width="240"> |
| Pulse Pad<br>*Pixel* | A free pulse whose width LFO 1 sweeps, doubled 12 cents up and swelling in: a chip pad.<br>Sample: the chords phrase | <img src="media/pulse-pad.png" width="240"> |
| Bit Bass<br>*Pixel* | A crunchy saw bass at 6 bits and 16 kHz, each note dropping a fifth into pitch; slides glide.<br>Sample: the acid phrase | <img src="media/bit-bass.png" width="240"> |
| Zap Toms<br>*Pixel* | The stepped triangle dropping an octave and a half into each hit: chip toms.<br>Sample: the steps phrase | <img src="media/zap-toms.png" width="240"> |
| Power Up<br>*Pixel* | A 25 % pulse that climbs two octaves into each note while flipping to its octave: a power-up jingle.<br>Sample: the count phrase | <img src="media/power-up.png" width="240"> |
| Count In<br>*Lexi* | Cycle from One with a Count of 4: four notes say one, two, three, four, each sung on its note.<br>Sample: the count phrase | <img src="media/count-in.png" width="240"> |
| Robot Hello<br>*Lexi* | A flat, monotone hello on every note from an impulse buzz on 6 bits.<br>Sample: the lead phrase | <img src="media/robot-hello.png" width="240"> |
| Ooh Machine<br>*Lexi* | A looping ooh on a saw buzz with breath, swelling into chords: a choir of robots.<br>Sample: the chords phrase | <img src="media/ooh-machine.png" width="240"> |
| Speak Keys<br>*Lexi* | Key mode: every key of the octave speaks its own word, short and dry at 8 kHz.<br>Sample: the arp phrase | <img src="media/speak-keys.png" width="240"> |
| Morph Scrub<br>*Lexi* | Morph slowed to a quarter and looped while LFO 1 scrubs where it starts.<br>Sample: the drone phrase | <img src="media/morph-scrub.png" width="240"> |
| Big Voice<br>*Lexi* | A giant saying no on every note: big, dark formants on a saw buzz, mono.<br>Sample: the bass phrase | <img src="media/big-voice.png" width="240"> |
| Yeah Lead<br>*Lexi* | Yeah as a legato lead on a crunchy impulse buzz, with a vibrato and an echo.<br>Sample: the lead phrase | <img src="media/yeah-lead.png" width="240"> |
| Hush Choir<br>*Lexi* | A whispered ah looping in chords: all breath, a small bright voice.<br>Sample: the cadence phrase | <img src="media/hush-choir.png" width="240"> |
| Beat Talk<br>*Lexi* | Key mode spoken fast and cut short at 6 kHz and 6 bits: every key a talking drum.<br>Sample: the beat phrase | <img src="media/beat-talk.png" width="240"> |
| Go Stop<br>*Lexi* | Cycle mode with a Count of 2: go, stop, go, stop, sung slowly with a big contour.<br>Sample: the steps phrase | <img src="media/go-stop.png" width="240"> |
| Theremin<br>*Ether* | The theremin: a legato hand that swoops and overshoots each leap, and a vibrato that grows in after half a second. The wheel widens it.<br>Sample: the swoop phrase | <img src="media/theremin.png" width="240"> |
| Space Signal<br>*Ether* | The 1950s flying saucer: a warm, thick theremin with a wide, fast vibrato through dripping springs.<br>Sample: the swoop phrase | <img src="media/space-signal.png" width="240"> |
| Ondes Palm<br>*Ether* | The ondes' sine with its octave stop, through twelve strings that ring along with the notes you play.<br>Sample: the lead phrase | <img src="media/ondes-palm.png" width="240"> |
| Gong Ondes<br>*Ether* | The hollow stop through a metal gong that rings on at its own fixed pitches after each note.<br>Sample: the lead phrase | <img src="media/gong-ondes.png" width="240"> |
| Nasal Ondes<br>*Ether* | The thin, reedy nasal stop with a body at 1.4 kHz; press harder to swell it.<br>Sample: the lead phrase | <img src="media/nasal-ondes.png" width="240"> |
| Hum Bass<br>*Ether* | The bowed stop as a warm mono bass: an exact hand and no vibrato.<br>Sample: the bass phrase | <img src="media/hum-bass.png" width="240"> |
| Ghost Pad<br>*Ether* | Airy sine chords with the octave stop, each note scooping up, through the springs and the chorus.<br>Sample: the chords phrase | <img src="media/ghost-pad.png" width="240"> |
| Night Whistle<br>*Ether* | A breathy whistle an octave up: a loose hand swoops far into each note, with a slow vibrato in a long room.<br>Sample: the lead phrase | <img src="media/night-whistle.png" width="240"> |
| Spring Pluck<br>*Ether* | The bowed stop plucked short into the springs, which ring on after each note.<br>Sample: the arp phrase | <img src="media/spring-pluck.png" width="240"> |
| Singing Saw<br>*Ether* | A pure, wavering sine that slides between notes with an early, wide vibrato. Play it legato.<br>Sample: the breaths phrase | <img src="media/singing-saw.png" width="240"> |
| Sitar<br>*Jawari* | Yaman on C#: a buzzing bridge and a ringing halo of sympathetic strings. Legato with a glide and a Bend range of 5, for meend.<br>Sample: the meend phrase | <img src="media/sitar.png" width="240"> |
| Bright Jawari<br>*Jawari* | The 1960s pop sitar: all buzz, struck hard near the bridge, short.<br>Sample: the lead phrase | <img src="media/bright-jawari.png" width="240"> |
| Taraf Drone<br>*Jawari* | A soft buzz into loud, long sympathetic strings on A: they hum on long after each note.<br>Sample: the drone phrase | <img src="media/taraf-drone.png" width="240"> |
| Raga Arp<br>*Jawari* | Bhairavi on D, plucked in arpeggios, each note muted short.<br>Sample: the arp phrase | <img src="media/raga-arp.png" width="240"> |
| Dark Surbahar<br>*Jawari* | The bass sitar: lower, rounder and longer, with a big gourd.<br>Sample: the bass phrase | <img src="media/dark-surbahar.png" width="240"> |
| Bloom Strings<br>*Jawari* | Plucked chords that swell in instead of striking, a soft buzz and a long, loud halo of sympathetic strings.<br>Sample: the chords phrase | <img src="media/bloom-strings.png" width="240"> |
| Dry Wire<br>*Jawari* | No buzz and no sympathetic strings: a bright, dry wire plucked near the bridge and muted fast.<br>Sample: the funk phrase | <img src="media/dry-wire.png" width="240"> |
| Slide Sitar<br>*Jawari* | A buzzing lead in Asavari on A, legato with a long glide, the sympathetic strings answering.<br>Sample: the riff phrase | <img src="media/slide-sitar.png" width="240"> |
| Chikari Strum<br>*Jawari* | The two drone strings loud on every note, each stroke muted quickly: rhythm strokes.<br>Sample: the steps phrase | <img src="media/chikari-strum.png" width="240"> |
| Marwa Dusk<br>*Jawari* | Marwa on C: the sympathetic strings ring loud and long on its flat second and sharp fourth, through the delay.<br>Sample: the rub phrase | <img src="media/marwa-dusk.png" width="240"> |
| Paris Musette<br>*Bellows* | Three middle reeds beating at 6 Hz: the bal-musette accordion. The mod wheel is the bellows.<br>Sample: the swell phrase | <img src="media/paris-musette.png" width="240"> |
| Harmonium<br>*Bellows* | Soft reeds an octave apart in a wooden box, slow to speak, the bellows turning every 2.5 s.<br>Sample: the chords phrase | <img src="media/harmonium.png" width="240"> |
| Blues Harp<br>*Bellows* | A harmonica in C: your velocity and pressure are the breath, and hard draw notes bend flat.<br>Sample: the lead phrase | <img src="media/blues-harp.png" width="240"> |
| Tango Reeds<br>*Bellows* | Dry reeds an octave apart, quick and bright, for tango and comping.<br>Sample: the comp phrase | <img src="media/tango-reeds.png" width="240"> |
| Reed Bass<br>*Bellows* | The low reed at pitch with the middle reed above it: a mono accordion bass.<br>Sample: the bass phrase | <img src="media/reed-bass.png" width="240"> |
| Musette Waltz<br>*2 parts · Bellows + Bellows* | Stradella bass and chord buttons below C5, a musette melody above, the bellows turning every two bars.<br>Sample: the waltz phrase | <img src="media/musette-waltz.png" width="240"> |
| Drone Box<br>*Bellows* | Worn harmonium reeds an octave apart, the bellows pumped slowly by hand: hold one or two notes as a drone.<br>Sample: the drone phrase | <img src="media/drone-box.png" width="240"> |
| Grand Bellows<br>*Bellows* | Every reed on and a gentle bellows shake: a wide, slow-speaking reed pad for held chords.<br>Sample: the cadence phrase | <img src="media/grand-bellows.png" width="240"> |
| Piccolo Reed<br>*Bellows* | The high reed alone with a light vibrato, played an octave down so it sounds at the key: a thin, whistling legato lead.<br>Sample: the lead phrase | <img src="media/piccolo-reed.png" width="240"> |
| Cupped Hands<br>*Bellows* | A harmonica played as chords, the hands fluttering over it; play harder for more breath.<br>Sample: the chords phrase | <img src="media/cupped-hands.png" width="240"> |
| Busker<br>*Bellows* | An old street accordion, bright, quick and a little out of tune: for short, punchy chords.<br>Sample: the funk phrase | <img src="media/busker.png" width="240"> |
| Shoreline<br>*Undertow* | Long, slightly uneven waves that sing the note at every crest. Hold a chord and let it breathe.<br>Sample: the drone phrase | <img src="media/shoreline.png" width="240"> |
| Night Swell<br>*Undertow* | Short waves on a major triad per note; every note of a chord breaks on its own.<br>Sample: the chords phrase | <img src="media/night-swell.png" width="240"> |
| Spray Lead<br>*Undertow* | Each note starts at the crest of a short, steep wave and throws spray: an airy mono lead.<br>Sample: the lead phrase | <img src="media/spray-lead.png" width="240"> |
| Breaker Bass<br>*Undertow* | Root and octave hitting at the crest of a short wave, silent between: a breathy bass.<br>Sample: the bass phrase | <img src="media/breaker-bass.png" width="240"> |
| Tide Pool<br>*Undertow* | Tiny, uneven waves on root and fifth spread wide: a glittering shimmer for arpeggios.<br>Sample: the arp phrase | <img src="media/tide-pool.png" width="240"> |
| Spindrift<br>*Undertow* | Spray off a breaking wave with only a hint of pitch: short splashes to play as percussion.<br>Sample: the steps phrase | <img src="media/spindrift.png" width="240"> |
| Sea Hum<br>*Undertow* | Gentle, steady surf with the root and its octave humming faintly inside it: a calm sea to hold under a melody.<br>Sample: the pedal phrase | <img src="media/sea-hum.png" width="240"> |
| Storm Surge<br>*Undertow* | Steep, uneven breakers crashing in a roar of foam, the backwash dragging the pitch down. Play low notes.<br>Sample: the hits phrase | <img src="media/storm-surge.png" width="240"> |
| Riptide<br>*Undertow* | Each note starts in the backwash, its pitch sinking as the water pulls back: a sliding mono lead.<br>Sample: the breaths phrase | <img src="media/riptide.png" width="240"> |
| Deep Current<br>*Undertow* | Long, dark waves on root and fifth, each note rolling in on its own: a slow, rumbling pad.<br>Sample: the cadence phrase | <img src="media/deep-current.png" width="240"> |
| Fiddlehead<br>*Fern* | An arch that grows six levels of finer detail over three seconds: one note uncurling like a fern.<br>Sample: the solo phrase | <img src="media/fiddlehead.png" width="240"> |
| Koch Organ<br>*Fern* | A zigzag drawn from four copies of itself: a bright, reedy organ with a jagged top.<br>Sample: the chords phrase | <img src="media/koch-organ.png" width="240"> |
| Endless Frond<br>*Fern* | Copies of the arch stacked an octave apart and sliding upward for ever under a slow saw: a rising drone that never arrives.<br>Sample: the drone phrase | <img src="media/endless-frond.png" width="240"> |
| Bramble Lead<br>*Fern* | A rough, twisted Leaf for a mono lead: play harder for a fizzier top.<br>Sample: the lead phrase | <img src="media/bramble-lead.png" width="240"> |
| Ratio Bells<br>*Fern* | Copies 2.76 times apart, decaying: inharmonic bells from one simple shape.<br>Sample: the arp phrase | <img src="media/ratio-bells.png" width="240"> |
| Frond Bass<br>*Fern* | A ramp's harmonics copied an octave apart, the top softened: a full, buzzy mono bass.<br>Sample: the bass phrase | <img src="media/frond-bass.png" width="240"> |
| Stair Keys<br>*Fern* | A Leaf drawn from steps on two branches, decaying: soft, woody keys; play harder for a rougher tone.<br>Sample: the comp phrase | <img src="media/stair-keys.png" width="240"> |
| Moss Pad<br>*Fern* | Copies a twelfth apart, half twisted, the twist drifting slowly: a soft, hollow pad.<br>Sample: the pedal phrase | <img src="media/moss-pad.png" width="240"> |
| Spore Pluck<br>*Fern* | A zigzag Leaf whose roughness snaps shut after the attack: a bright, clicky pluck for sequences.<br>Sample: the steps phrase | <img src="media/spore-pluck.png" width="240"> |
| Thicket<br>*Fern* | Copies packed close together, eight levels deep, slowly zooming: a dense, glinting cluster to hold.<br>Sample: the rub phrase | <img src="media/thicket.png" width="240"> |
| Clockwork<br>*Ratchet* | Every note of a chord ticks at its own rate, five accents in eight: chords become interlocking clockwork.<br>Sample: the chords phrase | <img src="media/clockwork.png" width="240"> |
| Phase Drift<br>*Ratchet* | A held fifth ticks three against two in ringing pings, drifting slowly in and out of step.<br>Sample: the drone phrase | <img src="media/phase-drift.png" width="240"> |
| Rhythm to Tone<br>*Ratchet* | Each note starts as a slow rhythm and speeds up into a tone within half a second.<br>Sample: the lead phrase | <img src="media/rhythm-to-tone.png" width="240"> |
| Gear Bass<br>*Ratchet* | Chirps at the note's own pitch, three accents in eight: a bass with a sub-harmonic growl.<br>Sample: the bass phrase | <img src="media/gear-bass.png" width="240"> |
| Tick Arp<br>*Ratchet* | Swung noise ticks, seven in sixteen, each note counting from its own start.<br>Sample: the arp phrase | <img src="media/tick-arp.png" width="240"> |
| Ratchet Roll<br>*Ratchet* | Noise ticks three octaves below the note, fading: every low note becomes a drum roll, faster as you play higher.<br>Sample: the hits phrase | <img src="media/ratchet-roll.png" width="240"> |
| Telegraph<br>*Ratchet* | Short beeps an octave up in a five-in-eight pattern: a mono lead that taps out code.<br>Sample: the lead phrase | <img src="media/telegraph.png" width="240"> |
| Hailstones<br>*Ratchet* | Ringing pings at random times around every note of a chord: a glittering, restless pad.<br>Sample: the chords phrase | <img src="media/hailstones.png" width="240"> |
| Escapement<br>*Ratchet* | Long bell pings two octaves up, three in seven, locked in step: a slow clockwork music box.<br>Sample: the cadence phrase | <img src="media/escapement.png" width="240"> |
| Zipper Bass<br>*Ratchet* | Clicks two octaves below the note in a two-in-three pattern: a buzzing, stuttering mono bass that glides.<br>Sample: the acid phrase | <img src="media/zipper-bass.png" width="240"> |
| Ping Pong<br>*Bounce* | A ping-pong ball on a wooden block for every note, bouncing faster and softer; harder notes drop it from higher.<br>Sample: the arp phrase | <img src="media/ping-pong.png" width="240"> |
| Marble Drop<br>*Bounce* | Three marbles on a glass plate, dropped from slightly different heights, their bounces interleaving.<br>Sample: the spell phrase | <img src="media/marble-drop.png" width="240"> |
| Steel Rain<br>*Bounce* | Eight balls scattered over a metal plate: a shower of pings over each chord that thins out.<br>Sample: the chords phrase | <img src="media/steel-rain.png" width="240"> |
| Tom Rebound<br>*Bounce* | A stick rebounding off a drum skin a few times, caught when you lift the key.<br>Sample: the bass phrase | <img src="media/tom-rebound.png" width="240"> |
| Superball<br>*Bounce* | A superball on glass: high, lively bounces that take seconds to settle.<br>Sample: the lead phrase | <img src="media/superball.png" width="240"> |
| Loose Change<br>*Bounce* | A handful of coins spilled on a metal tray, each landing differently.<br>Sample: the count phrase | <img src="media/loose-change.png" width="240"> |
| Hand Patter<br>*Bounce* | Two fingers on a drum skin with a quick grace bounce: hand drums; play harder for a brighter slap.<br>Sample: the beat phrase | <img src="media/hand-patter.png" width="240"> |
| Icicle Keys<br>*Bounce* | A bead dropped on glass from just above it: one strike and a grace note, ringing on.<br>Sample: the nocturne phrase | <img src="media/icicle-keys.png" width="240"> |
| Moon Bounce<br>*Bounce* | Two balls on a wooden floor in moon gravity: slow, floating bounces that take seconds to settle.<br>Sample: the drone phrase | <img src="media/moon-bounce.png" width="240"> |
| Popcorn<br>*Bounce* | Six kernels on a hot wooden pan in heavy gravity: a crackle of short pops on every note.<br>Sample: the arp phrase | <img src="media/popcorn.png" width="240"> |
| Sierpinski<br>*Life* | Rule 90 from one cell on a ladder of whole tones: a held note draws a Sierpinski triangle.<br>Sample: the solo phrase | <img src="media/sierpinski.png" width="240"> |
| Rule 30 Organ<br>*Life* | Rule 30's chaos on the harmonics, seeded by each key: an organ whose chord of partials never repeats.<br>Sample: the chords phrase | <img src="media/rule-30-organ.png" width="240"> |
| Traffic<br>*Life* | Rule 184's traffic: cars of partials sliding up a ladder of whole tones, from a scattered start.<br>Sample: the arp phrase | <img src="media/traffic.png" width="240"> |
| Glider Bass<br>*Life* | Rule 110 on sixteen odd harmonics: a hollow mono bass whose top crawls with gliders.<br>Sample: the bass phrase | <img src="media/glider-bass.png" width="240"> |
| Mutant Haze<br>*Life* | Rule 22 with mutations, fast, every cell trailing for two seconds: a shimmering granular cloud.<br>Sample: the drone phrase | <img src="media/mutant-haze.png" width="240"> |
| Cell Bells<br>*Life* | Rule 150 from one cell on a ladder of fifths, every cell ringing on: bells that grow as they fade.<br>Sample: the spell phrase | <img src="media/cell-bells.png" width="240"> |
| Rule 54 Lead<br>*Life* | Rule 54 on twelve harmonics, seeded by the key: a gliding mono lead whose colour flickers.<br>Sample: the lead phrase | <img src="media/rule-54-lead.png" width="240"> |
| Cluster Cells<br>*Life* | Rule 45 on a ladder of quarter tones, slow and blurred: a cluster pad that keeps shifting.<br>Sample: the pedal phrase | <img src="media/cluster-cells.png" width="240"> |
| Blip Grid<br>*Life* | Rule 90 on odd harmonics, a new row every sixteenth at 120 BPM: crisp, rhythmic blips.<br>Sample: the count phrase | <img src="media/blip-grid.png" width="240"> |
| Bit Storm<br>*Life* | Rule 30 with mutations, forty rows a second over 32 semitones: a storm of sparks on every hit.<br>Sample: the hits phrase | <img src="media/bit-storm.png" width="240"> |
| Tight Drum<br>*Mesh* | A small taut skin struck near the rim, harder hits brighter and starting sharp, like a tom.<br>Sample: the hits phrase | <img src="media/tight-drum.png" width="240"> |
| Talking Skin<br>*Mesh* | A rubbed skin as a mono bass; the mod wheel and a slow LFO move where it is heard from, so it talks.<br>Sample: the bass phrase | <img src="media/talking-skin.png" width="240"> |
| Sheet Metal<br>*Mesh* | A stiff, warped steel strip hit hard: clangy, inharmonic and long.<br>Sample: the hits phrase | <img src="media/sheet-metal.png" width="240"> |
| Glass Plate<br>*Mesh* | A glass plate rubbed with a soft cloth: a slow, shimmering drone.<br>Sample: the drone phrase | <img src="media/glass-plate.png" width="240"> |
| Mallet Mesh<br>*Mesh* | A soft mallet on a small stiff plate: a woody, marimba-like voice for chords.<br>Sample: the chords phrase | <img src="media/mallet-mesh.png" width="240"> |
| Oil Drum<br>*Mesh* | A stiff, warped steel plate struck with a rubber stick: a ringing, tuned drum for melodies.<br>Sample: the arp phrase | <img src="media/oil-drum.png" width="240"> |
| Skin Kit<br>*Mesh* | Oblong skins under the drum keys, starting sharp and settling: a kit of hand-tuned drums.<br>Sample: the beat phrase | <img src="media/skin-kit.png" width="240"> |
| Brushed Steel<br>*Mesh* | A long steel strip rubbed hard, the listening point wandering: a grinding, singing metal drone.<br>Sample: the rub phrase | <img src="media/brushed-steel.png" width="240"> |
| Block Tones<br>*Mesh* | The smallest plate struck hard in the middle, its highs dying at once: dry, pitched wood blocks.<br>Sample: the steps phrase | <img src="media/block-tones.png" width="240"> |
| Thump Bass<br>*Mesh* | A slack skin thumped in the middle, dropping in pitch: a round mono bass; play harder for more attack.<br>Sample: the funk phrase | <img src="media/thump-bass.png" width="240"> |
| Open Strings<br>*Sympathy* | Plucked strings that ring each other: a harp-like chord blooming on its shared harmonics as it holds.<br>Sample: the chords phrase | <img src="media/open-strings.png" width="240"> |
| Tanpura<br>*Sympathy* | A bowed drone through a buzzing bridge, swelling as its notes feed each other.<br>Sample: the drone phrase | <img src="media/tanpura.png" width="240"> |
| Pedal Down<br>*Sympathy* | A felt piano with the pedal held: struck, slightly stiff strings ringing each other.<br>Sample: the arp phrase | <img src="media/pedal-down.png" width="240"> |
| Rub<br>*Sympathy* | Wide reach and full coupling: clusters rasp and beat, fifths bloom.<br>Sample: the rub phrase | <img src="media/rub.png" width="240"> |
| Steel Bass<br>*Sympathy* | A clean, stiff struck bass with eight partials, played mono so nothing couples.<br>Sample: the bass phrase | <img src="media/steel-bass.png" width="240"> |
| Halo Strings<br>*Sympathy* | A bowed string pad whose held chords ring each other; push the wheel up and they swell and bloom on their shared harmonics.<br>Sample: the swell phrase | <img src="media/halo-strings.png" width="240"> |
| Iron Chimes<br>*Sympathy* | Hard-struck, very stiff strings: bright, slightly clanging chimes that ring on under the sustain pedal.<br>Sample: the pedal phrase | <img src="media/iron-chimes.png" width="240"> |
| Snap Wire<br>*Sympathy* | A bright, short pluck that stops dead when you let go; play harder for more bite.<br>Sample: the funk phrase | <img src="media/snap-wire.png" width="240"> |
| Rosin<br>*Sympathy* | A bowed solo string with a little bridge buzz and a gentle vibrato; play it legato and it slides.<br>Sample: the bowing phrase | <img src="media/rosin.png" width="240"> |
| Bridge Buzz<br>*Sympathy* | Ringing plucked strings through a fully buzzing bridge: every note rasps and its neighbours answer. Bend range 5 for slides.<br>Sample: the meend phrase | <img src="media/bridge-buzz.png" width="240"> |
| Monsoon<br>*Squall* | A full, warm downpour on the chord's harmonics, with wind and a distant rumble.<br>Sample: the chords phrase | <img src="media/monsoon.png" width="240"> |
| Howl<br>*Squall* | A sharp, whistling wind lead that bends with the gusts; the wheel stirs it up.<br>Sample: the lead phrase | <img src="media/howl.png" width="240"> |
| Tin Roof<br>*Squall* | Rain only: a quick patter of drops on each note's first three harmonics, plucky and in tune.<br>Sample: the arp phrase | <img src="media/tin-roof.png" width="240"> |
| Far Front<br>*Squall* | Thunder rolling under a soft, dark wind with a few drops: a distant storm as a drone.<br>Sample: the drone phrase | <img src="media/far-front.png" width="240"> |
| Gale Bass<br>*Squall* | A mono bass of whistling wind and thunder, with drops only on the root: it growls and breathes.<br>Sample: the bass phrase | <img src="media/gale-bass.png" width="240"> |
| Hail Shower<br>*Squall* | A burst of tiny, high drops on each note, like hail on a window; harder notes hail harder.<br>Sample: the steps phrase | <img src="media/hail-shower.png" width="240"> |
| Drizzle<br>*Squall* | Slow, long-ringing drops on each note and its octave: soft keys that drip and fade.<br>Sample: the waltz phrase | <img src="media/drizzle.png" width="240"> |
| Twister<br>*Squall* | A whistling wind bending wide in quick gusts and sweeping from side to side: hold a note for a storm drone.<br>Sample: the drone phrase | <img src="media/twister.png" width="240"> |
| Thunderclap<br>*Squall* | Rain on a quiet storm; play hard and the thunder strikes at once under the note.<br>Sample: the dynamics phrase | <img src="media/thunderclap.png" width="240"> |
| Rising Storm<br>*Squall* | A light shower on the chord: push the wheel up and it builds into a full storm, then eases back.<br>Sample: the swell phrase | <img src="media/rising-storm.png" width="240"> |
| Old Cassette<br>*Rust* | Saw keys on a worn cassette: they warm, wobble and gather hiss as you hold, then settle.<br>Sample: the chords phrase | <img src="media/old-cassette.png" width="240"> |
| Melting Lead<br>*Rust* | A triangle lead that sags and wobbles as it holds, and dies with a tape stop on release.<br>Sample: the lead phrase | <img src="media/melting-lead.png" width="240"> |
| Dub Plate<br>*Rust* | A square bass pushed into the tape: saturated and thick, kept young by Fresh.<br>Sample: the bass phrase | <img src="media/dub-plate.png" width="240"> |
| Burial<br>*Rust* | A saw drone left to rot: the treble fades, holes and hiss creep in, and the pitch drifts.<br>Sample: the drone phrase | <img src="media/burial.png" width="240"> |
| Tape Bells<br>*Rust* | Sine bells on a tape that crumbles under every note: dropouts and print-through.<br>Sample: the arp phrase | <img src="media/tape-bells.png" width="240"> |
| Warped Pad<br>*Rust* | Saw chords on a stretched tape, dulled soft: a pad with a slow, seasick wow.<br>Sample: the chords phrase | <img src="media/warped-pad.png" width="240"> |
| Reel Pluck<br>*Rust* | A saw on a tape that wears out in half a second: each note dulls and saturates as it plucks.<br>Sample: the arp phrase | <img src="media/reel-pluck.png" width="240"> |
| Worn Sub<br>*Rust* | A sine bass that saturates into a growl as it holds; harder notes drive harder, and legato notes glide.<br>Sample: the acid phrase | <img src="media/worn-sub.png" width="240"> |
| Power Cut<br>*Rust* | A square hit whose tape grinds to a halt each time you let go: the pitch falls away.<br>Sample: the hits phrase | <img src="media/power-cut.png" width="240"> |
| Thrift Organ<br>*Rust* | A square organ on a cheap tape deck: fast flutter and a little hiss, kept young by Fresh.<br>Sample: the comp phrase | <img src="media/thrift-organ.png" width="240"> |
| Gathering<br>*Huddle* | Eight saws a note that start as a noisy cluster and gather into one tone in a third of a second.<br>Sample: the chords phrase | <img src="media/gathering.png" width="240"> |
| Fireflies<br>*Huddle* | Sixteen sines two octaves wide, starting in step, blooming apart, then gathering into one: a drone.<br>Sample: the drone phrase | <img src="media/fireflies.png" width="240"> |
| Restless<br>*Huddle* | Six saws that pull at each other but never lock: a beating, breathing cluster.<br>Sample: the chords phrase | <img src="media/restless.png" width="240"> |
| Snap Lead<br>*Huddle* | Five pulses that snap together in 80 ms, glide as one, and drift apart on release.<br>Sample: the lead phrase | <img src="media/snap-lead.png" width="240"> |
| Huddle Bass<br>*Huddle* | Four saws: a wide, detuned attack that tightens into one clean bass note.<br>Sample: the bass phrase | <img src="media/huddle-bass.png" width="240"> |
| Slow Accord<br>*Huddle* | Twelve triangles a note, close together, that take seconds to agree: a pad that settles as it holds.<br>Sample: the cadence phrase | <img src="media/slow-accord.png" width="240"> |
| Quick Lock<br>*Huddle* | Three sines that start in step and lock at once: a short pluck with a bright first beat.<br>Sample: the arp phrase | <img src="media/quick-lock.png" width="240"> |
| Scatter<br>*Huddle* | Saws that lock on each short note and fly apart as it rings out: play staccato.<br>Sample: the steps phrase | <img src="media/scatter.png" width="240"> |
| Push Pull<br>*Huddle* | Six pulses whose pull rises and falls: hold a note and they lock, break apart and lock again.<br>Sample: the solo phrase | <img src="media/push-pull.png" width="240"> |
| Crowd Brass<br>*Huddle* | Sixteen saws in a tight crowd with a brassy bite on each chord.<br>Sample: the comp phrase | <img src="media/crowd-brass.png" width="240"> |
| Glass Shatter<br>*Shard* | A folded sine cut into 15 ms shards that stutter and run backwards: a skittering arp.<br>Sample: the arp phrase | <img src="media/glass-shatter.png" width="240"> |
| Broken Lead<br>*Shard* | A saw-square lead that repeats and reverses its shards, at 10 bits.<br>Sample: the lead phrase | <img src="media/broken-lead.png" width="240"> |
| Chip Choir<br>*Shard* | Pulses at 6 bits and 8 kHz with the crush locked to each note: crunchy chords that stay in tune.<br>Sample: the chords phrase | <img src="media/chip-choir.png" width="240"> |
| Skip Bass<br>*Shard* | A synced saw that skips shards and drops out: a bass that trips over itself.<br>Sample: the bass phrase | <img src="media/skip-bass.png" width="240"> |
| Data Rain<br>*Shard* | A 2-second folded buffer with every glitch at 0.2, each side its own: data falling in the reverb.<br>Sample: the drone phrase | <img src="media/data-rain.png" width="240"> |
| Glitch Drums<br>*Shard* | Tiny pulse shards, stuttered, gapped and crushed: a pitched glitch kit on any keys.<br>Sample: the beat phrase | <img src="media/glitch-drums.png" width="240"> |
| Rewind Pad<br>*Shard* | Long, smooth folded shards that often run backwards: a pad on rewind.<br>Sample: the chords phrase | <img src="media/rewind-pad.png" width="240"> |
| Stutter Lead<br>*Shard* | A synced lead that breaks into stutters the longer you hold a note.<br>Sample: the riff phrase | <img src="media/stutter-lead.png" width="240"> |
| Crunch Keys<br>*Shard* | A saw-square at 4 bits with the crush locked to each key: gritty keys that stay in tune.<br>Sample: the split phrase | <img src="media/crunch-keys.png" width="240"> |
| Dead Pixel<br>*Shard* | Long pulse shards that skip and black out, their timbre jumping at random: hold a note for a broken signal.<br>Sample: the solo phrase | <img src="media/dead-pixel.png" width="240"> |
| Cave Drip<br>*Drip* | One tuned drip at a time, falling into a deep pool in a cave.<br>Sample: the arp phrase | <img src="media/cave-drip.png" width="240"> |
| Brook<br>*Drip* | A babbling stream of drops on the chord's notes and fifths.<br>Sample: the chords phrase | <img src="media/brook.png" width="240"> |
| Plink Keys<br>*Drip* | One liquid plink a note, rising into pitch.<br>Sample: the lead phrase | <img src="media/plink-keys.png" width="240"> |
| Bubble Bass<br>*Drip* | A gurgling, round bass over a deep pool.<br>Sample: the bass phrase | <img src="media/bubble-bass.png" width="240"> |
| Kettle<br>*Drip* | A rolling boil of drops on the chord's harmonics.<br>Sample: the drone phrase | <img src="media/kettle.png" width="240"> |
| Water Drum<br>*Drip* | One heavy drop a note into a full pool, with a splash: a tuned water drum.<br>Sample: the hits phrase | <img src="media/water-drum.png" width="240"> |
| Dew Keys<br>*Drip* | One clear, long-ringing drop a note that barely rises: soft, glassy keys.<br>Sample: the nocturne phrase | <img src="media/dew-keys.png" width="240"> |
| Faucet<br>*Drip* | A steady drip ten times a second on the note and its octaves: a dripping lead.<br>Sample: the breaths phrase | <img src="media/faucet.png" width="240"> |
| Sonar Ping<br>*Drip* | A slow ping a second that sweeps all the way up and echoes far.<br>Sample: the spell phrase | <img src="media/sonar-ping.png" width="240"> |
| Rain Garden<br>*Drip* | Random drops scattered over each note's harmonics: hold a chord for a garden in the rain.<br>Sample: the rub phrase | <img src="media/rain-garden.png" width="240"> |
| Breath Flute<br>*Haze* | Odd harmonics in a light haze with a chiff that settles; harder notes are breathier.<br>Sample: the lead phrase | <img src="media/breath-flute.png" width="240"> |
| Fog Pad<br>*Haze* | Twenty-four hazy harmonics, wide and slow: a pad made of fog.<br>Sample: the chords phrase | <img src="media/fog-pad.png" width="240"> |
| Spotlight<br>*Haze* | A clear harmonic walking up and down through the fog.<br>Sample: the chords phrase | <img src="media/spotlight.png" width="240"> |
| Tide<br>*Haze* | Thirty-two harmonics washing from tone into wind and back.<br>Sample: the drone phrase | <img src="media/tide.png" width="240"> |
| Steam Bass<br>*Haze* | Six dark harmonics with a burst of steam at each note.<br>Sample: the bass phrase | <img src="media/steam-bass.png" width="240"> |
| Mist Organ<br>*Haze* | Twelve nearly pure harmonics with a faint flutter: an airy organ.<br>Sample: the comp phrase | <img src="media/mist-organ.png" width="240"> |
| Whisper Choir<br>*Haze* | Breathy harmonics with a spotlight that drifts like a vowel: a whispering choir.<br>Sample: the cadence phrase | <img src="media/whisper-choir.png" width="240"> |
| Air Pluck<br>*Haze* | Harmonics that are almost all breath, cut short: a soft, airy pluck.<br>Sample: the funk phrase | <img src="media/air-pluck.png" width="240"> |
| Static Bloom<br>*Haze* | Thirty-two clear harmonics that dissolve into static as you push the wheel up.<br>Sample: the swell phrase | <img src="media/static-bloom.png" width="240"> |
| Ghost Whistle<br>*Haze* | Three dark, breathy harmonics with vibrato that glide from note to note: a ghostly whistle.<br>Sample: the swoop phrase | <img src="media/ghost-whistle.png" width="240"> |
| Prime Bells<br>*Spiral* | Twenty prime-numbered partials that ring and die, the high ones first: clear, slightly hollow bells.<br>Sample: the arp phrase | <img src="media/prime-bells.png" width="240"> |
| Golden Gong<br>*Spiral* | Thirty-two partials on powers of the golden ratio: a gong that blooms and fades.<br>Sample: the hits phrase | <img src="media/golden-gong.png" width="240"> |
| Root Drone<br>*Spiral* | Square-root partials: a cluster that thickens as it rises, beating between the sides.<br>Sample: the drone phrase | <img src="media/root-drone.png" width="240"> |
| Fibonacci Pad<br>*Spiral* | Fibonacci partials folded into two octaves: a soft cluster around the fifth and sixth.<br>Sample: the chords phrase | <img src="media/fibonacci-pad.png" width="240"> |
| Series Morph<br>*Spiral* | An organ that slowly turns into a gong and back.<br>Sample: the chords phrase | <img src="media/series-morph.png" width="240"> |
| Odd Bass<br>*Spiral* | A few prime partials that die fast, the high ones first: a woody, hollow bass. Play it short.<br>Sample: the bass phrase | <img src="media/odd-bass.png" width="240"> |
| Bronze Keys<br>*Spiral* | Golden-ratio partials struck like metal bars; play harder for a brighter ring.<br>Sample: the steps phrase | <img src="media/bronze-keys.png" width="240"> |
| Glint Lead<br>*Spiral* | Each note starts bent toward the primes and settles into a clear, shimmering tone; slides between legato notes.<br>Sample: the lead phrase | <img src="media/glint-lead.png" width="240"> |
| Stepped Chimes<br>*Spiral* | Golden partials that jump toward the primes and back at random, twice a second: hold a note and let it shift.<br>Sample: the drone phrase | <img src="media/stepped-chimes.png" width="240"> |
| Prime Blocks<br>*Spiral* | Four prime partials gone in a moment: a dry, tuned wood block for rhythms.<br>Sample: the count phrase | <img src="media/prime-blocks.png" width="240"> |
| Orbit Pad<br>*Helix* | Three strands on octaves turning slowly, each chord note fanned to its own angle: a pad that circles the room.<br>Sample: the chords phrase | <img src="media/orbit-pad.png" width="240"> |
| Binaural Drone<br>*Helix* | One sine whose ears sit 4 Hz apart: a binaural beat that stays alive in mono.<br>Sample: the drone phrase | <img src="media/binaural-drone.png" width="240"> |
| Helix Lead<br>*Helix* | Two saws in unison turning opposite ways: a legato lead that twists between the ears.<br>Sample: the lead phrase | <img src="media/helix-lead.png" width="240"> |
| Pendulum<br>*Helix* | Two triangle strands swinging to the far side and back: a pad that rocks left and right.<br>Sample: the chords phrase | <img src="media/pendulum.png" width="240"> |
| Spiral Stair<br>*Helix* | Six odd-harmonic strands, each turning twice as fast as the last: arpeggios that spiral upward.<br>Sample: the arp phrase | <img src="media/spiral-stair.png" width="240"> |
| Turning Bass<br>*Helix* | Triangles on the note and the octave, turning slowly between the ears, still solid in mono.<br>Sample: the bass phrase | <img src="media/turning-bass.png" width="240"> |
| Spin Pluck<br>*Helix* | Four sine strands spinning fast: a pluck that flickers between the ears, each note fanned to its own angle.<br>Sample: the arp phrase | <img src="media/spin-pluck.png" width="240"> |
| Sway Pad<br>*Helix* | Odd harmonics swinging out and back, every other one the other way: a slow pad that rocks side to side.<br>Sample: the chords phrase | <img src="media/sway-pad.png" width="240"> |
| Rotor Organ<br>*Helix* | Six sine drawbars turning fast against each other: an organ heard through a spinning speaker.<br>Sample: the comp phrase | <img src="media/rotor-organ.png" width="240"> |
| Vortex<br>*Helix* | Three saws whose spin speeds up into a roar and slows again; legato notes slide into each other.<br>Sample: the swoop phrase | <img src="media/vortex.png" width="240"> |
| Hold Note<br>*Bloom* | The classic: hold a note and the octave swells out of it and sings.<br>Sample: the riff phrase | <img src="media/hold-note.png" width="240"> |
| Fifth Wail<br>*Bloom* | A pushed amp where held notes wail on the fifth above the octave, wavering.<br>Sample: the riff phrase | <img src="media/fifth-wail.png" width="240"> |
| Amp Wall<br>*Bloom* | Chords into a loud amp: each note blooms on the harmonic the room favours.<br>Sample: the chords phrase | <img src="media/amp-wall.png" width="240"> |
| Clean Swell<br>*Bloom* | A clean string that slowly swells back on its own fundamental.<br>Sample: the drone phrase | <img src="media/clean-swell.png" width="240"> |
| Walk Up<br>*Bloom* | The player walks toward the amp and back: the bloom steps between harmonics.<br>Sample: the drone phrase | <img src="media/walk-up.png" width="240"> |
| Fuzz Bass<br>*Bloom* | A thick string into a hot, dark amp with no feedback: a fuzz bass for short notes.<br>Sample: the bass phrase | <img src="media/fuzz-bass.png" width="240"> |
| Clean Funk<br>*Bloom* | A clean, bright string picked near the bridge and muted fast: scratchy rhythm parts.<br>Sample: the funk phrase | <img src="media/clean-funk.png" width="240"> |
| High Scream<br>*Bloom* | Driven hard, two octaves up screams in fast and wavers. Hold a note and bend it.<br>Sample: the riff phrase | <img src="media/high-scream.png" width="240"> |
| Overtone Wash<br>*Bloom* | Chords left ringing far from the amp, a high overtone rising slowly over each one.<br>Sample: the chords phrase | <img src="media/overtone-wash.png" width="240"> |
| Crunch Stabs<br>*Bloom* | Short, crunchy chords, choked as soon as the keys come up.<br>Sample: the comp phrase | <img src="media/crunch-stabs.png" width="240"> |
| Pure Choir<br>*Just* | A soft choir whose chords settle into pure ratios from their root.<br>Sample: the chords phrase | <img src="media/pure-choir.png" width="240"> |
| Still Organ<br>*Just* | An organ without the beating: every chord goes still at once.<br>Sample: the cadence phrase | <img src="media/still-organ.png" width="240"> |
| Slow Settle<br>*Just* | Each chord slides audibly into tune from its lowest note.<br>Sample: the cadence phrase | <img src="media/slow-settle.png" width="240"> |
| Blue Seventh<br>*Just* | Barbershop sevenths in 7-limit ratios.<br>Sample: the chords phrase | <img src="media/blue-seventh.png" width="240"> |
| Fifths Drone<br>*Just* | Static just intonation in A: every note tuned from the tonic.<br>Sample: the drone phrase | <img src="media/fifths-drone.png" width="240"> |
| Pure Strings<br>*Just* | Dark saws that the mod wheel opens up, chords settling into tune as they swell.<br>Sample: the swell phrase | <img src="media/pure-strings.png" width="240"> |
| Clear Keys<br>*Just* | A triangle that rings and fades, already in tune; harder notes are brighter.<br>Sample: the cadence phrase | <img src="media/clear-keys.png" width="240"> |
| Calm Brass<br>*Just* | Saws with a filter that blooms on each chord, sevenths tuned to 7/4.<br>Sample: the comp phrase | <img src="media/calm-brass.png" width="240"> |
| Temper Sway<br>*Just* | The tuning swings slowly between equal temperament and pure: hold a chord and hear the beating come and go.<br>Sample: the rub phrase | <img src="media/temper-sway.png" width="240"> |
| Warm Ratios<br>*Just* | Warm, nearly sine voices tuned from C with 7-limit ratios: a still pad for one key.<br>Sample: the chords phrase | <img src="media/warm-ratios.png" width="240"> |
| Summer Field<br>*Cicada* | Eight cicadas a note, swelling out of step: a summer field.<br>Sample: the drone phrase | <img src="media/summer-field.png" width="240"> |
| Night Cricket<br>*Cicada* | A cricket scraping its file four times a second, each stroke a chirp.<br>Sample: the lead phrase | <img src="media/night-cricket.png" width="240"> |
| Tick Tock<br>*Cicada* | Ticking that follows the notes; harder notes snap more.<br>Sample: the arp phrase | <img src="media/tick-tock.png" width="240"> |
| Rattle Bass<br>*Cicada* | A rattling buzz bass from fast five-rib buckles.<br>Sample: the bass phrase | <img src="media/rattle-bass.png" width="240"> |
| Cicada Choir<br>*Cicada* | Slow calls from four callers a note, swelling into the hall.<br>Sample: the chords phrase | <img src="media/cicada-choir.png" width="240"> |
| Seed Pod<br>*Cicada* | One click into a ringing body: a tuned, hollow knock. Play rhythms.<br>Sample: the steps phrase | <img src="media/seed-pod.png" width="240"> |
| Hornet Lead<br>*Cicada* | A tight buzz with a vibrato that slides between legato notes: an insect that sings the tune.<br>Sample: the lead phrase | <img src="media/hornet-lead.png" width="240"> |
| Meadow Night<br>*Cicada* | Six scraping crickets a note, fast and ragged, spread wide: hold a note for a meadow after dark.<br>Sample: the drone phrase | <img src="media/meadow-night.png" width="240"> |
| Wing Organ<br>*Cicada* | The membrane buzzing almost at the note, never resting: a reedy organ for chords.<br>Sample: the cadence phrase | <img src="media/wing-organ.png" width="240"> |
| Chirp Pulse<br>*Cicada* | Calls a quarter of a second long with rests between: held chords pulse in quick chirps.<br>Sample: the chords phrase | <img src="media/chirp-pulse.png" width="240"> |
| Morning Field<br>*Corona* | Five drifting saws in octaves and fifths, slow to rise: a soft drone.<br>Sample: the drone phrase | <img src="media/morning-field.png" width="240"> |
| Cluster Hum<br>*Corona* | Five oscillators a few cents apart: a slow, rolling beat.<br>Sample: the drone phrase | <img src="media/cluster-hum.png" width="240"> |
| Copper Sky<br>*Corona* | Cross-modulated, band-passed, resonant and driven: the focused drone.<br>Sample: the drone phrase | <img src="media/copper-sky.png" width="240"> |
| Shortwave<br>*Corona* | Streams of random beeps from the clocked chaos box.<br>Sample: the drone phrase | <img src="media/shortwave.png" width="240"> |
| Low Siren<br>*Corona* | A slow siren wailing under a resonant filter.<br>Sample: the bass phrase | <img src="media/low-siren.png" width="240"> |
| Sun Lead<br>*Corona* | The melodic pair a few cents apart, gliding, through a singing filter.<br>Sample: the lead phrase | <img src="media/sun-lead.png" width="240"> |
| Grit Bass<br>*Corona* | Two oscillators an octave apart, driven through a buzzing filter that snaps on each note: a mono bass.<br>Sample: the acid phrase | <img src="media/grit-bass.png" width="240"> |
| Dusk Chord<br>*Corona* | Five squares on a minor seventh chord from one key, a band-pass sweeping slowly through them.<br>Sample: the solo phrase | <img src="media/dusk-chord.png" width="240"> |
| Static Ticks<br>*Corona* | The chaos box clocked fast, chopped and random, cut short: ticking static.<br>Sample: the count phrase | <img src="media/static-ticks.png" width="240"> |
| Wire Lead<br>*Corona* | Two oscillators a fifth apart bending each other through a band-pass, with a vibrato; legato notes glide.<br>Sample: the swoop phrase | <img src="media/wire-lead.png" width="240"> |
| Flare Pluck<br>*Corona* | A resonant filter snapping shut on every note: a mono pluck for arpeggios.<br>Sample: the arp phrase | <img src="media/flare-pluck.png" width="240"> |
| Concert Stage<br>*Ivory* | The concert grand from the bench, lid open: the reference piano.<br>Sample: the dynamics phrase | <img src="media/concert-stage.png" width="240"> |
| Recital Hall<br>*Ivory* | The concert grand heard from the hall, with more of its strings ringing together.<br>Sample: the pedal phrase | <img src="media/recital-hall.png" width="240"> |
| Studio Close<br>*Ivory* | Mics inside the lid on a brighter hammer, with a little of the action: a pop and jazz piano.<br>Sample: the chords phrase | <img src="media/studio-close.png" width="240"> |
| Parlour Grand<br>*Ivory* | A smaller grand with the lid half up and a little key-to-key unevenness.<br>Sample: the waltz phrase | <img src="media/parlour-grand.png" width="240"> |
| Home Upright<br>*Ivory* | An upright at home: lid shut, a slightly worn action you can hear.<br>Sample: the pedal phrase | <img src="media/home-upright.png" width="240"> |
| Felt Night<br>*Ivory* | The upright with the felt strip down: soft, close and intimate, with its noises.<br>Sample: the nocturne phrase | <img src="media/felt-night.png" width="240"> |
| Saloon Upright<br>*Ivory* | An upright with its strings out of tune with each other, hard felt and a worn action: the bar-room piano.<br>Sample: the waltz phrase | <img src="media/saloon-upright.png" width="240"> |
| Thunder Grand<br>*Ivory* | The concert grand struck hard in the bass, with all its knock and ring.<br>Sample: the hits phrase | <img src="media/thunder-grand.png" width="240"> |
| Far Hall<br>*Ivory* | From the back of the hall, lid half up, soft felt: a distant grand that blooms under the pedal.<br>Sample: the pedal phrase | <img src="media/far-hall.png" width="240"> |
| Even Grand<br>*Ivory* | A perfect machine: every string in tune, no stretch, no unevenness, ringing long and pure.<br>Sample: the cadence phrase | <img src="media/even-grand.png" width="240"> |
| Club Parlour<br>*Ivory* | The parlour grand miked close, lid down, quick dampers: short, dry comping.<br>Sample: the comp phrase | <img src="media/club-parlour.png" width="240"> |
| Walnut Bass<br>*Walnut* | Three saws, one an octave down, driven into the ladder: the fat mono bass.<br>Sample: the bass phrase | <img src="media/walnut-bass.png" width="240"> |
| Thumb Funk<br>*Walnut* | A square and a narrow pulse with a snappy contour and a little glide: a mono funk bass.<br>Sample: the funk phrase | <img src="media/thumb-funk.png" width="240"> |
| Singing Lead<br>*Walnut* | High Emphasis and full keytracking: a legato lead that whistles as it glides.<br>Sample: the lead phrase | <img src="media/singing-lead.png" width="240"> |
| Brass Section<br>*Walnut* | Three detuned saws with a slow filter attack, played as chords.<br>Sample: the chords phrase | <img src="media/brass-section.png" width="240"> |
| Breathing Poly<br>*Walnut* | A triangle and a shark tooth with a slow filter and Age at 0.7: a soft pad whose voices drift apart.<br>Sample: the swell phrase | <img src="media/breathing-poly.png" width="240"> |
| Overdriven Organ<br>*Walnut* | Squares on the note, the octave and the twelfth, the mixer driven hard: a gritty organ.<br>Sample: the comp phrase | <img src="media/overdriven-organ.png" width="240"> |
| Round Sub<br>*Walnut* | Triangles on the note and an octave down, the filter nearly shut: a round, deep sub that fades on its own.<br>Sample: the hits phrase | <img src="media/round-sub.png" width="240"> |
| Poly Pluck<br>*Walnut* | Two saws a hair apart, the filter snapping shut on each note: a pluck for chords and arpeggios.<br>Sample: the arp phrase | <img src="media/poly-pluck.png" width="240"> |
| Ladder Ping<br>*Walnut* | The filter on the edge of singing, pinged on each note: tuned drops of resonance. Velocity matters.<br>Sample: the steps phrase | <img src="media/ladder-ping.png" width="240"> |
| Old Strings<br>*Walnut* | Two saws and a pulse on tired cards, slow to rise, with a gentle vibrato: an old string machine.<br>Sample: the chords phrase | <img src="media/old-strings.png" width="240"> |
| Parallel Fifths<br>*Walnut* | Saws on the note, the fifth above and the octave below, gliding: a mono lead that plays in fifths.<br>Sample: the riff phrase | <img src="media/parallel-fifths.png" width="240"> |

<a id="chapter-7"></a>

## 7. MIDI: Playing it

### MIDI implementation

| Message | What it does |
|---|---|
| Note on / off | Plays every part whose channel and ranges the note falls in, on the exact sample. The note-off's velocity (how fast you let go) reaches the engines: Ivory's dampers fall faster on a quick release. |
| Pitch bend | Bends the notes on its channel by the part's **Bend** range. |
| CC 1 (mod wheel) | The **Wheel** source in the matrix. |
| CC 74 (brightness) | The **Bright** source. |
| Channel aftertouch | The **Pressure** source, for every note on the channel. |
| Poly aftertouch | The **Pressure** source, for that note only. |
| CC 64 (sustain) | Holds released notes until the pedal comes up (from half way down). Ivory hears how far it is down: half pedal lets its dampers touch the strings. |
| CC 67 (soft pedal) | The una corda: Hammer and Ivory play softer and darker while it is down. |
| CC 120, CC 123 | All sound off and all notes off. |

Bend, wheel, pressure and brightness are kept per channel, and each note follows its own channel's. So two parts on different channels bend separately. Every controller is smoothed over 10 ms, so it never steps.

### MPE

With **MPE** On, a part plays an MPE controller (Roli, Linnstrument, Osmose, Continuum…): each note arrives on its own channel with its own bend, pressure and brightness.

- The part listens to every channel. Channel 1 is the master: its bend (on the part's **Bend** range), wheel and pressure reach every note.
- Channels 2–16 carry one note each. Their bend uses **MPE bend** (48 semitones by default, the MPE standard) and adds to the master's.
- Route **Pressure** and **Bright** in the matrix to make each finger shape its own note.

### Note expressions (CLAP and VST3)

Hosts that edit single notes can send per-note **tuning** (in semitones), **pressure** and **brightness**. Synthmorph applies each one to the note it names, by the host's note id, so two notes of the same chord can bend apart.

### In a DAW

- **Automation:** every knob, switch and choice is a host parameter, grouped as Master, FX and Part 1–8 (with a Mod sub-group). Engine knobs appear as *Macro 1* to *Macro 16* in each part's group; what each does depends on the engine.
- **Saved with the project:** every parameter, the preset's name, the selected part, the view (Play, Mod or FX), the palette and the Parts chip.
- **Tempo:** synced LFOs and the delay follow the host's tempo. Without one, they follow the **BPM** field ([page 118](#mod)).
- **Tails:** while a part sends to an effect, Synthmorph tells the host how long the effects ring after the last note, so the echoes and the reverb are not cut when playback stops or a region ends.
- **Latency:** none. Synthmorph reports zero, and notes start on the exact sample the host sends them.

### One part per track

To play different parts from different tracks, give each part its own **Channel**, then send each track's MIDI to Synthmorph on that channel. In Ableton Live, add MIDI tracks whose *MIDI To* is the Synthmorph track, and pick the channel. In Bitwig and Reaper, route the tracks' notes to the instrument and set each track's output channel.

### Concert pitch

**Tune** on the Master card sets A4 for every part, from 415 Hz to 466 Hz: a semitone below and above 440 Hz.

<a id="chapter-8"></a>

<a id="perf"></a>

## 8. Appendix: Reference

### Specifications

|  |  |
|---|---|
| Parts | 8, each on a MIDI channel (1–16) or omni |
| Voices | Up to 32 per part (256 in all), with click-free stealing |
| Engines | 53 (chapter 3), up to 16 knobs each |
| Modulation per part | 2 envelopes, 2 LFOs (5 shapes, free or synced, per voice or global), 8 matrix routes |
| Effects | Chorus, stereo delay (up to 4 s, synced, ping-pong), reverb (8-line FDN, up to 20 s); 3 sends per part; 6 chain orders |
| Tuning | A4 from 415 to 466 Hz |
| Sample rates | Any the host or device runs at; tested at 44.1, 48 and 96 kHz |
| Latency | 0 samples |
| Formats | VST3, CLAP, standalone app, live app |
| Platform | macOS, Apple Silicon and Intel (universal bundles) |
| Window | 1200 × 760 points, resizable down to 1170 × 700 |
| Version | 1.0.0 |

### Performance

What each engine costs in CPU is on [page 188](#perf-table). Most of them play 8 parts of 16 voices well inside real time on one core.

### Troubleshooting

| Problem | Try this |
|---|---|
| No sound | Check the part's power dot, **M**, its **Channel** and its key and velocity ranges. Is another part soloed? In the live app, check the output in the footer. |
| The live app hears no MIDI | Connect the keyboard before starting the app, or start it with `--midi` and part of the port's name. |
| A note won't stop | Press **Panic**. Check for a stuck sustain pedal, or a key held with Shift-click. |
| Crackles in the live app | Raise `--period`, or lower the parts' **Voices**. |
| Ableton doesn't list it | Turn on the VST3 user folder in Settings → Plug-Ins and rescan. |
| The delay ignores Time | **Sync** is on: set it to Off to use Time. |

<a id="perf-table"></a>

### Performance

Microseconds of CPU per 512-sample block at 48 kHz, on one core of an Apple M2 Pro (median of 1000 blocks; real time is 10 667 µs), each engine at its default knobs. From `cargo test --release -p synth-core --test perf -- --ignored --nocapture`; the README also lists heavier settings. The three effects together add about 35 µs per block while they play; an effect that is off, or hears nothing, costs nothing.

| Engine | 1 voice | 8 voices | 8 parts × 16 voices |
|---|---|---|---|
| Sine | 15 µs | 73 µs | 1077 µs (10 % of real time) |
| Analog | 31 µs | 212 µs | 3313 µs (31 % of real time) |
| Opal | 35 µs | 210 µs | 3360 µs (32 % of real time) |
| Strand | 21 µs | 106 µs | 1604 µs (15 % of real time) |
| Prism | 49 µs | 344 µs | 5418 µs (51 % of real time) |
| Glyph | 14 µs | 54 µs | 755 µs (7 % of real time) |
| Drawbar | 25 µs | 141 µs | 2166 µs (20 % of real time) |
| Squelch | 30 µs | 182 µs | 2869 µs (27 % of real time) |
| Chorale | 22 µs | 119 µs | 1791 µs (17 % of real time) |
| Tine | 18 µs | 84 µs | 1250 µs (12 % of real time) |
| Kit<br>every voice a cymbal, its costliest drum | 20 µs | 100 µs | 1499 µs (14 % of real time) |
| Hollow<br>bowed, 16 modes | 45 µs | 302 µs | 4752 µs (45 % of real time) |
| Swarm | 26 µs | 152 µs | 2326 µs (22 % of real time) |
| Orbit | 19 µs | 102 µs | 1634 µs (15 % of real time) |
| Velvet | 34 µs | 210 µs | 3268 µs (31 % of real time) |
| Scan | 39 µs | 261 µs | 4072 µs (38 % of real time) |
| Kink | 24 µs | 135 µs | 2090 µs (20 % of real time) |
| Compass | 36 µs | 234 µs | 3629 µs (34 % of real time) |
| Hammer | 36 µs | 227 µs | 3417 µs (32 % of real time) |
| Snap | 23 µs | 124 µs | 1863 µs (17 % of real time) |
| Quill<br>8' + 8' | 24 µs | 123 µs | 1894 µs (18 % of real time) |
| Vibe | 20 µs | 105 µs | 1580 µs (15 % of real time) |
| Breath | 19 µs | 94 µs | 1409 µs (13 % of real time) |
| Bow | 27 µs | 160 µs | 2461 µs (23 % of real time) |
| Fold | 41 µs | 277 µs | 4377 µs (41 % of real time) |
| Rip | 21 µs | 114 µs | 1738 µs (16 % of real time) |
| Grain | 28 µs | 158 µs | 2413 µs (23 % of real time) |
| Pixel | 18 µs | 83 µs | 1230 µs (12 % of real time) |
| Lexi | 20 µs | 98 µs | 1487 µs (14 % of real time) |
| Ether | 36 µs | 237 µs | 3756 µs (35 % of real time) |
| Jawari | 56 µs | 393 µs | 6254 µs (59 % of real time) |
| Bellows | 30 µs | 184 µs | 2878 µs (27 % of real time) |
| Undertow | 41 µs | 260 µs | 4089 µs (38 % of real time) |
| Fern | 43 µs | 289 µs | 4479 µs (42 % of real time) |
| Ratchet | 19 µs | 90 µs | 1321 µs (12 % of real time) |
| Bounce | 21 µs | 107 µs | 1611 µs (15 % of real time) |
| Life | 32 µs | 195 µs | 3021 µs (28 % of real time) |
| Mesh | 42 µs | 288 µs | 4465 µs (42 % of real time) |
| Sympathy | 42 µs | 247 µs | 4572 µs (43 % of real time) |
| Squall | 36 µs | 230 µs | 3592 µs (34 % of real time) |
| Rust | 37 µs | 245 µs | 3779 µs (35 % of real time) |
| Huddle | 42 µs | 275 µs | 4300 µs (40 % of real time) |
| Shard | 20 µs | 101 µs | 1499 µs (14 % of real time) |
| Drip | 27 µs | 116 µs | 1645 µs (15 % of real time) |
| Haze | 33 µs | 206 µs | 3223 µs (30 % of real time) |
| Spiral | 33 µs | 206 µs | 3214 µs (30 % of real time) |
| Helix | 18 µs | 81 µs | 1289 µs (12 % of real time) |
| Bloom | 31 µs | 188 µs | 2935 µs (28 % of real time) |
| Just | 18 µs | 69 µs | 983 µs (9 % of real time) |
| Cicada | 18 µs | 84 µs | 1239 µs (12 % of real time) |
| Corona | 37 µs | 247 µs | 3912 µs (37 % of real time) |
| Ivory | 236 µs | 529 µs | 6840 µs (64 % of real time) |
| Walnut | 99 µs | 730 µs | 11634 µs (109 % of real time) |

### Parameter list

*Every parameter a host can automate, by id. Part parameters exist once per part: `p{n}` is `p1` to `p8`. The 16 engine knobs of each part are `p{n}_m1` to `p{n}_m16`; what they do depends on the engine (chapter 3).*

| Group | Id | Name | Range | Default | What it does |
|---|---|---|---|---|---|
| Master | master | Master | -48dB – 6.00dB | -6.00dB | Output level of the whole synth |
| Master | tune | Tune | 415.0Hz – 466.0Hz | 440.0Hz | Concert pitch: the frequency of A4, for every part |
| Master | tempo | Tempo | 20BPM – 300BPM | 120BPM | Beats per minute for synced LFOs and the delay. A plugin host's tempo wins when it gives one |
| Effects | chorus_on | On | Off – On | On | Switch the effect on or off |
| Effects | chorus_rate | Rate | 0.05Hz – 5.00Hz | 0.60Hz | How fast the chorus sweeps |
| Effects | chorus_depth | Depth | 0% – 100% | 50% | How far the chorus sweeps: more is wider and more seasick |
| Effects | chorus_level | Level | 0% – 100% | 50% | How loud the effect is in the mix, and how much of it the next effects hear |
| Effects | delay_on | On | Off – On | On | Switch the effect on or off |
| Effects | delay_time | Time | 10ms – 4.00s | 375ms | Time between echoes, when Sync is off |
| Effects | delay_sync | Sync | Off – 1/8D | Off | Lock the echoes to the tempo, in notes. Off uses Time |
| Effects | delay_feedback | Feedback | 0% – 95% | 35% | How much of each echo comes back: more repeats |
| Effects | delay_damp | Damp | 0% – 100% | 30% | Darkens each repeat a little more |
| Effects | delay_pingpong | Ping-pong | Off – On | Off | Echoes bounce between left and right |
| Effects | delay_level | Level | 0% – 100% | 50% | How loud the effect is in the mix, and how much of it the next effects hear |
| Effects | reverb_on | On | Off – On | On | Switch the effect on or off |
| Effects | reverb_size | Size | 0% – 100% | 50% | Room size: small and tight to large and spacious |
| Effects | reverb_decay | Decay | 200ms – 20s | 2.00s | How long the reverb takes to fade by 60 dB |
| Effects | reverb_damp | Damp | 0% – 100% | 30% | Highs fade faster than lows: a darker, softer room |
| Effects | reverb_predelay | Pre-delay | 0ms – 200ms | 10ms | A gap before the reverb starts, so the dry note stays clear |
| Effects | reverb_level | Level | 0% – 100% | 50% | How loud the effect is in the mix, and how much of it the next effects hear |
| Effects | fx_order | Order | 6 orders | Chorus > Delay > Reverb | Which effect feeds which: each one hears the effects before it |
| Part | p{n}_on | On | Off – On | On | Switch the part on or off. An off part plays nothing |
| Part | p{n}_channel | Channel | Omni – 16 | Omni | The MIDI channel this part plays on. Omni: every channel |
| Part | p{n}_engine | Engine | Sine – Walnut | Sine | The instrument this part plays |
| Part | p{n}_voices | Voices | 1 – 32 | 16 | How many notes can sound at once. The oldest note makes room for a new one |
| Part | p{n}_level | Level | -48dB – 6.00dB | -6.00dB | The part's volume |
| Part | p{n}_pan | Pan | L100 – R100 | C | Left or right in the stereo mix |
| Part | p{n}_attack | Attack | 1ms – 10s | 5ms | Time to reach full level after a key goes down |
| Part | p{n}_decay | Decay | 10ms – 20s | 300ms | Time to fall from full level to the Sustain level |
| Part | p{n}_sustain | Sustain | 0% – 100% | 70% | Level held while the key stays down |
| Part | p{n}_release | Release | 5ms – 20s | 300ms | Time to fade out after the key comes up |
| Part | p{n}_bend | Bend | 0st – 24st | 2st | How far the pitch wheel bends, up and down, in semitones |
| Part | p{n}_mode | Mode | Poly – Legato | Poly | Poly: chords. Mono: one note at a time. Legato: one note, and overlapping notes don't restart it |
| Part | p{n}_glide | Glide | Off – 10s | Off | Time to slide from one note's pitch to the next. Fully left: off |
| Part | p{n}_glide_mode | Glide on | Always – Legato | Always | Always: every note glides. Legato: only notes played while another is held |
| Part | p{n}_vel_curve | Velocity | Soft – Flat | Linear | How hard you play maps to loudness. Soft: light playing is louder. Hard: you need to dig in. Flat: every note at full velocity, like an organ |
| Part | p{n}_mpe | MPE | Off – On | Off | MPE: each note on its own channel, with its own bend, pressure and brightness. Channel 1 is the master |
| Part | p{n}_mpe_bend | MPE bend | 0st – 96st | 48st | How far a single note bends in MPE, in semitones |
| Part | p{n}_keylo | Key low | C-1 – G9 | C-1 | The lowest key this part plays. Set it with Key high to split the keyboard |
| Part | p{n}_keyhi | Key high | C-1 – G9 | G9 | The highest key this part plays |
| Part | p{n}_vello | Vel low | 1 – 127 | 1 | The softest velocity this part answers. Set it with Vel high to layer by how hard you play |
| Part | p{n}_velhi | Vel high | 1 – 127 | 127 | The hardest velocity this part answers |
| Part | p{n}_transpose | Transpose | -24st – +24st | 0st | Shift the part's notes up or down, in semitones. Key ranges still follow the keys you press |
| Part | p{n}_mute | Mute | Off – On | Off | Silence the part. Its notes keep playing, so unmuting brings them straight back |
| Part | p{n}_solo | Solo | Off – On | Off | Hear only the soloed parts |
| Mod | p{n}_env{1,2}_attack | Attack | 1ms – 10s | 10ms | Env attack: time to rise to full |
| Mod | p{n}_env{1,2}_decay | Decay | 10ms – 20s | 500ms | Env decay: time to fall to Sustain |
| Mod | p{n}_env{1,2}_sustain | Sustain | 0% – 100% | 0% | Env sustain: the level held while the key is down |
| Mod | p{n}_env{1,2}_release | Release | 5ms – 20s | 300ms | Env release: time to fall to zero after the key comes up |
| Mod | p{n}_lfo{1,2}_shape | Shape | Sine – S&H | Sine | LFO shape: sine, triangle, saw, square, or S&H (a new random step each cycle) |
| Mod | p{n}_lfo{1,2}_rate | Rate | 0.01Hz – 50Hz | 2.00Hz | LFO speed, in cycles per second (when Sync is off) |
| Mod | p{n}_lfo{1,2}_sync | Sync | Off – 1/8D | Off | Lock the LFO to the tempo: one cycle per note length. Off: use Rate |
| Mod | p{n}_lfo{1,2}_mode | Mode | Voice – Global | Voice | Voice: each note has its own LFO, starting with the note. Global: one LFO for the part, running free |
| Mod | p{n}_mod{1..8}_src | Source | Off – Random | Off | What moves the destination |
| Mod | p{n}_mod{1..8}_dest | Dest | Off – Release | Off | What gets moved |
| Mod | p{n}_mod{1..8}_amt | Amount | -1.00 – 1.00 | 0.00 | How much, and which way. Pitch: 1 = 12 semitones |
| Part | p{n}_send_chorus | Chorus | 0% – 100% | 0% | How much of this part goes to the chorus |
| Part | p{n}_send_delay | Delay | 0% – 100% | 0% | How much of this part goes to the delay |
| Part | p{n}_send_reverb | Reverb | 0% – 100% | 0% | How much of this part goes to the reverb |

![](../assets/icon/icon-256.png)

SYNTHMORPH

MULTI-INSTRUMENT SYNTH

VERSION 1.0.0 · MIT LICENSE
