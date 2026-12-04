---
name: add-parameter
description: Add a host-automatable parameter (global or per part) to Synthmorph without breaking hosts or presets. Use for any new knob, switch or choice that is not an engine macro.
---

# Add a parameter

Engine-specific controls are **macros** (`MacroSpec` in the engine), not new parameters. Use this skill for global and per-part params.

## Steps
1. **Decide where it goes.** Global params go in `Gp`; per-part params go in `Pp`. Both are in `crates/plugin/src/specs.rs`.
   - **Append** the variant at the end of the enum.
   - Raise `GLOBAL_COUNT` or `PP_COUNT`.
2. **Add the spec row.**
   - Global params go in the global block of `specs()`. Per-part params go at the end of the `fixed` array, unless they are modulation params: those are generated in the loop after it (`Pp::env`, `Pp::lfo`, `Pp::route`). `Pp::is_mod` (a range, `Env1Attack..=Mod8Amt`) puts a param in the host's "Part N/Mod" group and the Mod view. Per-part sends (`Pp::send`) sit after the mod rows. Global effect params take `Group::Fx` (the host's "FX" group).
   - A choice whose values are enums in synth-core (`Source`, `Dest`, `LfoShape`, `Sync`): the order is stored by hosts, so append only (D26).
   - Fill in: id (lowercase, short, and never changed afterwards), host name, UI label, (min, max, default), unit, scale (Linear / Log / Int / Choice) and percent.
   - Log ranges must have min > 0.
3. **Update `crates/plugin/ids.txt`.** Append the new id(s): one line for a global param, or `p1_x` … `p8_x` for a part param. The append-only test compares against this file. Earlier lines must not change, so put the new ids at the end of the file, in table order.
   - If the test complains about order, read it. It checks that every old id still exists. It does not check positions.
4. **Wire it to the audio:**
   - Add a field in `synth_core::PartParams` or `Settings` with a default.
   - Fill it in `specs::settings`.
   - Use it in `part.rs` or `synth.rs`. **If it is continuous and read per sample, smooth it** with a `Smoother` (10 ms is typical).
5. **Give it one home on screen.**
   - Add it to a `Card` in `crates/plugin/src/ui/layout.rs` (Play view) or `ui/modview.rs` (Mod view) or `ui/fxview.rs` (FX view: an `FxCard`'s rows, or `SENDS`; `fxview::homes` lists them for the one-home test), or to `ELSEWHERE` if a custom control shows it.
   - A global that is not part of a sound (like Tempo) must be left out by `presets::is_sound`.
   - `every_param_has_exactly_one_home` fails until you do. Check that `the_widest_card_row_fits_the_window` still passes.
6. **Write the tests:**
   - a behavioural test in synth-core that measures the effect;
   - `cargo test -p synthmorph` (the specs, presets and UI tests).
   - Old presets must still load: missing keys take the default automatically. Check `json_roundtrip_and_tolerance`.
7. **Look at it:** take a demo-mode screenshot of the card.
8. **Docs:** the README controls table and the manual, if they exist.

## Never
- Rename or reorder an existing id or enum variant.
- Store a value the audio thread needs anywhere other than the param (or an atomic in the live app).
