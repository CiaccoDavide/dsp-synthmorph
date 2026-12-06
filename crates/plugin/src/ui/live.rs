//! The live backdrops of the new engines' Engine cards (D54): the newest voice's
//! state, read from [`crate::engine::Meters::scope`], drawn faintly behind the knobs.
//! One painter per [`Live`] kind. Each one checks the length it gets and draws
//! nothing on a scope it doesn't recognise (for example for a block after an
//! engine change, while the old engine's voice still rings).

use super::skins::Live;
use std::f32::consts::FRAC_1_SQRT_2;
use nih_plug_egui::egui::{self, pos2, Color32, Id, Pos2, Rect, Stroke};

/// The backdrop's overall strength: it sits behind labels and knobs.
const ALPHA: f32 = 0.3;
/// Glyph's remembered picture columns.
const HISTORY: usize = 48;

/// Draw `kind` from `scope` inside `area`. `accent` is the skin's accent.
pub fn paint(p: &egui::Painter, area: Rect, kind: Live, scope: &[f32], accent: Color32, id: Id) {
    match kind {
        Live::Bars => bars(p, area, scope),
        Live::Pixels => pixels(p, area, scope, accent, id),
        Live::Formants => formants(p, area, scope, accent),
        Live::Modes => modes(p, area, scope),
        Live::Birds => birds(p, area, scope, accent),
        Live::Trail => trail(p, area, scope, accent),
        Live::Surf => surf(p, area, scope, accent),
        Live::Cycle => cycle(p, area, scope, accent),
        Live::Wheels => wheels(p, area, scope, accent),
        Live::Balls => balls(p, area, scope, accent),
        Live::Cells => cells(p, area, scope, accent),
        Live::Sheet => sheet(p, area, scope, accent),
        Live::Links => links(p, area, scope, accent),
        Live::Storm => storm(p, area, scope, accent),
        Live::Tape => tape(p, area, scope, accent),
        Live::Circle => circle(p, area, scope, accent),
        Live::Strip => strip(p, area, scope, accent),
        Live::Ripples => ripples(p, area, scope, accent),
        Live::Fog => fog(p, area, scope, accent),
        Live::Nautilus => nautilus(p, area, scope, accent),
        Live::Lissajous => lissajous(p, area, scope, accent),
        Live::Petals => petals(p, area, scope, accent),
        Live::Tuner => tuner(p, area, scope, accent),
        Live::Callers => callers(p, area, scope, accent),
    }
}

fn fade(c: Color32, a: f32) -> Color32 {
    let a = (a * ALPHA).clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
}

/// Heights 0..1 for amplitudes, in dB over the loudest (a 48 dB window).
fn relative_db(levels: &[f32], out: &mut [f32]) {
    let top = levels.iter().fold(1e-9_f32, |m, &a| m.max(a.abs()));
    for (o, &a) in out.iter_mut().zip(levels) {
        let db = 20.0 * (a.abs() / top).max(1e-6).log10();
        *o = ((db + 48.0) / 48.0).clamp(0.0, 1.0);
    }
}

/// A hue wheel (0..1 → a saturated colour), for Prism's rainbow.
pub fn hue(h: f32) -> Color32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

/// Prism: each pair of partials as a bar, lowest on the left, in rainbow order.
fn bars(p: &egui::Painter, area: Rect, scope: &[f32]) {
    if scope.len() != 32 {
        return;
    }
    let mut h = [0.0; 32];
    relative_db(scope, &mut h);
    let w = area.width() / 32.0;
    for (i, &v) in h.iter().enumerate() {
        if v <= 0.0 {
            continue;
        }
        let x = area.left() + i as f32 * w;
        let r = Rect::from_min_max(pos2(x + 2.0, area.bottom() - v * v * area.height() * 0.7), pos2(x + w - 2.0, area.bottom()));
        p.rect_filled(r, 1.0, fade(hue(i as f32 / 32.0 * 0.8), 0.4));
    }
}

/// Glyph: the rows' levels as a column of lit pixels, scrolling left, so the picture
/// the engine draws on the spectrogram also crosses the card.
fn pixels(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32, id: Id) {
    let rows = scope.len();
    if rows == 0 || rows > 32 {
        return;
    }
    let mut col = [0.0_f32; 32];
    col[..rows].copy_from_slice(scope);
    let history = p.ctx().data_mut(|d| {
        let h = d.get_temp_mut_or_insert_with::<Vec<[f32; 32]>>(id, Vec::new);
        h.push(col);
        if h.len() > HISTORY {
            h.remove(0);
        }
        h.clone()
    });
    let cell = (area.height() / rows as f32).min(area.width() / HISTORY as f32);
    let right = area.right();
    for (age, c) in history.iter().rev().enumerate() {
        let x = right - (age + 1) as f32 * cell;
        if x < area.left() {
            break;
        }
        for (row, &v) in c[..rows].iter().enumerate() {
            if v <= 0.02 {
                continue;
            }
            let y = area.bottom() - (row + 1) as f32 * cell;
            let r = Rect::from_min_size(pos2(x + 0.5, y + 0.5), egui::vec2(cell - 1.0, cell - 1.0));
            p.rect_filled(r, 0.0, fade(accent, v.min(1.0) * (1.0 - age as f32 / HISTORY as f32)));
        }
    }
}

/// Chorale: the five formants (Hz, level) as one curve over a log axis, 100 Hz–5 kHz.
fn formants(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() != 10 {
        return;
    }
    let (lo, hi) = (100f32.ln(), 5000f32.ln());
    let top = (0..5).fold(1e-9_f32, |m, i| m.max(scope[2 * i + 1].abs()));
    let n = 96;
    let mut pts = [Pos2::ZERO; 96];
    for (k, pt) in pts.iter_mut().enumerate() {
        let t = k as f32 / (n - 1) as f32;
        let f = lo + t * (hi - lo);
        let mut y = 0.0_f32;
        for i in 0..5 {
            let c = scope[2 * i].max(1.0).ln();
            let d = (f - c) / 0.12;
            y += scope[2 * i + 1].abs() / top * (-d * d).exp();
        }
        *pt = pos2(area.left() + t * area.width(), area.bottom() - y.min(1.0) * area.height() * 0.9);
    }
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(2.0_f32, fade(accent, 1.0))));
    for i in 0..5 {
        let t = ((scope[2 * i].max(1.0).ln() - lo) / (hi - lo)).clamp(0.0, 1.0);
        let x = area.left() + t * area.width();
        p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.0_f32, fade(accent, 0.35)));
    }
}

