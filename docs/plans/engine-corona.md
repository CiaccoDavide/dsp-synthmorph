# Engine plan: Corona (`corona`)

**Goal:** a classic drone-machine engine. In Drone, a note is a voice of five independently tuned, drifting oscillators that can cross-modulate. In Siren, a clock square bends, chops and randomises a tone square. In Melodic, two tracked oscillators play with a fixed sub (added by the user's answers, D92). Both go through a rough 12 dB Polivoks-style filter and a blended distortion. Spec: `docs/instruments/corona.md`.

## Scope
- **State, sized in `reset`:**
  - **per voice:** 5 phases, 5 drift walkers (current, target, steps left), one light sway, the Siren's clock phase, tone phase, held random offset and slew, the noise seed, and two filter states (L and R);
  - **sized by:** `SLOTS` and `SLOTS × 5`.
- **Drone:**
  - **oscillators:** five `dsp::blep` saws. Oscillator 1 is at `note_hz(ctx.note)`, oscillators 2–5 at the note plus Tune n.
  - **Drift:** walkers at seeded random targets every 0.5–3 s, with a raised-cosine glide between them. The "light" sway is a second walker, shared by the voice, four times slower.
  - **FM:** a ring, n → n+1, on the phase increment, using the previous sample's output (one-sample feedback, deterministic). The increment is clamped to ±0.45.
  - **Output:** normalised by √5. Fixed slight pans per oscillator.
- **Siren:**
  - **Clock:** a blep square at Clock Hz.
  - **Bend:** the tone's pitch is the note + Bend × 2 oct × clock, with a 3 ms one-pole slew.
  - **Chop:** gates the tone by `1 − Chop × low_half`, with a 1 ms slew so the steps don't click (the click test).
  - **Random:** a sample-and-hold of seeded noise on each rising clock edge (found at the edge's fractional time), plus noise FM grit.
- **Filter:** `dsp::Svf` (`tick_g`), with `tanh` on the band-pass state, and LP/BP blended by Peak.
  - **Bass makeup:** an extra one-pole low band of the input (at Cutoff / 4), added by `reso × makeup`. The makeup is calibrated by a unit test so the 60 Hz level holds.
  - **Bounds:** the filter is clamped at Resonance 1 so its self-oscillation stays bounded.
- **Drive:** +18 dB into an asymmetric `tanh`, blended by Drive, with level makeup `1 / (1 + Drive × k)`. `k` is calibrated in a unit test.
- **Ramps:** every macro is ramped across the render call (`Ramp`), as in Analog, except Voice, which is read at note start and at each call. A Voice change mid-note crossfades over 5 ms.
- **16 macros,** as in the spec (D92).
- **No new hooks.** It needs no `begin_chunk` and no `finished`.

## Files
- **Engine:** `engines/corona.rs`, `engines/mod.rs` (append `EngineKind::Corona`, `ALL`, `info`, the bank field, `get`, `get_ref`), `tests/corona.rs`.
- **Plugin:**
  - 5 presets before `Preset::init("Bass + Pad")`, with `Corona` added to the `use EngineKind::{…}` line;
  - the part sends set per preset (Reverb on all; Delay on Shortwave);
  - SAMPLES in `crates/demos/src/main.rs`.
  - The `drone` and `bass` phrases already exist, so `demo.rs` doesn't change.
- **Skin:** `CORONA` in `ui/skins.rs` with its arm in `skin()`. Corona is a classic, so it has no `Live` backdrop and no `scope`, and it is not added to `LIVE` in `tests/scope.rs`.
  - **Look:** the hardware's painted-enamel colour panels (they come in maize yellow, pink and blue), without copying the panel.
  - **Panel:** a warm maize-to-cream vertical gradient, with small black Round caps, an orange-red accent, dark labels, `Screws`, and a thin dark `Stripe` under the title.
  - **Contrast:** `skinned_labels_are_readable` (4.5 : 1) guards the light panel, as it does for Squelch.
- **Perf:** a row in `tests/perf.rs` ("Corona, Drone, FM 1, Drive 1") and in the README perf table.
- **Docs** (the instrument checklist, with no manual pages, D53):
  - README: the engine list and preset count, the sample rows, a feature bullet, a Controls sentence, the perf row and the roadmap;
  - the CHANGELOG;
  - BLUEPRINT: the scope line, a paragraph and the ALL list;
  - `docs/instruments/README.md`: the row set to done, and the Manual backlog;
  - `DESCRIPTIONS` in `scripts/manual_modules.py`;
  - D92 in `docs/DECISIONS.md`, recording the mapping table's choices (per-voice filter, no melodic VCOs, no cartridges, the Drone and Siren macros sharing one card).

## Tests (write each before its code)
- The spec's list: pitch, Tune ratio, microtonal beat rate, Drift at 0 and 1 (spread and slowness), FM sidebands, Siren clock period, Chop depth, Bend interval, Random distinct and deterministic, filter slope, band-pass, bass kept, self-oscillation bounded, Drive harmonics and level, first sample, render-call independence, aliasing at note 108.
- **The idle-voice macros do nothing:** in Drone, sweeping Clock, Bend, Chop and Random leaves the output bit-identical, and in Siren, Tune 2–5 and FM do the same.
- **Voice switch mid-note:** no step over −30 dBFS (`max_step`) at the 5 ms crossfade.
- **The standard ones:** level, release, NaN at each macro's 0 and 1, denormals, `no_alloc` (through `EngineKind::ALL`), and `far_notes` (automatic).
- **Final check:** `scripts/test-engine.sh corona`, which must say EXIT 0.

## Acceptance
- The definition of done of phase 0; clippy clean (only the existing block v0.1.6 warning).
- **Screenshots:** Engine card shots of Morning Field and Shortwave, looked at: 15 macros fit on two rows, the labels are readable on the light panel, and the part dot and edge are visible.
- **Demos:** five rendered, the montage looked at:
  - Morning Field shows slow beating bands that don't sit still;
  - Cluster Hum shows a dense, rolling low band;
  - Shortwave shows a scatter of short pitched dashes;
  - Copper Sky shows a bright resonant band with distortion harmonics.
- Listen to Morning Field and Shortwave. Whether it reads as "drone machine" and not as "detuned pad" is a judgement by ear.
- Commit "Add Corona, a drone-machine engine" and push.

## Don't
- **Don't name the hardware anywhere a user sees it:** not on the card, in presets or in the blurb. The spec and the instruments README may name it, as other classic specs do.
- **Don't add the melodic VCOs, touch-plate scales, the sequencer or the cartridge effects:** the part, the matrix and the master FX cover them.
- **Don't let Drift reach beyond ±35 cents,** and don't make it fast. It is a drift, not a vibrato.
- **Don't re-seed the walkers from the clock or from time:** seed from the slot and a counter, so the renders are deterministic.
