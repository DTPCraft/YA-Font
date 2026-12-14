//! The YA! family's window parts, drawn as YA! Design and YA! Box draw them (after Pixelmator
//! Pro): a slim top bar (in the title bar on macOS), groups of controls in capsules with the chosen
//! mode in the accent colour, the system's chevrons, and floating cards on a canvas with the same
//! gap around each.

use crate::settings::Pal;
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Shadow, Stroke, Vec2};

/// The top bar's height (YA! Design's and YA! Box's).
pub const TOP_H: f32 = 40.0;
/// The menu bar inside the window on Windows and Linux.
pub const MENUBAR_H: f32 = 26.0;
/// Room left of the top bar for the window's buttons (macOS puts them in the top bar).
pub fn top_lead() -> f32 {
    if cfg!(target_os = "macos") {
        78.0
    } else {
        10.0
    }
}
/// Height of a capsule in the top bar.
pub const CAPSULE_H: f32 = 26.0;

/// Which way a chevron points (down: open or a menu; right: folded).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    Down,
    Right,
}

/// The host system's chevron: thin and round-capped on macOS, lighter on Windows, heavier on
/// Linux (the family's).
pub fn chevron(p: &egui::Painter, c: Pos2, size: f32, dir: Dir, color: Color32) {
    let (stroke, depth) = if cfg!(target_os = "macos") {
        (1.6, 0.5)
    } else if cfg!(windows) {
        (1.3, 0.5)
    } else {
        (1.9, 0.55)
    };
    let (half, d) = (size / 2.0, size * depth / 2.0);
    let pts = match dir {
        Dir::Down => [c + Vec2::new(-half, -d), c + Vec2::new(0.0, d), c + Vec2::new(half, -d)],
        Dir::Right => [c + Vec2::new(-d, -half), c + Vec2::new(d, 0.0), c + Vec2::new(-d, half)],
    };
    let s = Stroke::new(stroke * (size / 9.0).clamp(0.55, 1.4), color);
    p.add(egui::Shape::line(pts.to_vec(), s));
    for q in pts {
        p.circle_filled(q, s.width / 2.0, color);
    }
}

/// The track of a group of related controls: a capsule a little darker than the bar, with a
/// hairline edge (the family groups every set of controls this way).
pub fn capsule_track(p: &egui::Painter, r: Rect, pal: &Pal) {
    let radius = CornerRadius::same((r.height() / 2.0).round() as u8);
    let fill = if pal.dark { Color32::from_rgb(0x16, 0x16, 0x17) } else { Color32::from_rgb(0xE6, 0xE6, 0xEA) };
    p.rect_filled(r, radius, fill);
    let edge = if pal.dark { Color32::from_white_alpha(20) } else { Color32::from_black_alpha(22) };
    p.rect_stroke(r, radius, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
}

/// The chosen item inside a capsule track: the accent (the chosen mode) or a raised neutral knob.
pub fn capsule_knob(p: &egui::Painter, r: Rect, pal: &Pal, accent: bool) {
    let radius = CornerRadius::same((r.height() / 2.0).round() as u8);
    if accent {
        p.rect_filled(r, radius, pal.accent);
    } else {
        p.add(Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(if pal.dark { 70 } else { 35 }) }.as_shape(r, radius));
        p.rect_filled(r, radius, if pal.dark { Color32::from_rgb(0x4A, 0x4A, 0x4F) } else { Color32::WHITE });
    }
}

/// A hairline between two parts of one capsule.
pub fn capsule_divider(p: &egui::Painter, x: f32, r: Rect, pal: &Pal) {
    let c = if pal.dark { Color32::from_white_alpha(34) } else { Color32::from_black_alpha(34) };
    p.line_segment([Pos2::new(x, r.top() + 6.0), Pos2::new(x, r.bottom() - 6.0)], Stroke::new(1.0, c));
}

/// The fill of an item under the pointer inside a capsule.
pub fn capsule_hover(p: &egui::Painter, r: Rect, pal: &Pal) {
    p.rect_filled(r, CornerRadius::same((r.height() / 2.0).round() as u8), pal.hover);
}

/// The box every group of a panel is drawn in (YA! Design's tool options, YA! Box's inspector): a
/// shade lighter than the panel's card, a hairline edge, corners of 10 pt.
pub fn section_frame(pal: &Pal) -> egui::Frame {
    let fill = if pal.dark { Color32::from_white_alpha(9) } else { Color32::from_black_alpha(9) };
    let edge = if pal.dark { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(14) };
    egui::Frame::NONE.fill(fill).stroke(Stroke::new(1.0, edge)).corner_radius(10).inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 9 })
}

/// Tiles and groups set inside a card (the font grid's squares): a shade apart from the card and a
/// hairline edge, as YA! Box draws the groups in its cards.
pub fn well(p: &egui::Painter, r: Rect, radius: u8, pal: &Pal, fill: Color32) {
    p.rect_filled(r, CornerRadius::same(radius), fill);
    let edge = if pal.dark { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(14) };
    p.rect_stroke(r, CornerRadius::same(radius), Stroke::new(1.0, edge), egui::StrokeKind::Inside);
}