/// Hollow's tint along Material: wood, then glass, then metal.
pub fn material_tint(m: f32) -> Color32 {
    let stops = [(0.0, [196.0, 128.0, 72.0]), (0.5, [150.0, 220.0, 235.0]), (1.0, [235.0, 215.0, 150.0])];
    let m = m.clamp(0.0, 1.0);
    let (a, b) = if m < 0.5 { (stops[0], stops[1]) } else { (stops[1], stops[2]) };
    let t = (m - a.0) / (b.0 - a.0);
    let c = |k: usize| (a.1[k] + t * (b.1[k] - a.1[k])) as u8;
    Color32::from_rgb(c(0), c(1), c(2))
}

/// Hollow: the modes' amplitudes as thin ringing bars, tinted by Material.
fn modes(p: &egui::Painter, area: Rect, scope: &[f32]) {
    let n = scope.len().saturating_sub(1);
    if n == 0 || n > 63 {
        return;
    }
    let tint = material_tint(scope[0]);
    let mut h = [0.0; 63];
    relative_db(&scope[1..], &mut h[..n]);
    let w = area.width() / n as f32;
    for (i, &v) in h[..n].iter().enumerate() {
        if v <= 0.0 {
            continue;
        }
        let x = area.left() + (i as f32 + 0.5) * w;
        let half = v * area.height() * 0.5;
        let mid = area.center().y;
        p.line_segment([pos2(x, mid - half), pos2(x, mid + half)], Stroke::new((w * 0.35).max(1.5), fade(tint, 0.9)));
    }
}

/// Swarm: each bird as a dot, pan across, pitch up, size by level.
fn birds(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.is_empty() || !scope.len().is_multiple_of(3) {
        return;
    }
    let n = scope.len() / 3;
    let span = (0..n).fold(150.0_f32, |m, i| m.max(scope[3 * i].abs())) * 1.15;
    let mid = area.center();
    p.line_segment([pos2(area.left(), mid.y), pos2(area.right(), mid.y)], Stroke::new(1.0_f32, fade(accent, 0.25)));
    for i in 0..n {
        let (off, pan, amp) = (scope[3 * i], scope[3 * i + 1], scope[3 * i + 2]);
        if amp <= 0.01 {
            continue;
        }
        let at = pos2(mid.x + pan.clamp(-1.0, 1.0) * area.width() * 0.45, mid.y - off / span * area.height() * 0.5);
        let a = amp.min(1.0);
        p.circle_filled(at, 5.0 + 4.0 * a, fade(accent, 0.25 * a));
        p.circle_filled(at, 1.8 + 1.5 * a, fade(Color32::WHITE, 0.6 + 0.4 * a));
    }
}

/// Orbit: the attractor's last points as a glowing line, oldest faintest.
fn trail(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() < 4 || !scope.len().is_multiple_of(2) {
        return;
    }
    let n = (scope.len() / 2).min(32);
    let c = area.center();
    // fit the points to the area: each system (and Chaos) has its own size
    let (mut mx, mut my) = (0.2_f32, 0.2_f32);
    for k in 0..n {
        mx = mx.max(scope[2 * k].abs());
        my = my.max(scope[2 * k + 1].abs());
    }
    let (sx, sy) = (area.width() * 0.46 / mx, area.height() * 0.46 / my);
    let pt = |k: usize| egui::vec2(scope[2 * k] * sx, -scope[2 * k + 1] * sy);
    // a Catmull-Rom curve through the points, four segments between each pair
    const SUB: usize = 4;
    let mut prev = c + pt(0);
    for k in 1..n {
        let (p0, p1, p2, p3) = (pt(k.saturating_sub(2)), pt(k - 1), pt(k), pt((k + 1).min(n - 1)));
        let a = k as f32 / n as f32;
        for j in 1..=SUB {
            let t = j as f32 / SUB as f32;
            let (t2, t3) = (t * t, t * t * t);
            let q = 0.5 * ((2.0 * p1) + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3);
            let next = c + q;
            p.line_segment([prev, next], Stroke::new(1.0 + 1.5 * a, fade(accent, a)));
            prev = next;
        }
    }
    p.circle_filled(c + pt(n - 1), 3.0, fade(Color32::WHITE, 1.0));
}

