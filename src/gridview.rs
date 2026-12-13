//! The grid view shows the fonts as tiles: one tile per
//! family with "Aa" set large in it, the family's name and how many styles it has underneath. The
//! size slider makes the tiles larger or smaller. A click selects the family (its details show at
//! the right) and uses it in the app YA! Font works with; a double-click does too; the asterisk
//! turns it on or off, the star marks it as a favourite, and right-click opens the font menu.
//!
//! The style bars (as the person uses the grid, with "Always show style bars" on):
//! along the foot of each tile of a family with several styles, one bar per style; the pointer over
//! a bar shows the tile in that style with its name underneath, a click keeps that style for the
//! tile and uses it in the app, and ← → step through the selected family's styles.

use crate::i18n::{self, K};
use crate::{libs, menus, nativemenu, App, Row};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Vec2};

/// Tile width at the default sample size (60 px), and its limits.
const TILE_PER_PX: f32 = 2.6;
const TILE_MIN: f32 = 120.0;
const TILE_MAX: f32 = 320.0;
const GAP: f32 = 12.0;
/// The style bars in a tile (mechanics.rs): how far in from its sides, and their centre line above
/// the sample square's bottom edge.
const BARS_SIDE: f32 = crate::mechanics::GRID_BARS_SIDE;
const BARS_FROM_BOTTOM: f32 = crate::mechanics::GRID_BARS_FROM_BOTTOM;

