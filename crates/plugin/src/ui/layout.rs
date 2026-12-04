//! The window: a header (wordmark, preset bar, panic), the Spectrogram and Parts
//! cards, the selected part's cards, and the keyboard.
//!
//! Card chrome, chips and knobs follow Spectromorph's look; see `theme.rs`.

use super::knob::Knob;
use super::theme::{self, alpha};
use super::view::Palette;
use super::{keyboard, parts, preset_bar, Gui};
use crate::engine::Meters;
use crate::specs::{self, specs, Gp, Pp, P};
use nih_plug_egui::egui::{self, pos2, vec2, Color32, CornerRadius, Margin, Rect, Sense, Stroke, StrokeKind, UiBuilder};
use synth_core::{EngineKind, Msg};

/// How the UI reads and writes parameters (`i` indexes `specs::specs()`), reads the
/// meters and plays notes. The plugin implements it with nih-plug's `ParamSetter`,
/// the live app with atomics, and the tests with a fake.
pub trait ParamAccess {
    fn norm(&self, i: usize) -> f32;
    fn default_norm(&self, i: usize) -> f32;
    fn begin(&self, i: usize);
    fn set_norm(&self, i: usize, v: f32);
    fn end(&self, i: usize);
    fn meters(&self) -> &Meters;
    /// Play a note or a panic from the UI (on-screen keyboard).
    fn send(&self, msg: Msg);

    /// The plain value of parameter `i`.
    fn plain(&self, i: usize) -> f32 {
        specs::from_norm(&specs()[i], self.norm(i))
    }

    /// Set parameter `i` to a plain value, as one gesture.
    fn set_plain(&self, i: usize, v: f32) {
        self.begin(i);
        self.set_norm(i, specs::to_norm(&specs()[i], v));
        self.end(i);
    }
}

pub const KNOB: f32 = 42.0;
/// Width of one knob in a card.
pub const CELL: f32 = 56.0;
pub const CARD_RADIUS: u8 = 10;
pub const CARD_PAD: f32 = 10.0;
pub const TITLE_H: f32 = 16.0;
const GAP: f32 = 10.0;
/// Width of the Parts card.
const PARTS_W: f32 = 236.0;
/// Width of the frequency labels left of the spectrogram.
const GUTTER: f32 = 28.0;
/// The engine card shows at most this many macros per row.
pub const MACROS_PER_ROW: usize = 8;

/// A card of fixed part parameters (the engine card is built from the engine's macros).
pub struct Card {
    pub title: &'static str,
    pub params: &'static [Pp],
}

pub const VOICE: Card = Card { title: "Voice", params: &[Pp::Attack, Pp::Decay, Pp::Sustain, Pp::Release, Pp::Voices, Pp::BendRange] };
pub const PART: Card = Card { title: "Part", params: &[Pp::Level, Pp::Pan, Pp::Channel] };
/// Part parameters that live elsewhere: the engine chips and the Parts card's power switch.
pub const ELSEWHERE: &[Pp] = &[Pp::Engine, Pp::On];

/// Draw the whole UI. `footer` lets a host add its own bottom bar (the live app's device pickers).
pub fn draw(ctx: &egui::Context, acc: &impl ParamAccess, gui: &mut Gui, footer: Option<&mut dyn FnMut(&mut egui::Ui)>) {
    keyboard::computer_keys(ctx, acc, gui);

    egui::TopBottomPanel::top("header")
        .exact_height(58.0)
        .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(Margin::symmetric(18, 10)))
        .show(ctx, |ui| header(ui, acc, gui));

    if let Some(footer) = footer {
        egui::TopBottomPanel::bottom("footer")
            .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(Margin::symmetric(18, 6)))
            .show(ctx, |ui| footer(ui));
    }

    let engine = specs::engine_of(&|i| acc.plain(i), gui.part);
    egui::TopBottomPanel::bottom("modules")
        .resizable(false)
        .exact_height(2.0 + cards_height(engine) + 8.0 + keyboard::HEIGHT + 12.0)
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin { left: 18, right: 18, top: 2, bottom: 12 }))
        .show(ctx, |ui| {
            gui.cards.clear();
            part_cards(ui, acc, gui);
            ui.add_space(8.0);
            keyboard::show(ui, acc, gui);
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin { left: 18, right: 18, top: 14, bottom: 10 }))
        .show(ctx, |ui| {
            let full = ui.available_rect_before_wrap();
            ui.allocate_rect(full, Sense::hover());
            let spec = Rect::from_min_max(full.min, pos2(full.right() - PARTS_W - GAP, full.bottom()));
            let parts_rect = Rect::from_min_max(pos2(spec.right() + GAP, full.top()), full.max);
            spectrogram_card(ui, gui, spec);
            parts::card(ui, acc, gui, parts_rect);
        });

    preset_bar::naming_dialog(ctx, acc, gui);
}

