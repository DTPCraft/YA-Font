//! YA! Font's own icons, made from the person's drawings (the «YA! Iconos» folder, last changed on
//! 2026-12-29; app/icon-tools/make_yafont_icons.py, kept on this computer, takes the editing marks
//! out of them and writes `assets/icons/source`): the app, an "A" with a butterfly and YA! Font's
//! green asterisk, on YA! Font's tile (the macOS one, the same on every system, as YA! Design's
//! icon), the butterfly's light details cut out so the tile shows through; the library (the .yfl
//! document), a page with the "A", the asterisk and "YFL"; and the logotype the About window
//! shows. Each has a light and a dark look (the violet lighter, the tile and the page dark). They
//! are drawn at any size with resvg.
//! `--make-icons <folder>` writes the sizes of every system's views of files, light and dark: the
//! PNGs (the Linux icon theme's sizes), the Windows .ico, the macOS .icns (written here: `iconutil`
//! refuses icon sets on macOS 26) and the iPhone/iPad icon; `--make-android-icons` the Android
//! launcher icons (adaptive, with a night look and a themed one). The running app shows the look
//! that matches the system's.

use std::path::Path;
use crate::settings::WidgetStyle;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    App,
    Document,
}

const APP_LIGHT: &str = include_str!("../assets/icons/source/app.svg");
const APP_DARK: &str = include_str!("../assets/icons/source/app-dark.svg");
const LIB_LIGHT: &str = include_str!("../assets/icons/source/library.svg");
const LIB_DARK: &str = include_str!("../assets/icons/source/library-dark.svg");
const LOGO: &str = include_str!("../assets/icons/source/logo.svg");

/// The sizes of the icon files: the Linux icon theme's (every view of the file managers and
/// menus, lists to huge icons), also written as PNG for every other system.
pub const PNG_SIZES: [usize; 11] = [16, 22, 24, 32, 48, 64, 96, 128, 256, 512, 1024];

/// The sizes in the Windows .ico files: Explorer's views (details, lists, small to extra-large
/// icons, tiles) at every screen scale from 100 to 400 %.
pub const ICO_SIZES: [usize; 15] = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256];

/// The share of the tile the drawing takes: 598 of its 824 points, 10 % bigger than the 544 it
/// had before (asked for on 2026-12-29).
const DRAWING: f32 = 598.0 / 824.0;

