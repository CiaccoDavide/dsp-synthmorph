//! The Parts card: one row per part, as a small mixer. Each row has the part's power
//! dot, engine, channel, Mute and Solo, a level fader with the peak meter inside, and
//! its voice count. Click a row to edit that part below; right-click it to copy and
//! paste parts, or load and save part presets.

use super::layout::{card_chrome, ParamAccess, CARD_PAD, TITLE_H};
use super::theme::{self, alpha};
use super::{preset_bar, Gui};
use crate::presets::PartPreset;
use crate::specs::{self, Pp, PP_COUNT, P};
use nih_plug_egui::egui::{self, pos2, vec2, Color32, CornerRadius, Rect, Sense, Stroke};
use synth_core::{MACROS, PARTS};

/// The shortest row the Parts card draws (it flexes from this to 30 px).
const MIN_ROW_H: f32 = 18.0;
/// The Parts card's smallest height: title, then eight rows at [`MIN_ROW_H`].
pub const MIN_H: f32 = CARD_PAD - 2.0 + TITLE_H + 8.0 + PARTS as f32 * MIN_ROW_H + CARD_PAD;

pub fn card(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, rect: Rect) {
    let title = card_chrome(ui.painter(), rect, "Parts", theme::part_accent(gui.part));
    gui.cards.push(("Parts", rect));
    let total: usize = (0..PARTS).map(|p| acc.meters().voices(p)).sum();
    ui.painter().text(pos2(title.right(), title.center().y), egui::Align2::RIGHT_CENTER, format!("{total} voices"), theme::mono(9.5), if total > 0 { theme::TEXT } else { theme::DIM });

    let top = title.bottom() + 8.0;
    let row_h = ((rect.bottom() - CARD_PAD - top) / PARTS as f32).clamp(MIN_ROW_H, 30.0);
    let any_solo = (0..PARTS).any(|k| acc.plain(specs::index(P::Part(k, Pp::Solo))) >= 0.5);
    for part in 0..PARTS {
        let r = Rect::from_min_size(pos2(rect.left() + CARD_PAD, top + part as f32 * row_h), vec2(rect.width() - 2.0 * CARD_PAD, row_h - 3.0));
        row(ui, acc, gui, part, r, any_solo);
    }
}

/// Where each control sits in a row.
pub struct RowLayout {
    pub dot: Rect,
    /// The part number and engine name.
    pub name: Rect,
    pub channel: Rect,
    pub mute: Rect,
    pub solo: Rect,
    pub fader: Rect,
    pub voices: Rect,
}

impl RowLayout {
    pub fn new(r: Rect) -> Self {
        let y = r.center().y;
        let span = |x0: f32, x1: f32, h: f32| Rect::from_min_max(pos2(x0, y - h / 2.0), pos2(x1, y + h / 2.0));
        let h = r.height().min(16.0);
        Self {
            dot: span(r.left() + 1.0, r.left() + 17.0, h),
            name: span(r.left() + 20.0, r.left() + 84.0, h),
            channel: span(r.left() + 86.0, r.left() + 118.0, h),
            mute: span(r.right() - 96.0, r.right() - 80.0, h),
            solo: span(r.right() - 78.0, r.right() - 62.0, h),
            fader: span(r.right() - 58.0, r.right() - 20.0, h),
            voices: span(r.right() - 16.0, r.right(), h),
        }
    }
}

/// The fader's value (0..1) for a pointer at `x`.
pub fn fader_norm(fader: Rect, x: f32) -> f32 {
    ((x - fader.left()) / fader.width()).clamp(0.0, 1.0)
}

fn set_plain_if(acc: &impl ParamAccess, i: usize, v: f32) {
    if acc.plain(i) != v {
        acc.set_plain(i, v);
    }
}

pub fn toggle_mute(acc: &impl ParamAccess, part: usize) {
    let i = specs::index(P::Part(part, Pp::Mute));
    acc.set_plain(i, if acc.plain(i) >= 0.5 { 0.0 } else { 1.0 });
}

