//! The spectrogram of the output is the artwork: it scrolls right to left, newest
//! sound at the right edge.
//!
//! History is kept as dB values, not pixels, so switching palette recolours the
//! whole image straight away. With part colours on, each pixel takes the colour of
//! the part loudest at that frequency (from the analyzer's per-part FFTs), at the
//! brightness the palette would give it.

use super::theme::{self, alpha};
use crate::engine::{Column, NO_PART, ROWS, VIEW_MAX_HZ, VIEW_MIN_HZ};
use nih_plug_egui::egui::{
    self, epaint::RectShape, pos2, Color32, ColorImage, CornerRadius, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions,
};

pub const HISTORY: usize = 480;
pub const DB_FLOOR: f32 = -96.0;

/// Frequencies labelled in the gutter. The bold ones also get a grid line.
const FREQ_LABELS: [(f32, &str, bool); 8] = [
    (50.0, "50", false),
    (100.0, "100", true),
    (200.0, "200", false),
    (500.0, "500", false),
    (1000.0, "1k", true),
    (2000.0, "2k", false),
    (5000.0, "5k", false),
    (10_000.0, "10k", true),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Palette {
    Magma,
    Aurora,
    Ember,
}

impl Palette {
    pub const ALL: [Palette; 3] = [Palette::Magma, Palette::Aurora, Palette::Ember];

    pub fn name(self) -> &'static str {
        match self {
            Palette::Magma => "Magma",
            Palette::Aurora => "Aurora",
            Palette::Ember => "Ember",
        }
    }

    fn stops(self) -> &'static [(f32, [f32; 3])] {
        match self {
            Palette::Magma => &[
                (0.00, [0.02, 0.01, 0.05]),
                (0.35, [0.23, 0.06, 0.44]),
                (0.60, [0.71, 0.21, 0.48]),
                (0.82, [0.98, 0.53, 0.38]),
                (1.00, [0.99, 0.99, 0.75]),
            ],
            Palette::Aurora => &[
                (0.00, [0.02, 0.02, 0.06]),
                (0.30, [0.10, 0.10, 0.35]),
                (0.55, [0.20, 0.45, 0.75]),
                (0.78, [0.30, 0.90, 0.75]),
                (1.00, [0.92, 1.00, 0.90]),
            ],
            Palette::Ember => &[
                (0.00, [0.03, 0.01, 0.01]),
                (0.35, [0.35, 0.04, 0.05]),
                (0.62, [0.85, 0.30, 0.05]),
                (0.85, [1.00, 0.72, 0.25]),
                (1.00, [1.00, 0.97, 0.85]),
            ],
        }
    }

    /// 256-entry lookup table.
    pub fn lut(self) -> [Color32; 256] {
        let stops = self.stops();
        let mut lut = [Color32::BLACK; 256];
        for (i, c) in lut.iter_mut().enumerate() {
            let t = i as f32 / 255.0;
            let j = stops.iter().position(|s| s.0 >= t).unwrap_or(stops.len() - 1).max(1);
            let (t0, c0) = stops[j - 1];
            let (t1, c1) = stops[j];
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            let ch = |k: usize| ((c0[k] + (c1[k] - c0[k]) * f) * 255.0).round() as u8;
            *c = Color32::from_rgb(ch(0), ch(1), ch(2));
        }
        lut
    }
}

pub fn db_to_index(db: f32) -> usize {
    (((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0) * 255.0) as usize
}

/// Vertical position (0 = bottom, 1 = top) of a frequency on the log axis.
pub fn freq_to_y(hz: f32) -> f32 {
    (hz / VIEW_MIN_HZ).ln() / (VIEW_MAX_HZ / VIEW_MIN_HZ).ln()
}

struct Layer {
    hist: Vec<f32>,
    /// The loudest part of each pixel ([`NO_PART`]: none), like `hist`.
    parts: Vec<u8>,
    img: ColorImage,
    tex: Option<TextureHandle>,
}

impl Layer {
    fn new() -> Self {
        Self {
            hist: vec![DB_FLOOR; HISTORY * ROWS],
            parts: vec![NO_PART; HISTORY * ROWS],
            img: ColorImage::new([HISTORY, ROWS], Color32::BLACK),
            tex: None,
        }
    }

    fn paint(&mut self, head: usize, lut: &[Color32; 256], tint: bool) {
        for x in 0..HISTORY {
            let at = ((head + x) % HISTORY) * ROWS;
            let (src, parts) = (&self.hist[at..at + ROWS], &self.parts[at..at + ROWS]);
            for (r, (&db, &part)) in src.iter().zip(parts).enumerate() {
                let i = db_to_index(db);
                self.img.pixels[(ROWS - 1 - r) * HISTORY + x] = if tint && part != NO_PART { tinted(theme::part_accent(part as usize), lut[i]) } else { lut[i] };
            }
        }
    }

    fn render(&mut self, head: usize, lut: &[Color32; 256], tint: bool, ctx: &egui::Context, name: &str) -> egui::TextureId {
        self.paint(head, lut, tint);
        match &mut self.tex {
            Some(t) => t.set(self.img.clone(), TextureOptions::LINEAR),
            None => self.tex = Some(ctx.load_texture(name, self.img.clone(), TextureOptions::LINEAR)),
        }
        self.tex.as_ref().unwrap().id()
    }
}

/// A part's colour as bright as the palette's colour `p` (so quiet stays as dark as
/// the palette has it), turning a little toward white at the loudest.
fn tinted(c: Color32, p: Color32) -> Color32 {
    let lum = (0.30 * p.r() as f32 + 0.59 * p.g() as f32 + 0.11 * p.b() as f32) / 255.0;
    let k = (lum * 1.6).min(1.0);
    let w = ((lum - 0.75) / 0.25).clamp(0.0, 1.0) * 0.3;
    let ch = |x: u8| ((x as f32 * k) * (1.0 - w) + 255.0 * w).round() as u8;
    Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
}

pub struct SpectrogramView {
    /// Colour the image by part (the "Parts" chip).
    pub part_colours: bool,
    output: Layer,
    /// Next column to write. The oldest column is at `head`.
    head: usize,
    palette: Palette,
    lut: [Color32; 256],
}

impl Default for SpectrogramView {
    fn default() -> Self {
        Self { part_colours: false, output: Layer::new(), head: 0, palette: Palette::Magma, lut: Palette::Magma.lut() }
    }
}

/// Text for a frequency: "840 Hz", "1.25 kHz".
pub fn format_hz(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{:.2} kHz", hz / 1000.0)
    } else {
        format!("{hz:.0} Hz")
    }
}