/// Draws one icon, `s` pixels square, as RGBA bytes: the drawing as large as fits, centred, with
/// `margin` (a share of the side) left clear around it.
fn render_svg(svg: &str, s: usize, margin: f32) -> Vec<u8> {
    use resvg::{tiny_skia, usvg};
    let mut out = vec![0u8; s * s * 4];
    let Ok(tree) = usvg::Tree::from_str(svg, &usvg::Options::default()) else { return out };
    let Some(mut pix) = tiny_skia::Pixmap::new(s as u32, s as u32) else { return out };
    let size = tree.size();
    let room = s as f32 * (1.0 - 2.0 * margin);
    let k = (room / size.width()).min(room / size.height());
    let (dx, dy) = ((s as f32 - size.width() * k) / 2.0, (s as f32 - size.height() * k) / 2.0);
    resvg::render(&tree, tiny_skia::Transform::from_row(k, 0.0, 0.0, k, dx, dy), &mut pix.as_mut());
    // tiny-skia keeps premultiplied colour; PNG and the window icon want it straight.
    for (o, p) in out.chunks_exact_mut(4).zip(pix.pixels()) {
        let c = p.demultiply();
        o.copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    out
}

/// The outline every macOS app icon shares since Big Sur (and still on macOS 26): a superellipse
/// |x/a|^5 + |y/b|^5 = 1 filling the tile, whose corners curve continuously into the sides as
/// Apple's icon template draws them (the tile is 824 of the icon's 1024 points).
fn apple_squircle(x: f32, y: f32, w: f32, h: f32) -> Option<resvg::tiny_skia::Path> {
    use resvg::tiny_skia::PathBuilder;
    const N: f32 = 5.0;
    let (a, b) = (w / 2.0, h / 2.0);
    let (cx, cy) = (x + a, y + b);
    let steps = 720;
    let mut pb = PathBuilder::new();
    for i in 0..steps {
        let t = i as f32 / steps as f32 * std::f32::consts::TAU;
        let (c, s) = (t.cos(), t.sin());
        let px = cx + a * c.signum() * c.abs().powf(2.0 / N);
        let py = cy + b * s.signum() * s.abs().powf(2.0 / N);
        if i == 0 {
            pb.move_to(px, py);
        } else {
            pb.line_to(px, py);
        }
    }
    pb.close();
    pb.finish()
}

/// The tile's plate, top and bottom, light or dark.
fn plate(dark: bool) -> (resvg::tiny_skia::Color, resvg::tiny_skia::Color) {
    use resvg::tiny_skia::Color;
    // The YA! family's tile (2026-12-29, the same in YA! Design and YA! Box): white easing to a
    // pale lavender, or a dark violet grey.
    if dark {
        (Color::from_rgba8(0x3a, 0x38, 0x43, 255), Color::from_rgba8(0x23, 0x21, 0x2a, 255))
    } else {
        (Color::from_rgba8(0xff, 0xff, 0xff, 255), Color::from_rgba8(0xf1, 0xee, 0xf8, 255))
    }
}

/// The family's dark-look colours for the drawings' own (YA! Design and YA! Box map them alike):
/// the violet lighter, the light page and faces dark; anything else follows `lighter`.
const DARK_COLOURS: [(&str, &str); 3] = [("6432C8", "9C7DFF"), ("F5F5F5", "2C2A34"), ("FFFFFF", "2C2A34")];

/// Puts the app's drawing (light or dark), `inner` pixels square, in the middle of `pix`.
fn draw_art(pix: &mut resvg::tiny_skia::Pixmap, dark: bool, inner: usize) {
    use resvg::tiny_skia::{IntSize, Pixmap, PixmapPaint, Transform};
    let inner = inner.max(1);
    let art = render_svg(if dark { APP_DARK } else { APP_LIGHT }, inner, 0.0);
    let Some(size) = IntSize::from_wh(inner as u32, inner as u32) else { return };
    if let Some(art_pix) = Pixmap::from_vec(premultiply(art), size) {
        let ax = ((pix.width() as f32 - inner as f32) / 2.0).round() as i32;
        let ay = ((pix.height() as f32 - inner as f32) / 2.0).round() as i32;
        pix.draw_pixmap(ax, ay, art_pix.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
}

/// The app icon on its tile, the same on every system (2026-12-29, as YA! Design's icon, which
/// takes this tile too): the outline macOS apps share (824 of the icon's 1024 points), a soft
/// shadow straight down, the plate with macOS 26's glass edge, and the drawing in the middle.
/// `style` is Settings › Appearance › App icon (the system's look, dark, clear or tinted).
fn render_tile(s: usize, dark: bool, style: WidgetStyle, accent_idx: usize) -> Vec<u8> {
    use resvg::tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, Pixmap, Point, SpreadMode, Stroke, Transform};
    let sf = s as f32;
    let Some(mut pix) = Pixmap::new(s as u32, s as u32) else { return vec![0; s * s * 4] };
    let body = (sf * (824.0 / 1024.0)).round();
    let half_h = body / 2.0;
    let cy = sf / 2.0;
    let x0 = ((sf - body) / 2.0).round();
    let y0 = x0;

    // Apple's icon template shadow: straight down 12 of 1024 points, softly blurred (about 28
    // points) at about 30 % black, built from stacked outlines growing and fading out.
    if s >= 32 {
        let layers = 10;
        for i in 0..layers {
            let k = i as f32 / (layers - 1) as f32;
            let grow = sf * (14.0 / 1024.0) * k;
            let y_shift = sf * (12.0 / 1024.0);
            if let Some(p) = apple_squircle(x0 - grow, y0 + y_shift - grow, body + 2.0 * grow, body + 2.0 * grow) {
                let mut paint = Paint::default();
                let alpha = (if dark { 30.0 } else { 20.0 } * (1.0 - k * 0.85)).round() as u8;
                paint.set_color(Color::from_rgba8(0, 0, 0, alpha.max(1)));
                paint.anti_alias = true;
                pix.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }

    let Some(tile) = apple_squircle(x0, y0, body, body) else { return vec![0; s * s * 4] };

    let is_dark_tile = match style {
        WidgetStyle::Dark | WidgetStyle::Tinted => true,
        WidgetStyle::Default | WidgetStyle::Clear => dark,
    };

    let (top, bottom, edge) = match style {
        WidgetStyle::Tinted => {
            let acc = crate::settings::accent_color(accent_idx, true);
            let (ar, ag, ab) = (acc.r() as f32, acc.g() as f32, acc.b() as f32);
            (
                Color::from_rgba8((ar * 0.22).round() as u8, (ag * 0.22).round() as u8, (ab * 0.22).round() as u8, 255),
                Color::from_rgba8((ar * 0.08).round() as u8, (ag * 0.08).round() as u8, (ab * 0.08).round() as u8, 255),
                Color::from_rgba8((ar * 0.7).round() as u8, (ag * 0.7).round() as u8, (ab * 0.7).round() as u8, 140),
            )
        }
        WidgetStyle::Clear => {
            if dark {
                (Color::from_rgba8(48, 48, 56, 190), Color::from_rgba8(20, 20, 26, 170), Color::from_rgba8(255, 255, 255, 90))
            } else {
                (Color::from_rgba8(255, 255, 255, 215), Color::from_rgba8(230, 230, 236, 175), Color::from_rgba8(255, 255, 255, 150))
            }
        }
        _ => {
            let (t, b) = plate(is_dark_tile);
            // A hairline edge, so the tile holds on backgrounds of its own colour.
            (t, b, if is_dark_tile { Color::from_rgba8(255, 255, 255, 28) } else { Color::from_rgba8(0, 0, 0, 30) })
        }
    };

    let mut paint = Paint::default();
    paint.anti_alias = true;
    if let Some(g) = LinearGradient::new(Point::from_xy(0.0, cy - half_h), Point::from_xy(0.0, cy + half_h), vec![GradientStop::new(0.0, top), GradientStop::new(1.0, bottom)], SpreadMode::Pad, Transform::identity()) {
        paint.shader = g;
    }
    pix.fill_path(&tile, &paint, FillRule::Winding, Transform::identity(), None);

    {
        let mut line = Paint::default();
        line.anti_alias = true;
        line.set_color(edge);
        pix.stroke_path(&tile, &line, &Stroke { width: (sf / 512.0).max(0.75), ..Stroke::default() }, Transform::identity(), None);
    }

    // macOS 26's glass edge, as its own icons show it (Calculator, Notes at 1024 px): a light rim
    // about 7 of 1024 points wide just inside the outline, brightest at the top left and fading
    // towards the bottom right, with a softer glow inward. Drawn inside the tile only.
    if s >= 32 {
        if let Some(mask) = {
            let mut m = resvg::tiny_skia::Mask::new(s as u32, s as u32);
            if let Some(m) = m.as_mut() {
                m.fill_path(&tile, FillRule::Winding, true, Transform::identity());
            }
            m
        } {
            let (strong, weak) = if is_dark_tile { (110u8, 26u8) } else { (235u8, 90u8) };
            let rim = |width: f32, a_top: u8, a_bottom: u8, pix: &mut Pixmap| {
                let mut paint = Paint::default();
                paint.anti_alias = true;
                if let Some(g) = LinearGradient::new(
                    Point::from_xy(x0, y0),
                    Point::from_xy(x0 + body, y0 + body),
                    vec![
                        GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, a_top)),
                        GradientStop::new(0.55, Color::from_rgba8(255, 255, 255, ((a_top as u16 + a_bottom as u16) / 3) as u8)),
                        GradientStop::new(1.0, Color::from_rgba8(255, 255, 255, a_bottom)),
                    ],
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    paint.shader = g;
                }
                // Twice the width: the outer half falls outside the tile and is masked away.
                pix.stroke_path(&tile, &paint, &Stroke { width: width * 2.0, ..Stroke::default() }, Transform::identity(), Some(&mask));
            };
            rim(sf * (16.0 / 1024.0), strong / 5, weak / 5, &mut pix);
            rim(sf * (7.0 / 1024.0), strong / 2, weak / 2, &mut pix);
            rim(sf * (2.5 / 1024.0), strong, weak, &mut pix);
            // The plate's bottom edge darkens a little, as light falls from above.
            let mut shade = Paint::default();
            shade.anti_alias = true;
            if let Some(g) = LinearGradient::new(
                Point::from_xy(0.0, y0 + body * 0.82),
                Point::from_xy(0.0, y0 + body),
                vec![GradientStop::new(0.0, Color::from_rgba8(0, 0, 0, 0)), GradientStop::new(1.0, Color::from_rgba8(0, 0, 0, if is_dark_tile { 40 } else { 14 }))],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                shade.shader = g;
            }
            pix.stroke_path(&tile, &shade, &Stroke { width: sf * (10.0 / 1024.0), ..Stroke::default() }, Transform::identity(), Some(&mask));
        }
    }

    // The drawing sits inside the tile with room on every side, as other apps' symbols do (two
    // thirds of the tile), so it never reaches the rounded edge.
    draw_art(&mut pix, is_dark_tile, (body * DRAWING).round() as usize);
    let mut out = vec![0u8; s * s * 4];
    for (o, p) in out.chunks_exact_mut(4).zip(pix.pixels()) {
        let c = p.demultiply();
        o.copy_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    out
}

/// Straight RGBA to the premultiplied form tiny-skia draws with.
fn premultiply(mut rgba: Vec<u8>) -> Vec<u8> {
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u16;
        for c in &mut p[..3] {
            *c = ((*c as u16 * a + 127) / 255) as u8;
        }
    }
    rgba
}

/// One icon, `s` pixels square, as RGBA bytes.
pub fn render(kind: Kind, s: usize, dark: bool) -> Vec<u8> {
    render_styled(kind, s, dark, WidgetStyle::Default, 0)
}

/// One icon with specific widget style and accent color.
pub fn render_styled(kind: Kind, s: usize, dark: bool, style: WidgetStyle, accent_idx: usize) -> Vec<u8> {
    match kind {
        // The app: its drawing on its tile, in the look the settings ask for.
        Kind::App => render_tile(s, dark, style, accent_idx),
        // A library: the page fills the icon, as document icons do (the drawing keeps its margin).
        Kind::Document => render_svg(if dark { LIB_DARK } else { LIB_LIGHT }, s, 0.0),
    }
}

/// A colour as light as it must be to read on a dark background: the same hue and a little more
/// saturation, at least 72 % lightness (for the logotype in the dark look).
fn lighter(hex: &str) -> Option<String> {
    let v = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)?;
    let (r, g, b) = (((v >> 16) & 0xff) as f32 / 255.0, ((v >> 8) & 0xff) as f32 / 255.0, (v & 0xff) as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let (s, l) = ((s * 1.15).min(1.0), l.max(0.72));
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let (r1, g1, b1) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Some(format!("{:02X}{:02X}{:02X}", to(r1), to(g1), to(b1)))
}

/// The logotype (the person's drawing), `width` pixels wide and as tall as its shape asks, as
/// straight RGBA; in the dark look its violet the family's dark violet (#9C7DFF, as in YA! Design's
/// About window), so it reads there.
pub fn logo(width: u32, dark: bool) -> Option<(Vec<u8>, u32, u32)> {
    use resvg::{tiny_skia, usvg};
    let svg = if dark {
        let mut s = LOGO.to_string();
        let mut at = 0;
        while let Some(i) = s[at..].find("fill:#").map(|i| i + at + 6) {
            let colour = s.get(i..i + 6).map(|c| c.to_ascii_uppercase());
            let family = colour.as_deref().and_then(|c| DARK_COLOURS.iter().find(|(from, _)| *from == c)).map(|(_, to)| to.to_string());
            if let Some(light) = family.or_else(|| colour.as_deref().and_then(lighter)) {
                s.replace_range(i..i + 6, &light);
            }
            at = i;
        }
        s
    } else {
        LOGO.to_string()
    };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let k = width as f32 / size.width();
    let height = (size.height() * k).round().max(1.0) as u32;
    let mut pix = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pix.as_mut());
    Some((pix.take_demultiplied(), width, height))
}

/// The iPhone and iPad icon, light or dark, `s` pixels, without transparency (red, green, blue):
/// the plate filling the whole square and the drawing as large as on the tile, because iOS rounds
/// the corners itself and shows transparent pixels as black.
pub fn ios_rgb(s: usize, dark: bool) -> Vec<u8> {
    use resvg::tiny_skia::{GradientStop, LinearGradient, Paint, Pixmap, Point, Rect, SpreadMode, Transform};
    let sf = s as f32;
    let Some(mut pix) = Pixmap::new(s as u32, s as u32) else { return vec![0; s * s * 3] };
    let (top, bottom) = plate(dark);
    let mut paint = Paint::default();
    if let Some(g) = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, sf), vec![GradientStop::new(0.0, top), GradientStop::new(1.0, bottom)], SpreadMode::Pad, Transform::identity()) {
        paint.shader = g;
    }
    if let Some(r) = Rect::from_xywh(0.0, 0.0, sf, sf) {
        pix.fill_rect(r, &paint, Transform::identity(), None);
    }
    draw_art(&mut pix, dark, (sf * DRAWING).round() as usize);
    pix.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue()]
    }).collect()
}