/// Undertow: the wave's height over one period as water (columns up to the curve), the
/// foam as spray scattered above the crest, the backwash as a thin falling band near the
/// bottom, and a bright dot where the newest note is in its wave.
fn surf(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    use synth_core::engines::undertow::{SCOPE_LEN, SCOPE_POINTS as N};
    if scope.len() != SCOPE_LEN {
        return;
    }
    let (h, foam, back) = (&scope[..N], &scope[N..2 * N], &scope[2 * N..3 * N]);
    let (phi, level) = (scope[3 * N].clamp(0.0, 1.0), scope[3 * N + 1]);
    let top = h.iter().fold(0.05_f32, |m, &v| m.max(v));
    let base = area.bottom() - area.height() * 0.08;
    let span = area.height() * 0.7;
    let x_at = |t: f32| area.left() + t * area.width();
    let y_at = |v: f32| base - (v / top).clamp(0.0, 1.0) * span;
    // the water: thin columns under a smooth curve through the points
    let at = |t: f32| {
        let f = t * (N - 1) as f32;
        let i = (f as usize).min(N - 2);
        let u = f - i as f32;
        h[i] + (h[i + 1] - h[i]) * u
    };
    let cols = 64;
    let mut prev = pos2(x_at(0.0), y_at(at(0.0)));
    for k in 0..=cols {
        let t = k as f32 / cols as f32;
        let pt = pos2(x_at(t), y_at(at(t)));
        p.line_segment([pt, pos2(pt.x, base)], Stroke::new(area.width() / cols as f32, fade(accent, 0.1)));
        if k > 0 {
            p.line_segment([prev, pt], Stroke::new(2.0_f32, fade(accent, 0.8)));
        }
        prev = pt;
    }
    // the foam: spray above the curve where the foam envelope is up (a fixed scatter)
    for (i, &f) in foam.iter().enumerate() {
        if f < 0.05 {
            continue;
        }
        let t = i as f32 / (N - 1) as f32;
        for j in 0..6 {
            let seed = (i * 7 + j * 13) as f32;
            let dx = ((seed * 12.9898).sin() * 43_758.547).fract() - 0.5;
            let dy = ((seed * 78.233).sin() * 12_345.679).fract().abs();
            let pt = pos2(x_at(t) + dx * area.width() / N as f32 * 2.0, y_at(at(t)) - dy * f * area.height() * 0.25);
            p.circle_filled(pt, 1.2 + 1.5 * f, fade(Color32::WHITE, 0.4 + 0.6 * f));
        }
    }
    // the backwash: a falling band along the bottom
    let btop = back.iter().fold(1e-3_f32, |m, &v| m.max(v));
    for (i, &b) in back.iter().enumerate() {
        if b <= 0.01 {
            continue;
        }
        let t = i as f32 / (N - 1) as f32;
        let x = x_at(t);
        p.line_segment([pos2(x, base), pos2(x, base + (b / btop) * area.height() * 0.07)], Stroke::new(area.width() / N as f32, fade(accent, 0.5)));
    }
    // where the note is
    let at_phi = pos2(x_at(phi), y_at(level.max(0.0)));
    p.circle_filled(at_phi, 7.0, fade(accent, 0.5));
    p.circle_filled(at_phi, 3.0, fade(Color32::WHITE, 1.0));
}

/// Fern: one cycle of the waveform (64 points, normalised to ±1) as a line with a soft
/// glow under it, through the middle of the card.
fn cycle(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() != 64 {
        return;
    }
    let mid = area.center().y;
    let amp = area.height() * 0.38;
    let pt = |i: usize| pos2(area.left() + area.width() * i as f32 / 63.0, mid - scope[i].clamp(-1.0, 1.0) * amp);
    p.line_segment([pos2(area.left(), mid), pos2(area.right(), mid)], Stroke::new(1.0_f32, fade(accent, 0.25)));
    for i in 1..64 {
        let (a, b) = (pt(i - 1), pt(i));
        p.line_segment([a, b], Stroke::new(6.0_f32, fade(accent, 0.15)));
        p.line_segment([a, b], Stroke::new(2.0_f32, fade(accent, 0.9)));
    }
}

/// Ratchet's scope: [steps, hits, rotate, count], then (place, note, light) per wheel.
fn wheels(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() < 4 {
        return;
    }
    let (steps, hits, count) = (scope[0].max(1.0) as i64, scope[1] as i64, scope[3] as usize);
    if count == 0 || scope.len() != 4 + 3 * count {
        return;
    }
    let pitch = Color32::from_rgb(0xf4, 0xea, 0xd2);
    let gap = area.width() / count as f32;
    let radius = (area.height() * 0.42).min(gap * 0.46);
    let dot = (radius * 0.08).clamp(1.5, 4.0);
    for k in 0..count {
        let (place, light) = (scope[4 + 3 * k], scope[6 + 3 * k].clamp(0.0, 1.0));
        let c = pos2(area.left() + gap * (k as f32 + 0.5), area.center().y);
        let at = |s: f32, r: f32| {
            let a = std::f32::consts::TAU * s / steps as f32 - std::f32::consts::FRAC_PI_2;
            pos2(c.x + r * a.cos(), c.y + r * a.sin())
        };
        p.circle_stroke(c, radius, Stroke::new(1.0_f32, fade(accent, 0.2)));
        let now = place.floor() as i64;
        for j in 0..steps {
            let hit = synth_core::engines::ratchet::is_hit(j, hits, steps);
            let q = at(j as f32, radius);
            if j == now.rem_euclid(steps) && light > 0.01 {
                p.circle_filled(q, dot * (1.5 + 1.5 * light), fade(accent, 0.35 * light));
            }
            if hit {
                p.circle_filled(q, dot, fade(accent, 0.5));
            } else {
                p.circle_stroke(q, dot * 0.6, Stroke::new(1.0_f32, fade(accent, 0.3)));
            }
        }
        // the hand: the stream's place in the pattern
        p.line_segment([c, at(place, radius * 0.8)], Stroke::new(1.5_f32, fade(pitch, 0.5)));
        p.circle_filled(c, dot, fade(pitch, 0.5));
    }
}

/// Bounce's scope: [count], then (pan, height, light) per ball.
fn balls(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.is_empty() {
        return;
    }
    let count = scope[0] as usize;
    if count == 0 || scope.len() != 1 + 3 * count {
        return;
    }
    let floor = area.top() + area.height() * 0.82;
    let top = area.top() + area.height() * 0.12;
    let r = (area.height() * 0.035).clamp(3.0, 9.0);
    let white = Color32::from_rgb(0xf2, 0xf7, 0xf4);
    p.line_segment([pos2(area.left() + 8.0, floor + r), pos2(area.right() - 8.0, floor + r)], Stroke::new(2.0_f32, fade(white, 0.5)));
    for b in 0..count {
        let (pan, h, light) = (scope[1 + 3 * b], scope[2 + 3 * b].clamp(0.0, 1.0), scope[3 + 3 * b].clamp(0.0, 1.0));
        // spread by pan, and a little by ball so a centred flock still reads
        let x = area.center().x + area.width() * (0.4 * pan.clamp(-1.0, 1.0) + 0.05 * (b as f32 - 0.5 * (count - 1) as f32));
        let y = floor - h * (floor - top);
        if light > 0.01 {
            p.circle_filled(pos2(x, floor + r), r * (1.0 + 1.5 * (1.0 - light)), fade(accent, 0.4 * light));
        }
        // a shadow that shrinks as the ball rises
        p.line_segment([pos2(x - r * (1.0 - 0.6 * h), floor + r), pos2(x + r * (1.0 - 0.6 * h), floor + r)], Stroke::new(2.0_f32, fade(Color32::BLACK, 0.8)));
        p.circle_filled(pos2(x, y), r, fade(accent, 0.75));
        p.circle_filled(pos2(x - r * 0.3, y - r * 0.3), r * 0.35, fade(white, 0.6));
    }
}

