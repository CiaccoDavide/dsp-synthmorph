//! The on-screen keyboard (click and drag to play, Shift-click to latch a note) and
//! the computer keyboard (A W S E D F T G Y H U J K = C to C, Z / X = octave down /
//! up, 1–8 = select a part). Notes go to the selected part's channel (omni parts
//! hear them anyway). Keys held on any part, from MIDI or the host too, light up in
//! that part's colour.

use super::layout::{ParamAccess, CARD_RADIUS};
use crate::engine::Meters;
use super::theme::{self, alpha};
use super::Gui;
use crate::specs::{self, Pp, P};
use nih_plug_egui::egui::{self, pos2, vec2, CornerRadius, Key, Rect, Sense, Stroke, StrokeKind};
use synth_core::{Msg, PARTS};

pub const HEIGHT: f32 = 54.0;
const WHITE_KEYS: usize = 22;
const VELOCITY: f32 = 0.8;

/// Computer keys and their semitone above the octave's C.
const KEYS: [(Key, u8); 13] = [
    (Key::A, 0),
    (Key::W, 1),
    (Key::S, 2),
    (Key::E, 3),
    (Key::D, 4),
    (Key::F, 5),
    (Key::T, 6),
    (Key::G, 7),
    (Key::Y, 8),
    (Key::H, 9),
    (Key::U, 10),
    (Key::J, 11),
    (Key::K, 12),
];

/// What the keyboard remembers between frames.
pub struct KeyboardState {
    /// MIDI note of the lowest C shown (and of the A key).
    pub base: u8,
    /// Notes held by the UI (mouse, latch or computer keys).
    pub held: [bool; 128],
    /// Notes Shift-clicked on: they hold until Shift-clicked again (or Panic).
    pub latched: [bool; 128],
    mouse: Option<u8>,
    keys: Vec<(Key, u8)>,
}

impl Default for KeyboardState {
    fn default() -> Self {
        Self { base: 48, held: [false; 128], latched: [false; 128], mouse: None, keys: Vec::new() }
    }
}

/// The MIDI channel (0..=15) the UI plays on: the selected part's, or 1 for omni.
fn channel(acc: &impl ParamAccess, gui: &Gui) -> u8 {
    let ch = acc.plain(specs::index(P::Part(gui.part, Pp::Channel))).round() as u8;
    ch.saturating_sub(1)
}

fn note_on(acc: &impl ParamAccess, gui: &mut Gui, note: u8) {
    let channel = channel(acc, gui);
    gui.keyboard.held[note as usize] = true;
    acc.send(Msg::note_on(channel, note, VELOCITY));
}

fn note_off(acc: &impl ParamAccess, gui: &mut Gui, note: u8) {
    let channel = channel(acc, gui);
    gui.keyboard.held[note as usize] = false;
    acc.send(Msg::NoteOff { channel, note });
}

/// The mouse went down on `note`. With `shift` it latches the note, or releases a
/// latched one; otherwise the note plays until [`release_mouse`].
pub fn press(acc: &impl ParamAccess, gui: &mut Gui, note: u8, shift: bool) {
    let n = note as usize;
    if shift {
        gui.keyboard.latched[n] = !gui.keyboard.latched[n];
        if gui.keyboard.latched[n] {
            if !gui.keyboard.held[n] {
                note_on(acc, gui, note);
            }
        } else {
            note_off(acc, gui, note);
        }
    } else if !gui.keyboard.latched[n] {
        note_on(acc, gui, note);
        gui.keyboard.mouse = Some(note);
    }
}

/// The mouse let go (or moved off its key): stop the note it plays, unless latched.
pub fn release_mouse(acc: &impl ParamAccess, gui: &mut Gui) {
    if let Some(n) = gui.keyboard.mouse.take() {
        if !gui.keyboard.latched[n as usize] {
            note_off(acc, gui, n);
        }
    }
}

/// Silence everything, and forget the notes the UI holds (latched ones too).
pub fn panic(acc: &impl ParamAccess, gui: &mut Gui) {
    gui.keyboard.held = [false; 128];
    gui.keyboard.latched = [false; 128];
    gui.keyboard.mouse = None;
    gui.keyboard.keys.clear();
    acc.send(Msg::AllNotesOff);
}

