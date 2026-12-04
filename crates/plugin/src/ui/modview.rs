//! The Mod view: the selected part's modulation, swapped in for the Voice, Part, Range
//! and Master cards by the Play / Mod switch (D25). Three cards: Envelopes (Env 1 and
//! Env 2), LFOs (LFO 1 and LFO 2, with the Tempo they sync to) and the Matrix (eight
//! slots: source → destination, with a bipolar amount bar).
//!
//! Destinations name the engine's own macros ("Tone"), and a Pitch amount reads in
//! semitones.

use super::layout::{card_chrome, knob_raw, ParamAccess, CARD_PAD, CELL, KNOB_ROW_H, TITLE_H};
use super::theme::{self, alpha};
use super::Gui;
use crate::specs::{self, specs, Gp, Pp, P};
use nih_plug_egui::egui::{self, pos2, vec2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind};
use synth_core::modulation::{Dest, Source, DESTS, PITCH_RANGE, ROUTES};
use synth_core::EngineInfo;

/// A card of knob rows, each row tagged ("1", "2") at its left.
pub struct ModCard {
    pub title: &'static str,
    /// Row tag, then the params of that row: `(tag, k)` with `params(k)`.
    pub rows: [(&'static str, [Pp; 4]); 2],
}

impl ModCard {
    pub fn contains(&self, pp: Pp) -> bool {
        self.rows.iter().any(|r| r.1.contains(&pp))
    }
}

pub const ENVELOPES: ModCard = ModCard {
    title: "Envelopes",
    rows: [("1", [Pp::env(0, 0), Pp::env(0, 1), Pp::env(0, 2), Pp::env(0, 3)]), ("2", [Pp::env(1, 0), Pp::env(1, 1), Pp::env(1, 2), Pp::env(1, 3)])],
};
pub const LFOS: ModCard = ModCard {
    title: "LFOs",
    rows: [("1", [Pp::lfo(0, 0), Pp::lfo(0, 1), Pp::lfo(0, 2), Pp::lfo(0, 3)]), ("2", [Pp::lfo(1, 0), Pp::lfo(1, 1), Pp::lfo(1, 2), Pp::lfo(1, 3)])],
};
pub const CARDS: [&ModCard; 2] = [&ENVELOPES, &LFOS];
/// Global params at home in the Mod view: Tempo, in the LFOs card's title row.
pub const GLOBALS: [Gp; 1] = [Gp::Tempo];

/// Is `pp` a matrix slot's source, destination or amount?
pub fn in_matrix(pp: Pp) -> bool {
    (0..ROUTES).any(|k| (0..3).any(|f| Pp::route(k, f) == pp))
}

/// Width taken by a row's tag.
const TAG_W: f32 = 14.0;
/// The narrowest the Matrix card may be (its rows need this much).
pub const MATRIX_MIN_W: f32 = 2.0 * CARD_PAD + SRC_W + DEST_W + AMOUNT_MIN_W + 2.0 * ROW_GAP;
const SRC_W: f32 = 62.0;
const DEST_W: f32 = 70.0;
const AMOUNT_MIN_W: f32 = 64.0;
/// The Matrix card stops growing here (its amount bars would only get longer).
pub const MATRIX_MAX_W: f32 = 2.0 * CARD_PAD + SRC_W + DEST_W + 200.0 + 2.0 * ROW_GAP;
const ROW_GAP: f32 = 4.0;

pub fn mod_card_width() -> f32 {
    2.0 * CARD_PAD + TAG_W + 4.0 * CELL
}

/// What a destination is called on this engine: its macros by name.
pub fn dest_label(info: &EngineInfo, d: Dest) -> String {
    match d {
        Dest::Macro(m) => info.macros.get(m as usize).map_or_else(|| format!("M{}", m + 1), |s| s.name.to_string()),
        d => d.name().to_string(),
    }
}

/// The destinations offered for this engine: Off, its macros, then the part's own.
pub fn dest_choices(info: &EngineInfo) -> Vec<Dest> {
    let mut v = vec![Dest::Off];
    v.extend((0..info.macros.len()).map(|m| Dest::Macro(m as u8)));
    v.extend([Dest::Level, Dest::Pan, Dest::Pitch, Dest::Attack, Dest::Decay, Dest::Release]);
    v
}

/// An amount as text: semitones for Pitch, percent for the rest.
pub fn amount_text(d: Dest, amount: f32) -> String {
    match d {
        Dest::Pitch => format!("{:+.1}st", amount * PITCH_RANGE),
        _ => format!("{:+.0}%", amount * 100.0),
    }
}

/// The amount (-1..1) for a pointer at `x` on the amount bar.
pub fn amount_at(bar: Rect, x: f32) -> f32 {
    (((x - bar.left()) / bar.width()) * 2.0 - 1.0).clamp(-1.0, 1.0)
}

/// Draw the Mod view's cards in `row`, after the Engine card ending at `x`. Pushes
/// their rects into `gui.cards`.
pub fn cards(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, info: &EngineInfo, row: Rect, mut x: f32, gap: f32) {
    let accent = theme::part_accent(gui.part);
    let part = gui.part;
    for card in CARDS {
        let rect = Rect::from_min_size(pos2(x, row.top()), vec2(mod_card_width(), row.height()));
        mod_card(ui, acc, gui, card, part, rect, accent);
        x += rect.width() + gap;
    }
    let w = (row.right() - x).min(MATRIX_MAX_W);
    let rect = Rect::from_min_size(pos2(x, row.top()), vec2(w, row.height()));
    matrix(ui, acc, gui, info, part, rect, accent);
}

fn mod_card(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, card: &ModCard, part: usize, rect: Rect, accent: Color32) {
    let title = card_chrome(ui.painter(), rect, card.title, accent);
    gui.cards.push((card.title, rect));
    if card.title == LFOS.title {
        tempo(ui, acc, Rect::from_min_max(pos2(title.right() - 74.0, title.top()), title.max), accent);
    }
    for (r, (tag, params)) in card.rows.iter().enumerate() {
        let top = rect.top() + CARD_PAD + TITLE_H + 6.0 + r as f32 * KNOB_ROW_H;
        let left = rect.left() + CARD_PAD;
        ui.painter().text(pos2(left + 3.0, top + 23.0), egui::Align2::LEFT_CENTER, *tag, theme::mono(10.0), alpha(accent, 0.8));
        let knobs = Rect::from_min_size(pos2(left + TAG_W, top), vec2(4.0 * CELL, KNOB_ROW_H));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(knobs).layout(egui::Layout::left_to_right(egui::Align::Min)));
        child.spacing_mut().item_spacing.x = 0.0;
        for &pp in params {
            let p = P::Part(part, pp);
            let i = specs::index(p);
            let s = &specs()[i];
            let text = specs::format(s, acc.plain(i));
            knob_raw(&mut child, acc, i, s.label, &text, acc.default_norm(i), accent, specs::tip(p));
        }
    }
}

/// The Tempo control: a number to drag up and down (double-click resets).
fn tempo(ui: &mut egui::Ui, acc: &impl ParamAccess, r: Rect, accent: Color32) {
    let i = specs::index(P::Global(Gp::Tempo));
    let resp = ui.interact(r, egui::Id::new("tempo"), Sense::click_and_drag());
    if resp.double_clicked() {
        acc.set_norm_gesture(i, acc.default_norm(i));
    } else {
        if resp.drag_started() {
            acc.begin(i);
        }
        if resp.dragged() {
            let fine = ui.input(|i| i.modifiers.shift);
            let per_px = if fine { 0.1 } else { 0.5 };
            let v = (acc.plain(i) - resp.drag_delta().y * per_px).clamp(specs()[i].min, specs()[i].max);
            acc.set_norm(i, specs::to_norm(&specs()[i], v));
        }
        if resp.drag_stopped() {
            acc.end(i);
        }
    }
    let active = resp.hovered() || resp.dragged();
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(5), if active { alpha(accent, 0.15) } else { theme::KNOB_BODY });
    p.text(r.center(), egui::Align2::CENTER_CENTER, format!("{:.0} BPM", acc.plain(i)), theme::mono(9.5), if active { accent } else { theme::MUTED });
    resp.on_hover_text(format!("{}. Drag up or down (Shift: fine), double-click: 120", specs::tip(P::Global(Gp::Tempo))));
}

