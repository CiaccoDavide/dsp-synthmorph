# Decisions

Short records of choices another agent might otherwise re-open. Newest last. Format: what, why, consequence.

## D1. One plugin, many engines, multi-timbral by MIDI channel
- **What:** Synthmorph is one CLAP/VST3 instrument with 8 parts. Each part has its own MIDI channel (or omni) and its own engine.
- **Why:**
  - The user asked for a "multi-instrument" synth.
  - One plugin keeps one UI, one preset system and one build.
  - Splits and layers come from channel and key ranges.
- **Consequence:** every engine must fit the shared `Instrument` API and the 16-macro model.

## D2. Same stack and look as Spectromorph
- **What:** Rust, nih-plug at the pinned rev, egui (glow), cpal + midir for the live app. Spectromorph's theme, knob, cards and preset bar.
- **Why:** they are proven in the sister project: they pass clap-validator and pluginval, and the screenshot pipeline works.
- **Consequence:** keep `Cargo.lock` versions in step with `../dsp-spectrogram` unless there is a reason to move.

## D3. 16 normalized macros per part, named by the engine
- **What:** each part has 16 host parameters `p{n}_m1..m16`, stored 0..1. The selected engine's `MacroSpec`s give them names, ranges, units and curves.
- **Why:** hosts need a fixed parameter list. A table that grew per engine would give 8 parts × every engine × every control.
- **Consequence:**
  - An engine has at most 16 user controls. Deeper settings go in engine-specific choice macros or in the modulation matrix (phase 4).
  - Switching engine resets the part's macros to that engine's defaults (UI and presets).
  - Host automation of `m3` means different things on different engines, which is acceptable.

## D4. Presets store macros by engine-local id, in engine units
- **What:** `"macros": {"1": {"tone": 0.4, "fine": 7.0}}` instead of raw `m1..m16`.
- **Why:** engines can then add, reorder or rescale macros without breaking presets. A missing key falls back to its default.
- **Consequence:** `MacroSpec::id` is append-only and never renamed, just like parameter ids.

## D5. Every engine preallocated per part; switching is an index
- **What:** `EngineBank` holds one instance of every engine for each part, created in `new` / `reset`.
- **Why:** switching engine on the audio thread must not allocate.
- **Consequence:**
  - Memory grows with (engines × parts). An engine with large tables (samples, wavetables) should share them read-only through `Arc` built off the audio thread, not copy them per part.
  - Dispatch is `&mut dyn Instrument` from a `match`. That costs no allocation and one virtual call per voice per block.

## D6. The part owns envelope, velocity, level, pan and bend; the engine makes the raw voice
- **Why:** voice handling stays identical across engines (stealing, kill fade, sustain), and each engine stays small.
- **Consequence:** an engine that needs its own envelopes (FM operators, a filter envelope) keeps them internally and reacts to `start` / `release`. The part's amp envelope still applies on top. Phase 4 adds shared mod envelopes and LFOs.

## D7. Sample-accurate events by splitting the block
- **What:** `Synth::process` renders up to each event's time, applies the event, and continues.
- **Why:** timing is exact and needs no per-sample event checks inside engines.
- **Consequence:** engines must handle `render` calls of any length from 1 sample to `max_block`.

## D8. The UI talks plain values, not nih-plug's normalized values
- **What:** `ParamAccess::norm` is `specs::to_norm(plain)`.
- **Why:** the spec table's log curve differs from nih-plug's skewed range, and the live app has no nih-plug at all.
- **Consequence:** knob travel can differ slightly from a host's generic slider for log params. Values are always exact.

## D9. The Engine choice range is at least 0..1
- **What:** with one engine, the range is 0..1 and the extra value clamps to the last engine.
- **Why:** a range of 0..0 breaks normalization (NaN) and nih-plug.
- **Consequence:** none for users. The range grows as engines are added, and hosts store plain values.