/// The frame and title row every card shares. Returns the title row.
pub fn card_chrome(p: &egui::Painter, rect: Rect, title: &str, accent: Color32) -> Rect {
    p.rect_filled(rect, CornerRadius::same(CARD_RADIUS), theme::CARD);
    p.rect_stroke(rect, CornerRadius::same(CARD_RADIUS), Stroke::new(1.0_f32, theme::CARD_BORDER), StrokeKind::Inside);
    let row = Rect::from_min_size(rect.min + vec2(CARD_PAD, CARD_PAD - 2.0), vec2(rect.width() - 2.0 * CARD_PAD, TITLE_H));
    title_row(p, row, title, accent);
    row
}

pub fn title_row(p: &egui::Painter, r: Rect, title: &str, accent: Color32) {
    p.circle_filled(pos2(r.left() + 4.0, r.center().y), 6.0, alpha(accent, 0.2));
    p.circle_filled(pos2(r.left() + 4.0, r.center().y), 3.0, accent);
    let t = p.layout_job(theme::spaced(title, 10.0, theme::TEXT, 2.5));
    p.galley(pos2(r.left() + 14.0, r.center().y - t.size().y / 2.0), t, theme::TEXT);
}

fn spectrogram_card(ui: &mut egui::Ui, gui: &mut Gui, rect: Rect) {
    let title = card_chrome(ui.painter(), rect, "Spectrogram", gui.view.accent());
    gui.cards.push(("Spectrogram", rect));
    let left = rect.left() + CARD_PAD + GUTTER;
    let hero = Rect::from_min_max(pos2(left, title.bottom() + 8.0), pos2(rect.right() - CARD_PAD, rect.bottom() - CARD_PAD));
    gui.view.paint_hero(ui, hero, left - 6.0);
    // title row, right side: dB legend and palettes
    ui.scope_builder(UiBuilder::new().max_rect(title).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for pal in Palette::ALL.iter().rev() {
            if small_chip(ui, pal.name(), gui.view.palette() == *pal, gui.view.accent()) {
                gui.view.set_palette(*pal);
            }
        }
        ui.add_space(10.0);
        let (r, _) = ui.allocate_exact_size(vec2(118.0, TITLE_H), Sense::hover());
        let p = ui.painter();
        p.text(pos2(r.right(), r.center().y), egui::Align2::RIGHT_CENTER, "0", theme::mono(8.5), theme::DIM);
        gui.view.paint_legend(p, Rect::from_min_max(pos2(r.left() + 24.0, r.center().y - 3.0), pos2(r.right() - 10.0, r.center().y + 3.0)));
        p.text(pos2(r.left() + 20.0, r.center().y), egui::Align2::RIGHT_CENTER, "-96", theme::mono(8.5), theme::DIM);
    });
}

