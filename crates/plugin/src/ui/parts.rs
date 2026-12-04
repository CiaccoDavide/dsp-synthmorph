//! The Parts card: one row per part with its colour, engine, channel, voices and a
//! level meter. Click a row to edit that part below; the dot switches it on and off.

use super::layout::{card_chrome, ParamAccess, CARD_PAD, TITLE_H};
use super::theme::{self, alpha};
use super::Gui;
use crate::specs::{self, Pp, P};
use nih_plug_egui::egui::{self, pos2, vec2, CornerRadius, Rect, Sense, Stroke};
use synth_core::PARTS;

pub fn card(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, rect: Rect) {
    let title = card_chrome(ui.painter(), rect, "Parts", theme::part_accent(gui.part));
    gui.cards.push(("Parts", rect));
    let total: usize = (0..PARTS).map(|p| acc.meters().voices(p)).sum();
    ui.painter().text(pos2(title.right(), title.center().y), egui::Align2::RIGHT_CENTER, format!("{total} voices"), theme::mono(9.5), if total > 0 { theme::TEXT } else { theme::DIM });

    let top = title.bottom() + 8.0;
    let row_h = ((rect.bottom() - CARD_PAD - top) / PARTS as f32).clamp(18.0, 30.0);
    for part in 0..PARTS {
        let r = Rect::from_min_size(pos2(rect.left() + CARD_PAD, top + part as f32 * row_h), vec2(rect.width() - 2.0 * CARD_PAD, row_h - 3.0));
        row(ui, acc, gui, part, r);
    }
    let _ = TITLE_H;
}

fn row(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, part: usize, r: Rect) {
    let color = theme::part_accent(part);
    let on_i = specs::index(P::Part(part, Pp::On));
    let on = acc.plain(on_i) >= 0.5;
    let selected = gui.part == part;
    let resp = ui.interact(r, egui::Id::new(("part-row", part)), Sense::click());
    let dot_c = pos2(r.left() + 9.0, r.center().y);
    let dot = ui.interact(Rect::from_center_size(dot_c, vec2(16.0, 16.0)), egui::Id::new(("part-on", part)), Sense::click());
    if dot.clicked() {
        acc.set_plain(on_i, if on { 0.0 } else { 1.0 });
    } else if resp.clicked() {
        gui.part = part;
    }
    let p = ui.painter();
    if selected || resp.hovered() {
        p.rect_filled(r, CornerRadius::same(6), alpha(color, if selected { 0.14 } else { 0.06 }));
    }
    if selected {
        p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, 4.0), vec2(2.0, r.height() - 8.0)), CornerRadius::same(1), color);
    }
    // the power dot: filled when on
    if on {
        p.circle_filled(dot_c, 6.0, alpha(color, 0.2));
        p.circle_filled(dot_c, 3.5, color);
    } else {
        p.circle_stroke(dot_c, 3.5, Stroke::new(1.2_f32, theme::DIM));
    }
    let text_c = if on { theme::TEXT } else { theme::DIM };
    let engine = specs::engine_of(&|i| acc.plain(i), part);
    p.text(pos2(r.left() + 22.0, r.center().y), egui::Align2::LEFT_CENTER, format!("{}", part + 1), theme::mono(10.0), theme::MUTED);
    p.text(pos2(r.left() + 36.0, r.center().y), egui::Align2::LEFT_CENTER, engine.info().name, egui::FontId::proportional(12.0), text_c);
    let ch = specs::format(specs::spec(P::Part(part, Pp::Channel)), acc.plain(specs::index(P::Part(part, Pp::Channel))));
    let ch = if ch == "Omni" { "omni".to_string() } else { format!("ch {ch}") };
    p.text(pos2(r.left() + 118.0, r.center().y), egui::Align2::LEFT_CENTER, ch, theme::mono(9.0), theme::MUTED);
    // the meter: peak level as a bar, voices as a number
    let voices = acc.meters().voices(part);
    let peak_db = 20.0 * acc.meters().peak(part).max(1e-6).log10();
    let fill = ((peak_db + 60.0) / 60.0).clamp(0.0, 1.0);
    let bar = Rect::from_min_size(pos2(r.right() - 58.0, r.center().y - 2.0), vec2(36.0, 4.0));
    p.rect_filled(bar, CornerRadius::same(2), theme::TRACK);
    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * fill, bar.height())), CornerRadius::same(2), color);
    p.text(pos2(r.right() - 4.0, r.center().y), egui::Align2::RIGHT_CENTER, voices.to_string(), theme::mono(9.5), if voices > 0 { color } else { theme::DIM });
    resp.on_hover_text(format!("Part {}: {} · {}. Click to edit; the dot switches it on and off", part + 1, engine.info().name, if on { "on" } else { "off" }));
}
