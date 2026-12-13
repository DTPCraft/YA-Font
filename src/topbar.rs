//! The window's top bar and the font list's card, the YA! family's way (YA! Design, YA! Box,
//! after Pixelmator Pro):
//! - the top bar (in the title bar on macOS): at the left the panels button (its icon shows or
//!   hides both panels, its chevron lists them), in the middle the three ways of showing the fonts
//!   (grid, samples, list) in a capsule with the one in use in the accent colour, at the right the
//!   app YA! Font works with and the search. Every other command is in the menu bar.
//! - the list's card: the sample text (phrase, Aa, ABC, abc, 123 and its field) and the size at
//!   its top, the fonts, and how many families and styles show at its foot.

use crate::family::{self, capsule_divider, capsule_hover, capsule_knob, capsule_track, Dir};
use crate::i18n::{self, K};
use crate::menubar::{self, Action};
use crate::settings::ViewMode;
use crate::{finder, mechanics, uiicons, App};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};

/// Height of the sample bar at the top of the list's card, and of its foot.
const SAMPLE_BAR_H: f32 = 46.0;
const FOOT_H: f32 = 26.0;
/// Room the size takes (value, the two "A"s and the slider), and the narrowest the sample's field
/// may be beside it before it moves to a row of its own.
const SIZE_W: f32 = 210.0;
const FIELD_MIN_W: f32 = 180.0;

impl App {
    pub(crate) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let lang = self.settings.lang;
        let t = move |k: K| i18n::tr(lang, k);
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        ui.painter().line_segment([Pos2::new(rect.left(), rect.bottom() - 0.5), Pos2::new(rect.right(), rect.bottom() - 0.5)], Stroke::new(1.0, pal.line));
        // The empty bar moves the window (it is the title bar on macOS); a double click zooms it.
        let drag = ui.interact(rect, ui.scope_id().with("titlebar"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        let cy = rect.center().y;
        let ch = family::CAPSULE_H;
        let mut chosen: Option<Action> = None;

        // The panels button, YA! Design's: its icon shows or hides both panels (⇧⇥), its chevron
        // lists everything that can be shown or hidden.
        let pr = Rect::from_min_size(Pos2::new(rect.left() + family::top_lead(), cy - ch / 2.0), Vec2::new(60.0, ch));
        capsule_track(ui.painter(), pr, &pal);
        let split = pr.left() + 33.0;
        let dr = Rect::from_min_max(pr.min, Pos2::new(split, pr.bottom())).shrink(2.0);
        let dresp = ui.interact(dr, ui.scope_id().with("panels"), Sense::click());
        let shown = self.left_open || (self.settings.show_details && self.right_open);
        if dresp.hovered() {
            capsule_hover(ui.painter(), dr, &pal);
        }
        uiicons::paint(ui, "panel-left", dr.center(), 15.0, if dresp.hovered() || shown { pal.ink } else { pal.muted });
        if dresp.on_hover_text(format!("{} ({})", t(K::TogglePanels), menubar::pretty_key("Shift+Tab", lang))).clicked() {
            chosen = Some(Action::TogglePanels);
        }
        capsule_divider(ui.painter(), split, pr, &pal);
        let vr = Rect::from_min_max(Pos2::new(split, pr.top()), pr.max).shrink(2.0);
        let vresp = ui.interact(vr, ui.scope_id().with("panels-chevron"), Sense::click());
        let vopen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&vresp));
        if vopen {
            ui.painter().rect_filled(vr, egui::CornerRadius::same((vr.height() / 2.0) as u8), finder::selection_fill(&pal));
        } else if vresp.hovered() {
            capsule_hover(ui.painter(), vr, &pal);
        }
        family::chevron(ui.painter(), vr.center() + Vec2::new(0.0, 0.5), 8.0, Dir::Down, if vopen || vresp.hovered() { pal.ink } else { pal.muted });
        let vresp = if vopen { vresp } else { vresp.on_hover_text(t(K::PanelsTip)) };
        let items = self.panel_items();
        egui::Popup::menu(&vresp).show(|ui| {
            ui.set_min_width(250.0);
            menubar::draw_menu_items(ui, &items, lang, &mut chosen);
        });