/// Life's scope: [cells, rows], then each row (oldest first) as its low and high 16
/// bits. Drawn newest at the right, cell 0 at the bottom (low partials low).
fn cells(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() < 2 {
        return;
    }
    let (count, rows) = (scope[0] as usize, scope[1] as usize);
    if count == 0 || count > 32 || scope.len() != 2 + 2 * rows {
        return;
    }
    let columns = synth_core::engines::life::HISTORY;
    let (cw, ch) = (area.width() / columns as f32, area.height() / count as f32);
    for k in 0..rows {
        let row = scope[2 + 2 * k] as u32 | (scope[3 + 2 * k] as u32) << 16;
        let col = columns - rows + k;
        // older rows fade
        let age = (rows - 1 - k) as f32 / columns as f32;
        let color = fade(accent, 0.15 + 0.5 * (1.0 - age));
        for i in 0..count {
            if row >> i & 1 == 1 {
                let x = area.left() + col as f32 * cw;
                let y = area.bottom() - (i + 1) as f32 * ch;
                p.rect_filled(Rect::from_min_size(pos2(x + 1.0, y + 1.0), egui::vec2((cw - 2.0).max(1.0), (ch - 2.0).max(1.0))), 1.0, color);
            }
        }
    }
}

/// Mesh's scope: [cols, rows, hit x, hit y, listen x, listen y] (0..1 across the sheet),
/// then the displacement at cols × rows points, row by row, scaled to ±1. Drawn as a
/// wire mesh, each point lifted by its displacement; a ring marks the Hit point and a
/// dot the Listen point.
fn sheet(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() < 6 {
        return;
    }
    let (cols, rows) = (scope[0] as usize, scope[1] as usize);
    if !(2..=58).contains(&cols) || !(2..=58).contains(&rows) || scope.len() != 6 + cols * rows {
        return;
    }
    let inner = area.shrink2(egui::vec2(area.width() * 0.04, area.height() * 0.12));
    let lift = inner.height() / rows as f32 * 0.7;
    let at = |i: usize, j: usize| {
        let v = scope[6 + j * cols + i].clamp(-1.0, 1.0);
        pos2(inner.left() + (i as f32 + 0.5) / cols as f32 * inner.width(), inner.top() + (j as f32 + 0.5) / rows as f32 * inner.height() - v * lift)
    };
    // rows as lines across, columns barely there: a surface rather than a cage
    let line = Stroke::new(1.3_f32, fade(accent, 0.6));
    let soft = Stroke::new(1.0_f32, fade(accent, 0.15));
    for j in 0..rows {
        for i in 0..cols {
            if i + 1 < cols {
                p.line_segment([at(i, j), at(i + 1, j)], line);
            }
            if j + 1 < rows {
                p.line_segment([at(i, j), at(i, j + 1)], soft);
            }
        }
    }
    let spot = |x: f32, y: f32| pos2(inner.left() + x.clamp(0.0, 1.0) * inner.width(), inner.top() + y.clamp(0.0, 1.0) * inner.height());
    let white = Color32::from_rgb(0xee, 0xf3, 0xf6);
    p.circle_stroke(spot(scope[2], scope[3]), 6.0, Stroke::new(2.0_f32, fade(white, 0.9)));
    p.circle_filled(spot(scope[4], scope[5]), 3.5, fade(white, 0.9));
}

/// Sympathy's scope: [notes, partials, reach (cents), B], then for each held note its
/// f0 and its partials' levels (0..1). Each note is a column, its partials placed by
/// pitch (so shared partials sit level with each other), lit by level; lines join
/// partials of different notes that lie within Reach and both sound.
fn links(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() < 4 {
        return;
    }
    let (notes, count, reach, b) = (scope[0] as usize, scope[1] as usize, scope[2].max(1.0), scope[3].max(0.0));
    if notes == 0 || notes > 8 || !(4..=16).contains(&count) || scope.len() != 4 + notes * (1 + count) {
        return;
    }
    let hz = |n: usize, k: usize| {
        let f0 = scope[4 + n * (1 + count)];
        let m = (k + 1) as f32;
        f0 * m * (1.0 + b * m * m).sqrt()
    };
    let level = |n: usize, k: usize| scope[5 + n * (1 + count) + k];
    let (mut lo, mut hi) = (f32::MAX, 0.0f32);
    for n in 0..notes {
        if hz(n, 0) <= 0.0 {
            return;
        }
        lo = lo.min(hz(n, 0).log2());
        hi = hi.max(hz(n, count - 1).log2());
    }
    let inner = area.shrink2(egui::vec2(area.width() * 0.08, area.height() * 0.1));
    let span = (hi - lo).max(1.0);
    // notes spread across in pitch order
    let mut order = [0usize; 8];
    for (i, o) in order.iter_mut().enumerate().take(notes) {
        *o = i;
    }
    order[..notes].sort_by(|&a, &c| hz(a, 0).total_cmp(&hz(c, 0)));
    let mut column = [0.0f32; 8];
    for (slot, &n) in order[..notes].iter().enumerate() {
        column[n] = inner.left() + (slot as f32 + 0.5) / notes as f32 * inner.width();
    }
    let at = |n: usize, k: usize| pos2(column[n], inner.bottom() - (hz(n, k).log2() - lo) / span * inner.height());
    let white = Color32::from_rgb(0xfa, 0xee, 0xde);
    for a in 0..notes {
        for c in a + 1..notes {
            for i in 0..count {
                for j in 0..count {
                    let both = level(a, i).min(level(c, j));
                    if both < 0.03 {
                        continue;
                    }
                    let cents = 1200.0 * (hz(c, j) / hz(a, i)).log2();
                    let w = (-(cents / reach).powi(2)).exp();
                    if w > 0.05 {
                        p.line_segment([at(a, i), at(c, j)], Stroke::new(1.0 + 2.0 * both, fade(white, (both * w).sqrt() * 0.9)));
                    }
                }
            }
        }
    }
    for n in 0..notes {
        p.line_segment([at(n, 0), at(n, count - 1)], Stroke::new(1.0_f32, fade(accent, 0.25)));
        for k in 0..count {
            let lv = level(n, k);
            p.circle_filled(at(n, k), 1.5 + 2.5 * lv.sqrt(), fade(accent, 0.15 + 0.5 * lv.sqrt()));
        }
    }
}