/// The window/dock icon matching the system's look, rendered at full 512x512 resolution.
pub fn window_icon(dark: bool) -> eframe::egui::IconData {
    window_icon_styled(dark, WidgetStyle::Default, 0)
}

/// The window/dock icon with custom widget style and accent color.
pub fn window_icon_styled(dark: bool, style: WidgetStyle, accent_idx: usize) -> eframe::egui::IconData {
    let s = 512;
    eframe::egui::IconData { rgba: render_styled(Kind::App, s, dark, style, accent_idx), width: s as u32, height: s as u32 }
}

/// Puts the light or dark tile in the Dock while YA! Font runs (macOS: NSApp's application icon
/// image; eframe sets it once at start and winit can't change it afterwards). Main thread only.
#[cfg(target_os = "macos")]
#[allow(dead_code)]
pub fn set_dock_icon(dark: bool) {
    set_dock_icon_styled(dark, WidgetStyle::Default, 0);
}

#[cfg(target_os = "macos")]
pub fn set_dock_icon_styled(dark: bool, style: WidgetStyle, accent_idx: usize) {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    let bytes = png(&render_styled(Kind::App, 512, dark, style, accent_idx), 512);
    let run = || unsafe {
        let data = objc2_foundation::NSData::with_bytes(&bytes);
        let img: Option<Retained<AnyObject>> = msg_send![msg_send![class!(NSImage), alloc], initWithData: &*data];
        let Some(img) = img else { return };
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if !app.is_null() {
            let _: () = msg_send![app, setApplicationIconImage: &*img];
        }
    };
    let _ = objc2::exception::catch(std::panic::AssertUnwindSafe(run));
}