/// Frequency at a 0..1 height on the log axis (inverse of [`freq_to_y`]).
pub fn y_to_freq(y: f32) -> f32 {
    VIEW_MIN_HZ * (VIEW_MAX_HZ / VIEW_MIN_HZ).powf(y.clamp(0.0, 1.0))
}

impl SpectrogramView {
    pub fn push(&mut self, col: &Column) {
        let at = self.head * ROWS;
        self.output.hist[at..at + ROWS].copy_from_slice(&col.output);
        self.output.parts[at..at + ROWS].copy_from_slice(&col.part);
        self.head = (self.head + 1) % HISTORY;
    }

    pub fn palette(&self) -> Palette {
        self.palette
    }

    pub fn set_palette(&mut self, p: Palette) {
        if p != self.palette {
            self.palette = p;
            self.lut = p.lut();
        }
    }

    /// A bright colour from the current palette, used as the spectrogram's accent.
    pub fn accent(&self) -> Color32 {
        self.lut[210]
    }

    /// The palette as a small horizontal gradient (a dB legend).
    pub fn paint_legend(&self, p: &egui::Painter, rect: Rect) {
        let mut mesh = egui::Mesh::default();
        let steps = 16;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = rect.left() + t * rect.width();
            let c = self.lut[(t * 255.0) as usize];
            mesh.colored_vertex(pos2(x, rect.top()), c);
            mesh.colored_vertex(pos2(x, rect.bottom()), c);
            if i > 0 {
                let k = 2 * i as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        p.add(mesh);
        p.rect_stroke(rect, CornerRadius::same(2), Stroke::new(1.0_f32, theme::CARD_BORDER), StrokeKind::Outside);
    }

    /// The image with its frequency gutter (labels right-aligned at `gutter_right`)
    /// and a hover readout.
    pub fn paint_hero(&mut self, ui: &egui::Ui, rect: Rect, gutter_right: f32) {
        let ctx = ui.ctx().clone();
        let tex = self.output.render(self.head, &self.lut, self.part_colours, &ctx, "spectro-out");
        self.paint_image(ui, rect, tex);
        let p = ui.painter();
        for (hz, label, line) in FREQ_LABELS {
            let y = rect.bottom() - freq_to_y(hz) * rect.height();
            let a = if line { 0.08 } else { 0.035 };
            p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0_f32, alpha(Color32::WHITE, a)));
            p.text(pos2(gutter_right, y), egui::Align2::RIGHT_CENTER, label, theme::mono(9.0), if line { theme::MUTED } else { theme::DIM });
        }
        let Some(pos) = ui.ctx().pointer_hover_pos().filter(|p| rect.contains(*p)) else { return };
        let fy = (rect.bottom() - pos.y) / rect.height();
        let fx = (pos.x - rect.left()) / rect.width();
        let x = (fx * HISTORY as f32) as usize;
        let row = ((fy * ROWS as f32) as usize).min(ROWS - 1);
        let db = self.output.hist[(self.head + x.min(HISTORY - 1)) % HISTORY * ROWS + row];
        p.line_segment([pos2(rect.left(), pos.y), pos2(rect.right(), pos.y)], Stroke::new(1.0_f32, alpha(Color32::WHITE, 0.22)));
        p.line_segment([pos2(pos.x, rect.top()), pos2(pos.x, rect.bottom())], Stroke::new(1.0_f32, alpha(Color32::WHITE, 0.10)));
        let text = format!("{}   {:.0} dB", format_hz(y_to_freq(fy)), db.max(DB_FLOOR));
        let galley = p.layout_no_wrap(text, theme::mono(10.0), theme::TEXT);
        let size = galley.size() + egui::vec2(14.0, 8.0);
        // keep the label inside the image, on the side away from the pointer
        let mut at = pos + egui::vec2(12.0, -size.y - 8.0);
        if at.x + size.x > rect.right() - 6.0 {
            at.x = pos.x - size.x - 12.0;
        }
        at.y = at.y.max(rect.top() + 6.0);
        let pill = Rect::from_min_size(at, size);
        p.rect_filled(pill, CornerRadius::same(6), alpha(theme::BG, 0.85));
        p.rect_stroke(pill, CornerRadius::same(6), Stroke::new(1.0_f32, alpha(self.accent(), 0.5)), StrokeKind::Inside);
        p.galley(pill.min + egui::vec2(7.0, 4.0), galley, theme::TEXT);
    }

    /// The image, a glowing "now" edge on the right, a vignette and a hairline frame.
    fn paint_image(&self, ui: &egui::Ui, rect: Rect, tex: egui::TextureId) {
        let p = ui.painter();
        let r = CornerRadius::same(6);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.add(RectShape::filled(rect, r, Color32::WHITE).with_texture(tex, uv));
        // the "now" edge on the right, where new columns appear
        let glow = self.accent();
        let x = rect.right() - 1.5;
        let (y0, y1) = (rect.top() + 4.0, rect.bottom() - 4.0);
        p.line_segment([pos2(x, y0), pos2(x, y1)], Stroke::new(3.0_f32, alpha(glow, 0.22)));
        p.line_segment([pos2(x, y0), pos2(x, y1)], Stroke::new(1.0_f32, alpha(glow, 0.75)));
        // a soft inner vignette, then a hairline frame
        for (i, a) in [(1.0, 0.30), (3.0, 0.14)] {
            p.rect_stroke(rect.shrink(i), r, Stroke::new(2.0 * i, alpha(theme::BG, a)), StrokeKind::Inside);
        }
        p.rect_stroke(rect, r, Stroke::new(1.0_f32, theme::CARD_BORDER), StrokeKind::Inside);
    }
}