/// Squall's scope: [gust, wind level, thunder strike, drops], then each recent drop
/// as (age 0..1, harmonic height 0..1, pan −1..1). Drops fall as short streaks to a
/// height set by their harmonic and spread by pan, rippling out as they age; the wind
/// is a wavy line that swells with the gust; a strike flashes the card and draws a bolt.
fn storm(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() < 4 {
        return;
    }
    let (gust, wind, strike, count) = (scope[0], scope[1], scope[2], scope[3] as usize);
    if count > 20 || scope.len() != 4 + 3 * count || !(gust.is_finite() && wind.is_finite() && strike.is_finite()) {
        return;
    }
    let white = Color32::from_rgb(0xee, 0xf2, 0xf6);
    let inner = area.shrink2(egui::vec2(area.width() * 0.04, area.height() * 0.08));
    // lightning: a flash and a jagged bolt, fixed in shape so it doesn't flicker about
    if strike > 0.05 {
        p.rect_filled(area, 8.0, fade(white, 0.35 * strike));
        let mut x = inner.left() + inner.width() * 0.72;
        let mut prev = pos2(x, inner.top());
        for (i, dx) in [-14.0, 10.0, -18.0, 12.0, -10.0, 16.0].iter().enumerate() {
            x += dx;
            let next = pos2(x, inner.top() + (i + 1) as f32 / 6.0 * inner.height() * 0.8);
            p.line_segment([prev, next], Stroke::new(2.5_f32, fade(white, strike)));
            prev = next;
        }
    }
    // the wind: a line across the middle, its waves deeper as the gust swells
    let t = p.ctx().input(|i| i.time) as f32;
    let depth = inner.height() * 0.12 * (wind * gust).clamp(0.0, 1.0);
    let mid = inner.center().y;
    let points: Vec<Pos2> = (0..=48).map(|i| {
        let u = i as f32 / 48.0;
        pos2(inner.left() + u * inner.width(), mid + depth * (TAU_F * (2.0 * u - 0.4 * t)).sin() * (0.6 + 0.4 * (TAU_F * (0.7 * u + 0.13 * t)).sin()))
    }).collect();
    p.add(egui::Shape::line(points, Stroke::new(1.5_f32, fade(white, 0.4 + 0.5 * wind))));
    // the drops
    for &[age, height, pan] in scope[4..].as_chunks::<3>().0 {
        let (age, height, pan) = (age.clamp(0.0, 1.0), height.clamp(0.0, 1.0), pan.clamp(-1.0, 1.0));
        let x = inner.center().x + pan * inner.width() * 0.46;
        let y = inner.bottom() - height * inner.height() * 0.85;
        if age < 0.25 {
            let fall = 1.0 - age / 0.25;
            p.line_segment([pos2(x, y - 18.0 - 30.0 * fall), pos2(x, y - 30.0 * fall)], Stroke::new(1.5_f32, fade(accent, 0.9)));
        }
        let r = 3.0 + 16.0 * age;
        p.add(egui::Shape::ellipse_stroke(pos2(x, y), egui::vec2(r, r * 0.35), Stroke::new(1.2_f32, fade(accent, 1.0 - age))));
    }
}

const TAU_F: f32 = std::f32::consts::TAU;

/// Rust's scope: [age, left head, right head (0..1)], then 58 points of the loop. The
/// cycle is drawn as a line that turns from cream to rust and frays as the tape ages,
/// with a tick for each read head.
fn tape(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    const SHOWN: usize = 58;
    if scope.len() != 3 + SHOWN {
        return;
    }
    let age = scope[0].clamp(0.0, 1.0);
    let cream = Color32::from_rgb(0xf4, 0xe8, 0xd0);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * age) as u8;
    let line = Color32::from_rgb(mix(cream.r(), accent.r()), mix(cream.g(), accent.g()), mix(cream.b(), accent.b()));
    let inner = area.shrink(area.width() * 0.04);
    let mid = inner.center().y;
    let amp = inner.height() * 0.34;
    let x_at = |u: f32| inner.left() + inner.width() * u;
    let pt = |i: usize| pos2(x_at(i as f32 / (SHOWN - 1) as f32), mid - scope[3 + i].clamp(-1.5, 1.5) / 1.5 * amp);
    // the tape itself: a band along the middle
    p.line_segment([pos2(inner.left(), mid), pos2(inner.right(), mid)], Stroke::new(1.0_f32, fade(accent, 0.3)));
    for i in 1..SHOWN {
        let (a, b) = (pt(i - 1), pt(i));
        p.line_segment([a, b], Stroke::new(7.0_f32, fade(line, 0.12 + 0.2 * age)));
        p.line_segment([a, b], Stroke::new(2.0_f32 - age, fade(line, 0.9)));
    }
    // the heads
    for (k, &u) in scope[1..3].iter().enumerate() {
        let x = x_at(u.clamp(0.0, 1.0));
        let h = inner.height() * if k == 0 { 0.46 } else { 0.38 };
        p.line_segment([pos2(x, mid - h), pos2(x, mid + h)], Stroke::new(1.5_f32, fade(accent, 0.8)));
    }
}

