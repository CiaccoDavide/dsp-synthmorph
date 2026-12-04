# Synthmorph blueprint

This is the architecture as built, plus the shape it is meant to grow into. If code and this file disagree, fix one of them in the same change.

## Product

- **What it is:** one instrument plugin (CLAP and VST3, plus a standalone app) that holds **8 parts**. Each part listens to a MIDI channel (or all of them) and plays its own **engine** (instrument). The parts are mixed to one stereo output.
- **Uses:** layering, keyboard splits and multitimbral sequencing all come from this design.
- **The UI's centre** is the spectrogram of the output, in Spectromorph's darkroom look.

## Crates

```
synth-core   DSP only. Synth (the rack) -> Part x 8 -> Allocator + Envelopes + EngineBank -> Instrument engines
plugin       specs (param table) · engine (audio wrapper) · presets · demo phrases · ui/ · nih-plug glue
live         cpal output, midir input, computer keyboard, demo mode + screenshots
demos        offline renderer: preset x phrase -> mp3 + spectrogram png, gallery page
xtask        nih_plug_xtask (bundling)
```

`nih-plug` is pinned to rev `de421011f41a6d10fc8c7a6084e4f4dee0143683`, the same as Spectromorph, and `Cargo.lock` started from Spectromorph's.

## Signal and data flow

```
host MIDI / CLAP events ─┐
midir (live) ─────────────┼─> Vec<Event> (sample-accurate, preallocated)
on-screen keys / panic ──> rtrb ring<Msg> ─┘
                                            │
params (FloatParam / atomics) ─> specs::settings() ─> Settings (plain struct, no heap)
                                            │
                     Engine::process(events, l, r, &Settings)
                                            │
                     Synth::process: split the block at event times
                       └─ Part::handle(msg)  · Part::render (adds into l, r)
                            ├─ Allocator: which slot plays which note (steal, sustain)
                            ├─ Envelope (amp ADSR, kill fade) per slot
                            ├─ EngineBank.get(kind).render(voice, ctx) per slot
                            └─ level / pan smoothers, equal-power pan
                                            │
                     Analyzer: FFT 2048 every 10 ms -> Column (160 log rows) -> rtrb -> UI
                     Meters: active voices and peak per part (atomics) -> UI
```

## synth-core

- **`event.rs`:**
  - `Msg` is one of `NoteOn`, `NoteOff`, `Sustain`, `PitchBend` or `AllNotesOff`. Channels run 0..=15.
  - `Event { time, msg }` carries a sample offset in the block.
  - New messages (mod wheel, aftertouch, CLAP note expressions) go here.
- **`voice.rs`:**
  - `Allocator` holds `SLOTS = MAX_VOICES (32) + STEAL_RESERVE (8)` slots per part.
  - **Stealing order:**
    1. the same key on the same channel (a retrigger);
    2. otherwise, the oldest released note;
    3. otherwise, the oldest held note.
    The stolen slot gets a 3 ms kill fade while the new note starts in a reserve slot, so stealing never clicks.
  - The sustain pedal holds released notes.
- **`envelope.rs`:** a linear-attack ADSR whose decay and release are exponential, reaching −60 dB in the set time. A `Kill` stage fades out in 3 ms.
- **`smoother.rs`:** a linear ramp. Level, pan and master glide over 10 ms. Every new continuous param that the audio reads per sample must be smoothed.
- **`engine.rs`:** the engine API.
  ```rust
  pub trait Instrument: Send {
      fn info(&self) -> &'static EngineInfo;               // id, name, blurb, macros
      fn reset(&mut self, sample_rate: f32, max_block: usize); // may allocate: size per-voice state with SLOTS
      fn start(&mut self, voice: usize, ctx: &VoiceCtx);   // audio thread
      fn release(&mut self, _voice: usize) {}              // audio thread
      fn render(&mut self, voice: usize, ctx: &VoiceCtx, l: &mut [f32], r: &mut [f32]); // write, not add
  }
  ```
  - `VoiceCtx` gives the note (fractional, with bend applied), the velocity, the part's 16 normalized macros and the sample rate.
  - **The part owns the amp envelope, velocity, level, pan and bend.** An engine only makes the raw voice signal.
  - Each engine declares up to 16 `MacroSpec`s: id, name, (min, max, default), unit, and scale (Linear, Log, Int or Choice). `map` and `unmap` convert between normalized and real values.
- **`engines/`:**
  - `EngineKind` is an append-only enum. `EngineBank` holds **one preallocated instance of every engine per part**, so switching engine is an index change that never allocates.
  - Each voice remembers the engine it started on, so switching engine never cuts a ringing note.
  - `sine.rs` is the placeholder engine.
- **`part.rs`:** `PartParams` holds on, channel (0 = omni), engine, voices, level, pan, amp ADSR, bend range and macros. `Part` ties together the allocator, envelopes, bank and smoothers.
- **`synth.rs`:**
  - `Settings` holds master plus `[PartParams; 8]`.
  - `Synth::process` overwrites the outputs. It splits the block at every event time, so a note-on at offset 100 starts at sample 100.

