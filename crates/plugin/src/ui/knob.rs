//! A rotary knob painted from scratch: a 270° track, a glowing value arc in
//! the module's accent colour, and a pointer.
//!
//! Interaction: drag vertically to turn (Shift for fine control), double-click
//! to reset, scroll to nudge.

use super::skins::{pointer_on, Cap, KnobStyle};
use super::theme::{self, alpha};
use nih_plug_egui::egui::{self, pos2, vec2, Color32, Pos2, Sense, Shape, Stroke};
use std::f32::consts::PI;

/// Where the arc starts (down-left) and how far it sweeps (270°).
pub const START: f32 = 0.75 * PI;
pub const SWEEP: f32 = 1.5 * PI;
/// Pixels of vertical drag for a full turn (×5 with Shift).
pub const DRAG_PIXELS: f32 = 180.0;
/// The space a knob's label leaves inside its cell (knob cells touch in a row), so two
/// neighbouring labels never meet.
pub const LABEL_MARGIN: f32 = 4.0;
/// The same for values (mono, centred, with no letter spacing to spill).
pub const VALUE_MARGIN: f32 = 2.0;

/// A knob's label laid out to fit `width`: at its normal size, or smaller and tighter
/// for a long name ("Snare decay"), so neighbouring labels never run into each other.
pub fn fitted_label(ctx: &egui::Context, text: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    const SIZES: [(f32, f32); 4] = [(9.5, 0.8), (8.5, 0.5), (7.5, 0.3), (7.0, 0.0)];
    let mut galley = None;
    for (size, spacing) in SIZES {
        let g = ctx.fonts(|f| f.layout_job(theme::spaced(text, size, color, spacing)));
        let fits = g.size().x <= width;
        galley = Some(g);
        if fits {
            break;
        }
    }
    galley.expect("at least one size")
}

/// A knob's value laid out to fit `width`: smaller for a long choice ("Double scroll").
pub fn fitted_value(ctx: &egui::Context, text: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley> {
    let mut galley = None;
    for size in [10.0, 9.0, 8.0, 7.0] {
        let g = ctx.fonts(|f| f.layout_no_wrap(text.to_owned(), theme::mono(size), color));
        let fits = g.size().x <= width;
        galley = Some(g);
        if fits {
            break;
        }
    }
    galley.expect("at least one size")
}

#[derive(Default, Debug, Clone, Copy)]
pub struct KnobEvent {
    /// Begin an edit gesture (for host automation).
    pub started: bool,
    /// The new normalized value, if it changed.
    pub value: Option<f32>,
    /// End the edit gesture.
    pub stopped: bool,
}

pub struct Knob<'a> {
    pub norm: f32,
    pub default: f32,
    /// Normalized position of zero for bipolar parameters, where the arc starts.
    pub center: Option<f32>,
    pub label: &'a str,
    pub value_text: &'a str,
    pub accent: Color32,
    pub diameter: f32,
    pub cell_width: f32,
    /// Tooltip text (none when empty).
    pub tip: &'a str,
    /// The cap's shape and colours (the engine's skin, or the shared look).
    pub style: &'a KnobStyle,
    /// This knob's cap colour (from the style's per-knob caps, or its body).
    pub cap: Color32,
    pub label_color: Color32,
    pub value_color: Color32,
}

/// Angle on screen for a normalized value.
pub fn angle(norm: f32) -> f32 {
    START + norm.clamp(0.0, 1.0) * SWEEP
}

/// New normalized value after a vertical drag of `dy` pixels (negative = up = more).
pub fn drag_to(norm: f32, dy: f32, fine: bool) -> f32 {
    let scale = if fine { DRAG_PIXELS * 5.0 } else { DRAG_PIXELS };
    (norm - dy / scale).clamp(0.0, 1.0)
}