fn header(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui) {
    ui.horizontal_centered(|ui| {
        let word = ui.painter().layout_job(theme::spaced("Synthmorph", 20.0, theme::TEXT, 5.0));
        let (r, _) = ui.allocate_exact_size(word.size() + vec2(0.0, 14.0), Sense::hover());
        let p = ui.painter();
        p.galley(r.min + vec2(1.5, 1.5), word.clone(), alpha(theme::VIOLET, 0.35));
        p.galley(r.min, word, theme::TEXT);
        let tag = p.layout_job(theme::spaced("multi-instrument synth", 8.5, theme::VIOLET, 3.0));
        p.galley(pos2(r.left() + 2.0, r.bottom() - 9.0), tag, theme::VIOLET);

        ui.add_space(22.0);
        preset_bar::show(ui, acc, gui);

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if chip_sized(ui, "Panic", false, theme::ROSE, 22.0, 11.0).on_hover_text("Silence every voice at once").clicked() {
                acc.send(Msg::AllNotesOff);
            }
        });
    });
}

/// The selected part's cards: Engine, Voice, Part, and Master.
fn part_cards(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui) {
    let part = gui.part;
    let accent = theme::part_accent(part);
    let engine = specs::engine_of(&|i| acc.plain(i), part);
    let n_macros = engine.info().macros.len();
    let macro_cols = n_macros.clamp(2, MACROS_PER_ROW);
    let macro_rows = n_macros.div_ceil(MACROS_PER_ROW).max(1);
    let row_h = KNOB_ROW_H;
    let engine_w = 2.0 * CARD_PAD + macro_cols as f32 * CELL;
    let h = cards_height(engine);
    // one row of cards at explicit positions, so every card shares the same top
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    // a child, so the scopes below never move the parent's cursor
    let ui = &mut ui.new_child(UiBuilder::new().max_rect(row));
    let mut x = row.left();
    let mut next = |w: f32| {
        let r = Rect::from_min_size(pos2(x, row.top()), vec2(w, h));
        x += w + GAP;
        r
    };

    // engine: the engine choice, then its macros
    let rect = next(engine_w);
    card_chrome(ui.painter(), rect, &format!("{} · Engine", part + 1), accent);
    gui.cards.push(("Engine", rect));
    let chips = Rect::from_min_size(rect.min + vec2(CARD_PAD, CARD_PAD + TITLE_H + 4.0), vec2(engine_w - 2.0 * CARD_PAD, 20.0));
    ui.scope_builder(UiBuilder::new().max_rect(chips).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 3.0;
        for k in EngineKind::ALL {
            if small_chip_tip(ui, k.info().name, k == engine, accent, k.info().blurb) && k != engine {
                set_engine(acc, part, k);
            }
        }
    });
    if n_macros == 0 {
        ui.painter().text(pos2(rect.left() + CARD_PAD, chips.bottom() + 14.0), egui::Align2::LEFT_CENTER, "No controls", egui::FontId::proportional(10.0), theme::DIM);
    }
    for r in 0..macro_rows {
        let top = chips.bottom() + 6.0 + r as f32 * row_h;
        let knobs = Rect::from_min_size(pos2(rect.left() + CARD_PAD, top), vec2(engine_w - 2.0 * CARD_PAD, row_h));
        ui.scope_builder(UiBuilder::new().max_rect(knobs).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for m in r * MACROS_PER_ROW..((r + 1) * MACROS_PER_ROW).min(n_macros) {
                let i = specs::index(P::Macro(part, m));
                let label = specs::macro_label(engine, m).unwrap_or("");
                let text = specs::macro_text(engine, m, acc.norm(i));
                let default = engine.info().macros[m].default_norm();
                knob_raw(ui, acc, i, label, &text, default, accent);
            }
        });
    }
    for card in [&VOICE, &PART] {
        let rect = next(card_width(card.params.len()));
        param_card(ui, acc, gui, card.title, card.params.iter().map(|&pp| P::Part(part, pp)), rect, accent);
    }
    let rect = next(card_width(1));
    param_card(ui, acc, gui, "Master", [P::Global(Gp::Master)].into_iter(), rect, theme::WHITE);
}

/// Height of one row of knobs (knob, label and value).
const KNOB_ROW_H: f32 = KNOB + 32.0;

