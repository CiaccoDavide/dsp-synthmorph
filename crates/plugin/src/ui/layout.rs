//! The window: a header (wordmark, preset bar, panic), the Spectrogram and Parts
//! cards, the selected part's cards, and the keyboard.
//!
//! Card chrome, chips and knobs follow Spectromorph's look; see `theme.rs`.

use super::knob::Knob;
use super::skins::{self, Fill, Ornament, Skin};
use super::theme::{self, alpha};
use super::view::Palette;
use super::{keyboard, parts, preset_bar, Gui, Page};
use crate::engine::Meters;
use crate::specs::{self, specs, Gp, Pp, P};
use nih_plug_egui::egui::{self, pos2, vec2, Color32, CornerRadius, Margin, Rect, Sense, Stroke, StrokeKind, UiBuilder};
use synth_core::{EngineInfo, EngineKind, Msg};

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
        self.set_norm_gesture(i, specs::to_norm(&specs()[i], v));
    }

    /// Set parameter `i` to a normalized value, as one gesture.
    fn set_norm_gesture(&self, i: usize, v: f32) {
        self.begin(i);
        self.set_norm(i, v);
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
/// The engine card shows at most this many macros per row (D19).
pub const MACROS_PER_ROW: usize = 6;

/// A card of fixed part parameters in rows of knobs (the engine card is built from the
/// engine's macros).
pub struct Card {
    pub title: &'static str,
    pub rows: &'static [&'static [Pp]],
}

impl Card {
    pub fn contains(&self, pp: Pp) -> bool {
        self.rows.iter().any(|r| r.contains(&pp))
    }

    /// Knobs in the widest row.
    pub fn columns(&self) -> usize {
        self.rows.iter().map(|r| r.len()).max().unwrap_or(1)
    }
}

/// Every card has room for this many rows of knobs.
pub const CARD_ROWS: usize = 2;

pub const VOICE: Card = Card {
    title: "Voice",
    rows: &[&[Pp::Attack, Pp::Decay, Pp::Sustain, Pp::Release, Pp::Voices], &[Pp::Mode, Pp::Glide, Pp::GlideMode, Pp::VelCurve, Pp::Transpose]],
};
pub const PART: Card = Card { title: "Part", rows: &[&[Pp::Level, Pp::Pan, Pp::Channel], &[Pp::BendRange, Pp::Mpe, Pp::MpeBend]] };
/// The keys and velocities the part answers to: splits and layers.
pub const RANGE: Card = Card { title: "Range", rows: &[&[Pp::KeyLo, Pp::KeyHi], &[Pp::VelLo, Pp::VelHi]] };
/// The fixed-parameter cards, left to right after the Engine card.
pub const CARDS: [&Card; 3] = [&VOICE, &PART, &RANGE];
/// The global parameters, one per row.
pub const MASTER: &[&[Gp]] = &[&[Gp::Master], &[Gp::Tune]];
/// The Master card is one knob wide, plus room for its title.
pub const MASTER_W: f32 = 2.0 * CARD_PAD + CELL + 28.0;
/// Part parameters that live elsewhere: the engine chips, and the Parts card's power
/// dot, Mute and Solo. (The Parts card's level fader mirrors the Level knob, its home.)
pub const ELSEWHERE: &[Pp] = &[Pp::Engine, Pp::On, Pp::Mute, Pp::Solo];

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

    acc.meters().set_part_colours(gui.view.part_colours);
    let n_macros = engine_info(acc, gui).macros.len();
    egui::TopBottomPanel::bottom("modules")
        .resizable(false)
        .exact_height(2.0 + STRIP_H + cards_height(n_macros) + 8.0 + keyboard::HEIGHT + 12.0)
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin { left: 18, right: 18, top: 2, bottom: 12 }))
        .show(ctx, |ui| {
            gui.cards.clear();
            view_switch(ui, gui);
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

/// The engine the selected part's cards show.
pub fn engine_info(acc: &impl ParamAccess, gui: &Gui) -> &'static EngineInfo {
    gui.engine_override.unwrap_or_else(|| specs::engine_of(&|i| acc.plain(i), gui.part).info())
}

/// The Engine card's title: the part number and what it plays ("1 · Sine").
pub fn engine_title(part: usize, info: &EngineInfo) -> String {
    format!("{} · {}", part + 1, info.name)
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
    title_row_in(p, r, title, accent, theme::TEXT);
}

fn title_row_in(p: &egui::Painter, r: Rect, title: &str, accent: Color32, text: Color32) {
    p.circle_filled(pos2(r.left() + 4.0, r.center().y), 6.0, alpha(accent, 0.2));
    p.circle_filled(pos2(r.left() + 4.0, r.center().y), 3.0, accent);
    let t = p.layout_job(theme::spaced(title, 10.0, text, 2.5));
    p.galley(pos2(r.left() + 14.0, r.center().y - t.size().y / 2.0), t, text);
}

/// The Engine card's frame in its engine's skin (D53): the fill and ornaments, a thin
/// inner edge and the title dot in the part's colour. Returns the title row.
pub fn card_chrome_skinned(p: &egui::Painter, rect: Rect, title: &str, part_accent: Color32, skin: &Skin) -> Rect {
    let radius = CornerRadius::same(CARD_RADIUS);
    match skin.fill {
        Fill::Solid(c) => {
            p.rect_filled(rect, radius, c);
        }
        Fill::Gradient(top, bottom) => {
            // rounded ends in each stop, a vertical gradient between them
            let rr = CARD_RADIUS as f32;
            p.rect_filled(rect, radius, bottom);
            let cap = Rect::from_min_size(rect.min, vec2(rect.width(), rr * 2.0));
            p.rect_filled(cap, CornerRadius { nw: CARD_RADIUS, ne: CARD_RADIUS, sw: 0, se: 0 }, top);
            let band = Rect::from_min_max(pos2(rect.left(), rect.top() + rr), pos2(rect.right(), rect.bottom() - rr));
            let mut mesh = egui::Mesh::default();
            mesh.colored_vertex(band.left_top(), top);
            mesh.colored_vertex(band.right_top(), top);
            mesh.colored_vertex(band.left_bottom(), bottom);
            mesh.colored_vertex(band.right_bottom(), bottom);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 3, 2);
            p.add(egui::Shape::mesh(mesh));
        }
    }
    let inner = p.with_clip_rect(rect.shrink(1.0));
    for o in skin.ornaments {
        ornament(&inner, rect, o);
    }
    p.rect_stroke(rect, radius, Stroke::new(1.0_f32, skin.border), StrokeKind::Inside);
    p.rect_stroke(rect.shrink(1.0), CornerRadius::same(CARD_RADIUS - 1), Stroke::new(1.0_f32, alpha(part_accent, 0.45)), StrokeKind::Inside);
    let row = Rect::from_min_size(rect.min + vec2(CARD_PAD, CARD_PAD - 2.0), vec2(rect.width() - 2.0 * CARD_PAD, TITLE_H));
    title_row_in(p, row, title, part_accent, skin.title);
    row
}