/// Huddle's scope: [r, count], then each oscillator's phase (0..1). The oscillators are
/// fireflies on a ring at their phases, glowing brighter as the group gathers, and an
/// arrow from the centre is as long as r.
fn circle(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() < 2 {
        return;
    }
    let (r, n) = (scope[0].clamp(0.0, 1.0), scope[1] as usize);
    if !(2..=16).contains(&n) || scope.len() != 2 + n {
        return;
    }
    let c = area.center();
    let radius = area.height().min(area.width()) * 0.4;
    let at = |phase: f32, len: f32| {
        let a = std::f32::consts::TAU * phase - std::f32::consts::FRAC_PI_2;
        pos2(c.x + len * a.cos(), c.y + len * a.sin())
    };
    p.circle_stroke(c, radius, Stroke::new(1.0_f32, fade(accent, 0.3)));
    // the mean field: its direction is the circular mean of the phases
    let (sx, cx) = scope[2..].iter().fold((0.0f32, 0.0f32), |(s, k), &ph| {
        let a = std::f32::consts::TAU * ph;
        (s + a.sin(), k + a.cos())
    });
    let psi = sx.atan2(cx) / std::f32::consts::TAU;
    p.line_segment([c, at(psi, radius * r)], Stroke::new(3.0_f32, fade(accent, 0.9)));
    p.circle_filled(at(psi, radius * r), 4.0, fade(accent, 0.9));
    for &ph in &scope[2..] {
        let dot = at(ph, radius);
        p.circle_filled(dot, 9.0, fade(accent, 0.15 + 0.25 * r));
        p.circle_filled(dot, 3.5, fade(Color32::from_rgb(0xf4, 0xff, 0xc8), 0.9));
    }
}

/// Shard's scope: [shard length over the buffer, the playhead (0..1), count], then
/// (start 0..1, action) of the recent shards, newest first. The buffer is a strip cut
/// into slices with the playhead on it; the recent shards light their place on the
/// strip, fading with age, and a row of tiles beneath reads them in order, oldest on
/// the left. Forward is the accent, Repeat yellow, Reverse magenta, Skip grey,
/// Stutter orange, and a Gap only an outline.
fn strip(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.len() < 3 {
        return;
    }
    let (len, head, n) = (scope[0], scope[1].clamp(0.0, 1.0), scope[2] as usize);
    if !(len > 0.0 && len <= 1.0) || !(1..=16).contains(&n) || scope.len() != 3 + 2 * n {
        return;
    }
    let colour = |a: f32| match a as u8 {
        1 => Color32::from_rgb(0xf6, 0xd8, 0x4a),
        2 => Color32::from_rgb(0xd8, 0x5a, 0xe8),
        3 => Color32::from_rgb(0x9a, 0xa4, 0xb0),
        4 => Color32::from_rgb(0xf6, 0x8a, 0x3a),
        5 => Color32::from_rgb(0x50, 0x58, 0x66),
        _ => accent,
    };
    let inner = area.shrink(area.width() * 0.04);
    let band = Rect::from_min_max(pos2(inner.left(), inner.top() + inner.height() * 0.3), pos2(inner.right(), inner.top() + inner.height() * 0.55));
    let x_at = |u: f32| band.left() + band.width() * u;
    p.rect_stroke(band, 0.0, Stroke::new(1.0_f32, fade(accent, 0.5)), egui::StrokeKind::Inside);
    // the slice grid (thinned out when the slices are tiny)
    let every = (1.0 / len / 64.0).ceil().max(1.0);
    let mut u = 0.0;
    while u < 1.0 {
        p.line_segment([pos2(x_at(u), band.top()), pos2(x_at(u), band.bottom())], Stroke::new(1.0_f32, fade(accent, 0.25)));
        u += len * every;
    }
    // the recent shards on the strip, oldest first so the newest is on top
    for k in (0..n).rev() {
        let (start, action) = (scope[3 + 2 * k].clamp(0.0, 1.0), scope[4 + 2 * k]);
        let age = 1.0 - k as f32 / n as f32;
        let r = Rect::from_min_max(pos2(x_at(start), band.top()), pos2(x_at((start + len).min(1.0)), band.bottom()));
        if action as u8 == 5 {
            p.rect_stroke(r, 0.0, Stroke::new(1.5_f32, fade(colour(action), 0.9 * age)), egui::StrokeKind::Inside);
        } else {
            p.rect_filled(r, 0.0, fade(colour(action), 0.85 * age));
        }
    }
    // the playhead
    let x = x_at(head);
    p.line_segment([pos2(x, band.top() - 8.0), pos2(x, band.bottom() + 8.0)], Stroke::new(2.0_f32, fade(Color32::WHITE, 1.0)));
    // the row of tiles, in the order they played
    let row = Rect::from_min_max(pos2(inner.left(), inner.top() + inner.height() * 0.68), pos2(inner.right(), inner.top() + inner.height() * 0.8));
    let w = row.width() / 16.0;
    for k in 0..n {
        let action = scope[4 + 2 * k];
        let slot = 15 - k;
        let r = Rect::from_min_size(pos2(row.left() + w * slot as f32 + 1.0, row.top()), egui::vec2(w - 2.0, row.height()));
        if action as u8 == 5 {
            p.rect_stroke(r, 1.0, Stroke::new(1.5_f32, fade(colour(action), 0.9)), egui::StrokeKind::Inside);
        } else {
            p.rect_filled(r, 1.0, fade(colour(action), 0.9));
        }
    }
}

/// Drip's scope: [count], then per recent drop, newest first, (pan −1..1, cents from the
/// note / 1200, seconds since it fell). Each drop is a set of rings spreading from where
/// it fell (pan across, pitch up), fading as they grow over about 1.2 s.
fn ripples(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    const LIFE: f32 = 1.2;
    if scope.is_empty() {
        return;
    }
    let n = scope[0] as usize;
    if n > 15 || scope.len() != 1 + 3 * n {
        return;
    }
    let inner = area.shrink(area.width() * 0.06);
    let foam = Color32::from_rgb(0xe6, 0xfa, 0xf6);
    let reach = inner.height().min(inner.width()) * 0.35;
    for k in (0..n).rev() {
        let (pan, oct, age) = (scope[1 + 3 * k].clamp(-1.0, 1.0), scope[2 + 3 * k].clamp(-2.0, 2.0), scope[3 + 3 * k]);
        if !(0.0..LIFE).contains(&age) {
            continue;
        }
        let at = pos2(inner.center().x + pan * inner.width() * 0.45, inner.center().y - oct / 2.0 * inner.height() * 0.45);
        let life = 1.0 - age / LIFE;
        // three rings, each a little behind the last; flattened like water seen at an angle
        for ring in 0..3 {
            let t = age - 0.12 * ring as f32;
            if t <= 0.0 {
                continue;
            }
            let r = reach * (t / LIFE).sqrt();
            let shape: Vec<Pos2> = (0..40).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 40.0;
                pos2(at.x + r * a.cos(), at.y + 0.45 * r * a.sin())
            }).collect();
            p.add(egui::Shape::closed_line(shape, Stroke::new(1.5_f32, fade(accent, 0.9 * life * (1.0 - 0.25 * ring as f32)))));
        }
        if age < 0.15 {
            p.circle_filled(at, 3.0, fade(foam, 1.0 - age / 0.15));
        }
    }
}

