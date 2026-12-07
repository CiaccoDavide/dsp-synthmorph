# Instruments

Each Synthmorph instrument is an **engine**: a module in `crates/synth-core/src/engines/` that implements `Instrument` and names up to 16 macro controls. The engine API and its rules are in `docs/BLUEPRINT.md`. The reasons behind them are in `docs/DECISIONS.md` (D3–D6).

## How to add one

1. Copy `TEMPLATE.md` to `<name>.md` here (for example `fm.md`, `piano.md`, `drums.md`) and fill it in. Be as specific as you can about the sound and the controls. "Unknown" is a fine answer: the agent will ask.
2. Start a Claude Code session in the repo and paste `docs/prompts/new-instrument.md`, with the spec path filled in.
3. The agent builds the engine, its tests, 4–6 presets with demo samples and a screenshot, then reports back.

## The engines

| Engine | Id | Kind | Spec | Plan | Status |
|---|---|---|---|---|---|
| Sine | `sine` | placeholder | (none) | (none) | in the skeleton |
| Analog | `analog` | reference | (in the plan) | `docs/plans/phase-5-analog-engine.md` | done (phase 5), `engines/analog.rs` |
| Opal | `fm` | classic: four-operator FM | `fm.md` | `docs/plans/engine-fm.md` | done, `engines/fm.rs` |
| Squelch | `acid` | classic: acid bassline | `acid.md` | `docs/plans/engine-acid.md` | done, `engines/acid.rs` |
| Drawbar | `organ` | classic: tonewheel organ | `organ.md` | `docs/plans/engine-organ.md` | done, `engines/organ.rs` |
| Tine | `epiano` | classic: electric piano | `epiano.md` | `docs/plans/engine-epiano.md` | done, `engines/epiano.rs` |
| Strand | `pluck` | classic: plucked string | `pluck.md` | `docs/plans/engine-pluck.md` | done, `engines/pluck.rs` |
| Kit | `drums` | classic: analog drum machine | `drums.md` | `docs/plans/engine-drums.md` | done, `engines/drums.rs` |
| Prism | `prism` | new: additive with a moving comb | `prism.md` | `docs/plans/engine-prism.md` | done, `engines/prism.rs` |
| Glyph | `glyph` | new: draws pictures on the spectrogram | `glyph.md` | `docs/plans/engine-glyph.md` | done, `engines/glyph.rs` |
| Swarm | `swarm` | new: flocking oscillators | `swarm.md` | `docs/plans/engine-swarm.md` | done, `engines/swarm.rs` |
| Hollow | `hollow` | new: modal objects that morph material | `hollow.md` | `docs/plans/engine-hollow.md` | done, `engines/hollow.rs` |
| Orbit | `orbit` | new: a chaotic attractor locked to the note | `orbit.md` | `docs/plans/engine-orbit.md` | done, `engines/orbit.rs` |
| Chorale | `chorale` | new: a formant voice that sings words | `chorale.md` | `docs/plans/engine-chorale.md` | done, `engines/chorale.rs` |
| Velvet | `strings` | classic: string machine | `strings.md` | `docs/plans/engine-strings.md` | done, `engines/strings.rs` |
| Scan | `wavetable` | classic: wavetable scanning | `wavetable.md` | `docs/plans/engine-wavetable.md` | done, `engines/wavetable.rs` |
| Kink | `pd` | classic: phase distortion | `pd.md` | `docs/plans/engine-pd.md` | done, `engines/pd.rs` |
| Compass | `vector` | classic: vector synthesis | `vector.md` | `docs/plans/engine-vector.md` | done, `engines/vector.rs` |
| Hammer | `piano` | classic: acoustic piano model | `piano.md` | `docs/plans/engine-piano.md` | done, `engines/piano.rs` |
| Snap | `clav` | classic: clavinet | `clav.md` | `docs/plans/engine-clav.md` | done, `engines/clav.rs` |
| Quill | `harpsi` | classic: harpsichord | `harpsi.md` | `docs/plans/engine-harpsi.md` | done, `engines/harpsi.rs` |
| Vibe | `vibes` | classic: vibraphone and glockenspiel | `vibes.md` | `docs/plans/engine-vibes.md` | done, `engines/vibes.rs` |
| Breath | `wind` | classic: waveguide flute and clarinet | `wind.md` | `docs/plans/engine-wind.md` | done, `engines/wind.rs` |
| Bow | `bowed` | classic: bowed string waveguide | `bowed.md` | `docs/plans/engine-bowed.md` | done, `engines/bowed.rs` |
| Fold | `west` | classic: west-coast complex oscillator | `west.md` | `docs/plans/engine-west.md` | done, `engines/west.rs` |
| Rip | `sync` | classic: hard-sync lead | `sync.md` | `docs/plans/engine-sync.md` | done, `engines/sync.rs` |
| Grain | `granular` | classic: granular | `granular.md` | `docs/plans/engine-granular.md` | done, `engines/granular.rs` |
| Pixel | `chip` | classic: 8-bit sound chip | `chip.md` | `docs/plans/engine-chip.md` | done, `engines/chip.rs` |
| Lexi | `speech` | classic: LPC speech | `speech.md` | `docs/plans/engine-speech.md` | done, `engines/speech.rs` |
| Ether | `theremin` | classic: theremin and ondes | `theremin.md` | `docs/plans/engine-theremin.md` | done, `engines/theremin.rs` |
| Jawari | `sitar` | classic: sitar with buzzing bridge | `sitar.md` | `docs/plans/engine-sitar.md` | done, `engines/sitar.rs` |
| Bellows | `reed` | classic: accordion, harmonica, harmonium | `reed.md` | `docs/plans/engine-reed.md` | done, `engines/reed.rs` |
| Undertow | `undertow` | new: pitched breaking waves | `undertow.md` | `docs/plans/engine-undertow.md` | done, `engines/undertow.rs` |
| Fern | `fern` | new: fractal waveforms | `fern.md` | `docs/plans/engine-fern.md` | done, `engines/fern.rs` |
| Ratchet | `ratchet` | new: pitch becomes rhythm | `ratchet.md` | `docs/plans/engine-ratchet.md` | done, `engines/ratchet.rs` |
| Bounce | `bounce` | new: bouncing-ball physics | `bounce.md` | `docs/plans/engine-bounce.md` | done, `engines/bounce.rs` |
| Life | `life` | new: a cellular automaton as a spectrum | `life.md` | `docs/plans/engine-life.md` | done, `engines/life.rs` |
| Mesh | `mesh` | new: a 2-D mass-spring membrane | `mesh.md` | `docs/plans/engine-mesh.md` | done, `engines/mesh.rs` |
| Sympathy | `sympathy` | new: held notes ring each other | `sympathy.md` | `docs/plans/engine-sympathy.md` | done, `engines/sympathy.rs` |
| Squall | `squall` | new: pitched weather | `squall.md` | `docs/plans/engine-squall.md` | done, `engines/squall.rs` |
| Rust | `rust` | new: a decaying tape loop | `rust.md` | `docs/plans/engine-rust.md` | done, `engines/rust.rs` |
| Huddle | `huddle` | new: oscillators that synchronise | `huddle.md` | `docs/plans/engine-huddle.md` | done, `engines/huddle.rs` |
| Shard | `shard` | new: micro-montage glitch | `shard.md` | `docs/plans/engine-shard.md` | done, `engines/shard.rs` |
| Drip | `drip` | new: water drops and bubbles | `drip.md` | `docs/plans/engine-drip.md` | done, `engines/drip.rs` |
| Haze | `haze` | new: tone to noise | `haze.md` | `docs/plans/engine-haze.md` | done, `engines/haze.rs` |
| Spiral | `spiral` | new: number-theory spectra | `spiral.md` | `docs/plans/engine-spiral.md` | done, `engines/spiral.rs` |
| Helix | `helix` | new: a rotating stereo field | `helix.md` | `docs/plans/engine-helix.md` | done, `engines/helix.rs` |
| Bloom | `bloom` | new: guitar-amp feedback | `bloom.md` | `docs/plans/engine-bloom.md` | done, `engines/bloom.rs` |
| Just | `just` | new: adaptive just intonation | `just.md` | `docs/plans/engine-just.md` | done, `engines/just.rs` |
| Cicada | `cicada` | new: insect song | `cicada.md` | `docs/plans/engine-cicada.md` | done, `engines/cicada.rs` |
| Corona | `corona` | classic: multi-oscillator drone machine | `corona.md` | `docs/plans/engine-corona.md` | done, `engines/corona.rs` |
| Ivory | `ivory` | classic: physically modelled acoustic piano | `ivory.md` | `docs/plans/engine-ivory.md` | done, `engines/ivory.rs` |
| Walnut | `walnut` | classic: three-oscillator monosynth, made polyphonic | `walnut.md` | `docs/plans/engine-walnut.md` | done, `engines/walnut.rs` |