/// Solo `part`. Solos add up; an `exclusive` solo (Cmd/Ctrl-click) clears the others.
pub fn toggle_solo(acc: &impl ParamAccess, part: usize, exclusive: bool) {
    let i = specs::index(P::Part(part, Pp::Solo));
    let now = acc.plain(i) < 0.5;
    if exclusive {
        for k in (0..PARTS).filter(|&k| k != part) {
            set_plain_if(acc, specs::index(P::Part(k, Pp::Solo)), 0.0);
        }
    }
    acc.set_plain(i, if now { 1.0 } else { 0.0 });
}

/// `part`'s sound, as the clipboard and "save part" hold it.
pub fn copy_part(acc: &impl ParamAccess, part: usize) -> PartPreset {
    let mut values: Vec<f32> = Pp::ALL.iter().map(|&pp| acc.plain(specs::index(P::Part(part, pp)))).collect();
    values.extend((0..MACROS).map(|m| acc.norm(specs::index(P::Macro(part, m)))));
    PartPreset { name: String::new(), values }
}

/// Put a sound on `part` (paste, or load a part preset), keeping its placement.
pub fn paste_part(acc: &impl ParamAccess, part: usize, sound: &PartPreset) {
    for pp in Pp::ALL.into_iter().filter(|pp| !pp.is_placement()) {
        set_plain_if(acc, specs::index(P::Part(part, pp)), sound.get(pp));
    }
    for m in 0..MACROS {
        let i = specs::index(P::Macro(part, m));
        acc.begin(i);
        acc.set_norm(i, sound.values[PP_COUNT + m]);
        acc.end(i);
    }
}

/// Reset `part`'s sound to the defaults (the default engine and its macros), keeping
/// its placement: on, channel, ranges, mute and solo (D16).
pub fn init_part(acc: &impl ParamAccess, part: usize) {
    let mut values: Vec<f32> = Pp::ALL.iter().map(|&pp| specs::spec(P::Part(part, pp)).default).collect();
    values.extend(synth_core::EngineKind::default().default_macros());
    paste_part(acc, part, &PartPreset { name: String::new(), values });
}

/// A small square toggle with a letter (M, S).
fn toggle(ui: &mut egui::Ui, id: egui::Id, r: Rect, letter: &str, on: bool, color: Color32, tip: &str) -> egui::Response {
    let resp = ui.interact(r, id, Sense::click()).on_hover_text(tip);
    let p = ui.painter();
    let fill = if on { color } else if resp.hovered() { theme::TRACK } else { theme::KNOB_BODY };
    p.rect_filled(r, CornerRadius::same(4), fill);
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0_f32, if on { color } else { theme::CARD_BORDER }), egui::StrokeKind::Inside);
    p.text(r.center(), egui::Align2::CENTER_CENTER, letter, theme::mono(9.0), if on { theme::BG } else { theme::MUTED });
    resp
}