fn arc_points(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let (a0, a1) = if a0 <= a1 { (a0, a1) } else { (a1, a0) };
    let steps = (((a1 - a0) / SWEEP) * 64.0).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / steps as f32;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

impl Knob<'_> {
    pub fn show(self, ui: &mut egui::Ui) -> KnobEvent {
        let height = self.diameter + 32.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(self.cell_width, height), Sense::click_and_drag());
        let mut ev = KnobEvent::default();
        let fine = ui.input(|i| i.modifiers.shift);

        if resp.double_clicked() {
            ev = KnobEvent { started: true, value: Some(self.default), stopped: true };
        } else {
            if resp.drag_started() {
                ev.started = true;
            }
            if resp.dragged() {
                let v = drag_to(self.norm, resp.drag_delta().y, fine);
                if v != self.norm {
                    ev.value = Some(v);
                }
            }
            if resp.drag_stopped() {
                ev.stopped = true;
            }
            if resp.hovered() && !resp.dragged() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0 {
                    let step = if fine { 0.0004 } else { 0.002 };
                    ev = KnobEvent {
                        started: true,
                        value: Some((self.norm + scroll * step).clamp(0.0, 1.0)),
                        stopped: true,
                    };
                }
            }
        }
        let active = resp.hovered() || resp.dragged();
        let shown = ev.value.unwrap_or(self.norm);

        let painter = ui.painter_at(rect.expand(6.0));
        let c = pos2(rect.center().x, rect.top() + self.diameter / 2.0 + 2.0);
        let r = self.diameter / 2.0;

        let st = self.style;
        let to = angle(shown);
        let dir = vec2(to.cos(), to.sin());
        let pointer = pointer_on(self.cap, st.pointer);
        let arc = if st.arc_from_cap { self.cap } else { self.accent };
        // body
        match st.cap {
            Cap::Round => {
                painter.circle_filled(c + vec2(0.0, 2.0), r * 0.80, alpha(Color32::BLACK, 0.5));
                painter.circle_filled(c, r * 0.78, st.rim);
                painter.circle_filled(c, r * 0.72, self.cap);
                painter.circle_filled(c - vec2(0.0, r * 0.12), r * 0.52, alpha(Color32::WHITE, 0.025));
            }
            Cap::Skirted => {
                // a wide skirt with ticks, a small cap on top
                painter.circle_filled(c + vec2(0.0, 2.0), r * 0.84, alpha(Color32::BLACK, 0.55));
                painter.circle_filled(c, r * 0.82, st.rim);
                for k in 0..11 {
                    let a = START + SWEEP * k as f32 / 10.0;
                    let d = vec2(a.cos(), a.sin());
                    painter.line_segment([c + d * r * 0.66, c + d * r * 0.80], Stroke::new(1.0_f32, alpha(st.pointer, 0.35)));
                }
                painter.circle_filled(c, r * 0.56, self.cap);
                painter.circle_filled(c - vec2(0.0, r * 0.1), r * 0.40, alpha(Color32::WHITE, 0.04));
            }
            Cap::Chicken => {
                painter.circle_filled(c + vec2(0.0, 2.0), r * 0.80, alpha(Color32::BLACK, 0.45));
                painter.circle_filled(c, r * 0.76, st.rim);
                // a pointed head along the value direction
                let side = vec2(-dir.y, dir.x);
                let head = vec![c + dir * r * 0.70, c + side * r * 0.30 - dir * r * 0.10, c - dir * r * 0.55 + side * r * 0.16, c - dir * r * 0.55 - side * r * 0.16, c - side * r * 0.30 - dir * r * 0.10];
                painter.add(Shape::convex_polygon(head, self.cap, Stroke::new(1.0_f32, alpha(Color32::BLACK, 0.35))));
            }
            Cap::Flat => {
                let half = vec2(r * 0.62, r * 0.62);
                painter.rect_filled(egui::Rect::from_center_size(c + vec2(0.0, 2.0), half * 2.0 + vec2(2.0, 2.0)), 3.0, alpha(Color32::BLACK, 0.5));
                painter.rect_filled(egui::Rect::from_center_size(c, half * 2.0 + vec2(2.0, 2.0)), 3.0, st.rim);
                painter.rect_filled(egui::Rect::from_center_size(c, half * 2.0), 2.0, self.cap);
            }
            Cap::Ring => {
                painter.circle_stroke(c, r * 0.62, Stroke::new(1.5_f32, alpha(self.cap, 0.55)));
                painter.circle_filled(c, r * 0.56, alpha(st.body, 0.85));
            }
            Cap::Pixel => {
                let px = (r * 0.18).max(2.0);
                let half = (r * 0.62 / px).round() * px;
                painter.rect_filled(egui::Rect::from_center_size(c, vec2(2.0 * half + px, 2.0 * half + px)), 0.0, st.rim);
                painter.rect_filled(egui::Rect::from_center_size(c, vec2(2.0 * half, 2.0 * half)), 0.0, self.cap);
            }
        }

        // track
        painter.add(Shape::line(arc_points(c, r, START, START + SWEEP), Stroke::new(3.0_f32, st.track)));

        // value arc, drawn over a soft wide glow
        let from = angle(self.center.unwrap_or(0.0));
        if (to - from).abs() > 1e-3 {
            let glow = if active { 0.28 } else { 0.16 };
            painter.add(Shape::line(arc_points(c, r, from, to), Stroke::new(9.0_f32, alpha(arc, glow * 0.5))));
            painter.add(Shape::line(arc_points(c, r, from, to), Stroke::new(5.0_f32, alpha(arc, glow))));
            painter.add(Shape::line(arc_points(c, r, from, to), Stroke::new(2.5_f32, arc)));
        }
        let tip = c + dir * r;
        painter.circle_filled(tip, 3.2, arc);
        painter.circle_filled(tip, 6.0, alpha(arc, 0.18));

        // pointer
        match st.cap {
            Cap::Chicken => {}
            Cap::Skirted => {
                painter.line_segment([c + dir * r * 0.10, c + dir * r * 0.78], Stroke::new(2.0_f32, pointer));
            }
            Cap::Pixel => {
                let px = (r * 0.18).max(2.0);
                for k in 1..4 {
                    let p = c + dir * (k as f32 * px * 1.1);
                    painter.rect_filled(egui::Rect::from_center_size(pos2(p.x.round(), p.y.round()), vec2(px, px)), 0.0, pointer);
                }
            }
            Cap::Ring => {
                painter.circle_filled(c + dir * r * 0.40, 2.6, pointer);
            }
            Cap::Round | Cap::Flat => {
                painter.line_segment([c + dir * r * 0.22, c + dir * r * 0.62], Stroke::new(2.0_f32, pointer));
            }
        }

        // label, then value
        let label = fitted_label(ui.ctx(), self.label, self.cell_width - LABEL_MARGIN, self.label_color);
        let ly = rect.top() + self.diameter + 6.0;
        painter.galley(pos2(rect.center().x - label.size().x / 2.0, ly), label, self.label_color);
        let vcol = if active { arc } else { self.value_color };
        let value = fitted_value(ui.ctx(), self.value_text, self.cell_width - VALUE_MARGIN, vcol);
        painter.galley(pos2(rect.center().x - value.size().x / 2.0, ly + 14.0), value, vcol);

        if active {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if !self.tip.is_empty() && !resp.dragged() {
            resp.on_hover_text(self.tip);
        }
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_span_270_degrees_clockwise_from_down_left() {
        assert!((angle(0.0) - 0.75 * PI).abs() < 1e-6);
        assert!((angle(1.0) - 2.25 * PI).abs() < 1e-6);
        assert!((angle(0.5) - 1.5 * PI).abs() < 1e-6); // straight up
        assert_eq!(angle(2.0), angle(1.0));
    }

    #[test]
    fn dragging_up_increases_and_clamps() {
        assert!((drag_to(0.5, -DRAG_PIXELS / 2.0, false) - 1.0).abs() < 1e-6);
        assert_eq!(drag_to(0.9, -1000.0, false), 1.0);
        assert_eq!(drag_to(0.1, 1000.0, false), 0.0);
        // shift is 5x finer
        let coarse = drag_to(0.5, -10.0, false) - 0.5;
        let fine = drag_to(0.5, -10.0, true) - 0.5;
        assert!((coarse / fine - 5.0).abs() < 1e-3);
    }
}