/// Whether the system is set to its dark look.
pub fn system_is_dark() -> bool {
    let out = |prog: &str, args: &[&str]| -> String {
        crate::paths::command(prog).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
    };
    if cfg!(target_os = "macos") {
        out("defaults", &["read", "-g", "AppleInterfaceStyle"]).contains("Dark")
    } else if cfg!(target_os = "windows") {
        // Windows 10/11: AppsUseLightTheme = 0 is the dark look (the taskbar and windows).
        out("reg", &["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme"]).contains("0x0")
    } else if cfg!(target_os = "android") {
        out("cmd", &["uimode"]).to_lowercase().contains("yes")
            || out("settings", &["get", "secure", "ui_night_mode"]).trim() == "2"
    } else {
        // GNOME, Cinnamon, Budgie and others: the desktop's colour scheme, else a "-dark" GTK theme.
        let scheme = out("gsettings", &["get", "org.gnome.desktop.interface", "color-scheme"]);
        scheme.contains("dark") || out("gsettings", &["get", "org.gnome.desktop.interface", "gtk-theme"]).to_lowercase().contains("dark")
    }
}

fn png(rgba: &[u8], s: usize) -> Vec<u8> {
    png_wh(rgba, s, s, image::ExtendedColorType::Rgba8)
}

fn png_wh(pixels: &[u8], w: usize, h: usize, kind: image::ExtendedColorType) -> Vec<u8> {
    use image::ImageEncoder as _;
    let mut out = Vec::new();
    let _ = image::codecs::png::PngEncoder::new(&mut out).write_image(pixels, w as u32, h as u32, kind);
    out
}

