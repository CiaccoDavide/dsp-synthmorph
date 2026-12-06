# Engine plan: Ivory (`ivory`)

**Goal:** the most realistic acoustic piano Synthmorph can make: a physical model with a nonlinear hammer on stiff modal strings, unisons coupled at the bridge, longitudinal modes, a shared modal soundboard with sympathetic strings and mics, dampers, continuous pedalling and mechanical noises. Spec: `docs/instruments/ivory.md`. Hammer (`piano`) stays as the light piano.

It is several times the size of any engine so far, so it is built in **six milestones, each committed and pushed** once its tests pass. It stays hidden from the engine list until milestone 6 (see "Hiding it while in progress").

## Milestone 1: one string and the hammer (done)
- **The string is modal, not a waveguide (D93).** Each partial is a damped complex resonator at the stiff string's own frequency `n f0 √((1+Bn²)/(1+B))`, decaying at `b1 + b3 (nπ/L)²`, up to 96 modes below 12 kHz. B is exact at every partial (no dispersion all-pass to fit), and the hammer reads the string at the strike point as `Σ sin(nπβ) qn`.
- **The hammer** is a mass on a felt spring `K dᵖ` with a small Hunt–Crossley loss, coupled to the modes **implicitly**: each sample solves the felt force for the compression at the sample's end (Newton, from the string's one-sample give and the hammer's), so it stays stable at any speed with no sub-stepping. It exposes its contact count and length to tests.
- **The tables** (length, tension, B, T60, b3, strike point, hammer mass, felt K and p, and the voicer's gain per key) are smooth curves through published values for a concert grand; Parlour and Upright scale the bass. The stretch is an aural tuner's: 4:2 octaves from A3 up, 6:3 below, spread smoothly over the keys.
- **`velocity_is_loudness() -> bool`** (default true) lands here, since Ivory owns its loudness from the start: the part doesn't scale its voices by velocity.
- **Hidden:** `EngineKind::hidden()` keeps Ivory out of the picker, the README engine list and the demos' engine list until milestone 6.
- **Tests** (`tests/ivory.rs`): every A at its pitch; partials 1–30 of note 33 on the stiff-string formula; the stretch on the tuner's curve; one blow whose contact shortens and whose partial 16 rises 15 dB from velocity 0.2 to 1; the dynamic range set by Dynamics; every key near −6 dBFS at full velocity; the fundamental's T60 against the table, and scaled by Sustain; high partials dying faster; the damper and the undamped top; the first sample; call independence; voice reuse; the part leaving loudness to the engine; macro extremes; exact silence at the end.
- **The treble double contact** from the first draft is dropped: with one string and the implicit hammer, no key bounces at any velocity, and a real double contact needs the coupled unisons. Milestone 2 checks again.

## Milestone 2: unisons and the bridge (done)
- 1, 2 or 3 strings per key (from keys 29 and 48), with per-key seeded mistuning × Unison (the farthest string 0.6 cent out at Unison 1, the mean kept on the note). Each partial of the strings couples through the bridge: after each sample the bridge takes a share of the strings' mean, mode by mode, so their common motion loses `strings ×` the bridge's share of the loss (60 % of the fundamental's) and their differences none. It only removes energy, so it is passive at any setting (D93).
- **Cost:** once the hammer has gone, the top modes are dropped as they fall under −160 dB at the output. 16 voices of keys 36–81 take about 15 % of one core. The hammer strikes all of them, or one fewer under the soft pedal.
- **Tests:** the strings per key and the soft pedal's missed string; the double decay emerges at Unison 1 and in-tune unisons fall at one rate; a wider Unison leaves a louder aftersound; a single-string key ignores Unison; una corda is softer and darker; every key stays bounded at Unison 3. Pitch, partial and T60 tests read in-tune unisons (Unison 0), since mistuned strings beat.

## Milestone 3: the body (`post`) and the mics (done)
- **New hooks (D94):** `has_post`, `post(&mut self, macros, l, r)` and `post_ringing`, all with defaults that change nothing.
  - **Where it runs:** `Part::render_chunk` sums the voices of the engine with a shared stage into a bus of their own (after the amp envelope and voice gain), calls `post` on it, and adds it to the part's bus before Level and Pan. Other engines' voices (a switch in progress) stay on the plain bus. The part keeps calling `post` on silence while it says it rings, then stops.
  - **Records:** D94; the BLUEPRINT's Instrument section; `no_alloc` reaches it through `EngineKind::ALL`.
- **The body** (`engines/ivory_body.rs`): the plate's modes below 1.5 kHz per model (built in `reset`, about 45 on the concert grand), once per bridge; an 8-line FDN above 1.2 kHz; a high-passed direct path; the mics (Player, Close, Audience) as board points plus a direct mix; the lid (a high shelf, a level and a reflection off the lid); the Soundboard macro (the body's share and its ring).
- **Voices** write the bridge force by zone: L is the bass bridge (keys up to 28), R the treble (all of it from key 88), shared linearly between.
- **Tests:** the body rings at its modes after an impulse; each mic hears the bass and treble on its own sides (Audience mirrored); Soundboard lengthens the ring; the open lid is brighter and louder; every key peaks near −6 dBFS through the body; no delay; it rings on after the voices, then stops; a mic change doesn't click.

## Milestone 4: dampers, the pedal and resonance (done; D95 records what was built: hooks `owns_pedal`, `pedal`, `key_up` instead of `VoiceCtx` fields, the bank one-way and in `post`, the damper buzz and duplex moved to milestone 5)
- **New hooks:**
  - **`Instrument::owns_pedal() -> bool`** (default false). When true, the part sends `release` at key-up even under the pedal, and `VoiceCtx` gains **`pedal: f32`**, the raw CC 64 depth. The part needs that value (today it keeps a bool). Release velocity goes in `VoiceCtx` too, if the part has it.
  - **Note-off velocity:** `Msg::NoteOff` and `Msg::Sustain` carry a velocity and a depth (the plugin, the live app's MIDI and keys, the demo phrases and the tests all build them).
  - **Records:** D-entries, a BLUEPRINT update, and a part test that the other engines' pedal behaviour is unchanged.
- **Dampers:** a gradual, frequency-dependent loss ramp over 20–80 ms (slower in the bass), set by the release speed, plus the damper buzz. The top 18 keys have no dampers. Half-pedal pressure from `pedal`.
- **Sympathetic bank** in `post`:
  - 88 × 8 resonators at each key's own partials, driven by the bridge force, with their output back into the body;
  - a key is open when it is held, when the pedal is down (by depth) or when it has no damper;
  - **Held keys:** a voice that is held, even a silent one, opens its key (`begin_chunk`, D35, gives the busy flags; the voice tells the bank its key).
  - The duplex resonators in the treble.
- **Re-strike:** `start` finds the newest other voice on the same key and copies its string state (buffers sized alike in `reset`) before the hammer flies.
- **Tests:** the silent-key resonance, the pedal's sympathetic energy, the half-pedal decay ordering, the damper T60 and its bass/treble order, the undamped top keys, and re-strike with no click and with added level.

## Milestone 5: longitudinal modes, mechanics, character (done; D96 records what was built: one longitudinal ring per key on the squared bridge force, the damper buzz as the felt noise, and no duplex)
- **Longitudinal resonators** per key (2–4), driven by the squared slope at a few taps, plus the quadratic phantom term; the Knock macro.
- **Mechanics:** the keybed thump, the damper lift and return, the pedal thumps and the pedal "whoosh", all through the body.
- **Character:** per-key seeded unevenness (hardness, mistuning, level and strike point), per model.
- **Tests:**
  - the phantom partials grow at least 1.7 dB per dB and vanish at Knock 0;
  - Mechanics adds the onset burst;
  - Character 0 gives identical neighbouring keys (an equal spectral shape after transposition), and 1 gives measurable spread.

## Milestone 6: ship (done; D97)
- **CPU:** a perf row "Ivory, 32 voices, pedal down", under the budget. Optimisations if needed, in order:
  1. skip silent resonators;
  2. fewer modes in the bass, where the top partials are tiny;
  3. the sympathetic bank in 16-sample pieces.
- **Presets:**
  - six presets, with the sends set (a little Reverb);
  - a new phrase `nocturne` (and its test in `demo.rs`), with the pedal carried as CC 64 values, half depths included, if the phrase format allows; otherwise D-entry how;
  - SAMPLES; render, look at the montage, listen.
- **Skin:** `IVORY`, a classic look:
  - gloss black lacquer (a near-black vertical gradient with a soft highlight band), with ivory-white and black key-coloured knob caps alternating;
  - a thin gold stripe, and felt-red as the accent (the hammer felt);
  - no `Live` (a classic).
- **Screenshots:** two Engine card shots, looked at (14 macros: two rows).
- **Docs:** the usual instrument checklist (README, CHANGELOG, BLUEPRINT, the instruments README with its manual backlog, `DESCRIPTIONS`, D-entries). The README explains Ivory against Hammer.
- **Final check:** `scripts/test-engine.sh ivory`, which must say EXIT 0 and is the full suite, since the part changed.
- **Listening:** the user's A/B listening against a reference grand (spec, open question 5). Changes from it are logged in the D-entry.

## Hiding it while in progress
An `EngineKind` variant can't be added and later removed (append-only), so the variant is appended in milestone 1 with its final id `ivory`:
- `EngineKind::hidden()` keeps it out of the UI's engine picker, the README's engine list and the demos' engine list until milestone 6 (D93);
- `no_alloc`, `far_notes` and every other test see it from the first commit, so every milestone stays green and safe to push.

## Risks
- **The hammer's stability on treble ff:** solved by the implicit contact (D93).
- **The coupled bridge can go unstable if the admittance isn't passive:** the admittance is designed positive-real, and a stability test runs every key at Unison 3.
- **Modes cost:** 96 modes per string in the bass, and three strings per key from milestone 2. The perf row is watched from milestone 1.
- **CPU with pedal-down clusters:** the budget test, plus the fallback list above.
- **"Realistic" is judged by ear:** the measured tests keep the physics honest, and only listening sets the voicing.

## Don't
- Don't use samples or impulse responses of real pianos, and don't name any piano maker on the card, in presets or in the blurb.
- Don't fake what should emerge: no imposed double-decay envelopes, no filter for velocity brightness, no envelope for the hammer thump.
- Don't change Hammer's sound.
- Don't run an FFT on the audio thread (D37).