fn row(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, part: usize, r: Rect, any_solo: bool) {
    let color = theme::part_accent(part);
    let l = RowLayout::new(r);
    let on_i = specs::index(P::Part(part, Pp::On));
    let on = acc.plain(on_i) >= 0.5;
    let muted = acc.plain(specs::index(P::Part(part, Pp::Mute))) >= 0.5;
    let soloed = acc.plain(specs::index(P::Part(part, Pp::Solo))) >= 0.5;
    let heard = on && !muted && (!any_solo || soloed);
    let selected = gui.part == part;

    let resp = ui.interact(r, egui::Id::new(("part-row", part)), Sense::click());
    let dot = ui.interact(l.dot, egui::Id::new(("part-on", part)), Sense::click());
    let mute = toggle(ui, egui::Id::new(("part-mute", part)), l.mute, "M", muted, theme::ROSE, "Mute: silence this part (its notes keep playing)");
    let solo = toggle(ui, egui::Id::new(("part-solo", part)), l.solo, "S", soloed, theme::AMBER, "Solo: hear only soloed parts. Cmd/Ctrl-click: solo only this one");
    let level_i = specs::index(P::Part(part, Pp::Level));
    let fader = ui.interact(l.fader.expand2(vec2(0.0, 4.0)), egui::Id::new(("part-level", part)), Sense::click_and_drag());
    if dot.clicked() {
        acc.set_plain(on_i, if on { 0.0 } else { 1.0 });
    } else if mute.clicked() {
        toggle_mute(acc, part);
    } else if solo.clicked() {
        toggle_solo(acc, part, ui.input(|i| i.modifiers.command));
    } else if fader.double_clicked() {
        acc.set_norm_gesture(level_i, acc.default_norm(level_i));
    } else if fader.drag_started() || fader.clicked() {
        acc.begin(level_i);
    } else if resp.clicked() {
        gui.part = part;
    }
    if fader.dragged() || fader.drag_started() || fader.clicked() {
        if let Some(pos) = fader.interact_pointer_pos() {
            acc.set_norm(level_i, fader_norm(l.fader, pos.x));
        }
    }
    if fader.drag_stopped() || fader.clicked() {
        acc.end(level_i);
    }

    let p = ui.painter();
    if selected || resp.hovered() {
        p.rect_filled(r, CornerRadius::same(6), alpha(color, if selected { 0.14 } else { 0.06 }));
    }
    if selected {
        p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, 4.0), vec2(2.0, r.height() - 8.0)), CornerRadius::same(1), color);
    }
    // the power dot: filled when on
    let dot_c = l.dot.center();
    if on {
        p.circle_filled(dot_c, 6.0, alpha(color, 0.2));
        p.circle_filled(dot_c, 3.5, color);
    } else {
        p.circle_stroke(dot_c, 3.5, Stroke::new(1.2_f32, theme::DIM));
    }
    let text_c = if heard { theme::TEXT } else { theme::DIM };
    let engine = specs::engine_of(&|i| acc.plain(i), part);
    p.text(pos2(l.name.left() + 2.0, l.name.center().y), egui::Align2::LEFT_CENTER, format!("{}", part + 1), theme::mono(10.0), theme::MUTED);
    p.with_clip_rect(l.name).text(pos2(l.name.left() + 16.0, l.name.center().y), egui::Align2::LEFT_CENTER, engine.info().name, egui::FontId::proportional(12.0), text_c);
    let ch = specs::format(specs::spec(P::Part(part, Pp::Channel)), acc.plain(specs::index(P::Part(part, Pp::Channel))));
    let ch = if ch == "Omni" { "omni".to_string() } else { format!("ch {ch}") };
    p.text(pos2(l.channel.left(), l.channel.center().y), egui::Align2::LEFT_CENTER, ch, theme::mono(9.0), theme::MUTED);

    // the fader: the level as a handle, the peak meter as the fill under it
    let track = Rect::from_center_size(l.fader.center(), vec2(l.fader.width(), 4.0));
    let peak_db = 20.0 * acc.meters().peak(part).max(1e-6).log10();
    let fill = ((peak_db + 60.0) / 60.0).clamp(0.0, 1.0);
    p.rect_filled(track, CornerRadius::same(2), theme::TRACK);
    p.rect_filled(Rect::from_min_size(track.min, vec2(track.width() * fill, track.height())), CornerRadius::same(2), alpha(color, if heard { 1.0 } else { 0.35 }));
    let x = track.left() + track.width() * acc.norm(level_i);
    let handle_c = if fader.hovered() || fader.dragged() { color } else { theme::TEXT };
    p.rect_filled(Rect::from_center_size(pos2(x, track.center().y), vec2(2.0, 10.0)), CornerRadius::same(1), handle_c);
    let voices = acc.meters().voices(part);
    p.text(pos2(l.voices.right() - 4.0, l.voices.center().y), egui::Align2::RIGHT_CENTER, voices.to_string(), theme::mono(9.5), if voices > 0 { color } else { theme::DIM });
    let level_text = specs::format(specs::spec(P::Part(part, Pp::Level)), acc.plain(level_i));
    fader.on_hover_text(format!("Level {level_text}: drag to change, double-click to reset"));

    let resp = resp.on_hover_text(format!(
        "Part {}: {} · {}. Click to edit; the dot switches it on and off; right-click to copy, paste or load a part preset",
        part + 1,
        engine.info().name,
        if on { "on" } else { "off" }
    ));
    resp.context_menu(|ui| part_menu(ui, acc, gui, part));
}