fn matrix(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, info: &EngineInfo, part: usize, rect: Rect, accent: Color32) {
    card_chrome(ui.painter(), rect, "Matrix", accent);
    gui.cards.push(("Matrix", rect));
    let top = rect.top() + CARD_PAD + TITLE_H + 6.0;
    let h = ((rect.bottom() - CARD_PAD - top) / ROUTES as f32).floor();
    let inner_w = rect.width() - 2.0 * CARD_PAD;
    let amount_w = inner_w - SRC_W - DEST_W - 2.0 * ROW_GAP;
    let choices = dest_choices(info);
    for k in 0..ROUTES {
        let y = top + k as f32 * h;
        let row = Rect::from_min_size(pos2(rect.left() + CARD_PAD, y), vec2(inner_w, h - 2.0));
        let src_i = specs::index(P::Part(part, Pp::route(k, 0)));
        let dest_i = specs::index(P::Part(part, Pp::route(k, 1)));
        let amt_i = specs::index(P::Part(part, Pp::route(k, 2)));
        let src = Source::from_index(acc.plain(src_i).round().max(0.0) as usize);
        let dest = Dest::from_index((acc.plain(dest_i).round().max(0.0) as usize).min(DESTS - 1));
        let live = src != Source::Off && dest != Dest::Off;
        let src_r = Rect::from_min_size(row.min, vec2(SRC_W, row.height()));
        let dest_r = Rect::from_min_size(pos2(src_r.right() + ROW_GAP, row.top()), vec2(DEST_W, row.height()));
        let bar = Rect::from_min_size(pos2(dest_r.right() + ROW_GAP, row.top()), vec2(amount_w, row.height()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row));
        picker(&mut child, ("mod-src", part, k), src_r, Source::NAMES[src.index()], live, |ui| {
            for (n, name) in Source::NAMES.iter().enumerate() {
                if ui.selectable_label(n == src.index(), *name).clicked() {
                    acc.set_plain(src_i, n as f32);
                }
            }
        })
        .on_hover_text(format!("Slot {}: {}", k + 1, specs::tip(P::Part(part, Pp::route(k, 0)))));
        picker(&mut child, ("mod-dest", part, k), dest_r, &dest_label(info, dest), live, |ui| {
            for d in &choices {
                if ui.selectable_label(*d == dest, dest_label(info, *d)).clicked() {
                    acc.set_plain(dest_i, d.index() as f32);
                }
            }
        })
        .on_hover_text(specs::tip(P::Part(part, Pp::route(k, 1))));
        amount_bar(ui, acc, amt_i, dest, bar, live, accent, ("mod-amt", part, k));
    }
}