/// Width a card's title row keeps free on its right for a [`dice_button`].
pub const DICE_W: f32 = 18.0;

/// A dice at the right end of a card's title row `row`. True when clicked.
pub fn dice_button(ui: &mut egui::Ui, row: Rect, id: egui::Id, colour: Color32, tip: &str) -> bool {
    let side = 13.0;
    let r = Rect::from_center_size(pos2(row.right() - side / 2.0, row.center().y), vec2(side, side));
    let resp = ui.interact(r.expand(3.0), id, Sense::click()).on_hover_text(tip);
    let c = if resp.hovered() { colour } else { alpha(colour, 0.55) };
    let p = ui.painter();
    p.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.2_f32, c), StrokeKind::Inside);
    // the five face
    let d = side * 0.27;
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (0.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
        p.circle_filled(r.center() + vec2(x * d, y * d), 1.3, c);
    }
    resp.clicked()
}

/// A small deterministic hash, for ornaments that scatter (grain, stars).
fn scatter(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

fn ornament(p: &egui::Painter, rect: Rect, o: &Ornament) {
    match *o {
        Ornament::WoodCheeks => {
            for x in [rect.left(), rect.right() - 7.0] {
                let r = Rect::from_min_size(pos2(x, rect.top()), vec2(7.0, rect.height()));
                p.rect_filled(r, 0.0, Color32::from_rgb(0x5a, 0x3a, 0x22));
                for k in 0..6 {
                    let gx = r.left() + 1.0 + k as f32 * 1.0;
                    p.line_segment([pos2(gx, r.top()), pos2(gx + 0.5, r.bottom())], Stroke::new(0.6_f32, alpha(Color32::from_rgb(0x2e, 0x1c, 0x10), 0.35 + 0.3 * scatter(k))));
                }
            }
        }
        Ornament::Screws => {
            for (x, y) in [(7.0, 7.0), (rect.width() - 7.0, 7.0), (7.0, rect.height() - 7.0), (rect.width() - 7.0, rect.height() - 7.0)] {
                let c = rect.min + vec2(x, y);
                p.circle_filled(c, 2.6, Color32::from_gray(0x70));
                p.circle_stroke(c, 2.6, Stroke::new(0.6_f32, alpha(Color32::BLACK, 0.5)));
                p.line_segment([c - vec2(1.7, 1.0), c + vec2(1.7, 1.0)], Stroke::new(0.8_f32, Color32::from_gray(0x30)));
            }
        }
        Ornament::Stripe { color, y, h } => {
            let top = if y >= 0.0 { rect.top() + y } else { rect.bottom() + y - h };
            p.rect_filled(Rect::from_min_size(pos2(rect.left() + CARD_PAD, top), vec2(rect.width() - 2.0 * CARD_PAD, h)), 0.0, color);
        }
        Ornament::Grain(color) => {
            let mut y = rect.top() + 2.0;
            let mut i = 0;
            while y < rect.bottom() {
                p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y + 0.5)], Stroke::new(0.7_f32, alpha(color, 0.25 + 0.35 * scatter(i))));
                y += 2.0 + 3.0 * scatter(i + 977);
                i += 1;
            }
        }
        Ornament::Tolex => {
            let step = 4.0;
            let mut x = rect.left() - rect.height();
            while x < rect.right() {
                p.line_segment([pos2(x, rect.bottom()), pos2(x + rect.height(), rect.top())], Stroke::new(0.5_f32, alpha(Color32::WHITE, 0.025)));
                p.line_segment([pos2(x, rect.top()), pos2(x + rect.height(), rect.bottom())], Stroke::new(0.5_f32, alpha(Color32::BLACK, 0.25)));
                x += step;
            }
        }
        Ornament::Grid(color) => {
            let step = 6.0;
            let mut x = rect.left();
            while x < rect.right() {
                p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0_f32, color));
                x += step;
            }
            let mut y = rect.top();
            while y < rect.bottom() {
                p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0_f32, color));
                y += step;
            }
        }
        Ornament::Scanlines => {
            let mut y = rect.top();
            while y < rect.bottom() {
                p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0_f32, alpha(Color32::BLACK, 0.18)));
                y += 3.0;
            }
        }
        Ornament::Stars => {
            // few and faint, so they never compete with a label
            for i in 0..40u32 {
                let pos = rect.min + vec2(scatter(i) * rect.width(), scatter(i + 501) * rect.height());
                let b = scatter(i + 1009);
                p.circle_filled(pos, 0.4 + 0.6 * b, alpha(Color32::WHITE, 0.05 + 0.18 * b * b));
            }
        }
        Ornament::SoundHole(color) => {
            // beside the engine picker, at the card's top right
            let c = pos2(rect.right() - CARD_PAD - 22.0, rect.top() + CARD_PAD + TITLE_H + 6.0);
            p.circle_filled(c, 15.0, alpha(color, 0.85));
            for (rad, w) in [(17.5, 1.2_f32), (19.5, 0.8), (21.5, 1.6), (23.5, 0.6)] {
                p.circle_stroke(c, rad, Stroke::new(w, alpha(color, 0.6)));
            }
        }
        Ornament::Rainbow => {
            let y = rect.top() + CARD_PAD + TITLE_H - 1.0;
            let (x0, x1) = (rect.left() + CARD_PAD, rect.right() - CARD_PAD);
            let n = 48;
            for k in 0..n {
                let t = k as f32 / n as f32;
                let col = egui::ecolor::Hsva::new(t * 0.85, 0.75, 1.0, 0.7);
                let a = x0 + (x1 - x0) * t;
                p.line_segment([pos2(a, y), pos2(a + (x1 - x0) / n as f32, y)], Stroke::new(1.5_f32, Color32::from(col)));
            }
        }
    }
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
        let on = gui.view.part_colours;
        if small_chip_tip(ui, "Parts", on, theme::part_accent(gui.part), "Colour the spectrogram by part: each frequency takes the colour of the part loudest there") {
            gui.view.part_colours = !on;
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
                keyboard::panic(acc, gui);
            }
            let tip = "Randomize everything: a new engine, macros, voice, modulation and sends for every part that is on, and new master effects. Channels, levels and key ranges stay";
            if chip_sized(ui, "Randomize", false, theme::VIOLET, 22.0, 11.0).on_hover_text(tip).clicked() {
                super::random::everything(acc, &mut super::random::Dice::from_clock());
            }
        });
    });
}