        // The ways of showing the fonts, the one in use in the accent colour (as YA! Design's
        // Draw · Form · Pixel and YA! Box's modes).
        let modes = [
            (ViewMode::Grid, "layout-grid", t(K::ViewGrid), "Cmd+1"),
            (ViewMode::Samples, "letter-text", t(K::ViewSamples), "Cmd+2"),
            (ViewMode::List, "list", t(K::ViewList), "Cmd+3"),
        ];
        let font = FontId::proportional(12.5);
        let widths: Vec<f32> = modes.iter().map(|m| ui.painter().layout_no_wrap(m.2.to_string(), font.clone(), pal.ink).size().x + 40.0).collect();
        let total: f32 = widths.iter().sum::<f32>() + 4.0;
        let mx = (rect.center().x - total / 2.0).max(pr.right() + 16.0);
        let mr = Rect::from_min_size(Pos2::new(mx, cy - ch / 2.0), Vec2::new(total, ch));
        capsule_track(ui.painter(), mr, &pal);
        let mut x = mr.left() + 2.0;
        for ((mode, icon, label, key), w) in modes.iter().zip(widths) {
            let r = Rect::from_min_size(Pos2::new(x, mr.top() + 2.0), Vec2::new(w, ch - 4.0));
            x += w;
            let resp = ui.interact(r, ui.scope_id().with(("mode", *icon)), Sense::click());
            let on = self.settings.view_mode == *mode;
            if on {
                capsule_knob(ui.painter(), r, &pal, true);
            } else if resp.hovered() {
                capsule_hover(ui.painter(), r, &pal);
            }
            let col = if on { Color32::WHITE } else if resp.hovered() { pal.ink } else { pal.muted };
            uiicons::paint(ui, icon, Pos2::new(r.left() + 17.0, r.center().y), 14.0, col);
            ui.painter().text(Pos2::new(r.left() + 29.0, r.center().y), Align2::LEFT_CENTER, *label, font.clone(), col);
            if resp.on_hover_text(format!("{label} ({})", menubar::pretty_key(key, lang))).clicked() {
                chosen = Some(Action::Mode(*mode));
            }
        }