## plugin

- **`specs.rs`: the parameter table.**
  - **Order:** the global block first (`master`), then for each part `PP_COUNT` fixed params followed by 16 macros. `COUNT = 1 + 8 × 27 = 217`.
  - **Ids:** `master`, `p{1..8}_{on,channel,engine,voices,level,pan,attack,decay,sustain,release,bend}` and `p{1..8}_m{1..16}`.
  - `index(P)` is an O(1) `const fn`. `specs::settings(|i| plain_value)` builds `Settings` the same way for the plugin, the live app and presets.
  - **Adding a fixed part param:**
    1. Raise `PP_COUNT`, which renumbers every later index. That is fine, because hosts store ids, not indices.
    2. Append the id to `ids.txt` for every part.
- **`engine.rs`:** `Engine` wraps `Synth` for both hosts. It gathers host events and UI notes, runs the analyzer (`Column`, `ROWS = 160`, 30 Hz–18 kHz) and updates the `Meters`.
- **`presets.rs`:**
  - JSON holds `params` (non-macro values by id) and `macros` (per part, keyed by **engine-local macro ids**, in engine units). That way presets survive engines gaining macros.
  - Built-in factory presets live here. User presets go to `~/Library/Application Support/Synthmorph/Presets`.
- **`demo.rs`:** the MIDI phrases (`chords`, `bass`, `lead`, `arp`) used by demo mode and `render_demos`.
- **`ui/`:** these files are shared by the plugin editor and the live app, through the `ParamAccess` trait (norm, set, meters, send note).
  - `theme.rs` and `knob.rs` come from Spectromorph. `theme::PART_COLORS` gives one accent per part.
  - `layout.rs`:
    - **header:** wordmark, preset bar, Panic;
    - **centre:** the Spectrogram card and the Parts card;
    - **bottom:** the selected part's Engine (chips plus macro knobs), Voice, Part and Master cards;
    - the keyboard below the cards.
  - `parts.rs`: one row per part, with the power dot, engine, channel, peak meter and voice count. Click a row to select the part.
  - `keyboard.rs`: on-screen keys, plus the computer keys A W S E D F T G Y H U J K, with Z/X to change octave.
  - `view.rs`: the spectrogram with Magma, Aurora and Ember palettes.
- **`lib.rs` / `editor.rs`:** the nih-plug glue.
  - One `FloatParam` per spec row. MIDI is `MidiCCs`. Pitch bend, CC 64 (sustain) and CC 120/123 (all notes off) are mapped.
  - UI state persists with the project: the preset name, the palette and the selected part.
  - The editor talks to the params as **plain values**, because the spec table's normalization is not nih-plug's for log ranges.

## Live app and demos

- **`synthmorph_live`:**
  - Has an output device picker, MIDI from every port (`--midi NAME` to filter) and the last session restored.
  - `--demo PHRASE` plays a phrase through an engine at real-time pace with no audio device. With `--screenshot PNG --after S [--card TITLE] [--part N]`, it saves the window (or one card) and exits.
- **`render_demos`:**
  - Its `SAMPLES` list covers every factory preset, and `check_coverage` asserts that.
  - `--gallery` renders every preset × every phrase and writes `docs/SAMPLES.md`.

## Invariants (tested)

| Invariant | Test |
|---|---|
| A note sounds at its pitch (±1 cent), starts on its exact sample, releases to silence | `synth-core/tests/voices.rs` |
| Polyphony cap holds; stealing never clicks; sustain holds; channels filter; panic silences | `voices.rs` |
| The audio thread never allocates, for every engine and extreme values | `synth-core/tests/no_alloc.rs` (debug) |
| Param table complete, ids unique and append-only, norm round-trips | `plugin/src/specs.rs` |
| Presets round-trip and tolerate unknown/missing keys | `plugin/src/presets.rs` |
| Every param has exactly one home on screen; cards fit 1200×760; keyboard below cards | `plugin/src/ui/layout.rs` |
| Every factory preset has a demo sample | `demos` (`check_coverage`) |

## Where it grows (see docs/plans)

1. **The voice layer:** mono, legato and glide; mod wheel and aftertouch; MPE and CLAP note expressions; tuning.
2. **The rack:** key and velocity ranges (splits and layers), mute and solo, part copy and paste, part presets.
3. **The UI:** part colours on the spectrogram, a multi/part preset bar and hotkeys.
4. **Modulation:** 2 envelopes, 2 LFOs and an 8-slot matrix per part.
5. **The reference "Analog" engine:** proves the engine API end to end.
6. **Master FX:** chorus, delay, reverb, and sends per part.
7. **Ship:** presets, gallery, manual, icon and validation.

The user's instruments come after that, one spec at a time (`docs/instruments/`).
