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
- `--card TITLE` crops to one card: `Spectrogram`, `Parts`, `Engine`, `Voice`, `Part`, `Master` or `Keyboard` (titles from `gui.card_rects()`).
- `--part N` selects the part shown in the bottom cards (1-based).
- Screenshots are at the display's pixel density (2× on Retina).

## Check what you see
Read the PNG with the Read tool. Look for:
- **overlap:** cards on top of each other, the keyboard over the cards, text outside its card;
- **clipped labels and values** under knobs;
- **the spectrogram:** the phrase is visible (not black) and the palette matches;
- **the Parts card:** voices and meters on the parts the preset uses;
- **the accents:** the selected part's colour on its cards.

To compare several shots, use one contact sheet. **The output path goes last**, or `montage` overwrites an input:
```sh
montage /tmp/a.png /tmp/b.png -tile 2x -geometry +4+4 -background '#111' /tmp/sheet.png
```

## Layout gotcha
In egui, `ui.scope_builder(UiBuilder::new().max_rect(r))` moves the parent's cursor. For fixed layouts, allocate the rect, then draw inside `ui.new_child(UiBuilder::new().max_rect(rect))`. Pin panel heights with `exact_height`. The test `the_whole_ui_draws_headless_and_records_its_cards` checks that the keyboard stays below the cards.