/// Which part's colour `note` lights up in: the selected part when it holds the key
/// (or the UI does), else the lowest part holding it; `None` when no part does.
pub fn key_owner(meters: &Meters, note: u8, ui_held: bool, selected: usize) -> Option<usize> {
    if ui_held || meters.key_down(selected, note) {
        return Some(selected);
    }
    (0..PARTS).find(|&p| meters.key_down(p, note))
}

/// The part a number key selects (1–8).
fn part_key(key: Key) -> Option<usize> {
    const NUMS: [Key; PARTS] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8];
    NUMS.iter().position(|&k| k == key)
}

/// Play from the computer keyboard and select parts with 1–8, unless a text field has focus.
pub fn computer_keys(ctx: &egui::Context, acc: &impl ParamAccess, gui: &mut Gui) {
    if ctx.wants_keyboard_input() {
        return;
    }
    let events = ctx.input(|i| i.events.clone());
    for e in events {
        let egui::Event::Key { key, pressed, repeat: false, .. } = e else { continue };
        match (key, pressed) {
            (Key::Z, true) => gui.keyboard.base = gui.keyboard.base.saturating_sub(12).max(12),
            (Key::X, true) => gui.keyboard.base = (gui.keyboard.base + 12).min(96),
            (k, true) if part_key(k).is_some() => gui.part = part_key(k).unwrap_or(0),
            _ => {}
        }
        let Some(&(_, semi)) = KEYS.iter().find(|k| k.0 == key) else { continue };
        if pressed {
            let note = gui.keyboard.base + semi;
            gui.keyboard.keys.push((key, note));
            note_on(acc, gui, note);
        } else if let Some(at) = gui.keyboard.keys.iter().position(|k| k.0 == key) {
            let (_, note) = gui.keyboard.keys.remove(at);
            note_off(acc, gui, note);
        }
    }
}

fn is_black(semi: u8) -> bool {
    matches!(semi % 12, 1 | 3 | 6 | 8 | 10)
}

/// Key rectangles: (note, rect, black), white keys first.
pub fn key_rects(rect: Rect, base: u8) -> Vec<(u8, Rect, bool)> {
    let w = rect.width() / WHITE_KEYS as f32;
    let mut whites = Vec::new();
    let mut blacks = Vec::new();
    let mut x = rect.left();
    let mut note = base;
    while whites.len() < WHITE_KEYS {
        if is_black(note - base) {
            blacks.push((note, Rect::from_min_size(pos2(x - w * 0.3, rect.top()), vec2(w * 0.6, rect.height() * 0.6)), true));
        } else {
            whites.push((note, Rect::from_min_size(pos2(x, rect.top()), vec2(w, rect.height())), false));
            x += w;
        }
        note += 1;
    }
    whites.into_iter().chain(blacks).collect()
}

fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    format!("{}{}", NAMES[(note % 12) as usize], note as i32 / 12 - 1)
}