/// The Play / Mod switch: which of the selected part's cards the bottom row shows.
fn view_switch(ui: &mut egui::Ui, gui: &mut Gui) {
    let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), STRIP_H), Sense::hover());
    let ui = &mut ui.new_child(UiBuilder::new().max_rect(strip).layout(egui::Layout::left_to_right(egui::Align::Center)));
    ui.spacing_mut().item_spacing.x = 4.0;
    let accent = theme::part_accent(gui.part);
    for (page, name, tip) in [
        (Page::Play, "Play", "The part's voice, mix and range"),
        (Page::Mod, "Mod", "The part's modulation: two envelopes, two LFOs and the matrix"),
        (Page::Fx, "FX", "The master effects (chorus, delay, reverb) and the part's sends to them"),
    ] {
        if small_chip_tip(ui, name, gui.page == page, accent, tip) {
            gui.page = page;
        }
    }
}

/// The selected part's cards: Engine, then Voice, Part, Range and Master (Play), or
/// Envelopes, LFOs and Matrix (Mod).
fn part_cards(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui) {
    let part = gui.part;
    let accent = theme::part_accent(part);
    let engine = specs::engine_of(&|i| acc.plain(i), part);
    let info = engine_info(acc, gui);
    let n_macros = info.macros.len();
    let engine_w = engine_card_width(n_macros);
    let macro_rows = n_macros.div_ceil(MACROS_PER_ROW).max(1);
    let row_h = KNOB_ROW_H;
    let gp = |g: &Gp| P::Global(*g);
    let h = cards_height(n_macros);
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

    if gui.page == Page::Fx {
        super::fxview::cards(ui, acc, gui, row, GAP);
        return;
    }
    // engine: the engine choice, then its macros
    let rect = next(engine_w);
    let skin = skins::skin(engine);
    let title = card_chrome_skinned(ui.painter(), rect, &engine_title(part, info), accent, skin);
    gui.cards.push(("Engine", rect));
    if n_macros > 0 && dice_button(ui, title, egui::Id::new(("dice-engine", part)), skin.title, "Randomize this engine's controls") {
        super::random::engine(acc, part, &mut super::random::Dice::from_clock());
    }
    let chips = Rect::from_min_size(rect.min + vec2(CARD_PAD, CARD_PAD + TITLE_H + 4.0), vec2(engine_w - 2.0 * CARD_PAD, 20.0));
    acc.meters().set_scope_part(part);
    if let Some(kind) = skin.live {
        let mut scope = [0.0; synth_core::SCOPE];
        let len = acc.meters().scope(&mut scope);
        let area = Rect::from_min_max(pos2(rect.left() + CARD_PAD, chips.bottom() + 6.0), pos2(rect.right() - CARD_PAD, rect.bottom() - CARD_PAD));
        super::live::paint(&ui.painter().with_clip_rect(area), area, kind, &scope[..len], skin.accent, egui::Id::new(("live", part)));
    }
    let open_menu = std::mem::take(&mut gui.open_engine_menu);
    if let Some(k) = engine_picker(ui, part, engine, Rect::from_min_size(chips.min, vec2(ENGINE_PICKER_W, chips.height())), skin.accent, open_menu) {
        set_engine(acc, part, k);
    }
    if n_macros == 0 {
        ui.painter().text(pos2(rect.left() + CARD_PAD, chips.bottom() + 14.0), egui::Align2::LEFT_CENTER, "No controls", egui::FontId::proportional(10.0), skin.value);
    }
    for r in 0..macro_rows {
        let top = chips.bottom() + 6.0 + r as f32 * row_h;
        let knobs = Rect::from_min_size(pos2(rect.left() + CARD_PAD, top), vec2(engine_w - 2.0 * CARD_PAD, row_h));
        ui.scope_builder(UiBuilder::new().max_rect(knobs).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (m, spec) in info.macros.iter().enumerate().take(((r + 1) * MACROS_PER_ROW).min(n_macros)).skip(r * MACROS_PER_ROW) {
                let i = specs::index(P::Macro(part, m));
                let text = spec.format(spec.map(acc.norm(i)));
                knob_skinned(ui, acc, i, spec.name, &text, spec.default_norm(), skin, m, spec.blurb);
            }
        });
    }
    if gui.page == Page::Mod {
        let x = rect.right() + GAP;
        super::modview::cards(ui, acc, gui, info, row, x, GAP);
        return;
    }
    for card in CARDS {
        let rect = next(card_width(card.columns()));
        let rows: Vec<Vec<P>> = card.rows.iter().map(|r| r.iter().map(|&pp| P::Part(part, pp)).collect()).collect();
        param_card(ui, acc, gui, card.title, &rows, rect, accent);
        if card.title == VOICE.title {
            let title = Rect::from_min_size(rect.min + vec2(CARD_PAD, CARD_PAD - 2.0), vec2(rect.width() - 2.0 * CARD_PAD, TITLE_H));
            let tip = "Randomize the envelope, play mode, glide and velocity curve (voices and transpose stay)";
            if dice_button(ui, title, egui::Id::new(("dice-voice", part)), theme::TEXT, tip) {
                super::random::voice(acc, part, &mut super::random::Dice::from_clock());
            }
        }
    }
    let rect = next(MASTER_W);
    let rows: Vec<Vec<P>> = MASTER.iter().map(|r| r.iter().map(gp).collect()).collect();
    param_card(ui, acc, gui, "Master", &rows, rect, theme::WHITE);
}