        // At the right: the search, and before it the app YA! Font works with (click: the font is
        // used there; glyphs dragged onto it are inserted there).
        let rx = rect.right() - 12.0;
        let sw = (rx - mr.right() - 16.0 - 40.0).clamp(0.0, 240.0);
        let search_left = if sw > 110.0 {
            let sr = Rect::from_min_size(Pos2::new(rx - sw, cy - ch / 2.0), Vec2::new(sw, ch));
            capsule_track(ui.painter(), sr, &pal);
            uiicons::paint(ui, "search", Pos2::new(sr.left() + 15.0, sr.center().y), 13.0, pal.muted);
            let clear = !self.search.is_empty();
            let right_room = if clear { 26.0 } else { 10.0 };
            let inner = Rect::from_min_max(Pos2::new(sr.left() + 27.0, sr.top() + 4.0), Pos2::new(sr.right() - right_room, sr.bottom() - 4.0));
            ui.put(
                inner,
                egui::TextEdit::singleline(&mut self.search).id(egui::Id::unique(menubar::SEARCH_ID)).hint_text(t(K::SearchFonts)).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).align(egui::Align2::LEFT_CENTER),
            );
            if clear {
                let c = Pos2::new(sr.right() - 14.0, sr.center().y);
                let hit = Rect::from_center_size(c, Vec2::splat(18.0));
                let resp = ui.interact(hit, ui.scope_id().with("search-clear"), Sense::click());
                ui.painter().circle_filled(c, 7.0, if resp.hovered() { pal.ink } else { pal.muted });
                let st = Stroke::new(1.4, if pal.dark { Color32::from_rgb(0x16, 0x16, 0x17) } else { Color32::WHITE });
                ui.painter().line_segment([c + Vec2::new(-2.6, -2.6), c + Vec2::new(2.6, 2.6)], st);
                ui.painter().line_segment([c + Vec2::new(-2.6, 2.6), c + Vec2::new(2.6, -2.6)], st);
                if resp.clicked() {
                    self.search.clear();
                }
            }
            sr.left()
        } else {
            rx
        };
        let tile = Rect::from_min_size(Pos2::new(search_left - 8.0 - 28.0, cy - 14.0), Vec2::splat(28.0));
        if tile.left() > mr.right() + 8.0 {
            ui.scope_builder(egui::UiBuilder::new().max_rect(tile), |ui| self.target_button(ui));
        } else {
            self.autoact.target_rect = None;
        }

        if let Some(act) = chosen {
            self.menu_action(act, &ctx);
        }
    }

    /// The font list's floating card: the sample bar, the fonts and the foot.
    pub(crate) fn list_card(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let card = ui.max_rect();
        finder::paint_card(ui, card, &pal);
        // One row when the card is wide enough for the samples, a usable field and the size; the
        // field gets a row of its own when it isn't (narrow windows, wide panels).
        let presets_w = self.presets_width(ui);
        let one_row = card.width() - 24.0 >= presets_w + 10.0 + SIZE_W + FIELD_MIN_W;
        let head_h = if one_row { SAMPLE_BAR_H } else { SAMPLE_BAR_H + 36.0 };
        let head = Rect::from_min_size(card.min, Vec2::new(card.width(), head_h));
        let foot = Rect::from_min_max(Pos2::new(card.left(), card.bottom() - FOOT_H), card.max);
        let body = Rect::from_min_max(Pos2::new(card.left() + 1.0, head.bottom()), Pos2::new(card.right() - 1.0, foot.top()));
        let hair = if pal.dark { Color32::from_white_alpha(14) } else { Color32::from_black_alpha(14) };
        ui.painter().line_segment([Pos2::new(card.left() + 1.0, head.bottom() - 0.5), Pos2::new(card.right() - 1.0, head.bottom() - 0.5)], Stroke::new(1.0, hair));
        ui.painter().line_segment([Pos2::new(card.left() + 1.0, foot.top() + 0.5), Pos2::new(card.right() - 1.0, foot.top() + 0.5)], Stroke::new(1.0, hair));
        // Wide: the samples, the field and the size in one row. Narrower: the samples, then the
        // field and the size below them.
        let row = Rect::from_min_size(head.min, Vec2::new(head.width(), SAMPLE_BAR_H)).shrink2(Vec2::new(12.0, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            self.sample_presets(ui);
            if one_row {
                ui.add_space(10.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.sample_size(ui);
                    ui.add_space(8.0);
                    let w = ui.available_width().max(FIELD_MIN_W);
                    self.sample_field(ui, w);
                });
            }
        });
        if !one_row {
            let row2 = Rect::from_min_max(Pos2::new(head.left() + 12.0, head.top() + SAMPLE_BAR_H - 8.0), Pos2::new(head.right() - 12.0, head.bottom() - 8.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(row2).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                self.sample_size(ui);
                ui.add_space(8.0);
                let w = ui.available_width().max(60.0);
                self.sample_field(ui, w);
            });
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            self.list(ui);
        });
        self.list_foot(ui, foot.shrink2(Vec2::new(14.0, 0.0)));
    }

    /// How wide the samples' capsule is in the language in use.
    fn presets_width(&self, ui: &egui::Ui) -> f32 {
        let font = FontId::proportional(12.5);
        crate::presets(self.settings.lang).iter().map(|(label, _)| ui.painter().layout_no_wrap(label.to_string(), font.clone(), self.pal.ink).size().x + 20.0).sum::<f32>() + 4.0
    }

    /// The samples: the phrase, Aa, ABC, abc and 123 in a capsule, the one showing raised.
    fn sample_presets(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let lang = self.settings.lang;
        let t = move |k: K| i18n::tr(lang, k);
        let presets = crate::presets(lang);
        let tips: [String; 5] = [
            t(K::Sentence).to_string(),
            "Aa".to_string(),
            t(K::Uppercase).to_string(),
            t(K::Lowercase).to_string(),
            t(K::Numbers).to_string(),
        ];
        let showing = if self.preview == self.settings.default_preview {
            Some(0)
        } else {
            (1..5).find(|&i| self.preview == presets[i].1)
        };
        let font = FontId::proportional(12.5);
        let widths: Vec<f32> = presets.iter().map(|(label, _)| ui.painter().layout_no_wrap(label.to_string(), font.clone(), pal.ink).size().x + 20.0).collect();
        let total: f32 = widths.iter().sum::<f32>() + 4.0;
        let (track, _) = ui.allocate_exact_size(Vec2::new(total, family::CAPSULE_H), Sense::hover());
        capsule_track(ui.painter(), track, &pal);
        let mut x = track.left() + 2.0;
        for (i, ((label, text), w)) in presets.iter().zip(widths).enumerate() {
            let r = Rect::from_min_size(Pos2::new(x, track.top() + 2.0), Vec2::new(w, track.height() - 4.0));
            x += w;
            let resp = ui.interact(r, ui.scope_id().with(("sample", i)), Sense::click());
            let on = showing == Some(i);
            if on {
                capsule_knob(ui.painter(), r, &pal, false);
            } else if resp.hovered() {
                capsule_hover(ui.painter(), r, &pal);
            }
            ui.painter().text(r.center(), Align2::CENTER_CENTER, *label, font.clone(), if on || resp.hovered() { pal.ink } else { pal.muted });
            let key = ["Alt+Cmd+1", "Alt+Cmd+2", "Alt+Cmd+3", "Alt+Cmd+4", "Alt+Cmd+5"][i];
            if resp.on_hover_text(format!("{} ({})", tips[i], menubar::pretty_key(key, lang))).clicked() {
                self.preview = if i == 0 { self.settings.default_preview.clone() } else { text.to_string() };
            }
        }
    }

    /// The size (laid out from the right): its value, a large "A", the slider and a small "A".
    fn sample_size(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        let lang = self.settings.lang;
        ui.label(egui::RichText::new(format!("{} px", self.size.round())).color(pal.muted).monospace().size(12.0));
        ui.label(egui::RichText::new("A").size(18.0).color(pal.muted));
        ui.spacing_mut().slider_width = 110.0;
        ui.add(egui::Slider::new(&mut self.size, mechanics::SIZE_MIN..=mechanics::SIZE_MAX).show_value(false))
            .on_hover_text(format!("{} ({} {})", i18n::tr(lang, K::SizeMenu), menubar::pretty_key("Cmd+=", lang), menubar::pretty_key("Cmd+-", lang)));
        ui.label(egui::RichText::new("A").size(11.0).color(pal.muted));
    }

    /// The sample text's field, `w` wide, in a capsule: what the person types becomes the phrase
    /// "Frase" brings back.
    fn sample_field(&mut self, ui: &mut egui::Ui, w: f32) {
        let pal = self.pal;
        let lang = self.settings.lang;
        let (fr, _) = ui.allocate_exact_size(Vec2::new(w, family::CAPSULE_H), Sense::hover());
        capsule_track(ui.painter(), fr, &pal);
        let inner = fr.shrink2(Vec2::new(12.0, 4.0));
        let resp = ui.put(
            inner,
            egui::TextEdit::singleline(&mut self.preview).hint_text(i18n::tr(lang, K::TypeToPreview)).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).align(egui::Align2::LEFT_CENTER),
        );
        if resp.has_focus() {
            let ring = pal.accent.gamma_multiply(0.55);
            ui.painter().rect_stroke(fr.expand(2.0), egui::CornerRadius::same((fr.height() / 2.0 + 2.0) as u8), Stroke::new(3.0, ring), egui::StrokeKind::Inside);
        }
        let presets = crate::presets(lang);
        if resp.changed() && !presets.iter().skip(1).any(|(_, p)| *p == self.preview) {
            self.settings.default_preview = self.preview.clone();
        }
        if resp.lost_focus() {
            self.settings.save();
        }
    }

    /// The card's foot: how many families and styles show, and the latest notice.
    fn list_foot(&mut self, ui: &mut egui::Ui, r: Rect) {
        let pal = self.pal;
        let lang = self.settings.lang;
        let shown = self.count(self.view);
        let styles: usize = (0..self.lib.families.len()).filter(|&i| self.family_matches(i, self.view)).map(|i| self.lib.families[i].faces.len()).sum();
        let line = i18n::tr(lang, K::StatusLine).replace("{n}", &shown.to_string()).replace("{m}", &styles.to_string());
        let p = ui.painter();
        let end = p.text(Pos2::new(r.left(), r.center().y), Align2::LEFT_CENTER, line, FontId::proportional(12.0), pal.muted);
        if let Some(n) = &self.notice {
            let room = (r.right() - end.right() - 16.0).max(40.0);
            let shown = finder::fit(ui, n, &FontId::proportional(12.0), room);
            ui.painter().text(Pos2::new(end.right() + 16.0, r.center().y), Align2::LEFT_CENTER, shown, FontId::proportional(12.0), pal.warn);
        }
    }
}