/// Height of the part cards: the engine card's chips plus its rows of macros.
pub fn cards_height(engine: EngineKind) -> f32 {
    let rows = engine.info().macros.len().div_ceil(MACROS_PER_ROW).max(1);
    CARD_PAD + TITLE_H + 6.0 + 22.0 + rows as f32 * KNOB_ROW_H + CARD_PAD
}

/// Switch `part` to `engine`, with the engine's macro defaults (one gesture per parameter).
pub fn set_engine(acc: &impl ParamAccess, part: usize, engine: EngineKind) {
    acc.set_plain(specs::index(P::Part(part, Pp::Engine)), engine.index() as f32);
    for (m, v) in engine.default_macros().into_iter().enumerate() {
        let i = specs::index(P::Macro(part, m));
        acc.begin(i);
        acc.set_norm(i, v);
        acc.end(i);
    }
}

fn param_card(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, title: &'static str, params: impl Iterator<Item = P>, rect: Rect, accent: Color32) {
    card_chrome(ui.painter(), rect, title, accent);
    gui.cards.push((title, rect));
    let knobs = Rect::from_min_max(pos2(rect.left() + CARD_PAD, rect.top() + CARD_PAD + TITLE_H + 6.0), rect.max - vec2(CARD_PAD, CARD_PAD));
    ui.scope_builder(UiBuilder::new().max_rect(knobs).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for p in params {
            let i = specs::index(p);
            let s = &specs()[i];
            let text = specs::format(s, acc.plain(i));
            knob_raw(ui, acc, i, s.label, &text, acc.default_norm(i), accent);
        }
    });
}

pub fn card_width(knobs: usize) -> f32 {
    2.0 * CARD_PAD + knobs.max(1) as f32 * CELL
}

/// A knob wired to parameter `i`.
pub fn knob_raw(ui: &mut egui::Ui, acc: &impl ParamAccess, i: usize, label: &str, text: &str, default: f32, accent: Color32) {
    let s = &specs()[i];
    let center = (s.min < 0.0 && s.max > 0.0).then(|| specs::to_norm(s, 0.0));
    let ev = Knob { norm: acc.norm(i), default, center, label, value_text: text, accent, diameter: KNOB, cell_width: CELL }.show(ui);
    if ev.started {
        acc.begin(i);
    }
    if let Some(v) = ev.value {
        acc.set_norm(i, v);
    }
    if ev.stopped {
        acc.end(i);
    }
}

pub fn label(ui: &mut egui::Ui, text: &str) {
    ui.label(theme::spaced(text, 9.0, theme::DIM, 1.5));
}

/// A small pill toggle. Returns true when clicked.
pub fn chip(ui: &mut egui::Ui, text: &str, selected: bool, accent: Color32) -> bool {
    chip_sized(ui, text, selected, accent, 22.0, 11.0).clicked()
}

pub fn small_chip(ui: &mut egui::Ui, text: &str, selected: bool, accent: Color32) -> bool {
    chip_sized(ui, text, selected, accent, 17.0, 9.5).clicked()
}

pub fn small_chip_tip(ui: &mut egui::Ui, text: &str, selected: bool, accent: Color32, tip: &str) -> bool {
    chip_sized(ui, text, selected, accent, 17.0, 9.5).on_hover_text(tip).clicked()
}

