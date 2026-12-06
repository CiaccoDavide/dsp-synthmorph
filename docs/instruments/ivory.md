# Instrument: Ivory

## Identity
- **Engine id** (lowercase, stable, never renamed): `ivory`
- **Display name** (short, for chips): `Ivory`
- **One-line blurb** (shown as a tooltip): "A physically modelled acoustic piano: felt hammers on real strings, a soundboard, dampers, pedals and the whole instrument resonating"

## The sound
The most realistic acoustic piano Synthmorph can make, with no samples: a physical model in the spirit of the modelled pianos of the 2010s and 2020s.
- **The target:** a concert grand heard from the bench, that a pianist plays for an hour without it turning into "a synth". The parlour grand and the upright are variants of the same model.
- **What makes a piano real, and what Hammer (`piano`) only imitates:**
  - **The hammer** is a nonlinear felt spring that pushes back on the string. Harder playing shortens the contact and brightens the tone by physics, not by a filter. In the treble the hammer bounces and strikes twice.
  - **Strings are stiff:** the overtones run sharp, which is the low-note "growl".
  - **Two or three strings** per note, slightly out of tune, are coupled through the bridge. That is where the double decay and the slow beating come from: they emerge, they are not envelopes.
  - **Longitudinal waves and phantom partials:** the metallic "knock" of loud bass notes, which grows faster than the note itself.
  - **The soundboard** is what you actually hear: a dense body that colours every note and rings after it.
  - **The whole piano resonates.** Undamped strings answer:
    - under the pedal;
    - on held keys (press a chord silently, strike a note staccato, and the chord rings);
    - on the top keys, which have no dampers;
    - on the duplex scale.
  - **Dampers** land gradually and differently across the keyboard. A note released slowly sounds different from one released fast.
  - **The mechanics:** the key hitting the keybed, the damper lifting and returning, and the pedal's thump with the whole board breathing when it lifts the dampers.
  - **Unevenness:** each key of a real piano is voiced and tuned a little differently.
- **What it's for:** solo piano, classical, jazz and pop; the reference piano of the synth.
- **Must never sound like:** a sample loop, an organ with a decay, a perfectly even and perfectly tuned machine, or a piano through a reverb plugin (the body must be the piano's, not the room's).

**Hammer stays:** it is the light, cheap piano (about 10× cheaper). Ivory is the expensive, real one. Hammer's stored presets don't change.

## How it works