/// Haze's scope: [count], then per partial (level 0..1 of the loudest, bandwidth 0..1).
/// Each partial is a column at its place on the harmonic row, as tall as its level in dB.
/// A clear partial is a thin bright line; a hazy one spreads into a soft, wide glow (its
/// band's width in harmonic spacings, at least a sliver), so Bandwidth 1 fills the row.
fn fog(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.is_empty() {
        return;
    }
    let n = scope[0] as usize;
    if !(1..=31).contains(&n) || scope.len() != 1 + 2 * n {
        return;
    }
    let inner = area.shrink(area.width() * 0.04);
    let floor = inner.bottom();
    let step = inner.width() / n as f32;
    let mist = Color32::from_rgb(0xe8, 0xe0, 0xf4);
    let mut levels = [0.0f32; 31];
    relative_db(&scope[1..].iter().step_by(2).copied().collect::<Vec<_>>(), &mut levels[..n]);
    for k in 0..n {
        let (h, b) = (levels[k], scope[2 + 2 * k].clamp(0.0, 1.0));
        if h <= 0.0 {
            continue;
        }
        let x = inner.left() + step * (k as f32 + 0.5);
        let top = floor - inner.height() * 0.9 * h;
        // the band's width relative to the harmonic spacing: 0.1 % at 0, all of it at 1
        let spread = (10f32.powf(-3.0 + 3.0 * b) * step).max(1.5);
        // wide glows overlap their neighbours: thinner, so the row stays a mist behind the
        // labels rather than a wall
        let overlap = (2.8 * spread / step).max(1.0);
        for layer in 0..3 {
            let w = spread * (1.0 + layer as f32 * 0.6);
            let a = (0.4 - 0.1 * layer as f32) / (overlap * overlap);
            p.rect_filled(Rect::from_min_max(pos2(x - 0.5 * w, top), pos2(x + 0.5 * w, floor)), 0.0, fade(accent, a));
        }
        p.line_segment([pos2(x, top), pos2(x, floor)], Stroke::new(1.0_f32, fade(mist, 0.9 * (1.0 - b))));
    }
}

/// Spiral's scope: [count], then per partial (its ratio over the note, its level 0..1).
/// A logarithmic spiral turns once an octave from the note at its centre; each partial
/// is a dot at its ratio on it, sized and lit by its level, so a harmonic series lines
/// up on spokes and a golden one fans out evenly.
fn nautilus(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    if scope.is_empty() {
        return;
    }
    let n = scope[0] as usize;
    if !(1..=31).contains(&n) || scope.len() != 1 + 2 * n {
        return;
    }
    let c = area.center();
    let reach = area.height().min(area.width()) * 0.46;
    // seven octaves from the centre out, the radius growing linearly with the octave
    let at = |octave: f32| {
        let a = std::f32::consts::TAU * octave - std::f32::consts::FRAC_PI_2;
        let rad = reach * (0.08 + 0.92 * (octave / 7.0).clamp(0.0, 1.0));
        pos2(c.x + rad * a.cos(), c.y + rad * a.sin())
    };
    let line: Vec<Pos2> = (0..=280).map(|i| at(i as f32 / 40.0)).collect();
    p.add(egui::Shape::line(line, Stroke::new(1.0_f32, fade(accent, 0.35))));
    let chalk = Color32::from_rgb(0xf4, 0xee, 0xdc);
    for k in 0..n {
        let (ratio, level) = (scope[1 + 2 * k], scope[2 + 2 * k].clamp(0.0, 1.0));
        if ratio.is_nan() || ratio < 1.0 || level <= 0.0 {
            continue;
        }
        let q = at(ratio.log2());
        let lv = level.sqrt();
        p.circle_filled(q, 3.0 + 7.0 * lv, fade(accent, 0.25 + 0.5 * lv));
        p.circle_filled(q, 1.5 + 2.0 * lv, fade(chalk, 0.5 + 0.5 * lv));
    }
}

/// Helix's scope: one note cycle as 32 (L, R) points. Drawn as a vectorscope, mid up
/// and side across (the usual 45° turn), with a glowing trace: in phase it is a vertical
/// line, a quarter turn opens it into a circle, and anti-phase lays it flat.
fn lissajous(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    const POINTS: usize = 32;
    if scope.len() != 2 * POINTS {
        return;
    }
    let c = area.center();
    let reach = area.height().min(area.width()) * 0.42;
    // mid up, side across; scaled so the widest point touches the reach
    let ms = |k: usize| {
        let (l, r) = (scope[2 * k], scope[2 * k + 1]);
        (FRAC_1_SQRT_2 * (l + r), FRAC_1_SQRT_2 * (l - r))
    };
    let top = (0..POINTS).fold(1e-6f32, |t, k| {
        let (m, s) = ms(k);
        t.max(m.abs()).max(s.abs())
    });
    let at = |k: usize| {
        let (m, s) = ms(k);
        pos2(c.x + reach * s / top, c.y - reach * m / top)
    };
    // the axes: mid (up) and side (across)
    p.line_segment([pos2(c.x, c.y - reach), pos2(c.x, c.y + reach)], Stroke::new(1.0_f32, fade(accent, 0.2)));
    p.line_segment([pos2(c.x - reach, c.y), pos2(c.x + reach, c.y)], Stroke::new(1.0_f32, fade(accent, 0.2)));
    let trace: Vec<Pos2> = (0..=POINTS).map(|k| at(k % POINTS)).collect();
    p.add(egui::Shape::line(trace.clone(), Stroke::new(6.0_f32, fade(accent, 0.12))));
    p.add(egui::Shape::line(trace, Stroke::new(1.6_f32, fade(accent, 0.5))));
}