impl App {
    pub(crate) fn grid_view(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let lang = self.settings.lang;
        let t = move |k: K| i18n::tr(lang, k);
        let families: Vec<usize> = self.rows().into_iter().filter_map(|r| if let Row::Family(f) = r { Some(f) } else { None }).collect();
        if families.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new(t(K::NoMatch)).size(17.0).color(pal.muted));
            });
            return;
        }
        let ctx = ui.ctx().clone();
        let mut list_action: Option<menus::MenuAction> = None;
        let mut native_row: Option<Row> = None;
        let avail = ui.available_width() - 2.0 * GAP;
        let want = (self.size * TILE_PER_PX).clamp(TILE_MIN, TILE_MAX);
        let cols = ((avail + GAP) / (want + GAP)).floor().max(1.0) as usize;
        let tile_w = ((avail - GAP * (cols as f32 - 1.0)) / cols as f32).floor();
        let sample_h = (tile_w * 0.62).round();
        let tile_h = sample_h + 44.0;
        let rows_n = families.len().div_ceil(cols);
        let total = GAP + rows_n as f32 * (tile_h + GAP);
        egui::ScrollArea::vertical().id_salt("font-grid").auto_shrink(false).show_viewport(ui, |ui, viewport| {
            ui.set_min_height(total);
            let origin = ui.max_rect().min + Vec2::new(GAP, GAP);
            for (k, &family) in families.iter().enumerate() {
                let (r, c) = (k / cols, k % cols);
                let top = r as f32 * (tile_h + GAP);
                if top + tile_h < viewport.min.y - GAP || top > viewport.max.y {
                    continue;
                }
                let rect = Rect::from_min_size(origin + Vec2::new(c as f32 * (tile_w + GAP), top), Vec2::new(tile_w, tile_h));
                let row = Row::Family(family);
                let resp = ui.interact(rect, ui.scope_id().with(("tile", k)), Sense::click());
                let sel = self.selected == Some(row);
                // The style the tile shows: the one kept on its style bars (or with ← →), else the
                // family's usual one.
                let chosen = self.family_face(family);
                let sample = Rect::from_min_size(rect.min, Vec2::new(tile_w, sample_h));
                // Style bars along the foot of the sample square, centred, one per style.
                let bar_faces: Vec<usize> = if self.lib.families[family].faces.len() > 1 { self.lib.families[family].faces.clone() } else { Vec::new() };
                let bars = (!bar_faces.is_empty()).then(|| {
                    let (left, right) = (sample.left() + BARS_SIDE, sample.right() - BARS_SIDE);
                    let mut b = crate::style_bars_layout(left, right, sample.bottom() - BARS_FROM_BOTTOM, bar_faces.len());
                    let shift = ((right - left) - (b.end - b.x0)).max(0.0) / 2.0;
                    b.x0 += shift;
                    b.end += shift;
                    b
                });
                let bar_hover: Option<usize> = bars.as_ref().and_then(|b| ui.input(|i| i.pointer.hover_pos()).filter(|p| ui.clip_rect().contains(*p)).and_then(|p| b.index_at(p)));
                let face = bar_hover.map(|i| bar_faces[i]).unwrap_or(chosen);
                let p = ui.painter().clone();
                // The sample's square: a shade apart from the list's card with a hairline edge (as
                // the YA! family sets groups inside its cards), the accent's tint when chosen.
                let fill = if sel { pal.accent_soft } else if resp.hovered() { pal.hover } else { pal.card };
                crate::family::well(&p, sample, 10, &pal, fill);
                if sel {
                    p.rect_stroke(sample, CornerRadius::same(10), Stroke::new(2.0, pal.accent), egui::StrokeKind::Inside);
                }
                // "Aa" in the font (its own sample text when the font has no Latin letters), above
                // the style bars when the family has them.
                let room = if bars.is_some() { Rect::from_min_max(sample.min, Pos2::new(sample.right(), sample.bottom() - BARS_FROM_BOTTOM - 4.0)) } else { sample };
                let px = (sample_h * 0.56).round();
                let (mut tex, mut size, _, missing) = self.texture(&ctx, face, "Aa", px, tile_w - 16.0);
                if missing || tex.is_none() {
                    let own: String = self.preview_text(family).chars().filter(|c| !c.is_whitespace()).take(2).collect();
                    let alt = self.texture(&ctx, face, &own, px, tile_w - 16.0);
                    if alt.0.is_some() {
                        tex = alt.0;
                        size = alt.1;
                    }
                }
                if let Some(tex) = tex {
                    let k = ((tile_w - 16.0) / size.x.max(1.0)).min((room.height() - 16.0).max(8.0) / size.y.max(1.0)).min(1.0);
                    let shown = Rect::from_center_size(room.center(), size * k);
                    p.image(tex.id(), shown, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), pal.ink);
                }
                if let Some(b) = &bars {
                    if self.settings.style_bars_always || resp.hovered() || sel || bar_hover.is_some() {
                        for (i, &f) in bar_faces.iter().enumerate() {
                            let col = if f == face {
                                pal.accent
                            } else if f == chosen {
                                pal.muted.gamma_multiply(0.8)
                            } else {
                                pal.muted.gamma_multiply(0.35)
                            };
                            p.rect_filled(b.bar(i), crate::mechanics::STYLE_BAR_THICK / 2.0, col);
                        }
                    }
                }
                // Asterisk (on/off) at the top left, the star at the top right when it's a favourite
                // or under the pointer.
                self.activation_control(ui, row, sample.left_top() + Vec2::new(14.0, 14.0));
                let name = self.lib.families[family].name.clone();
                let is_fav = self.favorites.contains(&name);
                let star = Rect::from_center_size(sample.right_top() + Vec2::new(-14.0, 14.0), Vec2::splat(libs::ICON + 4.0));
                if is_fav || resp.hovered() {
                    let hot = ui.rect_contains_pointer(star);
                    let col = if is_fav { libs::STAR_ON } else if hot { libs::STAR_ON.gamma_multiply(0.6) } else { libs::ASTERISK_GRAY };
                    libs::paint_star(&p, star.center(), is_fav, col);
                }
                // Name and number of styles below, centred.
                let name_font = FontId::proportional(12.5);
                let shown_name = crate::finder::fit(ui, &name, &name_font, tile_w - 6.0);
                p.text(Pos2::new(rect.center().x, sample.bottom() + 14.0), Align2::CENTER_CENTER, shown_name, name_font, pal.ink);
                // Under the name: the style under the pointer on the bars (or the one kept), else
                // how many styles the family has.
                let n = self.lib.families[family].faces.len();
                let default = self.lib.families[family].default_face;
                let (styles, col) = if bar_hover.is_some() || (n > 1 && face != default) {
                    (self.lib.faces[face].style.clone(), if bar_hover.is_some() { pal.accent } else { pal.muted })
                } else if n == 1 {
                    (t(K::Style1).to_string(), pal.muted)
                } else {
                    (t(K::StylesN).replace("{n}", &n.to_string()), pal.muted)
                };
                let styles = crate::finder::fit(ui, &styles, &FontId::proportional(11.0), tile_w - 6.0);
                p.text(Pos2::new(rect.center().x, sample.bottom() + 31.0), Align2::CENTER_CENTER, styles, FontId::proportional(11.0), col);

                let resp = if bar_hover.is_some() { resp } else { resp.on_hover_text(&name) };
                if resp.clicked() {
                    let pos = resp.interact_pointer_pos().unwrap_or_default();
                    if let Some(i) = bars.as_ref().and_then(|b| b.index_at(pos)) {
                        // A style chosen on the bars: the tile keeps it, and it is used like a click
                        // on the tile.
                        self.row_style.insert(family, bar_faces[i]);
                        self.face_data = None;
                        self.selected = Some(row);
                        if let Some(app) = self.target_app() {
                            self.apply_to_app(app, bar_faces[i]);
                        }
                    } else if star.expand(2.0).contains(pos) {
                        if !self.favorites.remove(&name) {
                            self.favorites.insert(name.clone());
                        }
                        self.save_favorites();
                    } else {
                        self.selected = Some(row);
                        if let Some(app) = self.target_app() {
                            self.apply_to_app(app, face);
                        }
                    }
                }

                if nativemenu::available() {
                    if resp.secondary_clicked() {
                        self.selected = Some(row);
                        native_row = Some(row);
                    }
                } else {
                    resp.context_menu(|ui| {
                        self.selected = Some(row);
                        if let Some(a) = self.font_menu(ui, row) {
                            list_action = Some(a);
                        }
                    });
                }
            }
        });
        if let Some(row) = native_row {
            let (items, acts) = self.font_menu_native(row);
            self.open_native_menu(items, acts);
        }
        if let Some(a) = list_action {
            self.run_menu_action(a);
        }
        let _ = Color32::TRANSPARENT;
    }
}