/// A picture as a Windows bitmap for an .ico (BITMAPINFOHEADER, whose height counts the colour
/// rows and the mask's; the pixels in BGRA from the bottom row up; then the 1-bit mask, empty: the
/// alpha channel says it all).
fn dib(rgba: &[u8], s: usize) -> Vec<u8> {
    let mask_row = s.div_ceil(32) * 4;
    let mut b = Vec::new();
    for v in [40u32, s as u32, (s * 2) as u32] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    for v in [0u32, (s * s * 4 + mask_row * s) as u32, 0, 0, 0, 0] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    for y in (0..s).rev() {
        for x in 0..s {
            let i = (y * s + x) * 4;
            b.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    b.resize(b.len() + mask_row * s, 0);
    b
}

/// A Windows .ico holding the given pictures (bitmaps or PNG).
fn ico(pictures: &[(usize, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&(pictures.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pictures.len();
    for (s, data) in pictures {
        let d = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[d, d, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in pictures {
        out.extend_from_slice(data);
    }
    out
}

/// The Mac's .icns: one PNG per size, each under the code the Mac reads it by (16 to 512 points,
/// at 1× and 2×). `iconutil` refuses every icon set on macOS 26, so it is written here.
fn icns(png_of: &mut dyn FnMut(usize) -> Vec<u8>) -> Vec<u8> {
    let mut entries = Vec::new();
    for (code, px) in [(b"icp4", 16usize), (b"icp5", 32), (b"ic11", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512), (b"ic10", 1024)] {
        let data = png_of(px);
        entries.extend_from_slice(code);
        entries.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        entries.extend(data);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(entries.len() as u32 + 8).to_be_bytes());
    out.extend(entries);
    out
}

/// Writes every icon file into `dir`, light and dark: `png/yafont[-dark]-<n>.png` and
/// `png/yafont-library[-dark]-<n>.png` at `PNG_SIZES` (Linux's icon theme, and every system's
/// window icon), `yafont[-dark].ico` and `yafont-library[-dark].ico` at `ICO_SIZES` (Windows:
/// up to 48 pixels as bitmaps, which every Windows tool reads, the larger ones as PNG),
/// `yafont[-dark].icns` and `yafont-library[-dark].icns` (the Mac; also `AppIcon.icns`), and
/// `png/yafont-ios[-dark]-1024.png` (iPhone and iPad, without transparency).
pub fn make_all(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut made = Vec::new();
    let png_dir = dir.join("png");
    std::fs::create_dir_all(&png_dir)?;
    for (kind, base) in [(Kind::App, "yafont"), (Kind::Document, "yafont-library")] {
        for dark in [false, true] {
            let suffix = if dark { "-dark" } else { "" };
            // Each size drawn once.
            let mut drawn: std::collections::HashMap<usize, Vec<u8>> = std::collections::HashMap::new();
            let mut rgba = |s: usize| drawn.entry(s).or_insert_with(|| render(kind, s, dark)).clone();
            for s in PNG_SIZES {
                std::fs::write(png_dir.join(format!("{base}{suffix}-{s}.png")), png(&rgba(s), s))?;
            }
            let pictures: Vec<(usize, Vec<u8>)> = ICO_SIZES.iter().map(|&s| (s, if s <= 48 { dib(&rgba(s), s) } else { png(&rgba(s), s) })).collect();
            std::fs::write(dir.join(format!("{base}{suffix}.ico")), ico(&pictures))?;
            let mac = icns(&mut |s| png(&rgba(s), s));
            std::fs::write(dir.join(format!("{base}{suffix}.icns")), &mac)?;
            if kind == Kind::App && !dark {
                std::fs::write(dir.join("AppIcon.icns"), &mac)?;
            }
            made.push(format!("{base}{suffix}"));
        }
    }
    for (dark, name) in [(false, "yafont-ios-1024.png"), (true, "yafont-ios-dark-1024.png")] {
        std::fs::write(png_dir.join(name), png_wh(&ios_rgb(1024, dark), 1024, 1024, image::ExtendedColorType::Rgb8))?;
        made.push(name.into());
    }
    Ok(made)
}

/// An adaptive icon's layer, `px` wide: the app's drawing (light or dark) as on the tile the
/// launcher shows (the middle 72 dp of the layer's 108), inside the 66 dp circle it keeps whole.
fn android_layer(px: usize, dark: bool) -> Vec<u8> {
    let share = DRAWING * 72.0 / 108.0;
    render_svg(if dark { APP_DARK } else { APP_LIGHT }, px, (1.0 - share) / 2.0)
}

/// Android launcher icons: the classic one per screen density (`mipmap-*/ic_launcher.png`, the
/// tile), and the adaptive icon Android 8+ shows: the drawing on a light background, with the
/// night look the dark drawing on a dark one, and a one-colour layer for Android 13's themed icons.
pub fn make_android(res: &Path) -> std::io::Result<()> {
    let w = |dir: &str, name: &str, bytes: Vec<u8>| -> std::io::Result<()> {
        let d = res.join(dir);
        std::fs::create_dir_all(&d)?;
        std::fs::write(d.join(name), bytes)
    };
    for (dpi, s) in [("mdpi", 48usize), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)] {
        w(&format!("mipmap-{dpi}"), "ic_launcher.png", png(&render(Kind::App, s, false), s))?;
        let fs = s * 108 / 48;
        w(&format!("mipmap-{dpi}"), "ic_launcher_foreground.png", png(&android_layer(fs, false), fs))?;
        w(&format!("mipmap-night-{dpi}"), "ic_launcher_foreground.png", png(&android_layer(fs, true), fs))?;
        // The themed icon: the drawing's shape in white (Android tints it).
        let mut mono = android_layer(fs, false);
        for p in mono.chunks_exact_mut(4) {
            p[..3].copy_from_slice(&[255, 255, 255]);
        }
        w(&format!("mipmap-{dpi}"), "ic_launcher_monochrome.png", png(&mono, fs))?;
    }
    // High-resolution 512x512 launcher / store icons (light and dark).
    w("drawable-nodpi", "ic_launcher_512.png", png(&render(Kind::App, 512, false), 512))?;
    w("drawable-night-nodpi", "ic_launcher_512.png", png(&render(Kind::App, 512, true), 512))?;
    w("mipmap-xxxhdpi", "ic_launcher_512.png", png(&render(Kind::App, 512, false), 512))?;
    let adaptive = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<adaptive-icon xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <background android:drawable=\"@color/ic_launcher_background\"/>\n    <foreground android:drawable=\"@mipmap/ic_launcher_foreground\"/>\n    <monochrome android:drawable=\"@mipmap/ic_launcher_monochrome\"/>\n</adaptive-icon>\n";
    w("mipmap-anydpi-v26", "ic_launcher.xml", adaptive.as_bytes().to_vec())?;
    let color = |c: &str| format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <color name=\"ic_launcher_background\">{c}</color>\n</resources>\n");
    w("values", "ic_launcher_background.xml", color("#FFFFFF").into_bytes())?;
    // At night the family's dark tile's colour (YA! Design's too).
    w("values-night", "ic_launcher_background.xml", color("#23212A").into_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The icon files kept in assets/icons are the current drawing's (after changing a drawing,
    /// write them again: `cargo run -- --make-icons assets/icons`).
    #[test]
    fn kept_icons_are_the_current_ones() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons/png");
        for (kind, base) in [(Kind::App, "yafont"), (Kind::Document, "yafont-library")] {
            for dark in [false, true] {
                let file = root.join(format!("{base}{}-256.png", if dark { "-dark" } else { "" }));
                let kept = image::open(&file).expect("icon file").to_rgba8();
                let now = render(kind, 256, dark);
                let diff: u64 = kept.as_raw().iter().zip(&now).map(|(a, b)| a.abs_diff(*b) as u64).sum();
                let mean = diff as f64 / now.len() as f64;
                assert!(mean < 0.5, "{} is not the current icon ({mean:.2}): run --make-icons", file.display());
            }
        }
    }

    /// The scalable icons (Linux's icon theme) are the same picture as the one drawn here.
    #[test]
    fn scalable_icon_matches_the_tile() {
        for (dark, file) in [(false, "yafont.svg"), (true, "yafont-dark.svg")] {
            let svg = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons").join(file)).unwrap();
            let a = render_svg(&svg, 256, 0.0);
            let b = render(Kind::App, 256, dark);
            let diff: u64 = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y) as u64).sum();
            let mean = diff as f64 / a.len() as f64;
            assert!(mean < 3.0, "{file} differs from the drawn icon ({mean:.2})");
        }
    }

    /// The iPhone and iPad icon has no transparent (black) corners.
    #[test]
    fn ios_icon_fills_its_corners() {
        let rgb = ios_rgb(64, false);
        assert!(rgb[..3].iter().all(|v| *v > 200));
        let rgb = ios_rgb(64, true);
        assert!(rgb[..3].iter().all(|v| *v > 20));
    }
}
