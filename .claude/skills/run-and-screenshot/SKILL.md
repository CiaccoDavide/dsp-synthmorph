---
name: run-and-screenshot
description: Run Synthmorph's live app, play it, and take and check demo-mode screenshots of the whole window or one card. Use after any UI change, or to show the user what the app looks like.
---

# Run and screenshot

## Play it
```sh
cargo run --release -p synthmorph_live                    # default output, every MIDI input
cargo run --release -p synthmorph_live -- --list          # output devices
cargo run --release -p synthmorph_live -- --output "JBL" --midi "Keystation"
```
- **Computer keys:** A W S E D F T G Y H U J K play the notes from C to C. Z and X shift the octave.
- The on-screen keys play the selected part's channel.
- The last session is restored from `~/Library/Application Support/Synthmorph/live-session.json`.

## Screenshots (demo mode)
Demo mode plays a MIDI phrase through a fresh engine at real-time pace, with no audio device. It saves the window after `--after` seconds, then exits.
```sh
cargo build --release -p synthmorph_live
./target/release/synthmorph_live --demo chords --preset "Wide Layer" --palette Aurora \
    --part 2 --screenshot /tmp/synth.png --after 3
./target/release/synthmorph_live --demo arp --preset "Sine Pluck" --card Engine --screenshot /tmp/engine.png --after 3
```
- `--demo`: one of `chords`, `bass`, `lead` or `arp` (`crates/plugin/src/demo.rs`).
- `--card TITLE` crops to one card: `Spectrogram`, `Parts`, `Engine`, `Voice`, `Part`, `Range`, `Master` or `Keyboard` (titles from `gui.card_rects()`). In the Mod view: `Envelopes`, `LFOs` or `Matrix`. In the FX view: `Sends`, `Chorus`, `Delay`, `Reverb` or `Master`.
- `--mod` shows the Mod view (Envelopes, LFOs, Matrix) instead of Play. Fill matrix slots with `--set p1_mod1_src=6 --set p1_mod1_dest=1 --set p1_mod1_amt=0.6` (source and destination by index, D26). Demo mode sets the Tempo param to the phrase's tempo.
- `--fx` shows the FX view (Sends, the effects in chain order, Master). Set the order with `--set fx_order=N` (0–5, `FxOrder::NAMES`) and switch an effect with `--set delay_on=0`. Echo Pluck, Space Pad and Chorus Keys use the effects.
- `--part N` selects the part shown in the bottom cards (1-based).
- `--part-colours` turns the spectrogram's Parts chip on; `--menu` opens the preset menu; `--wide-engine` shows a 16-macro test engine on the Engine card (a layout check: it never plays).
- The live app's minimum window is `MIN_SIZE` plus its footer; the headless test `the_smallest_window_still_fits_everything` checks it with 16 macros.
- `--set ID=VALUE` (repeatable) sets a parameter by id, as a plain value, after the preset loads: `--set p3_mute=1 --set p2_solo=1`. In zsh, write each flag out; a variable holding several is not split.
- Screenshots are at the display's pixel density (2× on Retina).

## Check what you see
Read the PNG with the Read tool. Look for:
- **overlap:** cards on top of each other, the keyboard over the cards, text outside its card;
- **clipped labels and values** under knobs;
- **the spectrogram:** the phrase is visible (not black) and the palette matches;
- **the Parts card:** voices and meters on the parts the preset uses;
- **the keyboard:** keys the phrase holds lit in each part's colour;
- **the accents:** the selected part's colour on its cards.

To compare several shots, use one contact sheet. **The output path goes last**, or `montage` overwrites an input:
```sh
montage /tmp/a.png /tmp/b.png -tile 2x -geometry +4+4 -background '#111' /tmp/sheet.png
```

## Layout gotcha
In egui, `ui.scope_builder(UiBuilder::new().max_rect(r))` moves the parent's cursor. For fixed layouts, allocate the rect, then draw inside `ui.new_child(UiBuilder::new().max_rect(rect))`. Pin panel heights with `exact_height`. The test `the_whole_ui_draws_headless_and_records_its_cards` checks that the keyboard stays below the cards.