/// A small button showing `text` that opens a menu of choices.
fn picker(ui: &mut egui::Ui, id: (&str, usize, usize), r: Rect, text: &str, live: bool, menu: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let resp = ui.interact(r, egui::Id::new(id), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), if resp.hovered() { theme::TRACK } else { theme::KNOB_BODY });
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0_f32, theme::CARD_BORDER), StrokeKind::Inside);
    let color = if live { theme::TEXT } else { theme::DIM };
    p.with_clip_rect(r.shrink(2.0)).text(pos2(r.left() + 6.0, r.center().y), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(10.5), color);
    let popup = ui.make_persistent_id(id);
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    egui::popup_below_widget(ui, popup, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_min_width(r.width().max(90.0));
        menu(ui);
    });
    resp
}

/// The amount as a bar from the centre: drag sideways, double-click for 0.
#[allow(clippy::too_many_arguments)]
fn amount_bar(ui: &mut egui::Ui, acc: &impl ParamAccess, i: usize, dest: Dest, r: Rect, live: bool, accent: Color32, id: (&str, usize, usize)) {
    let resp = ui.interact(r, egui::Id::new(id), Sense::click_and_drag());
    if resp.double_clicked() {
        acc.set_norm_gesture(i, acc.default_norm(i));
    } else {
        if resp.drag_started() || resp.clicked() {
            acc.begin(i);
        }
        if resp.dragged() || resp.drag_started() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let fine = ui.input(|i| i.modifiers.shift);
                let v = if fine && resp.dragged() { (acc.plain(i) + resp.drag_delta().x / r.width() * 0.4).clamp(-1.0, 1.0) } else { amount_at(r, pos.x) };
                acc.set_norm(i, specs::to_norm(&specs()[i], v));
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            acc.end(i);
        }
    }
    let amount = acc.plain(i);
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(4), theme::KNOB_BODY);
    let c = r.center().x;
    let x = c + amount * r.width() / 2.0;
    let fill = Rect::from_min_max(pos2(c.min(x), r.top() + 3.0), pos2(c.max(x), r.bottom() - 3.0));
    p.rect_filled(fill, CornerRadius::same(2), alpha(accent, if live { 0.55 } else { 0.2 }));
    p.line_segment([pos2(c, r.top() + 2.0), pos2(c, r.bottom() - 2.0)], Stroke::new(1.0_f32, theme::CARD_BORDER));
    let text_c = if resp.hovered() || resp.dragged() { theme::WHITE } else if live { theme::TEXT } else { theme::DIM };
    // the value sits on the empty side of the bar, so the fill never covers it
    let (at, align) = if amount >= 0.0 { (pos2(c - 6.0, r.center().y), egui::Align2::RIGHT_CENTER) } else { (pos2(c + 6.0, r.center().y), egui::Align2::LEFT_CENTER) };
    p.text(at, align, amount_text(dest, amount), theme::mono(9.5), text_c);
    resp.on_hover_text("Amount: drag sideways (Shift: fine), double-click for none");
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth_core::EngineKind;

    #[test]
    fn destinations_name_the_engines_macros() {
        let sine = EngineKind::Sine.info();
        let names: Vec<String> = dest_choices(sine).into_iter().map(|d| dest_label(sine, d)).collect();
        assert_eq!(names, ["Off", "Tone", "Fine", "Level", "Pan", "Pitch", "Attack", "Decay", "Release"]);
        assert_eq!(dest_label(sine, Dest::Macro(9)), "M10", "a macro the engine doesn't name");
        assert_eq!(dest_choices(&crate::ui::WIDE_TEST_ENGINE).len(), 1 + 16 + 6);
    }

    #[test]
    fn a_pitch_amount_reads_in_semitones() {
        assert_eq!(amount_text(Dest::Pitch, 1.0 / 12.0), "+1.0st");
        assert_eq!(amount_text(Dest::Pitch, -1.0), "-12.0st");
        assert_eq!(amount_text(Dest::Macro(0), 0.5), "+50%");
        assert_eq!(amount_text(Dest::Level, -0.25), "-25%");
    }

    #[test]
    fn the_amount_bar_is_centred_on_zero() {
        let bar = Rect::from_min_size(pos2(100.0, 0.0), vec2(80.0, 16.0));
        assert_eq!(amount_at(bar, 140.0), 0.0);
        assert_eq!(amount_at(bar, 100.0), -1.0);
        assert_eq!(amount_at(bar, 180.0), 1.0);
        assert_eq!(amount_at(bar, 500.0), 1.0);
        assert_eq!(amount_at(bar, 160.0), 0.5);
    }
}