## D10. Controllers are per MIDI channel; MPE is a per-part switch
- **What:** every part tracks bend, mod wheel, pressure and CC 74 per MIDI channel, and each voice follows its own channel. A per-part `mpe` switch (with `mpe_bend`, default 48 st) makes the part an MPE lower zone: it listens to every channel (the Channel setting is ignored), channel 1 is the master and reaches every note (bend on the part's Bend range), and channels 2–16 add their own per note (bend on MPE bend).
- **Why:** the user chose this over "per channel, no switch" (no master channel, wrong bend range for MPE controllers) and "CLAP expressions only". Per-channel tracking is also right without MPE, for an omni part played from two keyboards.
- **Consequence:** two part params per part (`mpe`, `mpe_bend`). Upper zone and MPE configuration messages (RPN 6) are not handled; add them as new options if a controller needs them.

## D11. Glide works in every play mode
- **What:** in Poly, each new voice glides from the last note played (Prophet-style). `Glide on: Legato` glides only while another key is held. In Mono and Legato the slide starts from the sounding voice, mid-glide included.
- **Why:** the user chose it, so the Glide knob is never dead.
- **Consequence:** glide time is constant whatever the interval (a straight line in note units over the set time).

## D12. Mono retriggers like a steal; Legato and returns move the voice
- **What:** in Mono a new note starts a fresh voice and the old one takes the 3 ms kill fade (the stealing path), so engines get `start` and their own envelopes restart. Releasing the newest key while older ones are down moves the voice back to the newest held key with no new attack. Legato moves the voice for overlapping notes too. A voice held only by the pedal still counts as "on" for Legato.
- **Why:** it reuses the click-free stealing path, and it never calls `start` on a sounding voice (which would reset the phase and click).
- **Consequence:** `Instrument::start` is only ever called for a fresh voice. Velocity is kept across legato moves.

## D13. The Sine adds wheel, pressure and brightness to Tone (replaced in phase 4, see D26)
- **What:** the Sine's Tone is `tone macro + wheel + pressure + brightness`, clamped to 0..1.
- **Why:** the user chose to make expression audible now, and the tests can hear it (2nd-harmonic level by FFT).
- **Consequence:** phase 4's matrix may replace this with routes. If it does, update `sine.rs` and the tests in `tests/play.rs` that use the Sine to hear controllers.
- **Replaced (phase 4):** the user chose matrix routes over keeping the hard-wiring. The Sine's Tone is now only its macro (plus any routes). The matrix starts empty, so wheel, pressure and brightness do nothing until routed. `tests/play.rs` routes them to Tone in its `settings()`.

## D14. Part cards are two knob rows tall
- **What:** the Voice, Part and Master cards have two rows of knobs (`CARD_ROWS`). The row height includes room for the knob handle and value text (`KNOB_ROW_H = KNOB + 42`).
- **Why:** the user chose two rows over a tabbed Voice card. Phase 1's controls did not fit one row next to an 8-macro engine.
- **Also:** the Master card is one knob plus 28 px wide (`MASTER_W`), so its title fits; its knobs are centred.
- **Consequence:** the spectrogram is about 70 px shorter (cards are 210 px tall instead of 138). A card never has more rows than `CARD_ROWS` (tested).

## D15. Voices render at control rate; brightness is unipolar
- **What:** the part renders each voice in pieces of 32 samples, updating glide and smoothed controllers between pieces. Brightness (CC 74, CLAP brightness) is read as 0..1 from 0, not centred.
- **Why:** glide and expression need to move inside a block without per-sample virtual calls. A centred brightness would need a per-controller "rest" value that the MIDI stream does not give.
- **Consequence:** about 16 render calls per voice per 512-sample block. A4 is read per piece and not smoothed: a tuning jump is a pitch jump, but the phase stays continuous, so it never clicks.

## D16. A part preset (and Paste) carries the sound; the slot keeps its placement
- **What:** part presets, "Load part preset" and "Paste part" carry the engine, macros, envelope, voices, mode, glide, velocity curve, transpose, bend, MPE, level and pan. The target part keeps its on/off, channel, key and velocity ranges, mute and solo (`Pp::is_placement`).
- **Why:** the user chose it. Loading a bass into the low split keeps the split.
- **Consequence:** a part preset file has no placement keys. A new part param must be classed in `Pp::is_placement`: sound by default.

## D17. Mute and solo fade the output, like a desk
- **What:** a muted or un-soloed part's output fades to silence over 10 ms, but its voices keep playing, so unmuting during a held chord brings it straight back. Solo is exclusive-additive: soloed parts add up; Cmd/Ctrl-click on S solos only that part. Mute wins over solo.
- **Why:** the user chose desk behaviour over "a muted part stops taking notes".
- **Consequence:** muted parts still cost CPU. The Parts card's peak meter reads the faded output, so it is empty while muted (the voice count still shows).

## D18. Ranges test the key pressed; transpose applies at note-on
- **What:** key ranges test the incoming key, before transpose (a split at C4 stays at C4 when the bass part is transposed down). Velocity ranges are in MIDI units (1..127). An inverted range (low above high) holds nothing. Transpose is added when the note starts: changing it doesn't move held notes.
- **Why:** the user chose "the key you press", as samplers and workstations do. Applying transpose at note-on keeps note-offs, glide and the scale table simple.
- **Consequence:** note-offs, the pedal and controllers are never range-filtered, so a note whose range changed while it was held still releases.

## D19. A Range card, and 6 macros per Engine row
- **What:** the bottom row is Engine, Voice, Part, Range (Key low, Key high / Vel low, Vel high), Master. Transpose takes the free slot in Voice row 2. The Engine card shows 6 macros per row (was 8).
- **Why:** the user chose this over three knob rows, to keep the spectrogram's height.
- **Consequence:** engines with 7–12 macros use 2 rows, 13–16 use 3 (the cards grow with them). The Parts card's level fader mirrors the Level knob; the knob stays the param's one home.

## D20. Demo mode can set any parameter
- **What:** `synthmorph_live --demo … --set ID=VALUE` (repeatable) sets a parameter after the preset loads.
- **Why:** screenshots of states no factory preset has (mute and solo) without adding presets just for pictures.
- **Consequence:** in zsh, pass each `--set` as its own word (a `$VAR` holding several flags is not split).

## D21. Part colours on the spectrogram come from per-part FFTs
- **What:** behind the spectrogram's **Parts** chip (off by default, saved with the project), each pixel takes the colour of the part loudest at that frequency, at the brightness the palette gives it. `Synth` keeps each part's mono output for the last block (`part_output`); while the chip is on, the analyzer runs 8 more FFTs and sends the loudest part per row (`Column::part`, `NO_PART` below −90 dB).
- **Why:** the user chose it over a coloured strip of peak meters or tinting whole columns, which can't show a split. Measured: one FFT stream costs 0.15% of a core at 48 kHz, so the 8 more cost about 1.2%, only while the chip is on.
- **Consequence:** `Part::render` writes its own contribution into an optional mono buffer. Blocks longer than `max_block` still play, but their part outputs are not kept (the coloured columns then read the tail as silence). The UI turns the analysis on through an atomic in `Meters`.

## D22. The live app's minimum window fits a 16-macro engine
- **What:** `MIN_SIZE` is 1160×680 for the UI (the live app adds 40 px for its footer). The old 1060×660 did not fit: an engine with 6 or more macros needs a 1156 px card row, and 13–16 macros left the spectrogram and Parts card about 160 px. The bottom cards never flex; the spectrogram and Parts card do.
- **Why:** the user chose "raise the minimum" over fewer macros per row or a scrolling card row.
- **Consequence:** `the_smallest_window_still_fits_everything` draws the UI headless at `MIN_SIZE`, with Sine and with `WIDE_TEST_ENGINE` (16 macros). A card row that grows needs a larger `MIN_SIZE`. The plugin editor stays 1200×760.

## D23. The keyboard shows every part's keys, in its colour
- **What:** `Meters` holds a 128-bit keys-down mask per part, written each block from the part's key stack: the keys pressed (before transpose) that passed the range, not notes held only by the pedal. A key lights in the selected part's colour when that part (or the UI) holds it, else the lowest part holding it.
- **Why:** the user chose all parts over the selected part only, so a split shows its zones.
- **Consequence:** the keyboard shows what the host or MIDI plays, too.

## D24. Part actions live at the bottom of the preset menu
- **What:** the preset menu lists the multi presets, then "Part N · Engine": **Load into part** (a collapsing list of factory and user part presets), **Save part…** and **Init part**. "Save as…" is now "Save multi…". The Parts card's right-click menu keeps its own copy, paste, load and save, plus Init part.
- **Why:** the user chose one menu over a second pill in the header.
- **Consequence:** **Init part** resets the sound to the defaults (Sine, its macro defaults) and keeps the placement, like loading a part preset (D16).

## D25. Small UI behaviours
- **Shift-click latches a key** on the on-screen keyboard: it holds until Shift-clicked again or Panic, which also forgets every note the UI holds. A plain click never releases a latched key.
- **1–8 select a part** unless a text field has focus (the name dialog); they never play notes.
- **The Engine card's title is the part and its engine** ("1 · Sine"). `card_rects` still calls it "Engine", so `--card Engine` works.
- **Every knob has a tooltip:** fixed params from `specs::tip`, macros from `MacroSpec::blurb` (`.with_blurb`). A test fails on an empty one.
- **`WIDE_TEST_ENGINE`** is a 16-macro `EngineInfo` that the UI can show instead of the part's engine (`Gui::engine_override`, `--wide-engine`), only for layout tests and screenshots. It is not an `EngineKind`, so it never touches ids or presets.

## D26. How modulation works
- **What:** each part has 2 mod envelopes (ADSR, per voice), 2 LFOs and an 8-slot matrix (`synth-core/src/modulation.rs`). Every route adds `source × amount` (amount −1..1) to its destination; several routes to one destination add up.
- **Sources:** Velocity (after the curve, 0..1), Key (`(note − 60) / 60`, so C4 is 0 and the range is −1..1), Wheel, Pressure and Brightness (0..1, smoothed per voice), LFO 1 and 2 (−1..1), Env 1 and 2 (0..1), and Random (−1..1, drawn once per note). Brightness is a source too, since the controller exists from phase 1.
- **Destinations and units:**
  - a macro: its normalized value plus the sum, clamped to 0..1, so a macro never leaves its range (tested);
  - Level: amplitude × (1 + sum), clamped 0..2;
  - Pan: added to the part's pan per voice, clamped −1..1, equal-power;
  - Pitch: 1 = **±12 semitones** (the user's choice), added to the note;
  - Attack, Decay, Release: the amp envelope time × 2^(4 × sum), so 1 is ×16 and −1 is ÷16.
- **Rate:** modulation is evaluated per voice every `CONTROL` (32) samples, like pitch and controllers. Level and pan gains ramp linearly across each piece, so they never click (tested). Macros and pitch step per piece; engines already ramp their timbre controls across a call.
- **LFOs:** Sine, Triangle, Saw (up), Square and S&H (a new random value per cycle). **Voice** mode restarts the LFO at every note-on; **Global** mode runs one free LFO per part, whether or not anything plays. Rate is 0.01–50 Hz, or synced (D27).
- **Ids:** the order of `Source::ALL`, the destination index (Off 0, macros 1–16, Level 17, Pan 18, Pitch 19, Attack 20, Decay 21, Release 22), `LfoShape` and `Sync` are stored by hosts and presets as choice values: append only.
- **Params:** per part, `env{1,2}_{attack,decay,sustain,release}`, `lfo{1,2}_{shape,rate,sync,mode}` and `mod{1..8}_{src,dest,amt}` (40 params), in the host group "Part N/Mod". They are part of a part's sound, so they travel with part presets.
- **Not done:** no "via" scaling (e.g. the wheel scaling an LFO's depth); routes can't target the mod envelopes or LFO rates; host params are never modulated (the plan's rule).

## D27. Tempo: the host's, else the Tempo param
- **What:** synced LFOs use the host transport's tempo when the host gives one, else the global **Tempo** param (20–300 BPM, default 120). The live app has no host, so it always uses the param (a drag field in the LFOs card title). `synthmorph::tempo(host, param)` picks one.
- **Why:** the user chose host-first with a BPM fallback.
- **Tempo is not part of a sound:** `presets::is_sound` excludes it. Loading a preset leaves the BPM alone, and a new BPM doesn't mark the preset as modified. It is still written to preset files, so the live app's last session keeps its BPM.
- **Demos:** each demo phrase has a tempo (`demo::tempo`: bass and split 110, lead 150, otherwise 120). `render_demos` and demo mode use it, as a host would.
- **Not done:** global LFOs don't lock their phase to the host's song position; they run free from when the plugin starts.

## D28. A Play / Mod switch swaps the bottom cards
- **What:** two chips above the bottom cards (`STRIP_H` 22 px) switch them between **Play** (Engine, Voice, Part, Range, Master) and **Mod** (Engine, Envelopes, LFOs, Matrix). The choice is saved with the UI state (`UiPersist.mod_view`).
- **Why:** the user chose a switch over a taller window or a tab per card. The Engine card stays in both views, so the macros you route to stay in view.
- **Master is not in the Mod view.** The question proposed that Engine and Master stay; at 1170 px there was no width left for Master next to the Matrix. Master and Tune are one click away in Play.
- **Matrix:** a row per slot: source and destination pickers (destinations use the engine's macro names, unnamed macros read "M n") and a bipolar amount bar (drag; Shift for fine; double-click resets). The value reads in semitones for Pitch, in % otherwise, on the empty side of the bar. The card grows with the window up to `MATRIX_MAX_W`.
- **Size:** `MIN_SIZE` is now 1170×700 (from 1160×680): the Mod cards and the switch strip need it. `the_mod_switch_swaps_the_part_cards_and_they_fit` checks both views at `EDITOR_SIZE` and `MIN_SIZE`.

## D29. Analog: both filters, one Detune knob, no Drive
- **What:** Analog's 16 macros, in stored order: Wave 1, Wave 2, PW, Detune, Mix, Sub, Noise, Filter, Cutoff, Reso, Env amt, Keytrack, F.Attack, F.Decay, F.Sustain, F.Release.
- **Why:** the plan's controls came to 18. The user chose to keep both filters (a Filter choice: LP 12, BP, HP from the state-variable filter, and LP 24 from the ladder), to give osc 2 one continuous Detune knob (±24 semitones; Shift-drag for cents) instead of Semi and Fine, and to drop Drive.
- **Filter details:**
  - **Cutoff** is the −3 dB point with no resonance, for every type. The SVF is Butterworth there. The ladder's poles sit `POLE_SPREAD` (2.3×, in prewarped units) above the cutoff and come down to it as resonance rises, so the resonant peak lands near the knob's value.
  - **Resonance** stops short of self-oscillation: SVF Q 50, ladder feedback 3.9. The ladder gives back some of the bass that resonance takes (input × (1 + 0.6 × feedback)).
  - **Keytrack** is relative to C4: at 100% the cutoff moves an octave per octave, and C4 plays at the knob's cutoff.
  - **Env amt** is in octaves (±8). The filter envelope is the engine's own (D6), with the same shape as the amp envelope.
- **Antialiasing:** 2-point polyBLEP (and polyBLAMP for the triangle) without oversampling. A 3951 Hz saw at 48 kHz keeps its aliases below f0 at −70 dB, as measured. The plan asks for 60 dB.
- **Denormals:** filter states are flushed to zero below 1e-20, tested on both filters. A timing test would be flaky in CI.
- **Level:** one voice peaks around 0 dBFS, like the Sine. `dsp::soft_limit` bends anything above ±2 (only a screaming resonance gets there), so the output stays bounded.
- **Macro times** (`MacroSpec::format` with unit "s") read in ms below a second, like the part's own envelope knobs.

## D30. Factory presets never clip
- **What:** `every_factory_preset_stays_below_0_dbfs_on_every_phrase` plays every factory preset on every demo phrase, un-normalized (the demos normalize, which would hide it), and fails above 0 dBFS.
- **Consequence:** Wide Layer clipped on the split phrase (+0.5 dBFS). Its two parts are now at −8 dB (they were at the default −6 dB). The Analog pad and brass sit at −12 dB and the pluck at −9 dB for chords.

## D31. Master FX: three sends into an ordered cascade
- **What:** three master effects (Chorus, Delay, Reverb) and three sends per part, one per effect (`send_chorus`, `send_delay`, `send_reverb`, 0–100 %).
- **Why:** the user chose 3 sends in an ordered cascade over two shared sends (A: chorus and delay, B: reverb). Three sends cost 24 params and let each part pick its effects.
- **The cascade** (`FxRack::process`), in chain order:
  - each effect hears its own sends plus the outputs of the effects before it in the chain;
  - its output (× its Level) goes to the mix and on to the next effects;
  - the dry signal never passes through an effect. The effects are wet only, and the parts stay in the mix at their own level.
  - So with Chorus > Delay > Reverb, the reverb also hears the delay's echoes and the chorus. Reordering changes what feeds what (tested).
- **Sends** are taken after the part's level, pan and mute, so a muted part stops feeding the effects. Each send ramps over 10 ms (`Smoother`), so moving one never clicks (tested).
- **Level** is each effect's output gain. It also scales what the effect passes on down the chain.
- **On/Off:** off ramps the effect's gain to 0 over 10 ms. Once an effect is silent (its gain at 0, or its input quiet for longer than its tail), it is skipped and its state is cleared once, and it outputs exact zeros. That is what makes a part with every send at 0 **bit-identical** to the same render with no effects (tested), and it saves the CPU of idle effects.
- **Order:** a global choice param `fx_order`, an index into the 6 permutations (`FxOrder`, the names read "Chorus > Delay > Reverb"; append-only). The plan suggested Spectromorph's ChainOrder/ChainCell. A host param is already lock-free, saved with the project, carried by presets and automatable, so a ChainCell would add a second store for the same state. The UI's `<` and `>` move one effect a step (`FxOrder::moved`).
- **Effects:**
  - **Chorus:** one modulated delay per side, 7 ms + Depth × 8 ms, a sine LFO (Rate 0.05–5 Hz) with the right side a quarter cycle behind, so it widens the image.
  - **Delay:** stereo, up to 4 s, Time in seconds or synced (Sync: Off, or the LFOs' divisions, D27 tempo). Feedback 0–95 %, a one-pole low-pass in the loop (Damp), and Ping-pong (the input enters on the left and each repeat crosses sides). A time change glides over 50 ms, like a tape delay, rather than jumping.
  - **Reverb:** an FDN (the user's choice over a spectral reverb): pre-delay (up to 200 ms), 4 allpass diffusers, 8 delay lines (prime lengths scaled 0.35–1.25 by Size), a Hadamard mix, per-line gains set so the decay reaches −60 dB in Decay seconds (0.2–20 s), and a low-pass per line (Damp). RT60 is measured within 20 % at three sizes (tested).
- **Tail:** `fx::tail_seconds` adds up the tails of the effects that are on and audible (the delay's from its feedback, the reverb's from its pre-delay, decay and longest line). Adding them is conservative but covers a cascade. The plugin returns `ProcessStatus::Tail` with that tail when some part that is on sends anything, else `Normal`.
- **Not done:** Size changes the line lengths at once rather than gliding, which can be heard as a small jump while the reverb rings (not tested). The delay's Time knob is still shown, and ignored, while Sync is on.

## D32. A third view: Play | Mod | FX
- **What:** the switch above the bottom cards has three chips. **FX** shows Sends (the selected part's three sends), then the effect cards in chain order, then Master. Each effect card has `<` and `>` chips to move it in the chain and an On/Off chip. An effect that is off dims its accent.
- **Why:** the user chose a third view over a larger Master card.
- **Master is in Play and in FX**, but not in Mod (D28).
- **Persistence:** `UiPersist` gains `fx_view` next to `mod_view` (older projects load as before). `fx_view` wins if both are set. In code, `Gui.page` is a `Page { Play, Mod, Fx }`.
- **Size:** the FX cards fit 1170 px, so `MIN_SIZE` stays 1170×700. `the_fx_view_shows_the_sends_and_the_effects_in_chain_order_and_fits` checks it.

## D33. Release 1.0: what shipped and how it is checked
- **Version 1.0.0** in the workspace `Cargo.toml`, with `CHANGELOG.md`. The bundles carry it (`CFBundleShortVersionString`).
- **Presets:** each engine already had 7, more than the plan's 3. Two multis were added to show what Sine-only Wide Layer and Split Bass + Keys can't:
  - **Bass + Pad**, a split with a layer above it, mixing engines and effects;
  - **Velocity Keys**, a velocity layer. It needs a phrase whose velocities differ, so the demo phrases gained `dynamics` (each chord soft, then hard). Phrases are not stored ids, so adding one is free.
  - Tests check that each multi routes its notes to the right parts (`bass_and_pad_…`, `velocity_keys_…`). Wide Layer went from −8 to −9 dB per part, because its hard 4-note chords clipped by 0.4 dB on the new phrase (D30's test caught it).
- **Icon:** the user chose "8 part stripes": eight bands in the part colours merge into one waveform. It is drawn as SVG by `scripts/icon_svg.py`, so it can be changed in code. `build-icon.sh` renders it with `rsvg-convert`. Spectromorph's raster `icon-source.png` is gone.
- **Manual:** `docs/manual/manual.html` uses Spectromorph's styles and its page-numbering script.
  - `scripts/manual_modules.py` generates the engine knob tables, the factory preset pages and the parameter list from `render_demos --manual-data`. The preset descriptions live in the script, and it stops when a preset has none, so the manual can't drift from the code.
  - `scripts/build-manual-media.sh` takes the pictures in demo mode.
  - There is no Markdown edition (Spectromorph's `MANUAL.md`): the README covers that ground.
- **README controls:** checked, not generated. `crates/plugin/tests/readme.rs` fails when a parameter label or an engine knob name is missing from the Controls section. The table stays hand-written prose, which reads better than a generated list.
- **Performance:** an `#[ignore]`d test (`synth-core/tests/perf.rs`, run with `--ignored --nocapture`) rather than a criterion bench: no new dependency, and the numbers are a table for the docs, not a regression gate. The effects are measured as the difference with and without sends, because comparing two whole-rack runs was noisier than their cost.
- **Typed values:** clap-validator's `param-conversions` failed because only choices parsed typed text. `specs::parse` is now the inverse of `specs::format`: units, note names, pan "L50", glide "Off". Every value round-trips (tested), and the plugin uses it for every param.
- **pluginval** 1.0.4 (notarized, Tracktion) was installed in /Applications with the user's OK.
- **`render_demos`** refuses unknown flags: `--help` used to be taken as an output folder.

## D34. Engines can end their own voices: `Instrument::finished(voice)`
- **What:** an optional trait method, `fn finished(&self, voice: usize) -> bool`, with a default of `false`. `Part::render_chunk` frees a voice when its amp envelope is idle **or** its engine says it has finished.
- **Contract:** an engine returns `true` only once that voice's output is already silent (below −90 dB), so freeing it never clicks. Freeing a voice whose key is still held must leave no stale key in the allocator: a later note-off for it does nothing.
- **Why:** one-shot sounds (drums, pinged gates, bouncing balls, undamped piano notes, resonant speakers) end on their own. Without the hook they hold a voice until a long part release ends, and fast rolls steal early. The user chose this over the part detecting silence (which could cut quiet tails) and over long preset releases.
- **Consequence:** used by Kit, Fold, Bounce, Undertow, Hammer and Ether. The hook is implemented with the first of them to be built, with the held-key test and a BLUEPRINT update. **Built with Kit (D49).** The part's amp envelope still releases on key-up, so one-shot presets keep a long release (the envelope is only a gate); the hook is what frees their voices.

## D35. Cross-voice engines snapshot in `Instrument::begin_chunk(len, busy)`
- **What:** an optional trait method, `fn begin_chunk(&mut self, len: usize, busy: &[bool; SLOTS])`, a no-op by default. `Part::render_chunk` calls it once per chunk, on each engine kind with busy voices, before the per-voice loop. `busy` is the allocator's view of which slots will render this chunk (built on the stack). `EngineBank` gains an accessor for it.
- **Contract:** an engine that shares state between voices (held notes, partials a voice publishes) freezes it into a snapshot in `begin_chunk`. During the chunk, voices read only the snapshot and write only their own state; the next `begin_chunk` gathers what they wrote. So voices hear each other one chunk late, whatever their order. `busy` tells the engine which slots still sound, so stolen voices (which get no `release`) drop out at once, and `len` lets it keep its own sample clock.
- **Why:** the part renders each voice through the whole chunk before the next voice, so reading another voice's live state depends on slot order. The user chose one shared hook over each engine inventing its own lag ring or clock, and over interleaving the part's render loop.
- **Consequence:** used by Sympathy, Just and Ratchet (Glyph's Spell counter stays held-key based). Each such engine has a test that renders its voices in ascending and descending order and gets identical output. The hook is implemented with the first of them to be built: Ratchet (D75).

## D36. Large generated tables are built once per process and shared
- **What:** engines that need big generated tables (wavetables, grain sources) build them in a `static OnceLock` on the first `reset` and read them as `&'static` slices afterwards.
- **Why:** every part preallocates every engine (D5), so per-part copies of about 6 MB would cost about 50 MB. Building in `reset` keeps the audio thread allocation-free.
- **Consequence:** Scan (and Compass, through the shared `dsp/wavetable.rs`) and Grain. The first `reset` takes a short, one-time pause, off the audio thread.

## D37. synth-core depends on `realfft`, for table building only
- **What:** `realfft` moves from synth-core's `[dev-dependencies]` to `[dependencies]`. It may be used only in table builders that run in `reset` or a `OnceLock` init, never in `render`.
- **Why:** band-limited wavetables need an inverse FFT. `realfft` is pure Rust and already used across the workspace (analyzer, tests). The user preferred it to a hand-written FFT or slow additive building.
- **Consequence:** done with Scan, the first engine that needs it.

## D38. A Flat velocity curve
- **What:** the part's Velocity curve choice gains a fourth value, **Flat**, appended after Soft, Linear and Hard. Every note plays at velocity 1: loudness, `VoiceCtx::velocity` and the Velocity mod source alike.
- **Why:** organs and harpsichords don't respond to touch. The user chose a part-level curve over engines cancelling velocity (which would break D6) and over living with the Soft curve.
- **Consequence:** the choice is appended, so stored values and ids don't change. It lands with the first engine that needs it (Drawbar or Quill), following the `add-parameter` skill for the choice list, `specs::parse` and the UI. Any part can use it, whatever its engine.

## D39. `VoiceCtx` carries the sustain pedal
- **What:** `VoiceCtx` gains `sustain: bool`, filled by the part from its pedal flag (CC 64 on the part's channel).
- **Why:** a piano model needs the pedal to ring the undamped strings along (pedal resonance). The user chose engine-visible pedal state over a per-note imitation and over a Pedal mod source.
- **Consequence:** engines that don't need it ignore it. It lands with Hammer (or with Tine, if Tine wants it first), with a test that the flag follows CC 64 and a BLUEPRINT update.

## D40. The first engine that needs a demo phrase adds it
- **What:** a phrase planned by one engine (such as `beat`, `drone`, `hits` or `solo`) is added by whichever engine needs it first, as its spec describes it, with its test in `demo.rs`. Later engines reuse it.
- **Why:** engines are built in any order. The user chose this over adding phrases ahead of time and over stand-in phrases.

## D41. Opal: 16 knobs, fine per operator, carrier decay, a fixed op 4
- **What:** Opal's macros, in stored order: Algorithm, Ratio 1–4, Level 2–4, Feedback, Fine 2–4, M.Decay, M.Sustain, C.Decay, Op 4 fixed.
- **Why:** the spec had 15 knobs (one Detune, Mod decay/sustain/release, Vel → bright, Key scaling). The user asked for fine tuning on each operator, a carrier decay and a fixed-frequency op 4, which came to 20. The user chose to keep Mod decay and sustain and drop Mod release (M.Decay also sets the release), Vel → bright and Key scaling: presets do those with matrix routes onto the levels (Velocity → Level 4 in Glass EP). Op 1 has no fine knob: it is the pitch reference.
- **Details:**
  - **Index:** a modulator at full level is 4π radians (2 cycles). Op 4's feedback tops out at 0.6 cycles: a sine at 0, saw-like near 0.25, noisy at the top. At 0.8 the tone broke into noise with energy below 20 Hz only 17 dB down.
  - **Op 4 fixed** reads Ratio 4 as a multiple of 400 Hz (200 Hz to 6.4 kHz), with Fine 4 still applied.
  - **C.Decay** reaches −60 dB in its time; the top of its range (30 s) holds. Op 1 never decays: the part's envelope shapes it.
  - **Level:** the carriers' sum is normalised to at most 1, so algorithm 8 at full levels stays at the same peak as one carrier.
  - **DC:** a two-pole 10 Hz high-pass on the output. One pole at 5 Hz left a detuned 1:1 pair's sub-audio wobble only 23 dB down; two at 10 Hz take it below −40 dB and cost about 1 dB at 27.5 Hz.

## D42. Strand: a fixed body, no strumming, the position comb on the output
- **What:** Strand keeps the spec's nine knobs. The body is one fixed set of three peaks (100, 220, 420 Hz) with a Body amount, not a choice of body sizes. Strumming stays out of the engine: notes start when they arrive, and staggered chords belong to the player or the phrase.
- **Why:** the user chose both (the spec's two open questions). A body-size choice would have added a knob for a small colour change. In-engine strumming would need held-key tracking and would delay chords.
- **Details:**
  - **Pluck position** is a comb on each string's output, delayed by position × the true period (`dsp::string::Comb`), not a comb on the burst. The burst fills only the integer part of the period, so a comb on it put its notches off the harmonics: only 11 dB deep at the 8th. On the output (the same filter, since the string is linear) they are over 20 dB deep.
  - **Loss** follows the f² law of real strings: Damping adds up to 200 dB/s per kHz² (cubed on the knob), through a one-pole loss filter whose pole is worked out per note. The loop gain is set so the fundamental falls 60 dB in Sustain; it never exceeds 0.99999, so very high, damped notes decay faster than Sustain.
  - **Stiffness** is four first-order all-passes whose corner moves from 256 × f0 down to 4 × f0 (it stops at a quarter of the sample rate, so the top notes lose it). At full, a mid note's 10th partial is about 340 cents sharp.
  - **Detune** is read at note start: the second string runs only when it is above zero then (half the cost otherwise). The two strings are spread slightly left and right.
  - **Pitch bend:** when the delay length changes by a sample, the fractional all-pass is re-seeded so the output stays continuous. The engine outputs the all-pass's output, not the raw tap, which would skip a sample.

## D43. Prism: 64 partials, velocity through the matrix, Freeze later
- **What:** Prism has the spec's 13 knobs and at most 64 partials. Velocity brightens it only through a matrix route (Velocity → Tilt in Hollow Reed). A Freeze or resynthesis mode is a later idea with its own spec.
- **Why:** the user chose all three (the spec's open questions). 128 partials would double the worst-case cost for low notes only; a built-in Vel → bright knob would duplicate the matrix (D26, D41).
- **Details:**
  - **Knob names** are shortened to fit the Engine card: Comb (Comb depth), Density, Shift, Fmt amt (Formant amount) and B.Decay (Bright decay). The ids are the spec's.
  - **B.Decay** is the time the top partial takes to fall to the fundamental, at a steady rate in octaves (a straight line on the spectrogram). The spec's first idea, an exponential on the partial count, had half the partials gone after a tenth of the time. The top of the range (20 s) holds.
  - **Level:** scaled by `1 / max(1.45 L2, 0.75 L1)` of the levels that hold still (tilt, odd/even, formant, partial count). Measured for partials starting at sine phase 0: a flat spectrum peaks at 0.73 L1, a saw-like one at 1.43 L2. The comb and B.Decay are left out, so they don't pump the level.
  - **Comb:** notches are placed on log-frequency relative to 440 Hz (with no shift, one sits on A4), each `1 - depth × ((1 + cos θ) / 2)²`, so they stay put across the keyboard like a phaser.
  - **Spread** leaves the fundamental centred; only partials 2 and up go left (odd) or right (even).
  - **Drift** moves each partial along smooth random steps (cosine-interpolated, at Drift rate ± 30 % per partial), always within ± Drift cents.
  - **Cost:** 16 voices at 32 partials are about 6 % of an M2 Pro core, at 64 about 11 %.

## D44. Glyph: built-in pictures only, the product and musical words, 1-bit pixels
- **What:** Glyph ships 50 built-in glyphs and no image loading; loading PNGs is a later plan of its own. Word picks from SYNTHMORPH, SYNTH, MORPH, HELLO, PRISM, OPAL, STRAND, GLYPH, MUSIC, BASS, LEAD, PAD, CHORD, NOISE, WAVE and LOVE.
- **Why:** the user chose both (the spec's open questions). Image loading needs file I/O off the audio thread and a preset format change.
- **Details:**
  - **Pixels are 1-bit.** The spec allowed 2-bit shading; no glyph needed it.
  - **Glyph and Word are choice knobs** that show the glyph's or word's name. Glyph has exactly 50 entries (0–49), as specified, so stored values keep their meaning; more glyphs would need a new knob or bank.
  - **Key mode** counts from the Glyph knob: key C plays Glyph, C♯ the next one, and so on (wrapping at the end).
  - **Fades:** each row eases toward its pixel through two one-poles of half the Smear time, and a note fades in from silence. A single one-pole and an instant first column left bright vertical streaks on the spectrogram at every letter.
  - **Level:** a lit pixel is `0.6 × lit^(-Normalise/2) × 16^(-(1-Normalise)/2)`, so at Normalise 1 every column has the same RMS and at 0 every column is scaled as if full.
  - **The `spell` phrase** plays 0.45 s a letter, not the spec's 0.6 s: the spectrogram shows about 4.8 s, and the whole word must fit. Spell Synthmorph reads at 27 columns a second to match.
  - **Held keys without `begin_chunk`:** each voice keeps a held flag, cleared by `release`. A slot that starts while still flagged was stolen, so the part's count drops by one then. That covers stealing without the D35 hook, which waits for its first real user.
  - **Speed's unit** reads "/s" so the Engine card fits "SYNTHMORPH" next to it.

## D45. Drawbar: nine knobs, no rotary, a per-voice held flag, Flat landed
- **What:** Drawbar (`organ`) shows its nine drawbars as ordinary Int knobs and ships no rotary speaker; the rotary is a later plan of its own (a master or per-part effect).
- **Why:** the user chose both (the spec's open questions). The 15 knobs fit the Engine card in three rows, and a rotary acts on the part's stereo output, not on a voice.
- **Details:**
  - **Flat velocity curve (D38) landed here:** `VelCurve::Flat` appended, the spec's range 0–3. Every Drawbar preset sets it.
  - **Single trigger without `begin_chunk`:** the held-key count uses Glyph's per-voice held flag (D44); a test steals a held voice and checks the next lone key still strikes. D35 still waits for its first real user.
  - **Click 0 is a clean onset:** the wheels start at phase 0 then; Click scales a random start phase per wheel (the "phase-random onset") as well as the noise burst.
  - **Footage labels use an apostrophe (16'),** not the prime sign: the UI font has no ′.
  - **Vibrato depth** is the delay's peak-to-peak sweep (0.5, 1, 2 ms); the delay is `D/2 (1 − cos)`, so V3 bends the pitch about ±4.3 % (±74 cents) at 6.9 Hz. The chorus mixes it 50/50 with dry.
  - **Level:** a drawbar at 8 is a 0.28 sine, so registrations get louder as drawbars come out, as on the real organ; Drive bounds the output below 1.
  - **The `comp` phrase** is 160 BPM at velocity 0.7 (0.8 pushed Wide Layer just over 0 dBFS on the overlapping chords).
  - **CPU:** about 2× Sine per voice; 16 voices take 2.5 % of an M2 Pro core (the spec's budget is 4 %).

## D46. Squelch: Accent at is a knob; engines see the played velocity and a part clock
- **What:** Squelch (`acid`) keeps Accent at as a knob (1–127, default 100), and ships no step sequencer (a later plan of its own). `VoiceCtx` gains two fields: `played_velocity` (0..1, before the part's velocity curve) and `clock` (the part's sample count, counted through silences: at the start of each render call, or at the note in `start`).
- **Why:** the user chose the knob and to leave the sequencer for later. The accent compares the velocity as played: `ctx.velocity` comes after the curve, so on the Flat curve every note would be accented, and on Hard the threshold would move. The accent sweep must fall back over about a second even across a silence, when no engine call happens, and must not depend on which voice renders first; a level stored with the clock it was set at does both. Both fields are plain values filled by the part, so every engine gets them for free and none has to change.
- **Details:**
  - **The filter is its own module, `dsp/diode.rs`,** not a change to `Ladder`, so Analog's sound and tests don't move. Its "unequal stage gains" are unequal stage corners (1.2, 1.2, 1.2 and 4 × the cutoff): −7 dB at the cutoff, −18 dB an octave up. The resonant peak sits about 1.6 × above the Cutoff knob.
  - **Resonance bound:** feedback is 0.93 × a fit of the self-oscillation point that is never above the true one (checked from ratio 1 to 4), and the feedback high-pass only adds margin. A unit test rings the filter at full resonance at six cutoffs and checks the tail falls 60 dB within 2 s.
  - **The square** is `tanh(4(saw + 0.18))`: about 59 % duty, its 2nd harmonic about 12 dB under the 1st. A DC blocker sits between the filter and the drive (after the drive it overshot `soft_limit` on low notes).
  - **The sweep's numbers:** each accent adds 40 % of the room left, at up to 2 octaves (× Accent); it falls with a 0.35 s time constant (down to 6 % after a second). The accent's own filter decay is 0.2 s, at up to 2.5 octaves.
  - **The filter and oscillator don't reset at a note:** the oscillator is free-running per slot, and the filter state carries on so a mono retrigger doesn't jump. Only the two envelopes restart.
  - **Presets use the Flat curve** (the spec allowed Hard or flat), so the accent alone sets the dynamics; slides come from Legato mode with Glide on Legato.

## D47. Chorale: vowels only, the spec's words, a Morph scale; the Engine card gets a dropdown
- **What:** Chorale (`chorale`) sings vowels only (consonants are a later plan of their own) and ships the words none, a-o, o-a-i, u-a, i-e-a-o-u, mm-a, a-i and oo-a. The Engine card picks its engine from a dropdown instead of a row of chips.
- **Why:** the user chose all three. With nine engines the chips no longer fit the card (the selected one was cut off), and about 48 are planned; a dropdown scales and keeps the card's height.
- **Details:**
  - **A Word replaces Vowel** while it is set (Vowel sounds only on Word none): the spec's "Vowel picks the start vowel" would have clashed with words that name their own first vowel.
  - **A word step holds its vowel for 60 % of Word time, then glides** (smoothstep) to the next, so each vowel is heard; the last one holds.
  - **`MacroScale::Morph(names)`** is new: continuous like Linear, shown as the nearest name or the pair it lies between ("a/e"). Vowel uses it; the stored value is unchanged (0..6).
  - **Even loudness:** each vowel's levels are scaled by its formant energy (`Σ level² × bandwidth / f²`, the source falling 6 dB an octave), every formant is at least 0.6 × f0 wide, and F1 never sits below 1.05 × f0 (as a soprano tunes it). Without them the vowels spread over 24 dB and high "i" notes fell silent between the harmonics; with them one note sits between about -15 and -2 dBFS. A `soft_limit` catches the extreme corners (note 108, full breath and ensemble).
  - **Ensemble without delay lines:** the plan's 0–15 ms delays become each extra singer's own random phase, vibrato rate (±4 %) and onset, and wobble: the same decorrelation, without a buffer per singer.
  - **The formant tests use an LPC envelope** (`tests/common::formants`, order 14 at 12 kHz); Size is measured on A1 so the envelope's peaks don't snap to sparse harmonics.
  - **The dropdown** lists every engine, one line each, its blurb as a tooltip, scrolling past 240 px and scrolled to the part's engine when it opens. Demo mode's `--engine-menu` opens it for screenshots.

## D48. Tine: an on/off pedal, the tremolo in the matrix, a pickup whose lopsidedness grows with drive
- **What:** Tine (`epiano`) keeps the part's on/off sustain pedal (a half-pedal is a later plan of its own, for every engine) and has no tremolo of its own: Suitcase routes LFO 1 (Global) to Pan, Reed Piano to Level. The user chose both.
- **Details:**
  - **Complex resonators,** not two-pole biquads: a phasor that rotates and decays keeps its amplitude when it is retuned each call (bend) or switched to the damper, so neither clicks. The spec's "phases in cycles" don't apply: the resonators are driven, not free-running.
  - **The hammer's spectrum is the brightness:** each mode's input gain is the raised-cosine pulse's spectrum at that mode, so a short (hard) blow rings the bell and a long (soft) one barely does. The pulse is never longer than 0.45 periods, so the fundamental is never muffled.
  - **The pickup's offset scales with its drive** (`tanh(d·(x + Pickup))`). A fixed offset turns into a symmetric square when Bark drives it hard, which has no 2nd harmonic; scaled, the 2nd and 3rd harmonics both grow with velocity (about 20 dB and 35 dB between 0.3 and 1 at Bark 0.8). A makeup gain keeps the peak, so the part's velocity alone sets the loudness.
  - **No thump:** the lopsided pickup makes DC that appears in the hammer's millisecond. It is predicted from the modes' combined size (a 16-point mean of the pickup curve, every 8 samples) and subtracted; a 20 Hz 12 dB high-pass takes the rest, including the slow wobble of the reed's 2.01× mode against the 2nd harmonic. Below 30 Hz now sits 32 dB or more under the peak, against 13 dB with a plain DC blocker.
  - **Ring times** are longer than a first guess (C2 14 s, halving every 18 semitones) so a pedalled note sings for seconds; the bell keeps the spec's eighth of that.
  - **Measuring:** the bell test runs with the pickup clean, so no harmonic of the note sits near the bell; the Tine/Reed test uses a 1.4 s window, so the reed's 2.01× mode and the pickup's 2nd harmonic (which beat) are told apart.

## D49. Kit: the fixed GM map repeated by octaves, velocity for levels, `finished` and `VoiceCtx::key` built
- **What:** Kit (`drums`) plays one drum per key on the General MIDI drum map, with no assignable keys and no per-drum levels (velocity sets each hit's level). The user chose both. It is the first engine to end its own voices, so `Instrument::finished` (D34) is built with it.
- **Details:**
  - **The map repeats by octaves** instead of the spec's "nearest drum": keys 35–59 are the GM map (its extra keys, such as 40, 44 and 51, go to the drum of the same kind), and every other key plays the drum an octave or two away. So C is a kick everywhere, and a keyboard player gets the same layout in any octave.
  - **`VoiceCtx::key`** is new: the key as played plus transpose. `ctx.note` already includes bend, tuning and pitch modulation, so it couldn't tell Kit which drum a key is with the wheel up. `note - key` is what moves the tuned drums.
  - **One-shot presets keep a long release** (5 s). The part's amp envelope still releases on key-up; with an ordinary release it would cut a cymbal when the key comes up. The envelope is only a gate; `finished` frees each voice once its drum is under -100 dB, so a fast roll never runs out of voices (tested: 64 hats on 8 voices, the last as loud as the first). A short release is still there for anyone who wants key-up to cut the drums.
  - **Sub Kick is kick only by its key range** (Key low and Key high on C1) with a 12-semitone bend range, so the wheel plays its notes. With the fixed map the spec's melodic "bass" phrase would have played toms and snares, so it demos on `beat`.
  - **The clap's tail starts 12 dB under its bursts.** At full level the tail's noise made extra peaks, so the three bursts didn't read as distinct. The test checks four claps in a row (each with its own noise) for exactly three peaks that rise at least 8 dB from the dip before them.
  - **The snare's noise is band-passed only.** An extra high-pass of white noise put its centroid near 10 kHz (hiss) and left velocity nothing to brighten.
  - **Long knob names shrink to fit:** with 16 macros, names like "Snare decay" ran into their neighbours. `knob::fitted_label` steps the label down from 9.5 px (0.8 spacing) to 7 px (no spacing) until it fits its cell less 4 px; a headless test checks every engine's names. "Vel → tone" is "Vel to tone": the arrow isn't in the font.
  - **The perf table measures Kit on cymbals** (each voice its own cymbal key, Cymbal at 5 s): its drums end on their own, and the cymbal is the costliest.

## D50. Hollow: modes from physics, input weights, a friction bow with a floor, no body or jet yet
- **What:** Hollow (`hollow`) is a bank of up to 24 modal resonators struck, bowed or blown, with Material morphing wood, glass and metal. The user chose to leave the coupled body resonator for its own plan and to keep Blow as band-limited breath (no jet model).
- **Details:**
  - **The mode tables come from physics**, generated once by a script and stored in `hollow_modes.rs`: wood is a free bar (2.757, 5.404…), glass a rectangular plate (aspect 1.47), metal a Chladni plate ((m+2n)², with a 1.2 % split so pairs beat). Decays fall as `ratio^-1.5` (wood), `^-0.6` (glass) and `^-0.25` (metal), so metal's high modes ring at least 3× longer relative to the fundamental, which the spec's test asks for. Material morphs ratios, decays and levels on a log scale.
  - **Position cancels every second mode, not the "odd" ones:** counting from the fundamental as mode 0, `|cos(π k p)|` at the centre zeros modes 1, 3… (the 2nd and 4th) and keeps the fundamental. Cancelling the fundamental would leave a hollow centre with no pitch.
  - **Complex phasor resonators** (`z = z·p + input`, as in Tine): changing a mode's frequency or decay rotates and scales the state instead of re-deriving filter coefficients, so Material moved by an LFO doesn't click (tested on strike and bow).
  - **Position, size tilt and level weight the input, not the output**, so a mode that isn't excited stays silent and a bowed note's friction sees the same modes the listener hears.
  - **The bow has a coupling floor and rosin.** Scaling its drive by `1 − r` alone made the bow take seconds to speak (−40 dB and lower); a floor of 0.01 starts it within its attack. Bow pressure widens the friction curve's gain and adds rosin jitter, so it brightens by at least 15 dB (tested). Blow drives each mode by `sqrt(1 − r²)`, the white-noise steady state, so every mode settles at the same level whatever its decay.
  - **Struck voices end themselves** with `finished` (D34) once their energy is under -100 dB; Bow and Blow keep the resonators' state when a note restarts, so a re-bowed note doesn't click.
  - **The perf table measures Hollow bowed:** struck voices free themselves during the measurement. 8 voices at 16 modes take about 300 µs of a 5333 µs block, within the spec's 6 %.

## D51. Swarm: a Dispersal macro, flocks on their own, pan pulled to homes
- **What:** Swarm (`swarm`) flies up to 12 oscillators per note under boids rules. The user chose a 12th macro, Dispersal, for a scatter on key-up, and to keep each note's flock independent (no cross-voice attraction).
- **Details:**
  - **Separation, Cohesion and Gravity act in pitch only.** In a true 2-D flock the birds could keep their distance by spreading in pan at the same pitch, and Separation would stop meaning "the smallest detune". So separation is one-dimensional in cents, and Gravity is the same pull on every bird (it moves the centre, never squeezes the flock).
  - **Pan is pulled to a home per bird** (spread evenly across the field, shuffled), under the same wander, alignment and damping. With pan cohesion, Width would have done nothing at high Cohesion; with homes, Width 1 always decorrelates the channels (tested below 0.9).
  - **The springs are stiff enough to fold a cloud within a chord**: Gravity and Cohesion reach 40/s², with damping 10/s. At 20/s² Murmuration's cloud hadn't settled before the chords phrase changed chord. Energy's wander (1500 cents/s² at 1, smoothed over 0.3 s) was raised with them, so it still moves a settled flock tens of cents.
  - **The wander's random targets are scaled by `sqrt((2 − w)/w)`**, the one-pole's noise gain, so its spread doesn't depend on the call length.
  - **Speed max clamps every pitch velocity, Dispersal's push included**: the spec's speed check holds after key-up too, and a slow Speed max makes a slow bloom.
  - **The test hooks are `#[doc(hidden)] pub fn offsets` and `pans`.** Integration tests can't see `pub(crate)`, and reading the state is the only way to check the speed cap exactly.
  - **The convergence test also sets Cohesion 1 and Separation 0**: the spec names Gravity, Energy and Scatter only, but with Separation the flock settles as a cluster whose strongest FFT bin is any one bird, not the note.

## D52. Orbit: forced entrainment locked to f0, parameter ranges that stay alive, a bounded diode
- **What:** Orbit (`orbit`) runs Lorenz, Rössler or a double scroll at the note's pitch, with Order as a forcing term that entrains it. The user chose to lock to f0 (not f0 × Speed), so Speed changes the timbre and the pitch stays, and to keep three systems plus Output.
- **Details:**
  - **Order is forcing, `k (R cos φ − x)` on dx**, with `R` the attractor's own half-width at this Chaos and `k` scaled by the system's angular speed (Lorenz needs 3×: it is about 10× faster than Rössler and stiffer). It was prototyped in Python before the Rust (chaos × order grids of pitch, flatness and the f0/2 level): enough Order locks every system at every Chaos to exactly f0. Forcing x much past the attractor's size makes Rössler's z run away, hence `R` follows Chaos.
  - **The ranges differ from the spec's:** Rössler's c is 2.5–9 (not 4–9), so Chaos 0 is a single loop and the period doublings (the f0/2 test, at Chaos 0.15 with Order 0) are reachable; Lorenz's ρ is 25–45 (not 20–28), because below about 24.7 the free orbit falls into a fixed point and goes silent; the double scroll's α is 8–10 with β = 100/7.
  - **The double scroll's diode has outer segments with a positive slope** (beyond ±3). The textbook three-segment diode escapes to infinity as soon as it is forced.
  - **The reference cycles are measured, not derived:** Rössler's is x's period at Chaos 0 (tested within 1 %); the double scroll's is two turns (tested: free, it turns in half of it, so at Order 0 and Chaos 0 it sounds an octave up; forced, it swaps scrolls every turn); Lorenz has no periodic orbit in its range, so its cycle (1.135) is the one that locks most cleanly. Lorenz's Z turns once per wing, so it sounds an octave above X.
  - **At least 128 steps a cycle, up to 16 a sample:** with 32, Rössler's z spikes at full Chaos and Speed 4 on the top key went unstable. The attractor (and the note) is capped at an eighth of the sample rate, about F#8 at 48 kHz.
  - **Two DC blockers, either side of Drive**, and a knee above 0.9: saturating a lopsided wave (Lorenz's z) makes an offset of its own, and a blocker after Drive overshoots an orbit slowed to a few hertz. The second blocker is at 2 Hz so it barely overshoots.
  - **The DC test runs locked (Order 1):** the 2 s mean of a free Lorenz carries its slow, irregular swings between wings at about -50 dB whatever the filter, which isn't DC.
  - **The start points are found in `reset`** (8 points over one cycle of each attractor at Chaos 0.3) instead of a stored table; the result is the same and survives a change of constants.
  - **No soft clamp inside the box:** a state that leaves it (or isn't finite) is reset and counted, and the count is zero at every corner of Chaos, Order, Speed and Drive on keys 24, 60 and 108 for 10 s.
  - **Circuit Drone uses Order 0.25** (the spec says 0.2): at 0.2 the double scroll stays noise with no pitch; at 0.25 it opens in chaos and settles into a pitched drone.

## D53. The manual waits for the last instrument; every engine gets its own skin
- **What:** the user chose two changes for the instruments still to come.
  - **The manual is one final step.** New engines don't add manual pages, manual screenshots or a new PDF; each adds its presets' one-line `DESCRIPTIONS` and joins the manual backlog in `docs/instruments/README.md`. The plans' manual items wait for that step.
  - **A skin per engine, on the Engine card only** (`crates/plugin/src/ui/skins.rs`). The spectrogram, Parts, Voice, Part and Master cards keep the shared look, so eight parts on eight engines don't clash. The part colour stays in the card's title dot and a thin inner edge, so you always know which part you're editing. Classic designs recall the original (colours, materials, knob caps) with no names, logos or copied panels; new ideas are fictional, and draw a live backdrop from the engine's state (D54).
- **Why:** rebuilding the manual for every engine repeated slow work the next engine would redo, and one look for every instrument made them hard to tell apart.
- **Consequence:** `skin()` is an exhaustive match on `EngineKind`, so a new engine doesn't compile without a skin; a headless test checks every skin's labels are readable against its card.

## D54. The scope hook: the newest voice's state, one part at a time, through atomics
- **What:** `Instrument::scope(&self, voice, out: &mut [f32; SCOPE]) -> usize` (default 0) feeds the live backdrops of the new engines' Engine cards. `Part::scope` reads the newest voice that still sounds; the plugin's `Engine::process` asks for the part the UI shows (`Meters::set_scope_part`) once per block and stores up to 64 values as `AtomicU32` bits in `Meters`.
- **Why:**
  - **Atomics, not a ring:** the UI only wants the latest state, and a torn read between two blocks only mixes two neighbouring frames of a backdrop. The meters already work this way.
  - **One part, the newest voice:** the backdrop shows one card, and the newest note is the one the player is listening to. Summing voices would blur Swarm's birds and Orbit's trail.
  - **Engines report raw state (Hz, cents, normalized points, linear levels)**; the painters scale it (levels in dB against the loudest, Orbit's points fitted to the card). The engine stays free of UI choices, and the test can check the values against the engine's own hooks (Swarm's `offsets`).
  - **Orbit's trail is spread over four note cycles** (a point every `sr·4 / (f0·32)` samples) rather than one point per render call: once locked, the shape stands still (a Lorenz figure-8 in x and z) instead of aliasing into a zigzag. Lorenz shows x and z because its x and y move together.
  - **Glyph keeps a 48-column history in the UI** (egui temp memory), so the picture it draws on the spectrogram also scrolls across the card; the audio thread still sends one column.
- **Consequence:** classic engines report nothing and draw no backdrop (tested). A new engine with a `Live` skin implements `scope`; `tests/scope.rs` checks that every engine's scope is finite, that a live engine reports while a note sounds and goes quiet after it fades, and both no_alloc tests call it.

## D55. Velvet: a per-voice ensemble at the spec's depths, a Viola width knob, swing measured at the fundamental
- **What:** Velvet (`strings`), a divide-down string machine. The user chose a per-voice ensemble (not one shared per part: the engine has no clock shared across voices, and the master chorus already gives a global wash), three registers (no Contrabass or Horn), and a 10th macro, **Viola PW** (10–50 %, default 35 %), so the matrix can animate it.
- **Details:**
  - **Tone is a 4-pole Butterworth (two SVF sections)**, not the spec's 12 dB/oct: one section puts the 10th harmonic of note 57 only 14 dB lower at 1 kHz than at 16 kHz, and the spec's own test asks for 20.
  - **Ensemble 1 keeps 60 % of the dry signal** (the taps add on top). With the dry signal gone, the taps briefly cancel each other's fundamental and the sound turns into a flanger.
  - **The ensemble's swing and its rate are measured at the fundamental**, not the 4th harmonic. At ±2.5 ms the sweep turns the 4th harmonic's phase by about 10 radians, so its level swings at multiples of the rate (mostly the third, as the three taps are symmetric); at the fundamental the rate is exactly 0.6 Hz at Speed 1 and 1.2 Hz at Speed 2. The 4th harmonic is still checked to swing at least 3 dB, and less than 0.3 dB at Ensemble 0.
  - **The level series uses 2048-sample frames** (43 ms, not 20): with 1024 the Blackman-Harris main lobe reaches the neighbouring harmonics of a 220 Hz note, and a static note read as a 0.46 dB swing.
  - **"No audible vibrato" is measured as the autocorrelation pitch of 100 ms frames**, which follows the whole waveform as the ear does. The FFT peak of the fundamental alone wanders by up to 70 cents whenever the taps nearly cancel it, and smaller depths made that reading worse, not better: it reads the cancellation, not a pitch change. The autocorrelation pitch stays within ±8 cents at Ensemble 1.
  - **The knob is called "Vel bright"**, not "Vel → bright": the knob label font has no arrow glyph. A layout test now checks that every macro name's characters exist in the label font.

## D56. Scan: 1024 harmonics, an Osc 2 bank, crossfaded mip levels, and how its tests measure
- **What:** Scan (`wavetable`), six procedural banks of 32 waves on two oscillators and a ladder. The user chose a 12th macro, **Bank 2** (Same, then the six banks), so Osc 2 can read another table, and a **top level of 1024 harmonics** (not 512), so notes down to about 20 Hz keep their whole top. That is 11 levels and about 7 MB of tables, built once per process (tested under 50 ms in release) and shared by every part.
- **Details:**
  - **The two neighbouring mip levels are crossfaded** (`dsp::wavetable::level_mix`): each oscillator reads the lowest level whose top stays under 0.45 × the sample rate and fades into the next one as the pitch rises toward the switch. A level change is never a step, and the top octave below the limit is partly faded instead of switching off. Every level of a frame shares the frame's scale, so the fundamental keeps its level on every key (within 0.2 dB, tested every quarter semitone from 36 to 108).
  - **The banks drawn in the time domain** (Sync, Fold) are drawn at 16 384 samples a cycle, so their own folded harmonics sit near −80 dB before the 1024-harmonic cut.
  - **Preset renamed:** the spec's "Talking Bass" is taken by Chorale, so Scan's is **Vowel Bass**. The Vel → cutoff knob is **Vel cutoff** (the label font has no arrow, D55).
  - **The filter test measures the 16th harmonic**, not the 8th. The shared ladder's four equal poles sit above its −3 dB cutoff, so it reaches 24 dB/octave only an octave past it: 1.76 × the cutoff is 8 dB down, 3.5 × is over 20.
  - **Harmonic levels are measured by a Hann-windowed projection at the exact frequency** (`amp_at`), not the strongest FFT bin, which reads a partial that falls between two bins up to 0.8 dB low (it failed the saw's ±0.5 dB check at harmonic 5 on a perfect table).
  - **"Banks differ" compares the spectra in dB** (harmonics 1 to 40, floored at −80): in linear amplitude the first few harmonics dominate, and Pulse and Formant at 0.5 correlated 0.956 while sounding nothing alike.
  - **The Step test counts runs of changing cycles:** a change of wave moves one cycle, then the ladder's ringing spills into the next (up to a fifth of the change on a square), which a cycle-by-cycle count reads as a second change.

## D57. Kink: one shared DCW envelope, an interval with fifths, an exponential bend, and how its click test reads the resonant waves
- **What:** Kink (`pd`), phase distortion on two lines. The user chose **one DCW envelope shared by both lines** (as Opal shares its modulator envelope, D6), an **Interval 2 choice with fifths** (−1 oct, 0, +5th, +1 oct, +1 oct 5th) instead of octaves only, and **no noise source for now** (it can be appended later as a wave).
- **Details:**
  - **The bend is exponential in DCW.** With the spec's linear knee (0.5 × (1 − DCW)) the harmonics a bent wave adds (about 1 / knee) all arrive in the top few percent of the knob: a Saw at DCW 0.9 was nearly as dull as at 0.5, and a DCW envelope decaying to 0 lost almost all its brightness in the first few milliseconds. The knee is now `0.5 × (0.004 / 0.5)^DCW` (Pulse uses twice that as its width), still never narrower than 2 samples at the pitch. The resonant waves' multiplier is `16^DCW`, not `1 + 15 × DCW`, so the peak climbs evenly in pitch, and at low DCW the fundamental is the strongest harmonic.
  - **Reso 1 and 3 keep an edge at the cycle start.** Their windows drop by their full height once a cycle, as a saw does: that edge is the wave, not a click. The polyBLEP spreads it over two samples, so the click test allows half the jump plus the wave's own steepest step across a cycle start (unsmoothed it would be the whole jump). Reso 2's triangle closes to 0 and is held to its inside steps alone.
  - **Key tracking is checked on the 5th harmonic,** not the 2nd: with the exponential bend even a small DCW gives a full 2nd harmonic, so the 2nd barely moves while the upper harmonics fall away.
  - **The knob is "Vel DCW",** not "Vel → DCW": the label font has no arrow (D55).
  - **The DC blocker stays at 10 Hz:** a DCW envelope falling in 50 ms leaves under −50 dB below 50 Hz on every resonant wave (tested).

## D58. Compass: paired tuning, a Phase knob, gliding position, and where it departs from the spec
- **What:** Compass (`vector`), four sources on a diamond blended by a travelling X/Y position. The user kept the **paired tuning** (one Interval for East and West, North and South at the note), used the 16th slot for **Phase** (where along the path each note starts, so two layers can run the same path offset), and left **wave sequencing** for a possible engine of its own. The path stays in seconds: for tempo, route a synced Global LFO to X or Y.
- **Details:**
  - **The position glides** (a 3 ms one-pole, per call) before the weights are ramped. A looping N to S or W to E sweep jumps from its end back to its start once a trip; unsmoothed, the weights would step across one 32-sample call, which clicks. The fastest Circle (0.05 s) lags by under a degree.
  - **Unlike waves are quieter in the middle, by design.** The weights add to 1 (an amplitude law), so related waves never dip (tested within 0.1 dB) and one source alone is −12.04 dB at the centre, as the spec asks; four unrelated waves at the centre peak about 6 dB under a corner. So the engine runs at 1.2× with a limiter that stays linear to ±1, which keeps a corner's sine pure (−80 dB) and the default sound above −12 dBFS.
  - **Noise is filtered by 4 poles, not 2,** and its key test asks for 1.5 octaves, not 2. With 2 poles, the slow tail keeps the centroid of a low note high, and the two notes are only 1.2 octaves apart. Two octaves is the ideal ratio of the cutoffs (4×), so any tail fails it; with 4 poles the measurement reads 1.7 octaves, the gap left by the high note pressing against Nyquist.
  - **Circle is the unit circle pulled onto the diamond's edge** (it must reach the corners, where the spec's test wants 0 dB at North and silence at South), so it differs from Diamond only in speed: it lingers at the corners. **Eight** is the bow-tie N, E, W, S at constant speed, crossing the centre twice.
  - **Wander ignores Loop:** four smoothed random steps a trip, never repeating, seeded from the note and a per-engine counter.
  - **Detune is ± half its value on each pair** (N and E up, S and W down), so Detune is the gap between North and South.
  - **Names without arrows:** "N to S", "W to E" and "Vel cutoff" (D55).
  - **The table is 11 frames × 11 levels** (about 420 KB, not the spec's 300 KB at 10 levels), because it shares Scan's builder and its 1024-harmonic top (D56).

## D59. Hammer: the pedals in VoiceCtx, a re-struck key carries its ring, and a hammer that brightens by its slope
- **What:** Hammer (`piano`), additive stiff strings with a felt hammer, dampers, soundboard and sympathetic shimmer. The user kept the part's **on/off sustain pedal** (half-pedalling stays a later plan for every engine, as with Tine), chose to **carry a re-struck key's ring over**, and asked for the **soft pedal**: `Msg::SoftPedal` (CC 67, decoded by the plugin and the live app) sets the part's flag, and `VoiceCtx` gains `soft` beside `sustain` (D39, which lands here). Hammer reads `sustain` for the open strings' shimmer and `soft` at the strike (one string fewer on two- and three-string notes, half the hardness, 2 dB quieter).
- **Details:**
  - **The re-strike:** the part still steals the old voice with its 3 ms fade (no part change); Hammer's `start` finds the engine's newest other voice on the same key, copies its rotators, scales them by old ÷ new velocity (the part multiplies each voice by its own velocity) and strikes in step with each partial's motion, so the two add. The old voice's fade and the new voice's contact then crossfade identical rings. The soft limiter works at the post-velocity level, so a carried ring that runs hot inside the engine is not distorted.
  - **The hammer brightens by its slope, not only its corner.** With the spec's `|sin(πn/8)| / n` under a corner at 3 + 30h partials, velocity 0.3 to 1 moved the centroid of note 60 by 0.2 octave: the 1/n slope holds the centroid near the 4th partial whatever the corner. Now the slope runs from n^-2 (soft) to n^-0.5 (hard, floored), under a 4th-order roll-off at 1 + 40h² partials; the default (h 0.5) is close to the spec's sound, and the centroid rises an octave. The hammer's energy is normalised to that of h 0.5, so Hardness and velocity change the timbre and the part's velocity sets the loudness (Hardness 1 was 6 dB louder otherwise).
  - **Every partial starts at its own phase,** under the contact ramp (which brings them in from silence, so there is no click). In sine phase, every partial of every note of a chord peaked together: a 10-note cluster reached +8.7 dBFS at Hardness 1.
  - **One rotator per partial carries the double decay:** its decay coefficient follows the two-rate envelope (fast 85 %, T60 × 0.2, and slow), recomputed each call from the cached per-sample rates, and its level is pinned to the envelope at the call's end. Two rotators per partial would double the cost.
  - **The open strings answer at 0.08 × Resonance** of the partial they land on, not the spec's −24 dB of the note: three of the eight land on the fundamental and ring twice as long, so at 0.3 they outlasted the struck string within a second under the pedal.
  - **Test changes:** the cluster test plays at a chord preset's level (−12 dB): ten notes struck together sum about 10 dB above one, so with one note at −11 dBFS (the level test's floor is −12) no cluster fits under full scale at the default −6 dB. "No damper on note 96" compares the released note with a held one (its own T60 is 1.4 s, so it falls 20 dB in 0.5 s either way). The beating ripple is measured from 1 s, after the prompt sound, against a quadratic fit. The pitch and stiffness tests set Resonance 0: the open strings sit a few cents off the note's partials by design.
  - **Rock Organ and Flute are 1 dB quieter:** the new `pedal` phrase holds up to ten organ notes at full level.

## D60. Snap: 4 + 4 switches, the wah in the engine, and a strike sharp enough to sound like a clav
- **What:** Snap (`clav`), a tangent-struck waveguide string with two comb pickups, a felt Mute, a yarn damper with a key-up thump, an amp clip, four tone switches and a wah. It reuses `dsp::string` (built by Strand) with one addition, `Waveguide::excite`, which adds a sample into a ringing loop (the thump's pulse). The user kept **4 pickup and 4 tone settings** (the real switch combinations are more, but these four of each cover the useful sounds) and the **wah in the engine** (the master effects are sends; a per-part insert for every engine stays a later idea).
- **Details:**
  - **The strike is sharper than the spec's mapping.** Hardness × velocity at the default (0.6) gave a 0.57 ms pulse with a first spectral null near 1.7 kHz: too dark for a clav, and velocity moved the centroid only 0.4 octave. Now `hard = (Hardness + 0.4) × (0.4 + 0.6 × velocity)`, so the default at full velocity reaches the 0.3 ms end and velocity 0.3 sits near 0.6 ms; the strike's low-pass opens 5 octaves from 600 Hz with the same value.
  - **Soft is a 4-pole low-pass,** two `Svf`s at 1.5 kHz: the 2-pole of the spec left Soft's centroid within an octave of Bright's on this flat, bright string. Each tone switch has a level (Soft ×2, Bright ×0.7) so the four stay within a few dB of each other.
  - **Both and Thin keep their natural levels against Upper** (the strike is scaled by Upper's peak; Both at 0.85). Thin's fundamental is then 9 dB under Both's: the hollow sound comes from that lost low end, so it is not normalised away.
  - **Key-up eases into the Damp T60 over 4 ms** instead of switching at once, and with Thump 0 adds nothing else: the release shows no step above the held tone's.
  - **The wah's band-pass is blended at 1.5× gain** so a fully wet wah keeps about the dry level near its peak; at Wah amt 0 it is skipped, so the output matches the bypass to the bit.
  - **`funk` plays its bar three times, not four:** four bars at 100 BPM are 9.6 s, over the demos' 9 s.

## D61. Quill: one Registers choice, the thump on key-up only, and plucks fed into the loop a sample at a time
- **What:** Quill (`harpsi`), up to three plucked waveguide strings a key (two 8' choirs and a 4'), with staggered jacks, lute and buff stops, a soundboard and the jack's tock at key-up. The user kept **one Registers choice** (five useful combinations, 14 macros) rather than a switch per choir, and the **thump on key-up only**: a stolen voice fades in 3 ms, so a tock there would be cut short, and a steal is a software event, not a jack falling.
- **Details:**
  - **The pluck is fed in, not loaded.** `Tune` keeps four one-sample all-pass slots in the loop and the period is fractional, so a shape loaded with `Waveguide::pluck` was a few samples short: the 1/8 notch sat near the 9th harmonic, and rounding or rotating the shape left a seam that filled the notch in (−2 to −11 dB). Now each string gets one period of the bridge force, area-sampled at the true period, fed one sample a tick through `Waveguide::excite` (which now takes the read length, so it works on a silent string) and through the quill's one-pole low-pass with its tail. The string's spectrum is then exactly the pulse's times the low-pass, and the notches stay deep (more than 15 dB below their neighbours, as the test asks). The low-pass starting from zero also gives a soft onset with no rotation.
  - **The bridge force, not the displacement:** the loop holds the slope of the plucked triangle (a two-level wave, harmonics falling as 1/n with the pluck point's notches), not the triangle itself (1/n², far too dark for a harpsichord).
  - **"Bright decay" for the spec's "Brightness decay":** the longer label did not fit under its knob.
  - **4' alone plays at full level;** 4' level only sets the octave string against the 8's. At 0.6 the 4' register on its own fell below the −12 dB level floor.
  - **Quill's corner is 400 Hz to 18 kHz** (5.5 octaves), and Touch lowers Quill by Touch × (1 − velocity): with the spec-like 800 Hz to 18 kHz range, Touch 1 brightened velocity 1 over 0.3 by only 23 %.
  - **Test changes:** the 4' pitch test sets Spread 0 (the 4' sits −Spread/2 off by design); the Damper test uses a long part release and Bright decay 0, and finds silence in 10 ms frames (2 ms frames missed the peaks of a pulse-shaped wave).

## D62. Vibe: a motor phase per note that spins down, metal bars only, and a louder tube
- **What:** Vibe (`vibes`), modal metal bars (vibraphone and glockenspiel) with a tube resonator, a per-note motor tremolo and a damper. The user chose a **motor phase per note** (no shared-shaft option for now: one can be added if missed), to **leave wooden bars to Hollow**, and a motor that **spins down smoothly**: its speed glides with a 0.4 s time constant (also when turned up), and its depth fades to nothing below 0.5 Hz, so turning it off mid-chord never jumps. A new note starts with the motor already at its speed.
- **Details:**
  - **The tube is louder than "a little":** its level at Tube 1 is 1.8× the bar's fundamental. The spec moves the bar by only a third of Depth, so the tremolo's swing at full depth comes from the tube; at 1.3× it reached 10.7 dB, under the spec's 12.
  - **The tube's damper is twice as quick as the bar's:** the tube is driven at its own pitch, so with the same decay the two compound (a t·e^(−at) tail) and a released note fell 60 dB 20 % late.
  - **The mallet never touches the bar for longer than 0.7 of a period:** a 4 ms yarn pulse puts its first spectral null under a high note's fundamental, so note 96 came out 15 dB quieter than note 48. Stiffer, higher bars throw the mallet off sooner on the real instrument too.
  - **The level rises 1 dB an octave up the keyboard** (from C4), and Glock plays 1.3× louder (no tube): together they keep every note between −11 and −5.5 dBFS without the soft limiter, which otherwise bent the upper modes when the tube was up.
  - **The glockenspiel has no tube:** Tube does nothing on Glock.
  - **"Depth" and "Spread" for the spec's "Motor depth" and "Motor spread":** the longer labels did not fit their knobs; the tooltips name the motor.
  - **The centre strike:** antisymmetric modes (the 4× and 2.76× partials on Vibes, the 2nd and 4th modes on Glock) are weighted by cos(π/2 · Strike), the others lose up to 30 % (the fundamental is untouched).

## D63. Breath: pressure and the wheel through the matrix, no sax yet, and an overblow aimed at the next register
- **What:** Breath (`wind`), waveguide winds: Flute, Clarinet and Pan pipe. The user chose that **pressure through the matrix is enough** (no separate breath-controller input: CC 2 can be routed later), to **leave vibrato to the wheel and the LFO** (no built-in vibrato), and to add **the saxophone's conical bore later**.
- **Details:**
  - **The jet needs a DC blocker inside the loop:** without it the flute settled on a fixed point and never spoke. The jet is a delay of the pipe's DC-free signal, gain −2.5, offset by 0.4 × Lip, clamped at the cubic's peak.
  - **Overblow sets the jet to half a period of the next register:** the jet's delay is period × 0.5 / (1 + Overblow) on the flute and period × 0.5 / (1 + 2 × Overblow) on the stopped pan pipe. At Overblow 1 the octave (flute) or the third harmonic (pan pipe) is driven exactly as the fundamental was, so it lands in tune; on the way the pitch sags flat before it jumps, as on a real pipe. Shortening the jet by a fixed ratio landed the pan pipe 155 cents flat.
  - **A measured jet lag:** the jet pulls the note sharp, so 0.7 sample (flute) and 1.0 − 0.0001 × Hz (pan pipe) is given back to the bore; the default breath plays within 5 cents from note 50 to 96.
  - **The flute's 2nd harmonic comes from its mouth:** the bore alone gave h2 30 dB under h1. The output adds the jet's flow and a square term (3.6 × (0.3 + Lip) × loop² / breath), so h2 sits about 15 dB under h1; dividing by the breath keeps it from growing with the square of a hard blow (a lopsided wave the limiter turned into DC).
  - **The clarinet's breath follows a square root:** its reed speaks in a narrow band of pressure, so Breath walks it on a √ curve at 0.9 × full pressure; at full pressure it choked.
  - **The register vent fades out from 600 to 840 Hz:** above that the twelfth is too damped to take over, and the vent only choked the note.
  - **The pan pipe and clarinet output the bore's end; the DC blocker comes before the limiter.**
  - **The spec's Legato with a short glide:** the legato presets glide 30–50 ms on slurs only (Glide mode Legato).

## D64. Bow: sympathetic strings, a fixed vibrato, the mute as a preset, and a bow force that follows the player
- **What:** Bow (`bowed`), a bowed waveguide string with a friction model, a wooden body (Violin, Viola, Cello, Bass) and four open strings that ring along. The user chose a **fixed preset vibrato** (LFO 1 → Pitch; a delayed vibrato waits for a "via" route in the matrix), **sympathetic strings with a Sympathy macro** (the 12th macro: the body's four open strings as tuned combs, fed by the bridge), and **the mute as a preset** (Muted Violin) rather than a macro.
- **Details:**
  - **The bow's force follows the player (Schelleng):** with one friction slope for everything, a fast bow, a bow near the bridge or a low note slipped twice a period instead of locking into the Helmholtz motion. The slope is scaled by (0.15 / bow speed)^0.7, by the position against 0.12 (a square root nearer the bridge, linear beyond: measured), and by (Hz / 440)^0.3 below A4.
  - **The bowed loop gain is 0.97 at the fundamental on every note, and the loss follows the f² law** (`Tune`): a fixed pole took too much from the top notes, which died, and a fixed T60 took a quarter of a low note's energy per period, which broke its Helmholtz motion. The gain never reaches 1 at DC (a dark, high note blew up to NaN).
  - **Pressure also scales the string's loss** (8× more at 0, 8× less at 1): in Helmholtz bowing the friction slope alone barely changes the spectrum, and the spec wants the brightness to rise with Pressure. The slope runs from 2.6 (light) to 1.0 (heavy), so light pressure still locks.
  - **The loss filter's delay comes out of the bridge side,** so the bow sits at Position of the whole loop: at 0.25 the 4th and 8th harmonics are 15 dB and more under their neighbours.
  - **Lifting takes the bow's weight off while it keeps moving:** slowing the bow on the string damped it 11 dB before the free ring began, so the decay came out a quarter short of Lift + Ring.
  - **A bow nearer the bridge than 0.12 is turned down** (position / 0.12)^0.7: the string swings wider there, and at full Pressure and Speed it reached the limiter, whose lopsided clipping left DC.
  - **The pitch tests read a long window, the bass from its strongest harmonic:** the bass body's lowest resonance sits above the low E, whose fundamental is weak, as on a real double bass.
  - **CPU:** the open strings are plain interpolated combs tuned in `reset`, the neck's all-pass is first-order Thiran, and the speed's power is taken at the ends of each call: 8 voices cost about 3 % of real time.

## D65. Fold: the spec's FM check corrected, 2× with ADAA, a vactrol that slows as it empties, and a gate that tracks the key a little
- **What:** Fold (`west`), west-coast synthesis: a complex oscillator, a sine wavefolder and a low-pass gate. The user chose a **key-tracked modulator only** (no free-running pitch, so no extra macro) and **2× oversampling plus ADAA** (no 4× option).
- **Details:**
  - **The spec's FM check was wrong for ratio 2:** the carrier's sidebands sit at f ± 2kf, and the lower ones fold over 0 Hz, so the partial at 3f holds J1(β) and the folded k = −2 sideband with the opposite sign: |J1 − J2|, not J1 (and the fundamental holds J0 + J1). At FM 0.3, β = 0.3 × 4π ≈ 3.77, near a zero of J1, so the plain J1 reading would be off by many dB. The test computes the Bessel values by their series and compares 3f against f, which leaves out the output level.
  - **2× with a halfband, plus ADAA on the folder:** `dsp/halfband.rs` is the elliptic polyphase IIR halfband (six all-passes). The spec's numbers (pass to 0.4, stop from 0.55) are read against the output's Nyquist. With first-order ADAA on `sin(π/2 · g · u)`, note 96 at Fold 1 keeps every inharmonic component 50 dB under the strongest harmonic.
  - **Fold follows Fold^1.5 up to a gain of 12,** so the low end of the knob stays gentle and Fold 1 is at least 4× as bright as Fold 0.2 (centroid).
  - **The vactrol:** it charges in 1.5 ms (a 3 ms charge reached only 80 % of the strike within the 5 ms ping), and discharges with a time constant of 0.65 × Decay at full charge that grows to 3× as it empties. In Gate mode (level v^1.5) the note falls 40 dB in about 4 × Decay, and −20 to −40 dB takes more than 1.5× as long as the peak to −20 dB.
  - **Both mode closes the tone ahead of the level:** the cutoff follows v^1.3, so 400 ms into a Decay 0.6 s note the centroid is under half what it was at 50 ms.
  - **The gate's cutoff tracks the key by the square root of the pitch** (against middle C). Without it, high notes lost their folds to the gate and came out 14 dB quieter than middle notes.
  - **Filter mode still closes the level over the last 1 % of the vactrol,** so a closed gate is silent and a pinged voice can end (D34): it ends once the vactrol is under 1e-3 and its output under −90 dB.
  - **A restart on a sounding voice resets both phases** (each hit is the same strike) and bridges the jump with an offset that fades over 2 ms; 16 fast repeats step no further than the held tone does.
  - **The arrow labels became words** ("Mod to fold", "Vel to strike"): the label font has no "→".
  - **CPU:** two sines and a cosine per oversampled sample (the ADAA's antiderivative) and the cutoff's powers every 8 samples: 8 voices cost about 2.6 % of real time, 12 voices about 3.8 % (the spec's budget is 5 %).

## D66. Rip: band-limited sync from a table, not two-sample polyBLEPs
- **What:** Rip (`sync`), hard sync. The user chose **no key tracking for Sync** (the Tone filter's 50 % tracking is enough), **no second envelope for Tone** (the matrix routes Env 1 to Tone) and **hard sync only** (a soft-sync choice can be appended later).
- **Details:**
  - **The spec's two-sample polyBLEP/BLAMP corrections were not enough:** at note 84 with Sync 30 they left aliases 32 dB down between 10 and 15 kHz (the spec asks for 50, and 55 for the triangle). A Python model of the same corrections did no better, so it is the method, not a bug. `dsp/bandlimit.rs` smears each jump and slope change over 16 samples from a table (a Kaiser-windowed sinc and its integrals at 512 sub-sample positions): the saw's worst inharmonic component is 71 dB down, the triangle's 90 (a naive reset in the same test is 12 dB down). The cost is 8 samples (0.17 ms) of delay per voice; there is still no oversampling. With 64 positions the table's interpolation error alone was 41 dB down; 512 positions cost 66 KB, built once and shared.
  - **A slave corner that lands exactly on a reset is the reset's:** with Sync on a whole octave the slave's own wrap and the reset coincide, and counting the corner by its phase from below (and only once) keeps the jump from being lost on alternate cycles.
  - **Whole octaves of Sync hide the fundamental:** at Sync 12 the synced saw is simply a saw an octave up, so tests that compare against the fundamental (Sub's) use Sync 0.
  - **A note start is a band-limited reset** from the old note's values when the voice was still sounding (the part's clock says whether it was rendered right up to the note), or from silence. A voice that had ended keeps no stale state. Fold had that bug (a new note on an ended Hold voice began with the old note's last value, 0.6 at full scale); it now uses the same clock check.
  - **The sweep's decay reaches 5 % after Sweep decay,** so Sync 12, Sweep 24, decay 0.3 s puts the peak at the 6th harmonic 20 ms in.
  - **Two presets were renamed** for clashes with Scan's Sync Lead and Kink's Ring Bell: Hard Sync Lead and Ring Mod Bell. Rising Sync uses a 0.12 s attack and a 1.2 s decay instead of the spec's 0.8 s attack, so in the lead phrase each note dips and then climbs back.
  - **The level below 40 Hz is about 30 dB down** on the leads: the synced saw's cycles are lopsided, and the DC blocker only follows their mean slowly, as on an AC-coupled analog.
  - **CPU:** 16 voices cost about 2 % of real time (the budget is 3 %).

## D67. Grain: periodic reading, so the pitch never depends on where the grains read
- **What:** Grain (`granular`), granular synthesis from eight built-in sources. The user chose **to add a Mode macro** (Cloud, Synchronous) and its **Formant** (±24 st), and **2^16-frame sources**.
- **Details:**
  - **Memory:** 8 sources × 8 mip levels × 2^16 frames, stored as i16: about 8 MB, built once (D36). Every level keeps the full length: decimated levels would leave linear-interpolation images.
  - **Periodic reading:** a classic granulator reads a grain at the note's speed, so a high note sweeps through the whole source within one grain and the timbre (and its sidebands) follows the key. Every source but Bells and Air is a slowly changing single cycle of 65.19 Hz (89 cycles in the table), so a grain reads one period at a time: its position moves at real time and its phase at the note's pitch, and the waveform at that phase in the period at the position and the next one is crossfaded. Counting periods from the position less the phase keeps the read point continuous when the phase wraps (a naive wrap left harmonics 30 dB down).
  - **A grain never wraps round the source:** its start is clamped so it reaches the end (backwards, the start) inside the table. Position 1 means the end, not 0 again.
  - **The interval between grains is at least length / 23**, so a dense cloud of long grains spreads its 24 slots evenly instead of starting in bursts and skipping grains.
  - **The level holds from one grain to a dense cloud:** the sum is divided by a blend of the coherent gain (n grains × the window's mean, for grains that add in phase) and the power gain (√(n × mean square), for loose ones), by how loose the settings make the cloud (Spray, Jitter, Octaves, Reverse; Bells and Air and Synchronous count as loose).
  - **Synchronous grains are centred on one of the source's periods** (its pulse), so each holds a whole formant response and the pulse train is even; without it grains caught the pulses unevenly and the level jumped with Position. A synchronous grain lasts at most 23 periods of the note.
  - **A 20 Hz DC blocker** follows the sum: one-sided windows (Perc, Swell) and sparse clouds otherwise leave a slow offset.
  - **Morph holds a full saw over its last 15 %**, and a pure sine over its first 10 %.
  - **A sixth preset, Formant Voice,** shows Synchronous mode.
  - **CPU:** default settings cost about 1.5 % of real time for 8 voices (the budget is 5 %); a full cloud (Density 200, Size 0.5 s, all 24 grains) about 7 % for 8 voices and 15 % for 16 (the budget is 15 %), after the grain loop lost its `rem_euclid`s, divisions and per-sample mip-level logs.

## D68. Pixel: table-band-limited chip waves, and a fix to that table
- **What:** Pixel (`chip`), an 8-bit sound chip. The user chose **the crusher before the amp envelope** (a release fades smoothly, not in 4-bit volume steps), **fixed arpeggio patterns only** (an arpeggio over the held keys needs the engine API to see keys it didn't start; later), and **a fifth Duty, Free, with a Width macro** for PWM (macro 14).
- **Details:**
  - **Every jump goes through `dsp::bandlimit`** (D66), not the spec's polyBLEPs: the pulse's edges, the triangle's 32 stairs a cycle, the noise's clocks, sync resets and ring flips. One `Corrector` a voice holds them all (the corrections add), weighted by the copy they come from. With the crusher off, notes 96 stay 50 dB clean (pulse, triangle, synced saw). The voice runs 8 samples late.
  - **The band-limiting table was wrong for a jump landing within 1/512 of a sample:** its first row counted the tap on the jump as before it, so about one edge in 500 came out a whole step wrong (Rip had it too; its tests didn't catch it). The hard step now always starts at the sample being made, which is the oscillators' convention at both ends of the table; a test checks steps at the ends are as smooth as at the middle.
  - **The falling edge of a pulse is found against the moving width:** with Width swept, an edge crossing that is judged only against the new width is missed about 4 % of the time (an un-smoothed jump). The crossing is found in the phase less the width, which also catches the width passing the phase backwards.
  - **A synced wave's offset is taken off:** it ends each cycle part-way through its own, so its mean moves with Mod pitch (a synced saw at +5 st sits 0.17 off) and the amp envelope turned that into a thump at every note. The mean of the part cycle is known in closed form (pulse, saw, stairs) and subtracted, also at note start.
  - **The DC blocker is at 3 Hz,** low enough that the stairs keep their levels (at 5 Hz the tilt across a half cycle was a third of a stair).
  - **The sweep is an exponential lowered to reach 0 exactly at Sweep time** (2 time constants): the spec's checks (within a semitone of the offset 5 ms in, within 3 cents of the note after 1.5 × Sweep time) can't both hold for a plain exponential.
  - **Bits quantizes midtread** to 2^(Bits − 1) − 1 steps each side (15 values at 4 bits), so silence stays 0; 16 bits is off. Rate at or above 47 999 Hz is off.
  - **The second copy (Detune) starts as an exact copy** of the first, the first time Detune is above 0, and runs until the next note, so turning Detune up or down never clicks.
  - **Per-wave gains** (pulse 1, triangle and saw 1.5, noise 1.2) so a 25 % pulse, the triangle and the saw peak alike.
  - **Noise Kit is a split of two parts** (Long below the closed hat's key, Short from it up) instead of the spec's Key to Noise route: a route's amount reaches at most a whole Noise range across 60 keys, so Key can't flip the mode between the snare and the hat. It uses Sweep +24 (falling into each hit, like a kick) rather than −12, and Transpose +24 so the noise clock is bright enough.
  - **CPU:** 16 voices cost about 1.5 % of real time at default settings (the budget is 2 %).

## D69. Lexi: words as phoneme scripts, 14 of them, and a cleaner output than the spec's
- **What:** Lexi (`speech`), a talking chip. The user chose **Cycle back to Word after a 2 s pause** (as well as when Word, Mode or Count changes: the part's clock in `start` says how long since the last note), **four more words** (Go, Stop, Yeah, Synth, after the spec's ten: 14, Count up to 14), and **a burst flag on plosive frames**.
- **Details:**
  - **Words are phoneme scripts, not a frame table:** each word is a list of phonemes (formants from Peterson & Barney's male means and textbook values for glides, liquids, nasals and fricatives), each held a number of frames with loudness and pitch ramps. They are built into frames once, outside the audio thread (D36); a voiced phoneme glides into its formants over 2 frames. The scripts are short and readable, and the built table is about 230 frames. Nothing is taken from a chip or a ROM.
  - **Key mode** gives C to B the first 12 words (A♯ is Go and B is Stop, where the spec repeated Ah and Ooh).
  - **A plosive frame starts with 4 ms of noise at 3 × the frame's level,** through that frame's filter: the "t" of Two stands 6 dB over the breath after it. The first frame of a note starts at its own loudness (not faded in from silence), or the burst would be lost.
  - **Pole pairs above 0.4 × Rate are dropped** (the spec: just under Nyquist), and the low-pass after the hold has **6 poles** (the spec: 2). At 8 kHz, F4 and F5 sat just under 4 kHz and their images above 4.5 kHz were only 19 dB down; the spec's own check asks for 40.
  - **A 20 Hz DC blocker** follows: an impulse buzz has a mean, the filter's gain at 0 Hz lifts it, and the effects sends made it linger as a low band.
  - **Noise frames have wide bandwidths (800 to 1400 Hz) and the "s" spreads its poles over 2.7 to 5.8 kHz:** with the voiced bandwidths and its pole on top of the fixed F5, the "s" was a narrow band, no flatter than a vowel. The flatness check reads 1 to 7 kHz, where an "s" has its energy.
  - **The lattice goes into a soft limit** (half of it is Crunch's full scale) rather than a hard clamp.
  - **The coefficients on Crunch bits and the pitch step are set once an interpolation step and once a render call** (pitch bend and glide on a held sound still move it): 16 voices at Rate 24 kHz cost about 1.9 % of real time (the budget is 2 %).
  - **Recognisability is not tested by machine:** there is no speech recogniser here. The spectrograms show the formant moves and the "s" and "f" noise, and the words need a listen.

## D70. Ether: a hand on the pitch's error, a vibrato that waits, and per-voice speakers
- **What:** Ether (`theremin`), theremin and ondes leads. The spec's open questions were settled on their recommended answers: **no ribbon or intensity key** (Pressure → Level in the matrix plays the volume; the Nasal Ondes preset routes it), and **Palm stays per voice** (each voice has its own twelve strings; a part-wide resonator stays open).
- **Details:**
  - **The hand filters the pitch's error, not the pitch:** the error from the note takes up every move of the note when Hand is above 0, then rings out as a second-order system. At Hand 0 the error ignores moves (the pitch follows the note exactly, as the spec asks) but the Scoop still rises, at Hand 0's speed (about 20 ms), rather than vanishing. The overshoot is proportional to the leap: about 4 % of it at Hand 1 (46 cents on an octave).
  - **Vib delay waits, then grows over the same time** (a smoothstep). The spec's check (under 5 cents in the first 300 ms with a 0.5 s delay) rules out a fade that starts at the note.
  - **Bowed is a narrow pulse over half a saw:** a pulse alone has spectral nulls every f0 / width, and at width 0.18 one sat on 1.45 kHz for notes 48 and 60, so the body formant couldn't show there. The pulse stops' low-passes have floors (1.2 and 3 kHz), so low notes keep an edge.
  - **The gong's modes are boosted by 1/sqrt(k):** a narrow mode at unit centre gain gathered almost nothing from a tone that misses it (the gong was 40 dB under the dry tone). A harmonic right on a mode is then very loud, so the gong goes into a tanh. A pure sine barely rings the gong (it has nothing near the modes): that's what a plate does, and the Gong preset uses the Hollow stop.
  - **A 20 Hz DC blocker sits after Warmth,** before the speakers: Warmth's lopsided curve adds DC, the combs and spring loops resonate at 0 Hz, and the result was a low band under the Palm and Gong demos.
  - **Ringing speakers end their voices themselves (D34):** with Gong or Palm, key-up fades the dry tone over 0.1 s and the voice reports `finished` under −90 dB, so the long part releases (2.5 and 3 s) don't hold voices.
  - **Memory:** the delay lines have exact lengths (not powers of two): about 8 300 floats a voice at 48 kHz.

## D71. Jawari: a resting bridge, a bloom, DC taken out of the pull, and a brighter meend
- **What:** Jawari (`sitar`), a sitar. The user chose **a per-voice taraf** (as Ether's Palm: a part-wide one needs an engine-API change and stays open), **a small brightening while the string is pulled up**, and **11 taraf strings**.
- **Details:**
  - **The pluck is the string's shape, not a pick impulse:** one period of a triangle peaking at Position. The jawari acts on the displacement at the bridge, and a short impulse sat near zero for most of the period, so the bridge barely touched it. The triangle also gives Position its comb of missing harmonics by itself.
  - **The string rests on the bridge:** the curve starts 0.3 below rest (the spec: "past a threshold"), and the shortening is gentle (1 sample per unit of displacement, capped at 2 as the spec asks). Deeper settings measured less buzz: they throw the energy up so hard that the loop's losses (the interpolator's and the loss filter's) eat it. The spec's +12 dB above 8 × f0 measures 13.5 dB.
  - **The buzz blooms through an 80 ms grip:** the jawari grows in after the pluck. Without it the highs were there from the first period, and the centroid fell rather than rose.
  - **The DC the pull adds is cancelled at its source,** not by a high-pass in the loop: the read with the shortening, less the read without, is averaged (2 Hz) and taken out. A high-pass inside the loop, even at 0.5 Hz, turned the loop's DC mode into a slow mode a few Hz up and left a band under every note; the taraf, which rings at 0 Hz, made the pull's DC worse still. A test keeps everything below 40 Hz 45 dB under the fundamental.
  - **Meend brightening:** above the played key (bend, or a Pitch route), the extra high loss falls by up to 60 % at +2 semitones. The test holds a 300 ms meend: with Damping 0.4, the highs fall against the fundamental at least 3 dB less than unbent.
  - **Note names use "#"** (C#, F#), as the rest of the app does.
  - **The voice ends after key-up once it is under −90 dB** (D34), so the long part releases (4 to 6 s) don't hold voices.

## D72. Bellows: a clipped-sine reed, beats in Hz, Stradella rows, a clocked reversal and harp bends
  - **One reed model for three instruments:** the flow through the slot is a clipped sine, and polyBLAMP smooths both corners (each is a jump in slope of `2π cos θ / (1 − c)` per cycle). Where even a four-sample pulse doesn't fit, the clip level is held lower; above an eighth of the rate it stays at its floor (an early version clamped with min above max and panicked there, which the no_alloc storm caught).
  - **The flow's mean is taken off exactly, per reed,** from the clip level (`(2 cos θ − c(π − 2θ)) / (2π(1 − c))`). The 20 Hz DC blocker alone let each note start (and each harder note, through a Velocity → Pressure route) thump: up to −37 dB below 40 Hz on the slow harmonium, now under −79 dB. A test holds it under −65 dB.
  - **Musette is in Hz, not cents,** so the beat is the same on every key, as accordions are tuned.
  - **The open questions, answered by the user:** a Buttons macro (Off, Stradella) instead of a second engine; Reversal modelled from the part's clock (every voice of the part dips together, and a two-part preset with the same stroke dips both parts together) rather than left to an LFO route; and harmonica bends on the draw notes of holes 1, 2, 3, 4 and 6 (1, 2, 3, 1 and 1 semitones at full), from Pressure 0.6 up, eased in, set by Harp key and Hole bend.
  - **Stradella rows by octave:** below key 48 bass notes (the root folded into E2–D#3, with a reed an octave down), then major, minor, seventh (no fifth) and diminished (root, minor third, sixth) rows, 12 keys each, the chords folded into E3–D#4 with a musette reed. The `waltz` phrase and the Musette Waltz preset (a split at 72) play it.
  - **Pressure is a macro** (D26): presets route the wheel (Paris Musette) or velocity and pressure (Blues Harp) to it. Pressure 0 is silence, air included.

## D73. Undertow: a fourth-root ring, a tuned loop, a backwash that rings, and Stagger by steps
  - **The user's answers to the open questions:** a released note jumps to its backwash (the spec's default), and the waves of different notes never interact. The backdrop draws the wave itself.
  - **The comb feedback is (Pitch × height)^¼, capped at 0.995.** With g = Pitch × height even Pitch 0.98 rang too wide to sing clearly: noise through a resonance of a few Hz is narrowband noise, and its peak wandered ±20 cents. With the fourth root, Pitch 0.98 rings at 0.995 at the crest and measures within 1 cent at 44.1, 48 and 96 kHz; the calm keeps a faint pitch, as the spec's swell asks; Pitch 0 is still pure noise.
  - **The loop's low-pass delay is taken out of the line:** its phase delay at the comb's frequency is subtracted from the line length, recomputed every 8 samples with the cutoff. Its cutoff never falls below 3 × the note, or a dark sea would damp the note's own fundamental.
  - **The backwash rings through the combs:** its band-passed noise joins the rush, and the feedback rises by 0.85 × Backwash × drag where the wave has fallen. Otherwise the backwash's sinking pitch (Drag) was inaudible: the combs barely rang once the height was back at calm.
  - **Stagger moves each key 0.0665 period on from the last (wrapped),** not a random or golden-ratio offset. By Dirichlet's theorem no step keeps all of 1 to 10 semitones 0.1 period apart; this one fails only the semitone, and every chord interval (3, 4, 5, 7, 8, 9, 12) breaks at least 0.2 period apart. Stagger 1 spans a whole period rather than the spec's half.
  - **Tests listen around the noise:** pitch prominence uses 1.5 Hz bins and leaves out the window's main lobe; the foam test uses a darker crest so the band above 4 kHz is the spray's; the click test leaves the foam (crackle by design) out; the variance test hears the wave's shape on the rush alone, as a sharp ring wanders in level on its own.

## D74. Fern: exact IFS spectra, exact powers, partials that keep running, and an instant Unfurl
  - **The user's answers to the open questions:** in Leaf, Zoom blends between the floor and ceiling depths (it has no generations to slide); the seed is one of 4 fixed shapes (Arch, Ramp, Zigzag, Steps), not drawn by the player; the backdrop draws the cycle being played.
  - **Leaf's harmonics are the IFS's exact transform, not a drawn table.** `F(ω) = Ŝ(ω) + A(ω)(F(ω/N) − B̂(ω/N))`, where B is the seed's base line (S(0) to S(1)), so each copy joins its neighbours. Ŝ, B̂ and A's even and odd halves at ω = k/N^l are tabled in f64 for all 16 seed × Branches pairs in `reset`; a harmonic then costs Depth complex multiply-adds. The reference test draws the IFS on a 3¹⁰-point table (every squashed index lands on a sample) and applies it Depth − 1 times, which is what Depth means here (Depth 1 is the seed).
  - **With every dⱼ equal, A(k) is 0 unless N divides k,** so Leaf copies harmonic k to harmonic N·k, scaled by d. Roughness therefore lifts the copies, not every harmonic: the tests compare harmonic 3k with k against the recursion itself and check the slope of the octave maxima, not a smooth tilt.
  - **The Ramp seed is bent** ((0, −1), (0.35, 0), (0.7, 0.3), (1, 1)): a straight ramp equals its own base line, so every copy would be zero and Leaf would draw nothing.
  - **Fronds frequencies use exact powers:** (k + 1) · Ratio^(n−1) by `powi` times one shared Ratio^Zoom. At Ratio 2 generation n's harmonic 2k and generation n + 1's harmonic k must be bit-identical, or they beat. Coincident partials are not merged: they share a frequency and a phase, so they add.
  - **`partials::Bank` gains `free_run`:** a partial skipped for being silent still advances its phase (one `sin_cos` per call). Fern's generations fade out and back in under Zoom and Depth; frozen, they came back out of step with their coincident partners and cancelled them (a steady −11 dB at harmonic 8 in the Zoom wrap test). Other engines keep the old behaviour.
  - **Unfurl at or under 2 ms is instant:** Depth starts at its target. Otherwise the first 32-sample call ran with the age still under Unfurl, Depth dipped by one and a generation dropped out for one call. Outside the ramp Depth slews at 50 levels a second, so Depth jumps don't click.
  - **Phases are set at note start only;** later the levels change and the phases run. Recomputing phases mid-note would jump. **Twist is a smooth sign,** 1 − Twist·(1 − cos πp) in Fronds (so generations at odd positions flip and the window still sums cleanly), and the odd pieces' sign 1 − 2·Twist in Leaf.
  - **Leaf recomputes its spectrum every render call** (32 samples), not only when a control moves: modulation can move any macro every call, and a change test would cost branches for little. At Depth 8 that is 88 % of real time for 8 parts × 16 voices, the same as Prism's 64 partials; Fronds is 42 %.
  - **The `solo` phrase holds one note for 7.4 s,** not 8, so that every demo's last event comes before 7.5 s.

## D75. Ratchet: a note-on tick on a shared grid, the lowest note as Snap's reference, and a band-pass ring
  - **The user's answers to the open questions:** in Lock Shared a note joining a running grid also ticks on its own note-on (always at full level, as the attack), and a grid tick less than half a period after it is skipped, so there's no double tick. Snap pulls each rate to a ratio of the lowest held note (following the chord), not a fixed C. The backdrop is rhythm wheels: each sounding note as a ring of its steps, hits lit, a hand on its place.
  - **`begin_chunk` (D35) lands here,** and is called on the part's engine every chunk, silent ones included, as well as on other kinds with busy voices. Otherwise a held voice that ended on its own while nothing else sounded would stay in the held mask, and the next note wouldn't reset the downbeat.
  - **The shared clock is the part clock (`VoiceCtx::clock`),** not one the engine advances in `begin_chunk`: events split chunks, so `start` sees the exact note-on sample. A joining note's phase is rate × (now − origin); after that the phase accumulates (f64), so bends, Divide sweeps and Snap ratio changes stay continuous.
  - **Snap's interval uses the notes as they started** (`note0`), and the voice's live pitch for the rate itself, so a bend moves every stream together without changing their ratios. Ratios are every p/q with p, q ≤ 8 within an octave, plus whole octaves.
  - **The resonator is a band-pass** (zeros at DC and Nyquist, input gain ½), not the plain two-pole of the spec: a train of one-sided clicks through a two-pole builds a DC offset and a low band (seen on Rhythm to Tone and Gear Bass). With gain ½ a click rings at about 1, however short or low. At audio rates each tick is scaled by 1 − R^period, the share a coherent train adds, so a long Ring doesn't pile up.
  - **Two resonators a voice, one a channel:** Width throws alternate ticks left and right, and one shared resonator could only be panned by switching its output, which clicks.
  - **Test notes:** the sub-harmonic test reads the 7/8 and 9/8 lines beside the note, because the resonator, tuned to the note, damps f0/8 itself; the Euclid test skips slot 0, which sits under the amp envelope's first moments; voices of the order test are driven straight through `Instrument`. Clockwork and Phase Drift run at Divide 5, not the spec's 6 and 7, so the demo phrases show several ticks a note.

## D76. Bounce: closed-form impacts, a linear pulse width, band-pass modes and a soft ceiling
  - **The user's answers:** no tilt (the spec's 12 macros), and the backdrop draws the balls in flight over the surface, each flashing where it lands.
  - **Impacts are scheduled at the start of each render call,** with that call's Gravity and Bounciness, so modulation reshapes the bounces still to come; a pulse that straddles calls keeps its absolute start time in a pool of 16 per voice. Gaps never fall under 2 ms, so a ball lands at most once per 32-sample call (at most 8 impacts a call).
  - **Ball 1 is never scattered** (height, bounciness or start), so a one-ball note keeps the exact physics at any Scatter; the spec's timing tests hold with the default Scatter 0.3.
  - **No two impacts of a voice within 0.6 ms:** a ball whose next landing would come that close to another ball's last or next impact lands 0.6 ms after it. The cost is a timing cheat of under a millisecond, and it avoids flams that cancel.
  - **The pulse width falls linearly with Hardness × speed / v₀,** from 4 ms to 0.1 ms, not geometrically: geometrically the fifth bounce was still bright enough that its spectral centroid fell only 14 %. Brightness is measured over each impact's first 21 ms, on Glass at note 69, where the upper modes ring as long as the first (on Wood mode 1 dominates the energy whatever the pulse).
  - **Band-pass modes** (zeros at DC and Nyquist, as in D75), each at ½ × level / the RMS of the surface's levels. Pulses are scaled by 1/√Balls, and the output bends softly toward ±1 above ±½: eight balls on a 5 s metal ring pile up, and the spec wants that under 0 dBFS.
  - **Perf:** 15 % of real time at 8 parts × 16 voices, about 4 % of a core for 16 voices against the spec's 3 %. The 12 resonators a voice are the floor, and only the pulses overlapping a call are visited. The perf harness, as for Kit and Hollow, drops the balls from 4 m at Bounciness 0.98 with a 5 s ring, or they settle and free their voices before the timing starts.
  - **Marble Drop plays the `spell` phrase,** not `hits`: `hits` sits at notes 24 to 38, where a glass plate is a dull boom.

## D77. Life: one automaton per note, a 0–255 Rule, a Tilt-weighted gain and 16-sample pieces
  - **The user's answers:** one automaton per note (not a shared row), Rule as a 0–255 knob (it reaches every rule and can be modulated; the tooltip names 90, 30, 110 and 184), and the backdrop draws the automaton's recent rows.
  - **Orientation:** cell i's neighbourhood is (bit i + 1, bit i, bit i − 1), Wolfram's drawing with bit 0 on the right. Rule 30's centre column is the same either way (its mirror, Rule 86, has the same centre column), so the A051023 test can't tell; Rule 170 moves the row up a cell.
  - **The gain is 1 / √(½ + Σ live cells' Tilt levels²),** not the spec's 1 / √(live + 1): with Tilt 0 on the harmonics a full row came out about four times too loud and `soft_limit` folded intermodulation into the spectrum (the alias test caught a line at 2.4 kHz). Weighted by Tilt, one cell and a full row stay within 6 dB.
  - **Revive treats a still life as stuck,** as the spec says, so Rule 204 (the identity) reseeds at every step with Revive On. Tests of a fixed row turn Revive Off.
  - **Steps split the render call at the exact sample; envelopes move in pieces of at most 16 samples,** each one linear amplitude ramp in the partial bank (so the raised-cosine is drawn in segments of 0.33 ms, three across the fastest 1 ms fade). 8-sample pieces cost 33 % of real time at 8 × 16 voices; 16 cost 28 %, about 3.7 % of a core for 16 voices, within the spec's 4 %.
  - **Test notes:** the read-back test plays note 72, not 60, so cells 2 semitones apart stay six FFT bins apart at the bottom; the click test compares the worst sample step to the RMS while stepping at 50 Hz against a still row's.
  - **Sierpinski uses a 2-semitone ladder at 4 Hz** (the spec: 1 semitone, 6 Hz): 32 semitones were a thin band on the spectrogram, and the triangle wasn't recognisable.

## D78. Mesh: clamped edges, noise for Rub, tabled Warp tuning and per-note oversampling
  - **The user's answers:** clamped edges only (no free edges: they change the modes and the tuning a lot and complicate stability), Rub as filtered noise (not a stick-slip bow, which risks instability on a 2-D grid), and the backdrop draws the sheet's surface.
  - **Warp's pitch correction is a Rayleigh–Ritz table, not the spec's first-order estimate.** The mean tension under mode (1, 1) was 164 cents off at Warp −1. `mesh_tuning::ritz` solves the generalised eigenproblem over the 16 lowest odd-odd modes (within 20 cents for 6 × 6, 8 × 8 and 5 × 7 at Warp ±0.5 and ±1, checked against the full grid by Jacobi); `prepare` builds 27 geometries × 17 Warp steps once, in `reset`, and `rho` interpolates.
  - **Oversampling is chosen per note for the note plus 12 semitones** (`choose`): 1× covers 8 × 8 up to note 87 at 48 kHz, not the spec's note 100. At 8× and still over the bound, Stiffness is backed off in 0.05 steps; at render time a bend past the headroom scales λ² and μ² down to the bound, so the scheme never goes unstable. A unit test sweeps every grid, note, +24 semitones and three rates.
  - **Decimation is two Butterworth biquads at 0.45 × the output rate,** not a half-band filter: substeps go up to 8, and one 4th-order low-pass serves every factor.
  - **Damp highs** is a frequency-dependent loss `b (Lu − Lu⁻)`, with the fundamental's loss split so its T60 stays Decay; `b` is capped at 0.1 / 16 to stay inside the stability margin.
  - **The strike is at most 0.6 periods long:** a 5 ms soft pulse on a high note barely moved mode (1, 1) (−53 dBFS at note 84). The exciters scale with mode (1, 1)'s phase step as played (after the clamp), so the level doesn't follow pitch.
  - **Speed:** the update is two flat loops over the padded rows (the edge columns stay zero, so they need no special case), with Lu kept for the next step: 10× → 40× real time for 8 voices of 8 × 8. The heaviest corner, 12 × 12 at full Stiffness on high notes (8 substeps), costs 48 % of real time for 8 voices.

## D79. Sympathy: short chunks by request, a smooth published level, a sine-driven bow
  - **The user's answers:** the lag is bounded by a new opt-in hook, `Instrument::max_chunk` (default unlimited), which Sympathy sets to 256 samples (about 5 ms at 48 kHz) so no other engine's rendering changes; the backdrop draws each held note's partials and the links between them.
  - **The sympathetic answer is a sine at the partner's frequency whose amplitude chases Coupling × 0.9 × A × w at the partial's own decay rate,** not a drive into the resonator. A resonator with a multi-second ring is a fraction of a hertz wide, so driving it 2 cents off (the fifth's shared partial, 392.44 against 392.0 Hz) gave almost nothing; the chased sine is how a resonator answers a drive at its steady state, and it still beats against the partial's own ring.
  - **The published level A is the partial's own ring (a 10 ms follower of the resonator) plus half its sympathetic amplitude,** not a follower of the sum. The sum beats, and with that in the loop the bloom at 2 s moved by over 1 dB with the chunk size; the smooth measure makes the loop a plain decay with gain 0.45. The rotors start at the partials' own frequencies at note start, so their phase never depends on when the first chunk begins (that was the rest of the block-size difference).
  - **The bow is a sine at each partial's own frequency** through the resonator's unity-peak gain, plus a little noise for the rosin. The spec's noise alone made a long-ringing partial's level wander by several dB, since a narrow resonator driven by noise has a slowly random amplitude.
  - **A 20 Hz DC blocker follows the bridge** (it folds one side only, which added an offset), and **the output has a ceiling at 1** (linear to 0.7, then a tanh knee) instead of `soft_limit`, so eight coupled voices on one note stay under full scale.
  - **The stress test compares 15–20 s with 10–15 s,** not with 5–10 s: a bowed note at Decay 20 s is still swelling at 5–10 s even alone.
  - **Partials is read at note start,** and the noise is seeded by the key and velocity, not the slot, so a chord sounds the same whichever slots its notes land in.

## D80. Squall: sine-phase drops that fade before reuse, a bandwidth-normalised wind, centroid pitch tests
  - **The user's answers:** on release the storm passes (the wind fades with τ 0.25 s, the rain rate with τ 1 s, the thunder rolls on under the part's release); drop harmonics are weighted 1/k, fixed, with no tilt macro; the backdrop draws rain, wind and lightning.
  - **A drop is an all-pole resonator started in sine phase** (y = c·y1 − r²·y2 + x·2 sin w), not a two-pole band-pass struck by an impulse. The impulse into a band-pass put a broadband click on every drop, which dense rain turned into haze above 8 kHz.
  - **A busy pool fades its quietest drop over 2 ms before retuning it;** a silent one (level under 1e-3) is taken at once. Cutting a ringing drop measured −48 dB above 8 kHz in dense rain, and the fade measured −58 dB; the test sits at −53 dB between the two.
  - **The rain level is divided by √(expected overlap)** (Drops × Intensity × Drop ring, clamped 1..8), so a downpour is not much louder than a drizzle and the pool never sums past full scale.
  - **The wind is two cascaded band-passes per channel, with its level scaled by 0.55 √(2 sr / (f0 k)),** so Howl and the note change its colour, not its loudness. One band-pass left a noise floor under the whistle. Howl's damping runs exponentially from 2.4 to 0.041 (Q ≈ 24), short of self-oscillation; at Gust 0 the level holds within 1 dB.
  - **The pitch tests use a power-weighted centroid around the note,** not an FFT peak: narrowband noise has no stable peak bin. The gust bend is checked through a test hook (`wind_hz`) as well as by ear on loud windows, since a quiet window's centroid is random.
  - **The extremes test plays one note at a time** (notes 0, 60, 127): stacking four notes at full intensity measured the voice sum, which the part's level handles, not the engine.
  - **The random streams are time-varying Poisson processes** (an exponential mass used up at the current rate), so moving Intensity mid-note changes the rate at once and the counts hold at any sample rate and block size.
  - **Found by the stress test, fixed in Mesh (D78):** with Squall the engine rotation changed and a Mesh voice went NaN: Warp moving on a note bent past the note + 12 range, where λ sits on the bound, started each call's ramp from a λ clamped for the old tension field. Both ends of the ramp are now clamped under the current field, and the guard counts a NaN as infinitely loud (`f32::max` skips NaN) and clears the DC and decimation filters too. A square-wave Warp switched every 32 samples still pumps the sheet parametrically at any pitch; that is far past anything the matrix produces, so the test uses LFOs up to 60 Hz.

## D81. Rust: wear in seconds on every note, printed noise scaled by √w, a stop that fades
  - **The user's answers:** a legato move keeps the old tape (same loop, same age, played faster or slower; clean up to an octave above the start note); the tape's random streams (dropouts, hiss, wow) are seeded by the key and velocity, not the slot, so the same note always wears the same way; the backdrop draws the loop's cycle and the two heads.
  - **Dull is a blend toward a low-pass running along the tape, its cutoff fixed at the 3rd harmonic,** not the spec's one-pole between neighbouring points. A neighbour filter's loss per pass at a given harmonic falls with P², so a note two octaves down lost its treble sixteen times slower, failing the spec's own "same time on every note" test. With the cutoff in harmonics, each harmonic loses the same share per pass, and w = 1 / (f0 × Life) makes the passes per Life the same: notes 45 and 69 take 0.55 and 0.60 s to lose 10 dB at Life 1, and Life 2 takes 1.05 s. The constant K_DULL = 3 puts the spec's check (20 dB above 4 × f0 by 4 s at Life 2) at 35 dB.
  - **w is the period over Life from the start note's f0,** not P / sr: they agree when P is exact, but below about 23 Hz the loop is capped at 2048 points and read slower than one point a sample.
  - **The printed hiss is scaled by √w and leaks by 0.2 w × Hiss a pass,** so its steady level depends on Hiss only, not on the note or Life, and Hiss 0 leaves the tape alone (the periodicity and Fresh tests). Noise printed into a one-period loop repeats every cycle, so it roughens the timbre rather than hissing; **a playback hiss, Hiss × age, is added at the heads** for the hiss itself.
  - **Dropouts come at about 12 a Life at Dropouts 1,** not one: at the spec's rate a short note almost never took one.
  - **Points are worn two behind the head,** outside the cubic read's window, and at most 8 a sample (a far legato bend skips the rest). The no-seam test's largest step is 1.04 × a clean sine's.
  - **The tape stop fades the output with √(speed),** as a playback head's output falls with the tape speed; a halted tape is silent and `finished` frees the voice, rather than holding a frozen sample as DC.
  - **The right head drifts only by the difference of its flutter, blended by Width,** and the right playback hiss is its own noise only by Width, so Width 0 gives L == R exactly.
  - **Burial uses Life 3 s, not 20,** so the 6 s drone sample shows the whole decay.

## D82. A new engine runs the tests it can affect, not the whole suite
  - **`scripts/test-engine.sh <id>`** is the final check for an engine. If the diff touches only that engine's own files and the usual registration, preset, skin, live, demo and doc files, it runs the engine's tests, the tests that loop over every engine (synth-core's lib, `scope`, `modulation`), the plugin, live and demos crates, and both no_alloc tests. Any other change (`part.rs`, `engine.rs`, `dsp/`, another engine) runs the full suite. A new engine can't change what another engine's own tests measure; the every-engine tests stay, since adding an engine changes their rotation (that is how the Mesh blow-up of D80 was found).
  - **The preset level test renders its preset × phrase pairs in parallel,** each thread taking the next pair: 413 s single-threaded, 62 s on 10 cores, the same coverage. A check with the threshold lowered to 0.01 reported 5,056 of the 5,136 pairs, so every thread's findings are collected.
  - **Cargo flags never go in a plain shell variable:** zsh doesn't split it, `--test a --test b` became one test-name filter, and every binary passed with 0 tests run.

## D83. Huddle: an exact lock threshold per note, a coupling that grows, the lock on the note
  - **The user's answers:** one Sync knob (below half it never locks, above half it locks in a time from 10 s to 50 ms); each note huddles alone (no coupling across a chord, which would pull it out of tune); the backdrop draws the oscillators on a ring at their phases, with r as an arrow.
  - **The offsets are scaled so their mean frequency is the note,** not centred in cents. A locked Kuramoto group runs at its members' mean frequency, so centring in cents put Fireflies (Spread 1200) about 220 cents sharp once locked. At Sync 0 the oscillators still sit at their layout's intervals (400 cents apart for 4 at Spread 1200), with their mean frequency on the note.
  - **K_L is computed for each note's own offsets,** from the locked state's self-consistency (K_L = min over u of u / R(u), R(u) = mean √(1 − (dᵢ/u)²)), by a golden-section search at `start`. It covers any count and jitter exactly, where the plan's per-count constant wouldn't.
  - **The coupling grows instead of being set once.** A fixed K above K_L locks a cluster within a few of its own beat periods (about 50 ms at Spread 150 on A3) whatever K is, and the spec's K = K_L + c/T put the lock anywhere from 0.75 T to 22 T. Now K climbs geometrically, crossing K_L at 0.85 T, and an absolute excess, 800/T × (2^x − 1), grows past the crossing so a narrow, slowly beating group is pulled in too. Every group locks within 0.86 to 1.05 T across notes 33 to 81, Spreads 10 to 1200 cents and Sync 0.6 to 1. On the way up the cluster clumps, and it snaps when K crosses K_L; the final rise of r takes under a third of the time before it.
  - **"Locked" is every frequency within 1 % of the spread** (a test hook), with r ≥ 0.99 once the coupling has grown. Just above K_L the locked state has r near π/4, so the spec's r ≥ 0.99 only holds well past the lock.
  - **Noise is a diffusion of 0.2 × Noise × K_L,** not of K: K grows to its cap after the lock, and noise scaled by it made a locked group's pitch wander by several cents.
  - **A scattered start redraws its random phases (16 times at most) until r is between 0.2 and 0.4:** a chance clump would start half locked, and golden-ratio phases cancelled into a near-silent attack.
  - **Fireflies uses Sync 0.6 (a 3.5 s lock), not 0.55 (6 s),** so the 6 s drone sample shows the gathering.

## D84. Shard: a virtual buffer, cuts on whole cycles, in tune measured by periodicity
  - **The user's answers:** Slice in milliseconds, rounded to whole cycles of the note at its start (as Length is); the backdrop is the buffer as a strip of slices with the playhead, the recent shards coloured by action.
  - **The buffer is never recorded.** The source is a pure function of (cycle, phase), so reading any shard, backwards too, is evaluating it: no audio memory, and a reversed band-limited edge stays band-limited. Morph sweeps the timbre up the buffer and back (a triangle over the cycle index), so the loop point doesn't jump.
  - **Edge crossfades from the old shard carrying on past its end** to the new one, a raised cosine; a plain forward continuation gets none. The first shard always plays forward from the start, so every note begins on its attack.
  - **Width is a per-cut chance that the right side draws its own shard,** on the same grid; otherwise it copies the left, so Width 0 is exactly mono.
  - **The spec's "stays in tune" check is replaced by periodicity at the note's period.** With every chance at 0.3 the cuts and gaps put sidebands at the shard rate (25 Hz at 40 ms) around every harmonic, so the share of energy within ±3 % of f0 of a harmonic was about 35 % for Key and Free alike, though the pitch never moves. The normalized autocorrelation at one period ignores rhythm: glitched and crushed on Key it is above 0.9 at 1300 and 7000 Hz, and on Free at 1300 Hz it is 0.34. The calm spectral version (Key ≥ 90 %, Free < 70 % of the energy within 6 Hz of a harmonic) is kept at 1300 Hz.
  - **No wave carries DC into the output.** The Pulse is scaled by 1 / (2 (1 − width)) and the Sync has its cycle mean taken out; the narrow pulse's peak near 1.8 was bent by `soft_limit` into a DC offset that showed as a band under Chip Choir. Bits has 2^bits − 1 levels spanning ±1 exactly, symmetric, where a two's-complement range clipped the pulse's tops at 1 but not its bottoms. The sample-and-hold's own small mean (a saw held at a few fixed phases a cycle) is the crusher's real sound and is left alone.

## D85. Drip: drops stop at release, a pool per note, ripples, a DC blocker
  - **The user's answers:** no drops after release (the ringing ones and the pool fade under the part's Release); each note has its own pool (no cross-voice state); the backdrop draws ripples on water, placed by pan and pitch.
  - **The pool is fed an impulse at each drop's level,** not the drop signal: a spread drop far from the note would barely excite a resonator at the note. Its feed is scaled by 1 / √(1 + Rate × T60) on its own, since it rings far longer than a drop and would otherwise swamp a fast stream.
  - **A 10 Hz DC blocker on the output.** Each drop and each pool ring starts at phase 0 and so has a small positive mean; at 100+ drops a second they added up to a DC offset that showed as a band under Brook and Kettle, down into the reverb tail.
  - **The start test checks the attack adds no step beyond the drop's own slope** (0.8 × 2π f / sr) plus 0.05, not 0.05 flat: at 440 Hz the steady sine already moves 0.046 a sample, so the spec's figure only held for low notes.
  - **The drop's sine is a 9th-order polynomial,** as in Huddle: `sin` per drop per sample was most of the cost, and 8 voices at Rate 400 cost 4.05 % of a core against the spec's 4 %. Now 3.4 %.
  - **Brook and Kettle use Damp 0.4 and 0.5:** at Damp 1 their drops die in a few milliseconds and the stream reads as noise; longer drops show their pitch.

## D86. Haze: no stretch, no inverted focus, filters that start full, eight bands per pass
  - **The open questions, answered with the recommendations:** no inharmonic stretch (the plan rules it out; Hollow and Prism cover bells) and no negative Focus amt. The backdrop draws each partial as a glowing column on the harmonic row, blurred as wide as its band.
  - **The noise filters start at their steady level.** A band at Bandwidth 0.3 is under 2 Hz wide, and its filters took seconds to fill from rest, so a note started up to 5 dB quiet. `start` sets the I and Q states to a unit-variance draw, and the note fades in over 64 samples so the noise starting mid-swing doesn't click.
  - **The noise is fed into the filters already scaled,** so the filter state is in output units: a Bandwidth jump from wide to narrow keeps the state continuous instead of multiplying an old, wide state by a narrow band's large gain.
  - **Output gain 0.3:** one partial at Bandwidth 1 is near-Gaussian noise with peaks at 4 to 4.5 × its RMS, which went past 0 dBFS at 0.45.
  - **The bands run eight at a time per sample,** with I and Q from the high and low 16 bits of one xorshift draw. 16 voices of 32 bands went from about 16 % of a core to under 8 % (the spec's budget is 10 %).
  - **The spec's tests, adapted:** the aliasing test compares the energy below f0 / 2 with 32 partials to that with one (the band's own two-pole skirts reach −55 dB there, so an absolute −90 dB floor can't hold); the loudness test averages five notes, since a band under 2 Hz wide holds only a few independent cycles of its envelope in 2 s; the tilt test uses a note whose harmonics land on FFT bins.

## D87. Spiral: no undertones, A and B, a decay that sustains at 60 s, eight partials per pass
  - **The open questions, answered with the recommendations:** no undertone mode, and Morph stays between Series A and B rather than a 0–4 knob through all five (both as the plan says). The backdrop puts each partial on a logarithmic spiral that turns once an octave, sized by its level.
  - **Decay 60 s means no decay at all** (from 59.5 s up), so a sustaining preset's high partials don't fade under Decay tilt; below that, T60 = Decay × ratio^(−Decay tilt).
  - **Shimmer's seeded detune is at least half of Shimmer** (random sign, size ½ to 1), so the spec's "L and R apart by more than 0.5 cent at 10 ct" holds for every seed.
  - **Seeded phases need a fade-in too:** 32 partials at random phases still start at a random value, so the note fades in over 64 samples; the start test checks that the attack steps no more than the steady sound.
  - **The partials run eight at a time per sample:** 16 voices of 32 partials went from about 12 % of a core to under 7 % (the spec's budget is 8 %).

## D88. Helix: no L/R ratios, Fan keeps counting, a vectorscope, the guard as one matrix
  - **The open questions, answered with the recommendations:** a strand plays the same frequency in L and R (no 2:1 or 3:2 ratios, as the plan says: the pitch stays clear and the guard keeps its job), and Fan's counter is never reset by silence (a phrase still plays the same every time from a reset). The backdrop is a vectorscope: one cycle of the newest note as (side, mid), so a spin draws an ellipse that opens and closes.
  - **The guard is one mid/side matrix on the sum**, `M' = M + Guard·S`, `S' = Width·S`, scaled by `1 / max(1, Guard + Width)`: the mono sum never falls below Guard of the note and never flips sign, with no per-strand cost. OUT is 0.6, so the scaled sum and its release stay under 0 dBFS with six strands.
  - **θ is kept in cycles and wrapped at 2** (a full turn of both ears); Swing integrates θ through the change of its sine, so moving Twist, Direction or Motion mid-note never clicks.
  - **Tests measure what the ear hears:** pitch at a tiny Twist (at 0.5 Hz the two ears are 0.25 Hz off the note), the mono dips by frames spaced a period apart, the guard over 10 ms frames, and Swing's phase over centred 20 ms frames.

## D89. Bloom: one amp per voice, the AGC on the amp's input, calibrated for the held string
  - **The open questions, answered with the recommendations:** each voice has its own amp and loop (no shared amp, as the plan says), and one Harmonic for the whole keyboard (no harmonic map). The backdrop draws one period of the output round a circle, so the bloom harmonic shows as that many petals and glows as the AGC lets feedback through.
  - **The calibration uses every phase in the loop:** the pickup comb's phase, the speaker's lag and the DC blocker's lead at H × f0 go into the trim, and their gains into the coupling, with the amp's describing-function gain at the bloom's target level. A unit test opens the loop, feeds a sine at H × f0 and finds the loop gain within 5 % of Feedback, in phase, at harmonics 1 to 3. A comb notch is not made up (its gain is floored at 0.05), so Position = 1/H can't bloom.
  - **The coupling is set for the held string, not the muted one:** after key-up the string's loss rises, and recalibrating against it held the loop gain at Feedback while the note was meant to stop.
  - **The AGC follows the amp's input,** at 0.7 × Bloom level, pulling the coupling down as (target / level)^6: with Drive up, the bloom pushes the amp into its curve and sounds thick, and it still settles within about 1 dB of the target at Feedback 2.
  - **Sway on a fixed harmonic turns the loop at most 0.15 of that harmonic's cycle** (3 % of a 10 m delay is half a cycle at 660 Hz, which dropped the bloom in and out); in Auto it keeps the full 3 %, where moving is meant to change the harmonic. The loop delay slews at most 0.1 sample per sample, so a Distance jump glides. The string's extra high loss is fixed (5e-5 dB/s per Hz²), which is what makes Auto favour the lower harmonics, as a real string does.
  - **Walk Up's LFO runs at 0.1 Hz** (the spec says 0.05), so the 8 s demo shows the bloom stepping.

## D90. Just: released notes leave the chord, no root memory, keys from `ctx.key`
  - **The open questions, answered with the recommendations:** a released note leaves the chord at once, even while its release still sounds (as the plan says); Root has no "last root" bonus; and Just assumes equal-tempered input whatever the part's scale table. The backdrop is a clock of the pitch classes with each held note pulled off its equal-tempered mark by its retune, four times over.
  - **Keys come from `ctx.key`** (the played, transposed key), not `round(ctx.note)`: a bend then moves the whole chord without changing its intervals, and a bend past half a semitone can't flip a note's interval class. Key reference reads it in `render`, so legato moves retune.
  - **A new note snaps to its target on its first render,** after the `begin_chunk` that already counts it, so a chord struck at once starts fully in tune rather than each note tuned to the notes started before it.
  - **Each slot records its own Reference and Ratios; the snapshot uses the lowest-numbered held slot's.** Nothing a voice writes in a chunk is read until the next `begin_chunk`, so render order can't matter (a unit test renders ascending and descending and compares). Chunks are at most 128 samples (D79).
  - **OUT is 0.6**, like Helix, so a released note's tail is under −80 dB 50 ms after the release ends.
  - **`cadence` plays 0.75 s a chord** (the spec says 1.2 s), so its two rounds fit a 10 s demo.

## D91. Cicada: Blackman clicks at exact times, the body's ring-up made up, Spread as a fraction
  - **The open questions, answered with the recommendations:** callers of different notes don't answer each other (no cross-voice state, as the plan says), and the body has one resonance. The backdrop shows each caller as an insect placed by its pan, ringed by its call.
  - **A click is a sampled Blackman pulse eight samples wide (at 48 kHz) at its exact fractional time,** not a 4-sample Hann split linearly across two samples: the linear split changes the click's spectrum with its fraction, which put spurs about 35 dB under the note, and a 4-sample pulse aliases. Sampling a continuous pulse is an exact fractional delay, and the Blackman's sidelobes keep everything that folds back more than 70 dB under the note (tested at note 108, Divide 2). The first click starts on the note's first sample and peaks at its centre, four samples in.
  - **The body is a unity-peak band-pass times its ring-up made up,** `Q (1 − e^(−π Divide / Q)) / (pulse area × ω)`: a click train Divide cycles apart builds the resonance to about the same level whatever Body, Divide and the note.
  - **Every time is absolute** (f64 samples since the note): each caller's grid, its jittered buckle, its phrase phase and the scraper's phase are read at the buckle's own time, so 1-, 7- and 32-sample calls give the same output. Jitter moves each buckle off the grid, never the grid itself. Clicks go into a ring per side ahead of time, so one straddles calls.
  - **Rise scales the swell's loudness too** (`(1 − Rise) + Rise × swell`), so Rise 0 and Rest 0 is the steady buzz the spec asks for; Rest is silent at any Rise.
  - **Stridulate's tooth rate is `1 − Sweep × 0.4 × cos(stroke)`**, so each stroke starts slow, peaks and slows; the test reads its spread around the mean over time (teeth per second), since a per-tooth average leans to the fast part of the stroke.
  - **Spread is stored as a fraction (0 to 0.2) and shown in %,** like every other % knob.

## D92. Corona: three voices on 16 knobs, a melodic pair with a fixed sub, slow drift, and a filter that sings over a loud drone
- **What:** Corona (`corona`), a drone machine in the spirit of the Elta Music Solar 42N.
- **The user's answers:**
  - **Name:** Corona.
  - **A melodic voice** beside Drone and Siren, standing in for the hardware's two VCOs.
  - **A filter per note,** not one shared after the mix (no new hook).
  - **A Wave knob** for the oscillators.
  - **The melodic sub** at a fixed −6 dB, to stay within 16 knobs.
- **The 16 macros, in stored order:** Voice, Wave, Tune 2, Tune 3, Tune 4, Tune 5, Drift, FM, Clock, Bend, Chop, Random, Cutoff, Resonance, Peak, Drive.
  - **Wave** is a Morph knob: triangle, saw, square, then a pulse narrowing to 10 %. The pulse width rides on it, so it needs no knob of its own.
  - **Shared knobs:** Melodic reuses Tune 2 (oscillator B), FM (B into A) and Drift. The siren's four knobs are idle in Drone and Melodic, and the drone's in Siren; a test checks that the idle knobs change nothing.
- **Voice is read at note start.** A note keeps its kind; changing Voice affects the next note. Melodic is mono (the pair and the sub are centred); Drone spreads its five oscillators a little in stereo.
- **Drift walks in legs of 2–8 s** (the shared sway in legs of 6–20 s), not the spec's 0.5–3 s. At 25 cents a leg, 0.5 s legs moved the pitch up to 150 cents a second: a vibrato, not a drift.
- **FM is exponential** (up to ±2 octaves at full, read from the modulator's last sample), so a frequency is never negative and the polyBLEP corrections stay valid. Its sidebands sit slightly off `A + B` because the mean pitch rises, so the test measures a band rather than a line.
- **The filter's band-pass state saturates at ±4,** and the damping falls to −0.09 at Resonance 1.
  - **Why:** at ±2 with −0.01, a full drone at the input used up the saturation, and the filter stopped singing (the strongest peak was a drone harmonic, at 392 Hz against a 1 kHz cutoff). Now it sings within 2 % of the cutoff over the drone, and still stays bounded.
  - **The bass needs no makeup:** a state-variable low-pass keeps its bass under resonance (the 62 Hz fundamental moves under 2 dB from Resonance 0 to 0.9).
- **The output** is ×0.42 into a ceiling (linear to 0.7, then a tanh knee to 1), as in D79, so a resonant, driven voice never reaches full scale. The siren's tone sits at 0.8 and the melodic mix is halved, so the three voices peak within 3 dB of each other: −8 to −11 dBFS, below the release test's −80 dB at release time plus 50 ms.
- **Cost:** 37 % of real time for 8 parts of 16 voices at the defaults, and 48 % at FM 1, Resonance 0.8 and Drive 1. That is over the spec's "8 voices under 3 % of a core" (about 4.6 %), but in the middle of the engines' table.
  - **What made it cheaper:** the filter's gain and damping (a `tan` and a `powf`) and the tunings' ratios are worked out once per call and ramped; drift's few cents use a cubic for `2^x`; Drive 0 skips the distortion.
- **Seeds** come from the engine's note count and the key, so a render is deterministic; every walk advances a sample at a time, so the call size changes nothing.
- **Pitch tests:**
  - **Drift** is tracked by the FFT peak of half-second windows. Zero crossings picked up the drifting oscillators two octaves up as extra crossings.
  - **Drift 0** holds within 0.5 cent: there are small phase-rounding beats against the oscillators two octaves up.


## D93. Ivory: a modal piano built in hidden milestones, owning its loudness
- **What:** Ivory (`ivory`), the most realistic acoustic piano Synthmorph can make, beside Hammer (which stays as the light piano and keeps its sound). Spec `docs/instruments/ivory.md`, plan `docs/plans/engine-ivory.md`.
- **The user's answers:**
  - **A new engine,** Ivory; Hammer stays.
  - **Continuous half-pedalling:** the part will carry the CC 64 depth (milestone 4).
  - **Note-off velocity:** added to the messages and `VoiceCtx` (milestone 4).
  - **Delivery:** each milestone is committed and pushed to `release-1.0`, with the engine hidden until the last.
  - **Velocity:** the engine owns its loudness.
  - **The soundboard** is modelled, in a shared stage after the voices (the `post` hook, milestone 3).
  - **Reference recordings:** the user supplies them later, for listening only; tests rely on published measurements.
- **Hidden while it is built:** `EngineKind::hidden()` (true for Ivory only) filters it out of the engine picker, the README's engine list and the demos' engine list. Ids are append-only, so the variant lands at once with its final id, and `no_alloc`, `far_notes` and every test see it from the first commit. It is a method on the kind rather than an `EngineInfo` field, so no other engine's info changes.
- **`Instrument::velocity_is_loudness()`,** true by default. Ivory says false: its loudness and brightness both come from the hammer's speed, so the part's velocity gain would count velocity twice. It lands in milestone 1 (the plan had it in milestone 4), since the voicing is calibrated against it. A test plays two velocities through the part and checks the ratio is the engine's own.
- **The strings are modal, not waveguides** (the first draft planned `dsp::string` with a 16-stage dispersion all-pass):
  - **Why:** every partial sits exactly at the stiff string's frequency (no all-pass fit, which misses the bass partials above 20), each has its own decay from Chaigne and Askenfelt's `b1 + b3 k²` law, the hammer reads the string at the strike point directly, and per-partial coupling of the unisons (milestone 2) is one line. `dsp::string` and its six users don't change.
  - **Cost:** up to 96 modes per string (below 12 kHz and 0.42 × the rate), a complex multiply each. Fewer up the keyboard. The mode loop sums into 8 lanes so it vectorises (1.8× faster than a plain sum): 16 voices of one string, keys 36–81, take about 11 % of one core. Eight parts of 16 voices were 107 % of real time before that; the budget is met in milestone 6, with three strings a key.
- **The hammer is coupled implicitly.** The first, explicit version (string read before the force) blew up on stiff treble felt at speed: several contacts, peaks up to +38 dBFS. Now each sample predicts where the strike point and the hammer would be at the sample's end with no force, and Newton solves `F = K (ahead − c F)ᵖ`, where `c` is the string's one-sample give (`Σ φ gain sin`, recomputed with the rotations) plus the hammer's `dt²/m`. Every key gets one clean blow at every velocity, and its contact shortens as the speed rises (C4: 2.2 ms at velocity 0.2, 1.8 ms at 1).
- **The treble double contact** in the spec's tests is dropped for one string: it does not occur, and faking it would break "don't fake what should emerge". It is checked again with the coupled unisons.
- **Brightness is measured on partial 16, not the centroid.** The fundamental dominates the centroid, which barely moves; partial 16 against the fundamental rises about 24 dB from velocity 0.2 to 1, from the felt's nonlinearity alone.
- **Dynamics** sets the slowest hammer, 1.5 m/s down to 0.2 m/s (the fastest is 6 m/s): peaks span 11 dB at Dynamics 0, 17 dB at the default and 30 dB at 1 (the spec's 35 dB would need hammers slower than any player's).
- **The stretch** is an aural tuner's: each octave from A3 up matches lower partial 4 with upper partial 2, and below A3 partial 6 with partial 3. Each octave's widening is spread evenly over its twelve keys, out from A4, so the curve is smooth (chaining whole octaves left 3.7-cent steps at every A). Concert: −15 cents at A0, +22 at C8.
- **Voicing:** a per-key gain table (`concert::VOICE`), measured so that velocity 1 peaks near −6 dBFS along the keyboard. A voicer does the same to a real piano's hammers.
- **Milestone 2, the unisons:** a key has 1 string below key 29, 2 below 48 and 3 above, on every model. The coupling is resistive only: after each sample the bridge takes `1 − exp(−S σb dt)` of the strings' mean, mode by mode, with σb 60 % of the fundamental's loss, the same for every partial (the flat b1 part). In-tune strings move as one and fall at `σ + (S − 1) σb`; mistuned, their difference escapes the bridge and rings on. The reactive part of the bridge (which pulls the strings' frequencies together) is left out: the resistive part alone gives the double decay and the aftersound, and it can't go unstable.
  - **The table's T60 is for one string.** A test in tune checks `T60 / (1 + 0.6 (S − 1))`; the Sustain test runs on a one-string key.
  - **Tuning tests read Unison 0:** at Unison 1 and 2 the beating strings move the FFT peak by up to 4 cents, though their mean is on the note (`unison_cents` keeps it there, unit-tested).
  - **The soft pedal** (`VoiceCtx::soft`) makes the hammer miss one string of two or three, and its felt 30 % softer.
  - **Partial 12 falls 1.5× faster than the fundamental** at key 45, not 2×: the bridge takes the same share from every partial.
  - **Voicing** steps at keys 29 and 48 where the strings per key change; the table has points on both sides.
- **b3 in the bass** is raised from the first draft's values to between 9e-4 and 5.5e-4, so a bass note's partial 12 dies at least twice as fast as its fundamental; the draft's values left the bass partials ringing as long as the note.

## D94. The shared stage after the voices: `post`, for Ivory's soundboard
- **What:** three `Instrument` hooks with defaults that change nothing: `has_post()` (false), `post(macros, l, r)` (does nothing) and `post_ringing()` (false). Ivory is the only engine that uses them, for its soundboard, mics and lid (`engines/ivory_body.rs`), as the user asked: "modelled, in a shared stage".
- **Why a shared stage:** a soundboard is linear and shared by every string, so running it once on the voices' sum is the same as once per voice, at a fraction of the cost.
- **Where it runs:** `Part::render_chunk` sums the voices of the shared-stage engine into their own bus (after the amp envelope and the voice gain), calls `post` on it, and adds the result to the part's bus before Level and Pan.
  - **Which engine:** the part's engine if it has a stage; else the first sounding voice's kind that has one; else the last one while it still rings. Voices of other kinds (an engine switch in progress) stay on the plain bus, so a switch never runs one engine's body on another's voices.
  - **The tail:** while `post_ringing` says yes, the part keeps calling `post` on silence after the last voice ends; then it stops, and the output is exactly zero again. A part with no voices and no ringing stage does no work, as before.
  - **`macros`** are the part's settings, unmodulated: the matrix modulates voices, and the body is not a voice.
- **Ivory's body choices:**
  - **Voices write the bridge force by zone:** left is the bass bridge (keys up to 28), right the treble (from key 88), shared linearly between. The raw engine's output, before the body, is that force; tests on the strings read both channels summed.
  - **About 45 plate modes on the concert grand,** not the spec's 200: a plate's mode density is fixed by its size and first mode (Weyl), and a board whose first mode is at 48 Hz has a mode every 30 Hz up to 1.5 kHz, as measured boards do. The upright has about 31.
  - **The board rings once per bridge.** A mode heard at one point varies with frequency, so a single board made some notes louder on the wrong side. Ringing it once for what each bridge put in lets each mic channel hear more of its own side's bridge, by the same weights as its direct mix. The FDN takes each bridge into the lines on its side for the same reason.
  - **Mic stereo** is tested as an average over four bass and four treble keys: Player and Close hear the bass left and the treble right by more than 3 dB, Audience the other way round by more than 1 dB. A single key in the top octave can sit near the middle.
  - **Cost:** the body adds about 1.5 % of one core per part (16 voices: about 16 %).

## D95. Pedal depth and release speed in the messages; an engine can own the pedal (Ivory's dampers and sympathetic strings)
- **What:** the user asked for continuous half-pedalling and note-off velocity.
  - **`Msg::NoteOff` carries `velocity`** (the release speed, 0..1) and **`Msg::Sustain` carries `depth`** (0..1). `Msg::note_off(channel, note)` (velocity 0.5) and `Msg::sustain(channel, on)` build the plain cases; the demo phrases, the on-screen keys and the tests use them.
  - **Sources:** the plugin passes the host's note-off velocity and CC 64's value; the live app reads the MIDI note-off's velocity byte and CC 64 / 127 (a note-on at velocity 0 has no release speed: 0.5).
  - **Every other engine sees a switch:** the part's pedal is down from depth 0.5, as before (CC 64 ≥ 64), and any depth past half holds the same (a test on the Sine).
- **Three hooks, defaults unchanged:** `owns_pedal()` (false), `pedal(depth)` and `key_up(voice, velocity)` (which calls `release`).
  - **For an engine that owns the pedal,** the part calls `key_up` at every key-up, pedal or not, and never gates the amp envelope: the voice ends when the engine says `finished`. So the part's Release does nothing on Ivory; its dampers do that job (the Damper macro). Pedal messages go to `pedal` on the part's engine and on every kind still sounding, and the part repeats the depth before each note starts, so a new engine never misses it.
  - **Why hooks, not `VoiceCtx` fields:** the depth is the part's, not a voice's, and Ivory's shared stage needs it too; and `VoiceCtx` is built in 51 places across the tests.
- **Ivory's dampers:** a released key below 89 gets its damper down by `1 − lift(depth)`, where `lift` rises smoothly between a quarter and three quarters of the pedal's travel, so half-pedalling damps part way. A damper stops a string in `(0.02 + 0.5 (1 − Damper)) × (1 + 1.5 × bass)` s (heavy bass strings take longer), and lands over 20 ms (fast release) to 80 ms (slow), longer in the bass. Lifting is immediate.
- **Held keys keep their voice:** `finished` is only true after the key is up, so a held key's strings stay open however quiet they get (trimmed to almost no work). `begin_chunk` lets go of the key of any slot the part dropped without a key-up (stolen, all notes off).
- **A silent press:** a velocity under 0.02 never throws the hammer (the escapement lets it fall back): the key is held, its damper up, and its strings ring only in sympathy.
- **The sympathetic strings** run in `post`, before the body: every key's first 8 partials (stretched and inharmonic like its strings, tuned to the model and Stretch), driven by the voices' bridge force, their own force added back by zone.
  - **Open** while the key is held, the pedal lifts its damper (by `lift`), or it has none (89 and up); closed keys die at 140/s more. **A key whose voice is audible is left out:** that voice is its strings.
  - **One way:** they hear the voices, not each other, and don't drive the voices, so the bank can't feed back.
  - **Coupling** `1.0 × Resonance`: at the default, a silently held C3 answers a struck C4 about 25 dB under it, and the pedal adds about 1 dB of halo to a held C4 (1.9 dB at Resonance 1).
  - **Cost:** a key runs while it rings or is driven and open; silent and undriven, it stops. The undamped top keys wake with every note.
- **Re-strike:** a key struck while its strings still ring hands the newest voice's string state to the new voice (or keeps it, when the part reuses the slot), and silences any other voice on that key: one set of strings per key. A test checks there is no click and that the level is that of one string set, already moving.
- **Left for milestone 5:** the damper's buzz as it lands and the treble duplex resonators (with Mechanics and Knock).

## D96. Ivory's Knock, Mechanics and Character: what was built, and what was left out
- **Knock (longitudinal waves):** a string's tension rises with the square of its motion, and that pull runs along the string at its longitudinal speed. Ivory squares each voice's bridge force, high-passes it twice (about 500 Hz, so the slow swell of the square stays out), and rings it through one longitudinal resonance per key (`speed / 2L`, 3500 m/s below key 48 and 5100 above, T60 50 ms), at `60 × Knock`.
  - **Not 2–4 resonators driven at taps,** as the plan said: one short ring per key passes the phantom partials (sums of transverse partials) near it, and that is what is heard; more resonators cost per voice for a sound under the note.
  - **The blow itself is kept out:** the felt's squeezing, squared, is far louder than any knock, so the pull fades in over 5 ms once the hammer has left the strings, under a soft ceiling (about −30 dBFS).
  - **Measured:** Knock adds about 70 dB at 2 f8 of key 33 (nothing is there without it), and that phantom grows about 2 dB per dB of the fundamental across velocities, as a square should. A test asserts more than 1.7.
- **Mechanics:** noises queued by the events and played in `post`, through the sympathetic strings and the body, as part of the bridge force.
  - **The keybed:** each note kicks a 110 Hz resonance (35 ms) by velocity, on its side of the bridge. At Mechanics 1 it is about 19 dB under a soft note (velocity 0.2) in the first 40 ms, and lower against loud notes, which grow faster than the knock.
  - **The damper's felt:** at a key-up below 89 with the pedal down less than half, a burst of noise band-passed at 2.5 kHz and dying in 40 ms, louder for a fast release. It is about 16 dB under the dying note.
  - **The pedal:** a 60 Hz thump (80 ms) by how far the dampers move (softer as they fall), and a quarter-second rush of noise as they lift every string at once. About −48 dBFS at Mechanics 1, heard with no note playing. At Mechanics 0 the pedal alone is exact silence.
  - **The damper's buzz** as it lands is the felt noise; nothing else was built for it.
- **Character:** each key has a seeded tuning (±3 cents), level (±1.5 dB), strike point (±6 %) and hardness (±0.15 of Hammer), scaled by Character. At 0, keys 57–69 sit on the stretch curve within 0.01 cent; at 1, several stray by 1 to 3 cents. The tuning tests set Character 0.
- **Not built: the treble duplex.** The undamped top strings (89 and up) already ring with every note, by the same Resonance, and a duplex scale would add little that is heard over them. The Resonance blurb still says "open strings and the duplex", which the undamped strings answer.

## D97. Ivory ships: the sympathetic bank vectorised, six presets, the `nocturne` phrase and its skin
- **CPU:** with the pedal down every key's 8 sympathetic partials ring, and the bank cost about 770 µs a block on its own, more than 32 voices of strings. Each key's partials now run as fixed-size lanes held in registers for the chunk, with each partial's input weight worked out when its damper moves (not a `hypot` per sample). The bank fell to about 170 µs and 32 keys under the pedal to 15 % of one core, inside the plan's 20 % (a perf test checks it). The other fallbacks in the plan (fewer bass modes, 16-sample pieces) were not needed.
- **A bug the renders found:** the sympathetic partials were driven by `1 − r`, their total loss, so a damped key took in about 300 times more of the bridge force than an open one. Each time the pedal came up for a moment, every string charged up, then rang on as a noise-like cloud once the pedal went down again (the `pedal` phrase from its first change). The input weight is now the open string's own loss: a damper stops a string sooner but doesn't make it listen harder. A test changes the pedal mid-phrase and checks the open strings add under 1 dB after it (3.1 dB before the fix). The halo and silent-key tests pass unchanged. `reset` now clears the bank too.
- **Presets:** Concert Stage, Recital Hall, Studio Close, Parlour Grand, Home Upright and Felt Night. Ivory owns its loudness and its note ends, so the presets set no velocity routing and no Release, only Voices 32 and a little Reverb.
  - **Renamed from the spec:** "Concert D" names a maker's model, so it is Concert Stage; "Parlour" is Parlour Grand, to say what it is.
- **`nocturne`:** a C major chord pressed silently (velocity 0.01) and held for 7 s, staccato treble notes over it (they wake the chord's strings by sympathy), then a soft A1 under half a pedal (depth 0.45), a few notes, and the pedal let up through 0.3 to 0. The half pedal is 0.45, not 0.5: Ivory's dampers still lift about a third of the way, and the engines that hear the pedal as a switch see it up. At 0.5 they held every note, and Rock Organ, which plays the silent chord at full level, clipped. The phrase format already carries any pedal depth, so no CC 64 values were needed.
- **Skin:** gloss lacquer (a near-black gradient), caps alternating ivory and ebony in the pattern of the keys, a thin gold line and the hammer felt's red on the arcs and pointers. Hammer keeps its own black-and-gold skin; the alternating caps tell them apart.
- **Ivory and Hammer:** both stay. Ivory is the realistic one at about five times the cost a voice; Hammer is the light one for big layers.

## D98. Walnut: a nonlinear ladder beside the linear one, 2× with ADAA, and what Age touches
- **The user's answers:** Age gets its own knob (Osc 1's level is implied by Drive, the noise is Wave 3's 7th choice, the release equals F.Decay); 8 voice cards; the part's ADSR is the loudness contour (the presets set Release near F.Decay); renders are enough as references (no recordings of the original). Audio-rate Osc 3 → filter and supply sag are left out, as the spec recommends.
- **Cards:** each note takes the next of 8 cards in turn (`next`), independent of the part's slot, so a repeated note moves across cards and a 9-note chord shares one. A card's tolerances are seeded once; its phases are free-running and never reset by a note.
- **`NonlinearLadder` lives beside `Ladder` in `dsp/ladder.rs`.** Analog, Scan and the rest keep the linear one: their sound doesn't change. The nonlinear one is a ZDF with each stage's `tanh` replaced by its secant through the last state (`tanh_ratio`), which solves in one pass with no Newton loop, stays exactly the linear ladder at small signals, slews near the cutoff and sings past feedback 4. The ladder's own transfer doesn't compress at DC (by design); the compression a player hears is the input pair's `tanh`, which Drive pushes.
- **Antialiasing:** everything after the oscillators runs at 2× (`Halfband`); the oscillators are band-limited by the table corrector (`dsp::bandlimit`), the input pair's `tanh` uses first-order ADAA (`log_cosh`), and the VCA's soft bend is inside the oversampled loop (at the base rate it aliased). The clean saw at note 107 keeps aliases under −70 dB as the spec asks. Driven hard (Drive 1, Emphasis 0.9, cutoff 6 kHz) the tests ask −50 dB at note 71 and −40 dB at note 95, not the spec's −60 dB: 4× would double a cost that is already the highest of the subtractive engines.
- **CPU:** about 25 % of one core for 32 voices at Drive 1 and Emphasis 0.8 (the spec hoped for 12 %; Analog is 7.5 %). No single hotspot: three oscillators with correctors, drift, the ADAA pair, four `tanh` stages and the halfband per voice at 96 kHz. The perf test's budget is 30 %; a minimoog part is usually mono or a few voices.
- **Numbers that moved from the spec:**
  - **AC coupling 1 Hz per oscillator** (scaled by Age / 0.5), not 8 Hz: 8 Hz would droop a 40 Hz square by about 47 %, far past the spec's own 3–15 %. The coupling states start at their steady state for the note's first value, so a note starts with no DC step.
  - **Tracking 1.3 cents an octave** at Age 0.5, drift 2.5 cents and a fixed offset of 1.5 cents: with the spec's tracking the card spread came from tracking alone at the ends of the keyboard.
  - **The contour's attack charges toward 1.25 and stops at 1**, which lands 63 % at 30–45 % of the attack time, as the spec asks.
- **DC and the subsonic wander:** a 0.5 Hz output coupling capacitor (off at Age 0) takes away the input pair's steady DC; a held note's mean stays under 3 % of its RMS (a test). Driven, two detuned oscillators also make odd-order products at whole multiples of their beat, down to a few hertz (Singing Lead has about −27 dB of it). That is the real circuit, inaudible, and no high-pass can remove it without drooping a low square past the spec, so it stays.
- **Skin:** a walnut case (wood cheeks and grain around a warm black panel), aluminium caps on black skirts, cream labels and amber arcs, with a cream line under the title. Analog keeps its black panel with orange arcs.
- **Presets:** Walnut Bass, Thumb Funk, Singing Lead, Brass Section, Breathing Poly (the spec's "Velvet Poly", renamed so it isn't read as the Velvet engine) and Overdriven Organ.

## D99. The manual brought up to every engine; more of it generated
- **When:** after Walnut, the last engine of the plan (D53's final step). The manual covers all 53 engines, 277 presets and 88 parameters in 163 pages.
- **Each engine** has an intro page (what it is, its Engine card in its skin, how to play it, a tip) and a knob page, in the picker's order. The 39 new intro pages were drafted from the README, the specs, the D-entries and the presets, then read against the code.
- **Generated now, so they can't drift:** an engine index after chapter 3's opening (every engine's blurb and page, through `data-anchor="engine-ID"`, always an even number of pages so the engine spreads keep their sides), the CPU table in the appendix (each engine's default row of the README's Performance table; a missing row stops the build), and the engine and preset counts (`<span data-engines>`, `<span data-presets>`).
- **Octave names follow the app:** key 60 is C4 (`specs::note_name`). Kit's page named key 36 C1 and is now C2; Hammer's Damper tooltip said "above E7" for key 88, which is E6.
- **The parameter list** runs 23 rows on its first page and 24 after: the tips grew and the 26th row met the page number.
- **New engines** go back on the manual backlog in `docs/instruments/README.md`, and the manual is brought up to date after a batch, as D53 set out.

## D100. Showcase videos: a piece per preset, recorded in lockstep
- **What:** one video per engine (53), each playing every one of the engine's presets alone, plus one video of 20 multi-part songs. The user chose one video per engine because a YouTube description holds 5000 characters, and one video of all 542 presets would not fit its chapters. They also chose to play each preset alone, with no backing track.
- **Lengths:** a preset gets 15 s, with its music ending by 13.5 s so the tail fits. A song gets 30 s, ending between 26 and 29 s. YouTube wants chapters of at least 10 s, at least 3 of them, and the first at 0:00. Every engine has at least 9 presets.
- **Music as data:** `crates/plugin/src/showcase/`. A preset's row gives its role (what it is good for), which of the role's pieces it plays, and a transpose.
  - **Shared and own pieces:** pieces 0 to 2 are shared generators in `mod.rs`; 3 and up are written per group of engines (`table/gN.rs`, `extra`). That way seven people, or agents, could write the groups apart.
  - **Songs:** they are built from part presets (`factory_parts`), one part per channel, each with a level offset.
  - **Tests:** every factory preset has exactly one row, every piece ends in time, and every song's parts exist and play.
- **Lockstep recording:**
  - **How a frame is made:** `synthmorph_live --record` runs a fresh `Engine` on the UI thread. Each frame advances it by exactly one video frame of audio (1600 samples at 48 kHz and 30 fps), draws the UI, and asks for a screenshot. The screenshot goes to ffmpeg as raw RGBA the next frame.
  - **Why not record live:** a real-time capture drops or repeats frames whenever drawing is slow. Lockstep is exact, and here it runs about 3 times faster than real time.
  - **Sync:** a frame shows the audio up to its end, so the first frame is written twice to put the picture in step with the sound.
  - **Real-time safety:** the real-time path is untouched. Nothing plays live while recording, so running the engine on the UI thread is fine.
- **Sound:** each piece's audio is brought to −1 dBFS peak, with a quiet piece raised by at most 18 dB. The gain applies to the soundtrack only; the spectrogram shows the preset's own level. Changing Master instead would have marked every preset as modified in the header.
- **Output:** 2560×1440 H.264 (VideoToolbox, or libx264 when it isn't there) with AAC audio at 320 kbps, kept outside the repo (`~/Movies/Synthmorph Showcase`). Beside each MP4 is a `.txt` with the title, the description and the chapter lines; the chapters are also embedded in the MP4.


## D101. Randomize: three dice, playable ranges, the setup left alone

Three buttons: a dice on the Engine card (the macros), a dice on the Voice card (envelope, mode, glide, velocity curve) and **Randomize** in the header (every part that is on: a random engine, macros, voice, modulation and sends, plus the master effects). The code is `ui/random.rs`, with its own small generator (SplitMix64, seeded from the clock) so there is no new dependency and the tests use fixed seeds.

- **Playable ranges, not the knobs' full travel.** Times are drawn geometrically within a few seconds, glide is usually off, LFO sync lands between 1 bar and 1/16, and the matrix fills at most four routes, only to macros the engine has, at ±50 %. A full-range draw mostly gives 15-second attacks and silent parts.
- **Macros take the whole range.** Their meanings differ per engine, so there is no better guess than uniform.
- **The setup is not sound.** Channel, level, pan, key and velocity ranges, on, mute, solo, bend and MPE, polyphony, transpose, and Master, Tune and Tempo never change: a dice must not move a split or silence a part. Parts that are off stay as they are.
- Each value is its own host gesture, so a DAW records it and undo in the host works per parameter; the preset bar shows the sound as modified.