Add a row for each new spec. The "classic" engines follow well-known synthesis designs, and their specs name the instruments they're in the spirit of. Their names, presets and UI are Synthmorph's own.

**Ideas without a spec yet:** wave sequencing (stepping through a list of waves over time, in the spirit of the Wavestation), kept out of Compass as an engine of its own (D58).

### Before building them
- **The ids are not reserved.** An engine gets its `EngineKind` slot (append-only) when it is built, in build order, not in this table's order.
- **Each spec ends with open questions:** answer them before or during its build. The new-instrument prompt tells the agent to ask.
- **Decided** (in `docs/DECISIONS.md`). The first engine that needs a hook implements it, with its tests and a BLUEPRINT update; later engines reuse it.
  - **D34, voices that end on their own:** `Instrument::finished(voice)`, used by Kit, Fold, Bounce, Undertow, Hammer and Ether.
  - **D35, cross-voice engines:** `Instrument::begin_chunk(len, busy)` snapshots shared state once per chunk, so voice order never matters, and its busy flags show stolen voices. Used by Sympathy, Just and Ratchet. Glyph and Drawbar didn't need it: a per-voice held flag catches stolen voices (D44, D45).
  - **D36, large tables:** built once per process in a `static OnceLock` and shared read-only (Scan, Compass, Grain).
  - **D37, inverse FFT:** synth-core depends on `realfft`, for table building only (Scan).
  - **D38, Flat velocity curve:** a fourth part Velocity curve that plays every note at full velocity (Drawbar, Quill).
  - **D39, the sustain pedal in `VoiceCtx`:** `sustain: bool`, for Hammer's pedal resonance.
  - **D40, demo phrases:** the first engine that needs a planned phrase adds it.
  - **D53, the manual waits:** an engine no longer adds manual pages, manual screenshots or a new PDF. Skip the manual items in the plans; write the presets' one-line `DESCRIPTIONS` in `scripts/manual_modules.py` and add the engine to the backlog below. The manual is rebuilt once, when every instrument is built.
  - **D53, a skin per engine:** every engine's card has its own look in `crates/plugin/src/ui/skins.rs` (an exhaustive match: a new engine doesn't compile without one). Classic designs recall the original (colours, materials, knob caps) with no names, logos or copied panels; new ideas are fictional and inventive, and draw a live backdrop from the engine's state (`Instrument::scope`, D54).