#[cfg(test)]
impl SpectrogramView {
    fn render_for_test(&mut self) {
        let lut = self.lut;
        self.output.paint(self.head, &lut, self.part_colours);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luts_run_dark_to_bright() {
        for p in Palette::ALL {
            let lut = p.lut();
            let lum = |c: Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
            assert!(lum(lut[0]) < 40, "{p:?}");
            assert!(lum(lut[255]) > 600, "{p:?}");
            assert!(lum(lut[128]) > lum(lut[0]) && lum(lut[255]) > lum(lut[128]));
        }
    }

    #[test]
    fn db_and_frequency_mapping() {
        assert_eq!(db_to_index(DB_FLOOR), 0);
        assert_eq!(db_to_index(0.0), 255);
        assert!(freq_to_y(VIEW_MIN_HZ).abs() < 1e-6);
        assert!((freq_to_y(VIEW_MAX_HZ) - 1.0).abs() < 1e-6);
        for hz in [50.0, 440.0, 1000.0, 12_000.0] {
            assert!((y_to_freq(freq_to_y(hz)) / hz - 1.0).abs() < 1e-4);
        }
        assert_eq!(format_hz(1250.0), "1.25 kHz");
    }

    #[test]
    fn history_scrolls_oldest_first() {
        let mut v = SpectrogramView::default();
        for i in 0..HISTORY + 3 {
            let mut c = Column::silent(DB_FLOOR);
            c.output[0] = -(i as f32);
            v.push(&c);
        }
        assert_eq!(v.output.hist[v.head * ROWS], -3.0);
    }

    #[test]
    fn part_colours_tint_each_pixel_by_its_part() {
        let mut v = SpectrogramView::default();
        let mut c = Column::silent(DB_FLOOR);
        c.output[10] = -6.0;
        c.part[10] = 1;
        c.output[20] = -6.0; // loud but no part named: stays in the palette
        v.push(&c);
        let x = HISTORY - 1;
        let pixel = |v: &SpectrogramView, row: usize| v.output.img.pixels[(ROWS - 1 - row) * HISTORY + x];
        v.part_colours = true;
        v.render_for_test();
        let (tinted, plain) = (pixel(&v, 10), pixel(&v, 20));
        let cyan = theme::part_accent(1);
        let dist = |a: Color32, b: Color32| (a.r() as i32 - b.r() as i32).abs() + (a.g() as i32 - b.g() as i32).abs() + (a.b() as i32 - b.b() as i32).abs();
        assert!(dist(tinted, cyan) < 90, "part 2's cyan: {tinted:?} vs {cyan:?}");
        assert_eq!(plain, v.lut[db_to_index(-6.0)]);
        assert_eq!(pixel(&v, 0), v.lut[0], "silence stays dark");
        v.part_colours = false;
        v.render_for_test();
        assert_eq!(pixel(&v, 10), v.lut[db_to_index(-6.0)], "off: the palette again");
    }
}