/// Right-click on a row: copy, paste, part presets.
fn part_menu(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, part: usize) {
    ui.set_min_width(170.0);
    ui.label(egui::RichText::new(format!("Part {}", part + 1)).size(10.0).color(theme::DIM));
    if ui.button("Copy part").clicked() {
        gui.clipboard = Some(copy_part(acc, part));
        ui.close_menu();
    }
    if ui.add_enabled(gui.clipboard.is_some(), egui::Button::new("Paste part")).on_hover_text("The sound only: channel, ranges, mute and solo stay").clicked() {
        if let Some(c) = gui.clipboard.clone() {
            paste_part(acc, part, &c);
        }
        ui.close_menu();
    }
    ui.separator();
    ui.menu_button("Load part preset", |ui| {
        let mut pick = None;
        ui.label(egui::RichText::new("Factory").size(10.0).color(theme::DIM));
        for p in &gui.presets.factory_parts {
            if ui.button(&p.name).clicked() {
                pick = Some(p.clone());
            }
        }
        ui.label(egui::RichText::new("User").size(10.0).color(theme::DIM));
        if gui.presets.user_parts.is_empty() {
            ui.label(egui::RichText::new("Nothing saved yet").size(10.5).color(theme::DIM));
        }
        for p in &gui.presets.user_parts {
            if ui.button(&p.name).clicked() {
                pick = Some(p.clone());
            }
        }
        if let Some(p) = pick {
            paste_part(acc, part, &p);
            ui.close_menu();
        }
    });
    if ui.button("Save part as…").clicked() {
        preset_bar::start_part_naming(gui, part);
        ui.close_menu();
    }
    if ui.button("Init part").on_hover_text("Back to a plain sound: channel, ranges, mute and solo stay").clicked() {
        init_part(acc, part);
        ui.close_menu();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::layout::tests::Fake;

    fn plain(acc: &Fake, part: usize, pp: Pp) -> f32 {
        acc.plain(specs::index(P::Part(part, pp)))
    }

    #[test]
    fn mute_toggles_and_solo_adds_up_unless_exclusive() {
        let acc = Fake::default();
        toggle_mute(&acc, 2);
        assert_eq!(plain(&acc, 2, Pp::Mute), 1.0);
        toggle_mute(&acc, 2);
        assert_eq!(plain(&acc, 2, Pp::Mute), 0.0);
        toggle_solo(&acc, 0, false);
        toggle_solo(&acc, 3, false);
        assert_eq!((plain(&acc, 0, Pp::Solo), plain(&acc, 3, Pp::Solo)), (1.0, 1.0), "solos add up");
        toggle_solo(&acc, 5, true);
        let solos: Vec<f32> = (0..PARTS).map(|k| plain(&acc, k, Pp::Solo)).collect();
        assert_eq!(solos, [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0], "an exclusive solo clears the others");
        toggle_solo(&acc, 5, true);
        assert_eq!(plain(&acc, 5, Pp::Solo), 0.0, "and toggles off again");
    }

    #[test]
    fn paste_moves_the_sound_and_keeps_the_placement() {
        let acc = Fake::default();
        acc.set_plain(specs::index(P::Part(0, Pp::Attack)), 0.4);
        acc.set_plain(specs::index(P::Part(0, Pp::Transpose)), -12.0);
        acc.set_plain(specs::index(P::Part(0, Pp::Channel)), 3.0);
        acc.set_plain(specs::index(P::Part(0, Pp::KeyHi)), 59.0);
        acc.set_norm(specs::index(P::Macro(0, 0)), 0.8);
        acc.set_plain(specs::index(P::Part(4, Pp::Channel)), 7.0);
        acc.set_plain(specs::index(P::Part(4, Pp::KeyLo)), 60.0);
        let copied = copy_part(&acc, 0);
        paste_part(&acc, 4, &copied);
        assert!((plain(&acc, 4, Pp::Attack) - 0.4).abs() < 1e-4);
        assert_eq!(plain(&acc, 4, Pp::Transpose), -12.0);
        assert!((acc.norm(specs::index(P::Macro(4, 0))) - 0.8).abs() < 1e-6);
        assert_eq!((plain(&acc, 4, Pp::Channel), plain(&acc, 4, Pp::KeyLo), plain(&acc, 4, Pp::KeyHi)), (7.0, 60.0, 127.0), "placement kept");
    }

    #[test]
    fn the_fader_maps_across_its_width() {
        let fader = Rect::from_min_size(pos2(100.0, 0.0), vec2(40.0, 6.0));
        assert_eq!(fader_norm(fader, 100.0), 0.0);
        assert_eq!(fader_norm(fader, 140.0), 1.0);
        assert_eq!(fader_norm(fader, 120.0), 0.5);
        assert_eq!(fader_norm(fader, 500.0), 1.0);
    }

    #[test]
    fn a_mixer_row_fits_its_controls_without_overlap() {
        let r = Rect::from_min_size(pos2(10.0, 50.0), vec2(216.0, 24.0));
        let l = RowLayout::new(r);
        let parts = [l.dot, l.name, l.channel, l.mute, l.solo, l.fader, l.voices];
        for (i, a) in parts.iter().enumerate() {
            assert!(r.contains_rect(*a), "{i} inside the row: {a:?}");
            for b in &parts[i + 1..] {
                assert!(!a.intersects(*b), "{a:?} overlaps {b:?}");
            }
        }
        assert!(l.name.width() >= 44.0, "room for an engine name");
        assert!(l.mute.width() >= 14.0 && l.fader.width() >= 34.0, "big enough to hit");
    }

    #[test]
    fn init_part_resets_the_sound_and_keeps_the_placement() {
        let acc = Fake::default();
        acc.set_plain(specs::index(P::Part(3, Pp::Attack)), 2.0);
        acc.set_plain(specs::index(P::Part(3, Pp::Mode)), 1.0);
        acc.set_norm(specs::index(P::Macro(3, 0)), 0.9);
        acc.set_plain(specs::index(P::Part(3, Pp::On)), 1.0);
        acc.set_plain(specs::index(P::Part(3, Pp::Channel)), 5.0);
        acc.set_plain(specs::index(P::Part(3, Pp::KeyLo)), 60.0);
        acc.set_plain(specs::index(P::Part(3, Pp::Mute)), 1.0);
        init_part(&acc, 3);
        for pp in Pp::ALL.into_iter().filter(|pp| !pp.is_placement()) {
            let i = specs::index(P::Part(3, pp));
            assert!((acc.norm(i) - acc.default_norm(i)).abs() < 1e-6, "{pp:?} is back to its default");
        }
        assert_eq!(acc.norm(specs::index(P::Macro(3, 0))), synth_core::EngineKind::Sine.default_macros()[0]);
        assert_eq!((plain(&acc, 3, Pp::On), plain(&acc, 3, Pp::Channel), plain(&acc, 3, Pp::KeyLo), plain(&acc, 3, Pp::Mute)), (1.0, 5.0, 60.0, 1.0));
    }
}
