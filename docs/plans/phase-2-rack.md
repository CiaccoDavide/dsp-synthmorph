# Phase 2: the multi rack (done)

**Goal:** the 8 parts work as a real multitimbral rack, with splits, layers and a mixer.

## Scope
- **Ranges per part:** key range (low and high note) and velocity range (low and high). A note plays on a part only when it is inside both ranges.
- **Transpose per part:** ±24 semitones.
- **Mute and solo per part:** solo is exclusive-additive, as on a mixing desk.
- **Part copy and paste** (UI only).
- **Single-part presets:** "load into part N" and "save part". Use a JSON shape with one part's params and macros (`"kind": "part"`). Multi presets stay as they are.
- **A Parts card mixer:** mute and solo buttons and a level drag on each row.

## Files
- `synth-core/part.rs` (`PartParams` fields, `listens` gains key and velocity ranges), `synth.rs` (solo logic).
- `plugin/specs.rs`: append `keylo`, `keyhi`, `vello`, `velhi`, `transpose`, `mute`, `solo` per part, and update `ids.txt`.
- `plugin/presets.rs` (part presets), `ui/parts.rs`, `ui/preset_bar.rs`.

## Tests
- A keyboard split (part 1 below C4, part 2 from C4 up) plays each note on exactly one part. Check with `active_voices`.
- A velocity layer switches parts at the boundary.
- Solo of part 2 silences part 1. Mute silences a part even while it is soloed.
- A part preset round-trips and loads into another part with that part's channel kept.
- Transpose +12 measures one octave up.

## Acceptance
- The phase 0 definition of done.
- A screenshot of the Parts card with mute and solo.
- A factory preset "Split Bass + Keys" with its demo sample (`bass` and `chords` both work on one channel through the split).

## Don't
- Don't make ranges a property of engines.
- Don't renumber existing ids. Append only.