pub fn chip_sized(ui: &mut egui::Ui, text: &str, selected: bool, accent: Color32, h: f32, size: f32) -> egui::Response {
    let rt = egui::RichText::new(text).size(size).color(if selected { theme::BG } else { theme::MUTED });
    let mut b = egui::Button::new(rt).corner_radius(CornerRadius::same((h / 2.0) as u8)).min_size(vec2(0.0, h));
    b = if selected { b.fill(accent).stroke(Stroke::new(1.0_f32, accent)) } else { b.fill(theme::CARD).stroke(Stroke::new(1.0_f32, theme::CARD_BORDER)) };
    ui.scope(|ui| {
        if h < 20.0 {
            ui.spacing_mut().button_padding = vec2(7.0, 1.0);
        }
        ui.add(b)
    })
    .inner
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::cell::RefCell;
    use synth_core::engine::MACROS;

    /// A host for UI tests: values in a list, notes recorded.
    pub struct Fake {
        pub values: RefCell<Vec<f32>>,
        pub sent: RefCell<Vec<Msg>>,
        meters: Meters,
    }

    impl Default for Fake {
        fn default() -> Self {
            Self { values: RefCell::new(specs().iter().map(|s| specs::to_norm(s, s.default)).collect()), sent: RefCell::default(), meters: Meters::default() }
        }
    }

    impl ParamAccess for Fake {
        fn norm(&self, i: usize) -> f32 {
            self.values.borrow()[i]
        }
        fn default_norm(&self, i: usize) -> f32 {
            specs::to_norm(&specs()[i], specs()[i].default)
        }
        fn begin(&self, _: usize) {}
        fn set_norm(&self, i: usize, v: f32) {
            self.values.borrow_mut()[i] = v;
        }
        fn end(&self, _: usize) {}
        fn meters(&self) -> &Meters {
            &self.meters
        }
        fn send(&self, msg: Msg) {
            self.sent.borrow_mut().push(msg);
        }
    }

    #[test]
    fn every_param_has_exactly_one_home() {
        for s in specs() {
            let n = match s.p {
                P::Global(Gp::Master) => 1,
                P::Part(_, pp) => [&VOICE, &PART].iter().filter(|c| c.params.contains(&pp)).count() + ELSEWHERE.contains(&pp) as usize,
                // macros live on the engine card
                P::Macro(_, m) => (m < MACROS) as usize,
            };
            assert_eq!(n, 1, "{}", s.id);
        }
    }

    #[test]
    fn the_widest_card_row_fits_the_window() {
        let engine = 2.0 * CARD_PAD + MACROS_PER_ROW as f32 * CELL;
        let row = engine + card_width(VOICE.params.len()) + card_width(PART.params.len()) + card_width(1) + 3.0 * GAP;
        assert!(row <= crate::EDITOR_SIZE.0 as f32 - 36.0, "{row}");
    }

    #[test]
    fn the_whole_ui_draws_headless_and_records_its_cards() {
        let acc = Fake::default();
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        let ctx = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(crate::EDITOR_SIZE.0 as f32, crate::EDITOR_SIZE.1 as f32))), ..Default::default() };
        let _ = ctx.run(input, |ctx| draw(ctx, &acc, &mut gui, None));
        let _ = ctx.run(egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(crate::EDITOR_SIZE.0 as f32, crate::EDITOR_SIZE.1 as f32))), ..Default::default() }, |ctx| draw(ctx, &acc, &mut gui, None));
        let titles: Vec<&str> = gui.card_rects().iter().map(|c| c.0).collect();
        for t in ["Spectrogram", "Parts", "Engine", "Voice", "Part", "Master", "Keyboard"] {
            assert!(titles.contains(&t), "{t} missing from {titles:?}");
        }
        let rect = |t: &str| gui.card_rects().into_iter().find(|c| c.0 == t).unwrap().1;
        assert!(rect("Keyboard").top() >= rect("Engine").bottom(), "the keyboard sits below the cards");
        assert!(rect("Engine").top() >= rect("Spectrogram").bottom(), "the cards sit below the spectrogram");
        for (t, r) in gui.card_rects() {
            assert!(r.right() <= crate::EDITOR_SIZE.0 as f32 + 0.5, "{t} overflows: {r:?}");
        }
    }

    #[test]
    fn switching_engine_resets_its_macros() {
        let acc = Fake::default();
        let i = specs::index(P::Macro(3, 0));
        acc.set_norm(i, 0.9);
        set_engine(&acc, 3, EngineKind::Sine);
        assert_eq!(acc.norm(i), EngineKind::Sine.default_macros()[0]);
    }
}