### The per-voice signal flow: the struck strings
```
hammer (nonlinear felt, mass) ⇄ string 1..3 (modes) → bridge (coupled) → bridge force
                                       ↑ longitudinal modes (tension modulation) ↗
```
- **String:** a bank of modes per string, in `engines/ivory.rs` (D93: modal, not a waveguide).
  - **Partials:** each is a damped complex resonator at n·f1·√(1 + B n²)/√(1 + B), so partial 1 is the note and B is exact at every partial, up to 96 modes below 12 kHz. B comes from a per-model, per-key table.
  - **Loss:** each partial decays at b1 + b3 (nπ/L)² (Chaigne and Askenfelt's law). b1 is set from a per-key T60 for partial 1, so high partials die faster.
  - **Calibration tables** for B, T60, the strike point, hammer mass, felt stiffness and exponent: from published piano measurements (Fletcher, Conklin, Chaigne & Askenfelt, Bank), cited in the code, `const` per model, interpolated per key.
- **The hammer:**
  - **Felt:** a mass on a nonlinear felt spring, F = K·xᵖ, with a small Hunt–Crossley loss (it pushes harder while being squeezed than while letting go), interacting with string 1..n at the strike point (about 1/8 of the length, per key).
  - **Speed:** velocity maps to the hammer speed, up to 6 m/s; Dynamics sets the slowest, from 1.5 m/s down to 0.2 m/s.
  - **Update:** implicit. Each sample solves the felt force for the compression at the sample's end, from the string's and the hammer's one-sample give, so the stiff treble felt stays stable at any speed (D93). When the hammer leaves the strings, its cost is zero.
  - **What emerges:** the contact time, the brightness and the "thump" of the force pulse. None of them is a separate envelope.
- **Unison and the bridge:**
  - **Strings per key:** 1, 2 or 3, as on the model piano.
  - **Mistuning:** each key's strings are mistuned by a per-key seeded amount scaled by Unison.
  - **Coupling:** all strings of a key terminate on one bridge admittance (a low-order filter), so they exchange energy through it (Weinreich). That gives the double decay, the beating and the aftersound.
  - **Soft pedal (una corda):** shifts the hammer to strike one string fewer, on its less-worn felt (softer).
- **Longitudinal modes:**
  - **Drive:** the string's tension change, the square of the transverse slope summed along a few taps, drives 2–4 resonators per key at the string's longitudinal frequencies (roughly 15–20 × f1 in the bass, from a table).
  - **Phantom partials:** a quadratic term adds them at f_m + f_n.
  - **Range:** active in the bass and tenor, and grows with the square of the amplitude, so it shows at forte.
- **The voice's output** is the bridge force, not "sound", written to the part's bus. It goes left or right by where it lands on the bridge: the bass bridge to L, the treble to R, crossfaded across the break. The shared stage turns it into sound.

### The shared stage: the piano body (one per part)
A new hook, `Instrument::post(&mut self, macros, l, r)` (D94), runs on the part's summed voice bus before its Level and Pan, in `engines/ivory_body.rs`. The soundboard is linear, so applying it once to the sum is the same as once per voice, at 1/32 of the cost.
- **Soundboard:**
  - **Low modes:** the modes of an orthotropic plate below 1.5 kHz for each model (built in `reset`): about 45 on the concert grand, whose first mode is at 48 Hz, a mode every 30 Hz as on measured boards (a plate's mode density is set by its size and first mode). Each decays at `π η f`, and each has a gain at each bridge (bass and treble), so a bass note and a treble note excite the body differently. The board rings once per bridge, so each mic channel can hear more of its own side.
  - **High band:** above about 1.2 kHz the body is dense: an 8-line feedback delay network (3–13 ms lines, a Hadamard mix), each bridge feeding the lines on its side, so no FFT runs on the audio thread (D37 holds).
  - **Direct:** the bridge force itself, high-passed at 45 Hz (a board radiates little below its first mode), mixed by mic.
- **Sympathetic strings:**
  - **The bank:** one resonator set per key, 8 partials each, at that key's own stretched and inharmonic partials: 88 × 8 two-poles. They are driven by the bridge force, and their output goes back to the soundboard.
  - **Which keys are open:** a key's set is undamped while:
    - its key is down;
    - the sustain pedal lifts the dampers, by the continuous pedal depth;
    - or it has no damper (the top 20 keys, from 89).
    A key whose own voice sounds is left out (that voice is its strings). The bank hears the voices one way: its keys don't drive each other or the voices (D95). Silent, undriven keys cost nothing (skipped).
  - **A silent press:** a velocity under 0.02 holds a key with its damper up and no hammer blow.
  - **Duplex:** a few resonators above the treble bridge at the aliquot ratios.
- **Mechanical noises,** synthesized, through the soundboard:
  - the keybed thump (scaled by velocity);
  - the damper lift and return (scaled by release speed);
  - the pedal's down and up thump;
  - the "whoosh" of the sympathetic bank when the pedal lifts every damper.
- **Mics (listener):**
  - **Player:** the bench, bass left.
  - **Close:** inside the lid, wide and bright.
  - **Audience:** farther, the image flipped and narrow, with more body.
  - Each is two outputs from the modal body (different mode gains per mic, from their positions) plus 2–6 early reflections off the lid.
- **Lid:** Closed, Half or Open: a directional high shelf and lid reflections. The room reverb is the master reverb, as for every engine.

### Dampers and pedal
- **Release:** the engine owns the pedal (a new opt-in, `Instrument::owns_pedal`). Then the part sends `release` at key-up, as with no pedal, and the engine reads a continuous pedal depth from `VoiceCtx` (a new `pedal: f32`, the CC 64 value). So **half-pedalling** works:
  - the dampers' contact pressure follows the depth;
  - a key-up under a half pedal decays at a rate between free and damped;
  - partial pedal lifts ring on.
- **Damper landing:** a damper lands over 20–80 ms (slower in the bass), raising each string's loss gradually and frequency by frequency, with a little damper buzz on loud bass notes. The release velocity (note-off velocity, if the part carries it) sets the landing speed.
- **Top keys:** the top 18 keys have no dampers.
- **Re-strike:** striking a key that is still ringing copies the old voice's string state (its delay lines and filters, within preallocated buffers) into the new voice. The nonlinear hammer then hits a moving string. This physically replaces Hammer's carried-ring approximation (D59).

### Voicing and unevenness
- **Unevenness:** a per-key seeded variation of hammer hardness (±10 %), unison mistuning, string level (±1 dB) and strike point (±3 %), scaled by Character: 0 is a perfect machine, 0.5 a well-kept concert piano, 1 a worn one.
- **Seed:** per model, so a preset always sounds the same piano.
- **Stretch tuning:** a Railsback curve from the model's B values (computed, not drawn), scaled by Stretch.

## Controls (macros, at most 16)
| # | id | Name | Range | Default | Unit | Curve | What it does |
|---|----|------|-------|---------|------|-------|--------------|
| 1 | model | Piano | Concert, Parlour, Upright | Concert | | choice | the instrument: string scale, hammers, soundboard and case |
| 2 | mic | Mic | Player, Close, Audience | Player | | choice | where you listen from |
| 3 | lid | Lid | Closed, Half, Open | Open | | choice | the lid: darker and closer to brighter and wider |
| 4 | hammer | Hammer | 0–1 | 0.5 | % | linear | the felt: soft and mellow to hard and bright |
| 5 | dynamics | Dynamics | 0–1 | 0.6 | % | linear | the hammer speed range your velocity covers: narrow to the full pp–fff |
| 6 | unison | Unison | 0–3 | 1 | × | linear | how far each note's strings are out of tune with each other |
| 7 | stretch | Stretch | 0–1.5 | 1 | × | linear | the octave stretch from the strings' stiffness |
| 8 | decay | Sustain | 0.5–2 | 1 | × | log | scales how long the strings ring |
| 9 | damper | Damper | 0–1 | 0.5 | % | linear | how fast and hard the dampers stop a note |
| 10 | resonance | Resonance | 0–1 | 0.5 | % | linear | sympathetic strings and duplex: how much the piano rings with itself |
| 11 | body | Soundboard | 0–1 | 0.5 | % | linear | how much the body colours and lengthens the sound |
| 12 | phantom | Knock | 0–1 | 0.5 | % | linear | longitudinal waves: the metallic bite of loud bass notes |
| 13 | mechanics | Mechanics | 0–1 | 0.3 | % | linear | key, damper and pedal noises |
| 14 | character | Character | 0–1 | 0.4 | % | linear | key-to-key unevenness: a perfect machine to a worn piano |

## Per-voice behaviour
- **Note start:** the hammer starts its flight at the strike. A re-struck key carries the string's motion (above). There is no phase reset to cause a click: the string starts at rest or moving, and the hammer pulse shapes the onset.
- **Note release:** the engine's dampers (above). The part's amp is sustain 1 with a long release, and `finished` (D34) frees the voice once its strings fall below −90 dB.
- **Velocity:** the hammer's speed, and so everything above. The part's velocity curve sets the speed and is **not** also applied as loudness (an opt-out: a physical model's loudness comes from the speed). The engine reports `velocity_is_loudness() = false` (D93).
- **Pitch:** follows the keyboard, stretched. Bend works (the tuning is updated per call) but is not a piano behaviour.
- **Notes outside 21–108:** the tables are clamped and extrapolated (`far_notes` covers them).

## Polyphony and CPU
- **Polyphony:** 32 voices with the pedal down is the real case.
- **Budget:** 32 voices plus the body under 20 % of one M2 core at 48 kHz.
  - **Voice:** 3 strings × up to 96 modes (fewer up the keyboard: a mode is a complex multiply) plus 4 longitudinal resonators.
  - **Body:** about 45 modes × 2 bridges × 2 mic channels, plus the FDN, plus the open sympathetic resonators (up to 704 two-poles with the pedal down): 3–5 k operations a sample.
- **Fallback:** the sympathetic bank renders in 16-sample pieces of the bridge force when it is over budget.

## Presets to ship (6)
| Name | Description | Demo phrase |
|---|---|---|
| Concert D | Concert, Player, Open: the reference | dynamics |
| Recital Hall | Concert, Audience, Resonance 0.6 | pedal |
| Studio Close | Concert, Close, Hammer 0.6, Mechanics 0.4: a pop and jazz piano | chords |
| Parlour | Parlour, Half lid, Character 0.5 | waltz |
| Home Upright | Upright, Closed, Character 0.6, Mechanics 0.5 | pedal |
| Felt Night | Upright, Hammer 0.05, Lid Closed, Mechanics 0.6: the intimate felt piano | new: `nocturne` (slow, soft, half-pedalled, staccato over a silently held chord) |

## Tests that prove it works
- **Pitch and inharmonicity:**
  - Stretch 0: partial 1 of every A, from 21 to 105, within ±1 cent of the note.
  - Note 33: partials 1–30 within ±3 cents of n·f1·√(1 + Bn²)/√(1 + B), with the table's B.
  - The stretch, measured from the partials, matches the Railsback curve within ±3 cents across the keyboard.
- **The hammer:**
  - the contact time (from a test hook) shortens from pp to ff;
  - note 60's partial 16, against its fundamental, rises by at least 15 dB from velocity 0.2 to 1 (the centroid barely moves, since the fundamental dominates it);
  - every key gets one blow, with no bounce (the double contact of the first draft does not happen on one string; it is checked again with the unisons).
- **Dynamics:** the peak range from velocity 0.1 to 1 is at least 28 dB at Dynamics 1 (hammer speeds 0.25–6 m/s) and 14 dB at the default.
- **Coupling:**
  - **Double decay emerges:** note 60's fundamental falls at least twice as fast over 0–0.5 s as over 2–5 s, with no imposed envelope (a single string at Unison 0 shows one rate).
  - **Beating:** the partials' ripple is under 1 dB at Unison 0 and over 3 dB at Unison 2.
- **Longitudinal:** note 28: at ff, the phantom partials at f_m + f_n are present and rise by at least 1.7 dB per dB of the fundamental across velocities; at Knock 0, they are absent. (Built on key 33 at 2 f8, D96.)
- **T60:** the T60 per key against the table, within ±20 %.
- **Silent key:** hold C3 (velocity 0.01, nearly silent) and strike C4 staccato: C3's 2nd partial rings at least 20 dB above the same test with C3 not held.
- **Pedal:**
  - down: a staccato C4 makes the other keys' resonators ring, and the energy away from C4's partials is 10 dB above pedal-up;
  - a pedal depth of 0, 0.5 and 1 on a released note gives monotonic decay rates, with 0.5 strictly between.
- **Dampers:**
  - note 60 released falls 60 dB in about the table's damped T60;
  - bass dampers land slower than treble ones;
  - note 100 is undamped.
- **Re-strike:** a ringing note struck again has no step above the click threshold, and its level adds, not resets.
- **Soundboard and mics:**
  - the body's low modes appear in the response to a bridge impulse (a test hook);
  - note 30 pans left and note 100 right on Player, and reversed on Audience;
  - Soundboard 1 against 0 raises the body's ring 0.2–0.6 s after an impulse by at least 10 dB;
  - the open lid lifts partial 20 at least 5 dB over the closed one;
  - every key peaks between −11 and −2 dBFS through the body at full velocity;
  - the body rings on after the voices end, then the part stops calling it (exact silence).
- **Mechanics:** Mechanics 0 against 1 on a pp note: the keybed thump adds a low burst at the note's onset.
- **Determinism and blocks:**
  - render-call independence (1-, 7- and 32-sample calls give the same output ±1e-5);
  - bit-identical repeats;
  - the first sample of the note at its start.
- **Stability:** a 10-note fff cluster with the pedal down and every macro at its ends stays finite and below 0 dBFS at the chord preset level.
- **Standard:** level, release, NaN at the macro ends, denormals, no_alloc (both), far_notes, and the perf budget.

## Open questions (with the recommended answer)
1. **A new engine or an upgrade of Hammer?** *Recommended: new.* Hammer's stored presets keep their sound, and the two serve different budgets.
2. **New hooks:** `post` (a shared body), `owns_pedal` with `VoiceCtx::pedal` (half-pedalling), and `velocity_is_loudness`. *Recommended: add all three as opt-in defaults (no change to any other engine), with one D-entry each.*
3. **Soundboard: convolution or modes?** *Recommended: modes plus an FDN, no FFT on the audio thread.* Convolution needs a measured impulse response we don't have the rights to, and would break D37.
4. **Release velocity:** does the part pass note-off velocity? *Recommended: add it to `VoiceCtx` if it is missing (a small change); otherwise use a fixed landing time.*
5. **Reference recordings for A/B listening:** *Recommended:* the user supplies a few licensed recordings of a real grand, compared by ear and by spectrogram, and never committed. Tests rely only on published measurements.
6. **Name:** Ivory. *Recommended: yes.*
