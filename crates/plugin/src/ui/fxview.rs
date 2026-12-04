//! The FX view (D32): the selected part's sends, the three master effects in their
//! chain order, and Master. Each effect card has an On chip and `<` `>` chips that move
//! it earlier or later in the chain (the `fx_order` parameter).

use super::layout::{card_width, param_card, small_chip_tip, ParamAccess, MASTER, MASTER_W};
use super::{theme, Gui};
use crate::specs::{self, Gp, Pp, P};
use nih_plug_egui::egui::{self, pos2, vec2, Rect, UiBuilder};
use synth_core::fx::{FxOrder, FX};

/// One effect's card: its on switch and its knobs, in rows.
pub struct FxCard {
    pub unit: usize,
    pub title: &'static str,
    pub on: Gp,
    pub rows: &'static [&'static [Gp]],
}

impl FxCard {
    pub fn contains(&self, g: Gp) -> bool {
        self.on == g || self.rows.iter().any(|r| r.contains(&g))
    }
}

pub const CHORUS: FxCard = FxCard { unit: 0, title: "Chorus", on: Gp::ChorusOn, rows: &[&[Gp::ChorusRate, Gp::ChorusDepth], &[Gp::ChorusLevel]] };
pub const DELAY: FxCard = FxCard {
    unit: 1,
    title: "Delay",
    on: Gp::DelayOn,
    rows: &[&[Gp::DelayTime, Gp::DelaySync, Gp::DelayFeedback], &[Gp::DelayDamp, Gp::DelayPingpong, Gp::DelayLevel]],
};
pub const REVERB: FxCard = FxCard {
    unit: 2,
    title: "Reverb",
    on: Gp::ReverbOn,
    rows: &[&[Gp::ReverbSize, Gp::ReverbDecay, Gp::ReverbDamp], &[Gp::ReverbPredelay, Gp::ReverbLevel]],
};
/// By `fx` id.
pub const CARDS: [&FxCard; FX] = [&CHORUS, &DELAY, &REVERB];
/// The part's sends, by `fx` id.
pub const SENDS: [Pp; FX] = [Pp::SendChorus, Pp::SendDelay, Pp::SendReverb];
/// Every effect card is this wide: room for three knobs, and for its title and chips.
pub const FX_CARD_W: f32 = 2.0 * super::layout::CARD_PAD + 3.0 * super::layout::CELL;

/// How many homes the FX view gives global `g` (its order lives in the arrows).
pub fn homes(g: Gp) -> usize {
    CARDS.iter().filter(|c| c.contains(g)).count() + (g == Gp::FxOrder) as usize
}

/// The FX view's cards, left to right from `row.left()`.
pub fn cards(ui: &mut egui::Ui, acc: &impl ParamAccess, gui: &mut Gui, row: Rect, gap: f32) {
    let part = gui.part;
    let mut x = row.left();
    let mut next = |w: f32| {
        let r = Rect::from_min_size(pos2(x, row.top()), vec2(w, row.height()));
        x += w + gap;
        r
    };
    let rect = next(card_width(SENDS.len()));
    param_card(ui, acc, gui, "Sends", &[SENDS.iter().map(|&pp| P::Part(part, pp)).collect()], rect, theme::part_accent(part));

    let order_i = specs::index(P::Global(Gp::FxOrder));
    let order = FxOrder(acc.plain(order_i).round().max(0.0) as u8);
    let units = order.units();
    for (at, &unit) in units.iter().enumerate() {
        let card = CARDS[unit as usize];
        let rect = next(FX_CARD_W);
        let on_i = specs::index(P::Global(card.on));
        let on = acc.plain(on_i) >= 0.5;
        let accent = if on { theme::WHITE } else { theme::DIM };
        let rows: Vec<Vec<P>> = card.rows.iter().map(|r| r.iter().map(|&g| P::Global(g)).collect()).collect();
        param_card(ui, acc, gui, card.title, &rows, rect, accent);
        // the title row's chips: move earlier, move later, on
        let chips = Rect::from_min_max(pos2(rect.right() - 96.0, rect.top() + 7.0), pos2(rect.right() - 8.0, rect.top() + 7.0 + 20.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(chips).layout(egui::Layout::right_to_left(egui::Align::Center)));
        child.spacing_mut().item_spacing.x = 3.0;
        if small_chip_tip(&mut child, if on { "On" } else { "Off" }, on, theme::WHITE, "Switch the effect on or off") {
            acc.set_plain(on_i, if on { 0.0 } else { 1.0 });
        }
        if at + 1 < units.len() && small_chip_tip(&mut child, ">", false, theme::WHITE, "Move it later in the chain: it hears the effects before it") {
            acc.set_plain(order_i, order.moved(unit, 1).0 as f32);
        }
        if at > 0 && small_chip_tip(&mut child, "<", false, theme::WHITE, "Move it earlier in the chain") {
            acc.set_plain(order_i, order.moved(unit, -1).0 as f32);
        }
    }

    let rect = next(MASTER_W);
    let rows: Vec<Vec<P>> = MASTER.iter().map(|r| r.iter().map(|&g| P::Global(g)).collect()).collect();
    param_card(ui, acc, gui, "Master", &rows, rect, theme::WHITE);
}