/// Height of one row of knobs: the knob's own cell (knob, label and value: KNOB + 32)
/// plus room for its handle above and value text below, so stacked rows never touch.
pub const KNOB_ROW_H: f32 = KNOB + 32.0 + 10.0;
/// Height of the Play / Mod switch above the part cards.
pub const STRIP_H: f32 = 22.0;

/// Height of the part cards for an engine with `n_macros` macros: the engine card's
/// chips plus its rows of macros, or the other cards' [`CARD_ROWS`] rows of knobs,
/// whichever is taller.
pub fn cards_height(n_macros: usize) -> f32 {
    let macro_rows = n_macros.div_ceil(MACROS_PER_ROW).max(1);
    let engine_h = 22.0 + macro_rows as f32 * KNOB_ROW_H;
    let knobs_h = CARD_ROWS as f32 * KNOB_ROW_H;
    CARD_PAD + TITLE_H + 6.0 + engine_h.max(knobs_h) + CARD_PAD
}

/// Switch `part` to `engine`, with the engine's macro defaults (one gesture per parameter).
/// The engine picker's width on the Engine card.
const ENGINE_PICKER_W: f32 = 170.0;
/// The engine menu's height before it scrolls.
const ENGINE_MENU_H: f32 = 240.0;

/// The engine dropdown: a pill naming the part's engine that opens the list of every
/// engine (each with its blurb as a tooltip). Returns the engine picked, if another one
/// was. `open_now` opens the menu (demo screenshots).
fn engine_picker(ui: &mut egui::Ui, part: usize, engine: EngineKind, rect: Rect, accent: Color32, open_now: bool) -> Option<EngineKind> {
    let resp = ui.interact(rect, egui::Id::new(("engine-picker", part)), Sense::click());
    let popup = ui.make_persistent_id(("engine-menu", part));
    if open_now {
        ui.memory_mut(|m| m.open_popup(popup));
    }
    let open = ui.memory(|m| m.is_popup_open(popup));
    {
        let p = ui.painter();
        let r = CornerRadius::same((rect.height() / 2.0) as u8);
        p.rect_filled(rect, r, theme::KNOB_BODY);
        let edge = if open || resp.hovered() { alpha(accent, 0.8) } else { theme::CARD_BORDER };
        p.rect_stroke(rect, r, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
        p.text(pos2(rect.left() + 10.0, rect.center().y), egui::Align2::LEFT_CENTER, engine.info().name, egui::FontId::proportional(11.0), theme::TEXT);
        preset_bar::chevron(p, pos2(rect.right() - 11.0, rect.center().y), 3.0, true, theme::MUTED);
    }
    let resp = resp.on_hover_text(engine.info().blurb);
    // the frame the menu opens, it scrolls to the part's engine
    let opening = open_now || resp.clicked();
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let mut picked = None;
    egui::popup_below_widget(ui, popup, &resp, egui::PopupCloseBehavior::CloseOnClick, |ui| {
        ui.set_width(ENGINE_PICKER_W);
        egui::ScrollArea::vertical().max_height(ENGINE_MENU_H).show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                for k in EngineKind::ALL.into_iter().filter(|k| !k.hidden()) {
                    let info = k.info();
                    let text = egui::RichText::new(info.name).size(11.5).color(theme::TEXT);
                    let row = ui.add(egui::SelectableLabel::new(k == engine, text)).on_hover_text(info.blurb);
                    if k == engine && opening {
                        row.scroll_to_me(Some(egui::Align::Center));
                    }
                    if row.clicked() && k != engine {
                        picked = Some(k);
                    }
                }
            });
        });
    });
    picked
}