pub fn show(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click_and_drag());
    gui.cards.push(("Keyboard", rect));
    let color = theme::part_accent(gui.part);
    let keys = key_rects(rect, gui.keyboard.base);
    // mouse: the key under the pointer while the button is down (black keys on top)
    let pointed = resp
        .interact_pointer_pos()
        .filter(|_| resp.is_pointer_button_down_on())
        .and_then(|pos| keys.iter().rev().find(|k| k.1.contains(pos)).map(|k| k.0));
    let shift = ui.input(|i| i.modifiers.shift);
    if resp.drag_started() || resp.clicked() || resp.is_pointer_button_down_on() {
        // a Shift-click toggles the latch once, on the press
        if shift {
            if ui.input(|i| i.pointer.any_pressed()) {
                if let Some(n) = pointed {
                    press(acc, gui, n, true);
                }
            }
        } else if pointed != gui.keyboard.mouse {
            release_mouse(acc, gui);
            if let Some(n) = pointed {
                press(acc, gui, n, false);
            }
        }
    }
    if pointed.is_none() && gui.keyboard.mouse.is_some() {
        release_mouse(acc, gui);
    }
    let p = ui.painter();
    for (note, r, black) in &keys {
        let owner = key_owner(acc.meters(), *note, gui.keyboard.held[*note as usize], gui.part);
        let held = owner.is_some();
        let color = owner.map_or(color, theme::part_accent);
        let r = r.shrink2(vec2(if *black { 0.0 } else { 1.0 }, 0.0));
        let fill = match (black, held) {
            (_, true) => color,
            (false, false) => theme::KNOB_BODY,
            (true, false) => theme::BG,
        };
        p.rect_filled(r, CornerRadius::same(4), fill);
        p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0_f32, if held { color } else { theme::CARD_BORDER }), StrokeKind::Inside);
        if !black && (note % 12 == 0) {
            p.text(pos2(r.center().x, r.bottom() - 8.0), egui::Align2::CENTER_CENTER, note_name(*note), theme::mono(8.5), if held { theme::BG } else { theme::DIM });
        }
    }
    p.rect_stroke(rect, CornerRadius::same(CARD_RADIUS), Stroke::new(1.0_f32, alpha(color, 0.25)), StrokeKind::Outside);
    resp.on_hover_text("Click to play · Shift-click holds a note until you Shift-click it again · computer keys A–K play, Z / X change octave, 1–8 pick a part");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keyboard_has_its_keys_in_order() {
        let keys = key_rects(Rect::from_min_size(pos2(0.0, 0.0), vec2(880.0, 50.0)), 48);
        let whites: Vec<u8> = keys.iter().filter(|k| !k.2).map(|k| k.0).collect();
        assert_eq!(whites.len(), WHITE_KEYS);
        assert_eq!(&whites[..8], &[48, 50, 52, 53, 55, 57, 59, 60]);
        assert!(keys.iter().filter(|k| k.2).all(|k| is_black(k.0 - 48)));
        assert_eq!(note_name(60), "C4");
    }

    #[test]
    fn clicking_a_key_plays_and_releasing_stops_it() {
        let acc = crate::ui::layout::tests::Fake::default();
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        note_on(&acc, &mut gui, 60);
        note_off(&acc, &mut gui, 60);
        assert_eq!(*acc.sent.borrow(), [Msg::note_on(0, 60, VELOCITY), Msg::NoteOff { channel: 0, note: 60 }]);
    }

    #[test]
    fn shift_click_latches_a_note_until_shift_clicked_again() {
        let acc = crate::ui::layout::tests::Fake::default();
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        press(&acc, &mut gui, 60, true);
        release_mouse(&acc, &mut gui);
        assert!(gui.keyboard.latched[60] && gui.keyboard.held[60], "still held after the mouse lets go");
        assert_eq!(*acc.sent.borrow(), [Msg::note_on(0, 60, VELOCITY)]);
        // a plain click on another key plays and stops as usual; the latch stays
        press(&acc, &mut gui, 64, false);
        release_mouse(&acc, &mut gui);
        assert!(gui.keyboard.held[60] && !gui.keyboard.held[64]);
        press(&acc, &mut gui, 60, true);
        release_mouse(&acc, &mut gui);
        assert!(!gui.keyboard.latched[60] && !gui.keyboard.held[60]);
        assert_eq!(acc.sent.borrow().last(), Some(&Msg::NoteOff { channel: 0, note: 60 }));
    }

    #[test]
    fn panic_forgets_the_latched_notes() {
        let acc = crate::ui::layout::tests::Fake::default();
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        press(&acc, &mut gui, 60, true);
        press(&acc, &mut gui, 67, true);
        panic(&acc, &mut gui);
        assert!(gui.keyboard.latched.iter().all(|l| !l) && gui.keyboard.held.iter().all(|h| !h));
        assert_eq!(acc.sent.borrow().last(), Some(&Msg::AllNotesOff));
    }

    #[test]
    fn keys_light_up_in_the_colour_of_the_part_that_plays_them() {
        let acc = crate::ui::layout::tests::Fake::default();
        let m = acc.meters();
        m.store_keys(0, [1 << 36, 0]);
        m.store_keys(1, [0, 1 << (64 - 64)]); // key 64
        m.store_keys(2, [0, 1]); // key 64 too
        assert_eq!(key_owner(m, 36, false, 1), Some(0), "a bass key from MIDI, in part 1's colour");
        assert_eq!(key_owner(m, 64, false, 0), Some(1), "the lowest part wins when the selected one is not playing it");
        assert_eq!(key_owner(m, 64, false, 2), Some(2), "the selected part wins");
        assert_eq!(key_owner(m, 50, true, 5), Some(5), "a key the UI holds is the selected part's");
        assert_eq!(key_owner(m, 50, false, 0), None);
    }
}
