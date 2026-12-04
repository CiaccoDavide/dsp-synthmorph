# Phase 3: the UI (done)

**Goal:** the UI is complete and pleasant for a multitimbral synth, still in Spectromorph's look.

## Scope
- **The spectrogram in part colours** (optional, behind a chip):
  - The analyzer computes per-part columns. That costs 8 FFTs, so measure the CPU first.
  - Alternative: tint the column by the loudest part. A cheap option: per-part peak meters per column, drawn as a coloured strip under the image.
- **The preset bar:** a menu with "Load into part", Save part, Save multi and Init part.
- **Part hotkeys:** 1–8 select a part when no text field has focus. Show the selected part's name in the Engine card title.
- **Engine cards that grow:** 9–16 macros wrap to a second row. `cards_height` already accounts for that. Check it with a test engine that has 16 macros.
- **The keyboard:**
  - Show notes played from MIDI as well: the Meters get a 128-bit "keys down" mask per part, written by the audio thread as atomics.
  - Shift-click latches a note.
- **Tooltips** on every knob: the engine's `MacroSpec` blurb, once added.
- **Window resizing:** check the 1060×660 minimum. The spectrogram flexes and the cards don't.

## Files
- `plugin/ui/*`, plus `engine.rs` (the keys mask, and the per-part colour data if chosen).

## Tests
- Every param keeps exactly one home (`every_param_has_exactly_one_home`).
- A 16-macro test engine's cards fit the width and the keyboard stays below the cards.
- Headless rendering at 1060×660 doesn't overflow.

## Acceptance
- Screenshots, looked at:
  1. the full window with three active parts;
  2. a cropped Engine card (`--card Engine`);
  3. a cropped Parts card (`--card Parts`).
- Put them in `docs/media/` if they are for the README.

## Don't
- Don't use `ui.horizontal` / `scope_builder` for fixed layouts without a child `Ui`. Scopes move the parent cursor, and that put the keyboard on top of the cards once. Use explicit rects.