/// Bloom: one period of the output round a circle (radius out with the wave), so the
/// bloom harmonic H draws H petals; it glows as the feedback opens.
fn petals(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    const POINTS: usize = 32;
    if scope.len() != 2 + POINTS {
        return;
    }
    let open = scope[1].clamp(0.0, 1.0);
    let wave = &scope[2..];
    let top = wave.iter().fold(1e-6f32, |m, &v| m.max(v.abs()));
    let c = area.center();
    let base = area.height().min(area.width()) * 0.24;
    let at = |k: usize| {
        let th = std::f32::consts::TAU * k as f32 / POINTS as f32 - std::f32::consts::FRAC_PI_2;
        let r = base * (1.0 + 0.7 * wave[k % POINTS] / top);
        pos2(c.x + r * th.cos(), c.y + r * th.sin())
    };
    let trace: Vec<Pos2> = (0..=POINTS).map(at).collect();
    p.circle_filled(c, base * (0.08 + 0.25 * open), fade(accent, 0.1 + 0.3 * open));
    p.add(egui::Shape::line(trace.clone(), Stroke::new(7.0_f32, fade(accent, 0.06 + 0.12 * open))));
    p.add(egui::Shape::line(trace, Stroke::new(1.6_f32, fade(accent, 0.3 + 0.3 * open))));
}

/// Just: the twelve pitch classes round a clock, each held note a dot pulled off its
/// equal-tempered mark by its retune (×4), higher notes further out, the chord joined.
fn tuner(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    let Some(&count) = scope.first() else {
        return;
    };
    let count = count as usize;
    if scope.len() != 1 + 2 * count {
        return;
    }
    let c = area.center();
    let reach = area.height().min(area.width()) * 0.44;
    let dir = |pc: f32| {
        let a = pc / 12.0 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        (a.cos(), a.sin())
    };
    for pc in 0..12 {
        let (x, y) = dir(pc as f32);
        let w = if pc == 0 { 0.35 } else { 0.18 };
        p.line_segment([pos2(c.x + 0.9 * reach * x, c.y + 0.9 * reach * y), pos2(c.x + reach * x, c.y + reach * y)], Stroke::new(1.5_f32, fade(accent, w)));
    }
    let mut notes: Vec<(f32, f32)> = (0..count).map(|k| (scope[1 + 2 * k], scope[2 + 2 * k])).collect();
    notes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = |key: f32, cents: f32| {
        let r = reach * (0.35 + 0.5 * ((key - 36.0) / 60.0).clamp(0.0, 1.0));
        let (x, y) = dir(key.rem_euclid(12.0) + 4.0 * cents / 100.0);
        (r, pos2(c.x + r * x, c.y + r * y))
    };
    let shape: Vec<Pos2> = notes.iter().map(|&(k, ct)| at(k, ct).1).collect();
    if shape.len() > 2 {
        let mut closed = shape.clone();
        closed.push(shape[0]);
        p.add(egui::Shape::line(closed, Stroke::new(1.2_f32, fade(accent, 0.25))));
    }
    for &(key, cents) in &notes {
        let (r, dot) = at(key, cents);
        let (x, y) = dir(key.rem_euclid(12.0));
        let mark = pos2(c.x + r * x, c.y + r * y);
        p.line_segment([mark, dot], Stroke::new(2.0_f32, fade(accent, 0.45)));
        p.circle_filled(mark, 2.0, fade(accent, 0.3));
        p.circle_filled(dot, 4.5, fade(accent, 0.55));
    }
}

/// Cicada: each caller an insect across the card by its pan, one row each, ringed by
/// its call as it swells.
fn callers(p: &egui::Painter, area: Rect, scope: &[f32], accent: Color32) {
    let Some(&count) = scope.first() else {
        return;
    };
    let count = count as usize;
    if count == 0 || scope.len() != 1 + 2 * count {
        return;
    }
    let c = area.center();
    for k in 0..count {
        let (pan, level) = (scope[1 + 2 * k].clamp(-1.0, 1.0), scope[2 + 2 * k].clamp(0.0, 1.0));
        let x = c.x + pan * area.width() * 0.38;
        let y = area.top() + area.height() * (0.15 + 0.7 * (k as f32 + 0.5) / count as f32);
        let at = pos2(x, y);
        for ring in 1..=3 {
            let r = (5.0 + 7.0 * ring as f32) * (0.4 + 0.6 * level);
            p.circle_stroke(at, r, Stroke::new(1.2_f32, fade(accent, 0.3 * level / ring as f32)));
        }
        // the insect: a body and two wings
        p.circle_filled(at, 3.5, fade(accent, 0.25 + 0.45 * level));
        p.line_segment([pos2(x - 7.0, y - 4.0), pos2(x + 7.0, y + 4.0)], Stroke::new(1.0_f32, fade(accent, 0.2 + 0.3 * level)));
        p.line_segment([pos2(x - 7.0, y + 4.0), pos2(x + 7.0, y - 4.0)], Stroke::new(1.0_f32, fade(accent, 0.2 + 0.3 * level)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_runs_from_wood_to_glass_to_metal() {
        let wood = material_tint(0.0);
        let glass = material_tint(0.5);
        let metal = material_tint(1.0);
        assert!(wood.r() > wood.b(), "wood is warm");
        assert!(glass.b() > glass.r(), "glass is cool");
        assert!(metal.r() > metal.b() && metal.g() > 180, "metal is bright and warm");
    }

    #[test]
    fn heights_are_relative_to_the_loudest() {
        let mut h = [0.0; 3];
        relative_db(&[1.0, 0.0, 0.1], &mut h);
        assert_eq!(h[0], 1.0);
        assert_eq!(h[1], 0.0);
        assert!((h[2] - 28.0 / 48.0).abs() < 1e-3);
    }
}