- **Shared building blocks.** The first engine that needs one creates it in `crates/synth-core/src/dsp/`:
  - `string.rs`: a string delay line (Strand, Snap, Quill, Jawari, Bow, Bloom);
  - `partials.rs`: a bank of partials (Prism, Glyph, Spiral, Fern, Life);
  - `wavetable.rs`: mipmapped wavetables (Scan, Compass);
  - `halfband.rs`: 2× oversampling (Fold, and any engine that needs it).
- **New demo phrases:** `acid`, `comp`, `beat`, `spell`, `hits`, `drone`, `pedal`, `funk`, `breaths`, `bowing`, `steps`, `count`, `swoop`, `meend`, `swell`, `rub`, `solo`, `riff` and `cadence`. Each is described in the spec that needs it, and the first engine to need a shared phrase (`drone`, `hits`, `beat`, `solo`) adds it (D40).

### A suggested order
1. **Opal and Strand:** small, self-contained and well understood. They check the engine API on new ground (phase modulation, delay lines).
2. **Prism, then Glyph:** Glyph reuses Prism's oscillator bank. Both show off the spectrogram.
3. **Drawbar, Squelch and Chorale.**
4. **Tine**, and **Kit** after the one-shot decision.
5. **Hollow, Swarm and Orbit:** the most experimental, judged by ear as much as by tests.
6. **The second batch:** the classic designs first. Several reuse earlier engines' building blocks:
   - **Strand:** its delay line serves Snap, Quill, Jawari, Bow, Breath and Bloom.
   - **Prism:** its oscillator bank serves Spiral, Haze, Life and Fern.
   - **Hollow:** its modes serve Vibe, Hammer and Mesh.
   - **Chorale:** its formant filters serve Lexi.
   Then the new ideas, one at a time.

### Manual backlog
Engines built since the manual was last updated (with Orbit). In the final manual step each needs an intro page, a knob page (a `<!-- BEGIN:engine:ID -->` block) and a shot line in `scripts/build-manual-media.sh`.

- Velvet (`strings`)
- Scan (`wavetable`)
- Kink (`pd`)
- Compass (`vector`)
- Hammer (`piano`)
- Snap (`clav`)
- Quill (`harpsi`)
- Vibe (`vibes`)
- Breath (`wind`)
- Bow (`bowed`)
- Fold (`west`)
- Rip (`sync`)
- Grain (`granular`)
- Pixel (`chip`)
- Lexi (`speech`)
- Ether (`theremin`)
- Jawari (`sitar`)
- Bellows (`reed`)
- Undertow (`undertow`)
- Fern (`fern`)
- Ratchet (`ratchet`)
- Bounce (`bounce`)
- Life (`life`)
- Mesh (`mesh`)
- Sympathy (`sympathy`)
- Squall (`squall`)
- Rust (`rust`)
- Huddle (`huddle`)
- Shard (`shard`)
- Drip (`drip`)
- Haze (`haze`)
- Spiral (`spiral`)
- Helix (`helix`)
- Bloom (`bloom`)
- Just (`just`)
- Cicada (`cicada`)
- Corona (`corona`)
- Ivory (`ivory`)
- Walnut (`walnut`)