pub fn set_engine(acc: &impl ParamAccess, part: usize, engine: EngineKind) {
    acc.set_plain(specs::index(P::Part(part, Pp::Engine)), engine.index() as f32);
    for (m, v) in engine.default_macros().into_iter().enumerate() {
        let i = specs::index(P::Macro(part, m));
        acc.begin(i);
        acc.set_norm(i, v);
        acc.end(i);
    }
}

/// A card of knobs, one row of the card per entry in `rows`.
pub(crate) fn param_card(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, title: &'static str, rows: &[Vec<P>], rect: Rect, accent: Color32) {
    card_chrome(ui.painter(), rect, title, accent);
    gui.cards.push((title, rect));
    // centre the widest row; the others line up with it on the left
    let widest = rows.iter().map(Vec::len).max().unwrap_or(0) as f32 * CELL;
    let left = rect.left() + CARD_PAD + ((rect.width() - 2.0 * CARD_PAD - widest) / 2.0).max(0.0);
    for (r, params) in rows.iter().enumerate() {
        let top = rect.top() + CARD_PAD + TITLE_H + 6.0 + r as f32 * KNOB_ROW_H;
        let knobs = Rect::from_min_size(pos2(left, top), vec2(widest.max(CELL), KNOB_ROW_H));
        ui.scope_builder(UiBuilder::new().max_rect(knobs).layout(egui::Layout::left_to_right(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for &p in params {
                let i = specs::index(p);
                let s = &specs()[i];
                let text = specs::format(s, acc.plain(i));
                knob_raw(ui, acc, i, s.label, &text, acc.default_norm(i), accent, specs::tip(p));
            }
        });
    }
}

/// The Engine card's width for an engine with `n_macros` macros.
pub fn engine_card_width(n_macros: usize) -> f32 {
    2.0 * CARD_PAD + n_macros.clamp(2, MACROS_PER_ROW) as f32 * CELL
}

pub fn card_width(knobs: usize) -> f32 {
    2.0 * CARD_PAD + knobs.max(1) as f32 * CELL
}

/// A knob wired to parameter `i`, with a tooltip.
#[allow(clippy::too_many_arguments)]
pub fn knob_raw(ui: &mut egui::Ui, acc: &impl ParamAccess, i: usize, label: &str, text: &str, default: f32, accent: Color32, tip: &str) {
    let skin = Skin { accent, ..skins::DEFAULT };
    knob_skinned(ui, acc, i, label, text, default, &skin, usize::MAX, tip);
}

/// A knob in an engine's skin; `cap` picks the skin's per-knob cap colour (the macro's
/// index on the Engine card).
#[allow(clippy::too_many_arguments)]
pub fn knob_skinned(ui: &mut egui::Ui, acc: &impl ParamAccess, i: usize, label: &str, text: &str, default: f32, skin: &Skin, cap: usize, tip: &str) {
    let s = &specs()[i];
    let center = (s.min < 0.0 && s.max > 0.0).then(|| specs::to_norm(s, 0.0));
    let ev = Knob {
        norm: acc.norm(i),
        default,
        center,
        label,
        value_text: text,
        accent: skin.accent,
        diameter: KNOB,
        cell_width: CELL,
        tip,
        style: &skin.knob,
        cap: skin.knob.cap_color(cap),
        label_color: skin.label,
        value_color: skin.value,
    }
    .show(ui);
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
        use super::super::{fxview, modview};
        for s in specs() {
            let n = match s.p {
                // Master shows in Play and FX, from the one MASTER table
                P::Global(g) => MASTER.iter().filter(|r| r.contains(&g)).count() + modview::GLOBALS.contains(&g) as usize + fxview::homes(g),
                P::Part(_, pp) => {
                    CARDS.iter().filter(|c| c.contains(pp)).count()
                        + fxview::SENDS.contains(&pp) as usize
                        + modview::CARDS.iter().filter(|c| c.contains(pp)).count()
                        + modview::in_matrix(pp) as usize
                        + ELSEWHERE.contains(&pp) as usize
                }
                // macros live on the engine card
                P::Macro(_, m) => (m < MACROS) as usize,
            };
            assert_eq!(n, 1, "{}", s.id);
        }
    }

    #[test]
    fn the_widest_card_row_fits_the_window() {
        let engine = 2.0 * CARD_PAD + MACROS_PER_ROW as f32 * CELL;
        let row = engine + CARDS.iter().map(|c| card_width(c.columns()) + GAP).sum::<f32>() + MASTER_W;
        assert!(row <= crate::EDITOR_SIZE.0 as f32 - 36.0, "{row}");
        for card in CARDS {
            assert!(card.rows.len() <= CARD_ROWS, "{} has more rows than the cards are tall", card.title);
        }
        assert!(MASTER.len() <= CARD_ROWS);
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
        for t in ["Spectrogram", "Parts", "Engine", "Voice", "Part", "Range", "Master", "Keyboard"] {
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
    fn every_engine_card_draws_in_its_skin() {
        let ctx = egui::Context::default();
        let screen = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(crate::EDITOR_SIZE.0 as f32, crate::EDITOR_SIZE.1 as f32))), ..Default::default() };
        for kind in EngineKind::ALL {
            let acc = Fake::default();
            set_engine(&acc, 0, kind);
            let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
            let _ = ctx.run(screen(), |ctx| draw(ctx, &acc, &mut gui, None));
            let out = ctx.run(screen(), |ctx| draw(ctx, &acc, &mut gui, None));
            let engine = gui.card_rects().into_iter().find(|c| c.0 == "Engine").unwrap().1;
            assert!(engine.right() <= crate::EDITOR_SIZE.0 as f32 + 0.5, "{}: the Engine card overflows", kind.info().name);
            // the skin's fill is painted somewhere in the frame
            let fill = super::skins::skin(kind).fill.stops()[0];
            let painted = format!("{:?}", out.shapes).contains(&format!("{fill:?}"));
            assert!(painted, "{}: its card fill isn't drawn", kind.info().name);
        }
    }

    #[test]
    fn every_card_title_fits_inside_its_card() {
        let acc = Fake::default();
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        let ctx = egui::Context::default();
        let screen = || egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(crate::EDITOR_SIZE.0 as f32, crate::EDITOR_SIZE.1 as f32))), ..Default::default() };
        let _ = ctx.run(screen(), |ctx| draw(ctx, &acc, &mut gui, None));
        let _ = ctx.run(screen(), |ctx| draw(ctx, &acc, &mut gui, None));
        let width = |t: &str| ctx.fonts(|f| f.layout_job(theme::spaced(t, 10.0, theme::TEXT, 2.5)).size().x);
        // the accent dot takes 14 px before the title, a dice the end of some
        for (title, rect) in gui.card_rects() {
            let dice = if title == VOICE.title { DICE_W } else { 0.0 };
            let w = width(title);
            assert!(14.0 + w + dice <= rect.width() - 2.0 * CARD_PAD, "{title}: a {w} px title in a {} px card", rect.width());
        }
        // every engine's title, with its dice, on the card its macros make
        for k in EngineKind::ALL {
            let n = k.info().macros.len();
            let w = width(&engine_title(7, k.info()));
            let room = engine_card_width(n) - 2.0 * CARD_PAD;
            assert!(14.0 + w + DICE_W <= room, "{}: a {w} px title in a {room} px row", k.info().name);
        }
    }

    #[test]
    fn every_engine_knob_label_fits_its_cell() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let room = CELL - super::super::knob::LABEL_MARGIN;
        for kind in EngineKind::ALL {
            for m in kind.info().macros {
                let w = super::super::knob::fitted_label(&ctx, m.name, room, theme::MUTED).size().x;
                assert!(w <= room, "{} on {}: the label is {w:.0} px, the cell {room:.0}", m.name, kind.info().name);
                let font = egui::FontId::proportional(9.5);
                let missing: Vec<char> = m.name.to_uppercase().chars().filter(|&c| !ctx.fonts(|f| f.has_glyph(&font, c))).collect();
                assert!(missing.is_empty(), "{} on {}: the label font has no {missing:?}", m.name, kind.info().name);
            }
        }
    }

    #[test]
    fn every_engine_choice_fits_under_its_knob() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let room = CELL - super::super::knob::VALUE_MARGIN;
        for kind in EngineKind::ALL {
            for m in kind.info().macros {
                let (synth_core::MacroScale::Choice(names) | synth_core::MacroScale::Morph(names)) = m.scale else { continue };
                for name in names {
                    let w = super::super::knob::fitted_value(&ctx, name, room, theme::TEXT).size().x;
                    assert!(w <= room, "{name} ({} on {}): {w:.0} px, the cell {room:.0}", m.name, kind.info().name);
                }
            }
        }
    }

    #[test]
    fn the_engine_dropdown_opens_and_picks_an_engine() {
        let acc = Fake::default();
        set_engine(&acc, 0, EngineKind::Chorale);
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(crate::EDITOR_SIZE.0 as f32, crate::EDITOR_SIZE.1 as f32));
        let frame = |gui: &mut Gui, events: Vec<egui::Event>| {
            let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| draw(ctx, &acc, gui, None));
        };
        let click = |at: egui::Pos2| {
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            vec![egui::Event::PointerMoved(at), button(true), button(false)]
        };
        frame(&mut gui, vec![]);
        frame(&mut gui, vec![]);
        let card = gui.card_rects().into_iter().find(|c| c.0 == "Engine").unwrap().1;
        let pill = Rect::from_min_size(card.min + vec2(CARD_PAD, CARD_PAD + TITLE_H + 4.0), vec2(ENGINE_PICKER_W, 20.0));
        frame(&mut gui, click(pill.center()));
        frame(&mut gui, vec![]);
        assert!(ctx.memory(|m| m.any_popup_open()), "the menu opens");
        // the menu scrolls to Chorale, the last entry: click the row above it
        frame(&mut gui, click(pos2(pill.left() + 30.0, pill.bottom() + 16.0)));
        frame(&mut gui, vec![]);
        let engine = EngineKind::from_index(acc.plain(specs::index(P::Part(0, Pp::Engine))).round() as usize);
        assert_ne!(engine, EngineKind::Chorale, "nothing picked from the menu");
        assert!(!ctx.memory(|m| m.any_popup_open()), "the menu closes after a pick");
    }

    #[test]
    fn switching_engine_resets_its_macros() {
        let acc = Fake::default();
        let i = specs::index(P::Macro(3, 0));
        acc.set_norm(i, 0.9);
        set_engine(&acc, 3, EngineKind::Sine);
        assert_eq!(acc.norm(i), EngineKind::Sine.default_macros()[0]);
    }

    /// Draw the whole UI headless at `size` (two frames, so every rect settles).
    pub fn draw_at(acc: &Fake, gui: &mut Gui, size: (u32, u32), events: Vec<egui::Event>) -> egui::Context {
        let ctx = egui::Context::default();
        let screen = |events| egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0 as f32, size.1 as f32))), events, ..Default::default() };
        let _ = ctx.run(screen(vec![]), |ctx| draw(ctx, acc, gui, None));
        let _ = ctx.run(screen(events), |ctx| draw(ctx, acc, gui, None));
        ctx
    }

    fn rect(gui: &Gui, title: &str) -> Rect {
        gui.card_rects().into_iter().find(|c| c.0 == title).unwrap_or_else(|| panic!("{title}")).1
    }

    /// Every card inside the window and none on top of another; the keyboard below the cards.
    fn assert_fits(gui: &Gui, size: (u32, u32)) {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(size.0 as f32, size.1 as f32));
        let cards = gui.card_rects();
        for (i, (t, r)) in cards.iter().enumerate() {
            assert!(screen.expand(0.5).contains_rect(*r), "{t} leaves the {size:?} window: {r:?}");
            for (u, q) in &cards[i + 1..] {
                assert!(!r.shrink(0.5).intersects(q.shrink(0.5)), "{t} {r:?} overlaps {u} {q:?}");
            }
        }
        let lowest = cards.iter().filter(|c| c.0 != "Keyboard").map(|c| c.1.bottom()).fold(0.0, f32::max);
        assert!(rect(gui, "Keyboard").top() >= lowest, "the keyboard sits below the cards");
        assert!(rect(gui, "Parts").height() >= parts::MIN_H - 0.5, "the Parts card has room for its eight rows: {}", rect(gui, "Parts").height());
        assert!(rect(gui, "Spectrogram").height() >= parts::MIN_H - 0.5, "the spectrogram keeps its height");
    }

    #[test]
    fn a_16_macro_engine_wraps_and_its_cards_still_fit() {
        let acc = Fake::default();
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        gui.engine_override = Some(&super::super::WIDE_TEST_ENGINE);
        draw_at(&acc, &mut gui, crate::EDITOR_SIZE, vec![]);
        let engine = rect(&gui, "Engine");
        assert_eq!(engine.height(), cards_height(16), "the engine card grows to three rows of macros");
        assert!(cards_height(16) > cards_height(2));
        assert_eq!(engine.width(), card_width(MACROS_PER_ROW));
        assert_fits(&gui, crate::EDITOR_SIZE);
    }

    #[test]
    fn the_smallest_window_still_fits_everything() {
        for wide in [false, true] {
            let acc = Fake::default();
            let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
            gui.engine_override = wide.then_some(&super::super::WIDE_TEST_ENGINE);
            draw_at(&acc, &mut gui, crate::MIN_SIZE, vec![]);
            assert_fits(&gui, crate::MIN_SIZE);
        }
    }

    #[test]
    fn every_knob_has_a_tooltip() {
        for s in specs() {
            if !matches!(s.p, P::Macro(..)) {
                assert!(!specs::tip(s.p).is_empty(), "{} has no tooltip", s.id);
            }
        }
        for k in EngineKind::ALL {
            for m in k.info().macros {
                assert!(!m.blurb.is_empty(), "{} {} has no blurb", k.info().name, m.name);
            }
        }
    }

    #[test]
    fn the_engine_card_title_names_the_part_and_its_engine() {
        assert_eq!(engine_title(0, EngineKind::Sine.info()), "1 · Sine");
        assert_eq!(engine_title(7, EngineKind::Sine.info()), "8 · Sine");
    }

    fn key(key: egui::Key) -> Vec<egui::Event> {
        vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]
    }

    #[test]
    fn number_keys_select_a_part() {
        let acc = Fake::default();
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        draw_at(&acc, &mut gui, crate::EDITOR_SIZE, key(egui::Key::Num3));
        assert_eq!(gui.part, 2);
        draw_at(&acc, &mut gui, crate::EDITOR_SIZE, key(egui::Key::Num8));
        assert_eq!(gui.part, 7);
        draw_at(&acc, &mut gui, crate::EDITOR_SIZE, key(egui::Key::Num9));
        assert_eq!(gui.part, 7, "9 is not a part");
        assert!(acc.sent.borrow().is_empty(), "and no note plays");
    }

    #[test]
    fn number_keys_type_into_a_name_field_instead() {
        let acc = Fake::default();
        let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
        preset_bar::start_part_naming(&mut gui, 0);
        let ctx = egui::Context::default();
        let screen = |events| egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 760.0))), events, ..Default::default() };
        for _ in 0..3 {
            let _ = ctx.run(screen(vec![]), |ctx| draw(ctx, &acc, &mut gui, None));
        }
        let _ = ctx.run(screen(key(egui::Key::Num4)), |ctx| draw(ctx, &acc, &mut gui, None));
        assert_eq!(gui.part, 0, "the name field has the keys");
    }

    #[test]
    fn the_fx_view_shows_the_sends_and_the_effects_in_chain_order_and_fits() {
        use synth_core::fx::FxOrder;
        for size in [crate::EDITOR_SIZE, crate::MIN_SIZE] {
            let acc = Fake::default();
            let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
            gui.page = Page::Fx;
            draw_at(&acc, &mut gui, size, vec![]);
            let titles: Vec<&str> = gui.card_rects().iter().map(|c| c.0).collect();
            for t in ["Sends", "Chorus", "Delay", "Reverb", "Master"] {
                assert!(titles.contains(&t), "{t} in the FX view: {titles:?}");
            }
            for t in ["Engine", "Voice", "Matrix"] {
                assert!(!titles.contains(&t), "{t} is not an FX card");
            }
            assert_fits(&gui, size);
            let x = |gui: &Gui, t| rect(gui, t).left();
            assert!(x(&gui, "Chorus") < x(&gui, "Delay") && x(&gui, "Delay") < x(&gui, "Reverb"));
            // reverb, chorus, delay
            acc.set_plain(specs::index(P::Global(Gp::FxOrder)), FxOrder::from_units([2, 0, 1]).0 as f32);
            draw_at(&acc, &mut gui, size, vec![]);
            assert!(x(&gui, "Reverb") < x(&gui, "Chorus") && x(&gui, "Chorus") < x(&gui, "Delay"), "the cards follow the chain");
        }
    }

    #[test]
    fn the_mod_switch_swaps_the_part_cards_and_they_fit() {
        for (size, wide) in [(crate::EDITOR_SIZE, false), (crate::EDITOR_SIZE, true), (crate::MIN_SIZE, true)] {
            let acc = Fake::default();
            let mut gui = Gui::with_presets(crate::presets::PresetBank::with_dir(None));
            gui.engine_override = wide.then_some(&super::super::WIDE_TEST_ENGINE);
            gui.page = Page::Mod;
            draw_at(&acc, &mut gui, size, vec![]);
            let titles: Vec<&str> = gui.card_rects().iter().map(|c| c.0).collect();
            for t in ["Engine", "Envelopes", "LFOs", "Matrix"] {
                assert!(titles.contains(&t), "{t} in the Mod view: {titles:?}");
            }
            for t in ["Voice", "Part", "Range", "Master"] {
                assert!(!titles.contains(&t), "{t} is a Play card");
            }
            assert!(rect(&gui, "Matrix").width() >= super::super::modview::MATRIX_MIN_W, "{size:?}: {}", rect(&gui, "Matrix").width());
            assert_fits(&gui, size);
            gui.page = Page::Play;
            draw_at(&acc, &mut gui, size, vec![]);
            assert!(gui.card_rects().iter().any(|c| c.0 == "Voice"));
            assert_fits(&gui, size);
        }
    }
}
