//! The menu bar: every command and option of YA! Font, by menu and submenu, with its keys — the
//! Mac's own menu bar at the top of the screen (muda, NSMenu), and a bar at the top of the window
//! on Windows and Linux, as YA! Design and YA! Box have it. The window keeps what belongs to what
//! is in front: the panels button, the view modes and the search in the top bar, the sample text
//! and size in the list's card, and each panel's own controls.
//!
//! Keys shared with the rest of the family: ⌘, Settings, ⌘W Close Window, ⌘Q Quit, ⌘M Minimize,
//! ⌃⌘F Full Screen (F11 on Windows and Linux), ⇧⇥ Show or Hide Panels, ⌘F Find, ⌘P Print.

use crate::i18n::{self, K};
use crate::menus::{Confirm, MenuAction};
use crate::nativemenu::NItem;
use crate::panel::DetailTab;
use crate::settings::{ThemeChoice, ViewMode};
use crate::{fonts, mechanics, App, Row, View};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};

/// What a menu command does.
#[derive(Clone, PartialEq)]
pub enum Action {
    About,
    Settings,
    Quit,
    CloseWindow,
    Minimize,
    Zoom,
    Fullscreen,
    NewLibrary,
    AddFolder,
    ImportFonts,
    BrowseGoogle,
    OpenAdobe,
    Rescan,
    Print,
    FindFonts,
    CopyFontName,
    Mode(ViewMode),
    Sample(usize),
    Bigger,
    Smaller,
    DefaultSize,
    ToggleSidebar,
    ToggleDetails,
    TogglePanels,
    Page(DetailTab),
    StyleBars,
    Waterfall,
    StyleCount,
    Density(usize),
    Theme(ThemeChoice),
    Lang(usize),
    Go(View),
    Font(FontCmd),
    AutoActivation,
    MissingFonts,
    AllowAi,
    KeepInMenuBar,
    OpenAtLogin,
    Accessibility,
    Shortcuts,
}

/// The Font menu's commands, done on the selected family or style.
#[derive(Clone, PartialEq)]
pub enum FontCmd {
    Activate,
    Deactivate,
    Temporarily,
    Favorite,
    /// An item of the right-click font menu (its smart lists and libraries), by its id there.
    Item(String),
    Export,
    Reveal,
    Delete,
    Prev,
    Next,
    UseInApp,
}

#[derive(Clone)]
pub enum MItem {
    Act { label: String, act: Action, key: Option<&'static str>, checked: Option<bool>, enabled: bool },
    Sep,
    Sub { label: String, items: Vec<MItem> },
}

fn a(label: &str, act: Action, key: Option<&'static str>) -> MItem {
    MItem::Act { label: label.into(), act, key, checked: None, enabled: true }
}

fn on(label: &str, act: Action, key: Option<&'static str>, enabled: bool) -> MItem {
    MItem::Act { label: label.into(), act, key, checked: None, enabled }
}

fn ck(label: &str, act: Action, key: Option<&'static str>, checked: bool) -> MItem {
    MItem::Act { label: label.into(), act, key, checked: Some(checked), enabled: true }
}

fn sub(label: &str, items: Vec<MItem>) -> MItem {
    MItem::Sub { label: label.into(), items }
}

/// Full Screen's key: the Mac's ⌃⌘F; F11 elsewhere (Ctrl+F is Find there).
const FULL_SCREEN_KEY: &str = if cfg!(target_os = "macos") { "Ctrl+Cmd+F" } else { "F11" };

/// The About window, the same in the family's apps (asked for on 2026-12-29): a square of this
/// side (points, edge included), its content this far from the edge, the icon this share of the
/// side (112 points, YA! Design's icon size there) and the logotype this share of it wide (200
/// points, YA! Design's).
pub const ABOUT_SIDE: f32 = 400.0;
pub const ABOUT_MARGIN: f32 = 22.0;
pub const ABOUT_ICON: f32 = 0.28;
pub const ABOUT_LOGO: f32 = 0.50;

/// The item's shortcut as each system writes it: ⇧⌘M on the Mac, Ctrl+Mayús+M elsewhere.
pub fn pretty_key(k: &str, lang: usize) -> String {
    let parts: Vec<&str> = k.split('+').collect();
    let key = parts.last().copied().unwrap_or("");
    let mac = cfg!(target_os = "macos");
    let key = match key {
        "Tab" => if mac { "⇥".to_string() } else { "Tab".to_string() },
        "Comma" => ",".to_string(),
        "Enter" => if mac { "↩".to_string() } else { "Enter".to_string() },
        "ArrowLeft" => "←".to_string(),
        "ArrowRight" => "→".to_string(),
        "-" => if mac { "−".to_string() } else { "-".to_string() },
        other => other.to_string(),
    };
    if mac {
        let mut s = String::new();
        for (m, sym) in [("Ctrl", "⌃"), ("Alt", "⌥"), ("Shift", "⇧"), ("Cmd", "⌘")] {
            if parts.contains(&m) {
                s.push_str(sym);
            }
        }
        s + &key
    } else {
        let shift = if lang == 1 { "Mayús" } else { "Shift" };
        let mut s = String::new();
        for (m, name) in [("Cmd", "Ctrl"), ("Ctrl", "Ctrl"), ("Alt", "Alt"), ("Shift", shift)] {
            if parts.contains(&m) && !s.contains(name) {
                s.push_str(name);
                s.push('+');
            }
        }
        s + &key
    }
}

/// The item's shortcut as egui reads it from the keyboard.
fn parse_shortcut(k: &str) -> Option<egui::KeyboardShortcut> {
    let parts: Vec<&str> = k.split('+').collect();
    let mut m = egui::Modifiers::NONE;
    for p in &parts[..parts.len().saturating_sub(1)] {
        match *p {
            "Cmd" => m = m | egui::Modifiers::COMMAND,
            "Shift" => m = m | egui::Modifiers::SHIFT,
            "Alt" => m = m | egui::Modifiers::ALT,
            "Ctrl" => m = m | egui::Modifiers::CTRL,
            _ => {}
        }
    }
    let key = egui::Key::from_name(parts.last()?)?;
    Some(egui::KeyboardShortcut::new(m, key))
}

/// Keys with ⌘, ⌃ or ⌥: they work while text is being typed too (none of them edits text).
fn works_while_typing(k: &str) -> bool {
    k.contains("Cmd") || k.contains("Ctrl") || k.contains("Alt") || k.starts_with('F')
}

fn collect_shortcuts(items: &[MItem], out: &mut Vec<(&'static str, Action)>) {
    for it in items {
        match it {
            MItem::Act { key: Some(k), act, enabled: true, .. } => out.push((k, act.clone())),
            MItem::Sub { items, .. } => collect_shortcuts(items, out),
            _ => {}
        }
    }
}

fn draw_items(ui: &mut egui::Ui, items: &[MItem], lang: usize, chosen: &mut Option<Action>) {
    for it in items {
        match it {
            MItem::Sep => {
                ui.separator();
            }
            MItem::Sub { label, items } => {
                egui::containers::menu::SubMenuButton::from_button(egui::Button::new(label.as_str()).right_text("›")).ui(ui, |ui| draw_items(ui, items, lang, chosen));
            }
            MItem::Act { label, act, key, checked, enabled } => {
                let text = match checked {
                    Some(true) => format!("✓ {label}"),
                    Some(false) => format!("    {label}"),
                    None => label.clone(),
                };
                let mut b = egui::Button::new(text);
                if let Some(k) = key {
                    b = b.shortcut_text(pretty_key(k, lang));
                }
                if ui.add_enabled(*enabled, b).clicked() {
                    *chosen = Some(act.clone());
                    ui.close();
                }
            }
        }
    }
}

/// A list of menu items in a pop-up (the top bar's panels chevron).
pub fn draw_menu_items(ui: &mut egui::Ui, items: &[MItem], lang: usize, chosen: &mut Option<Action>) {
    draw_items(ui, items, lang, chosen)
}

/// The right-click font menu's items, as menu bar items (its smart lists and libraries).
fn from_native(items: &[NItem]) -> Vec<MItem> {
    items
        .iter()
        .map(|it| match it {
            NItem::Item { id, label, enabled, .. } => MItem::Act { label: label.clone(), act: Action::Font(FontCmd::Item(id.clone())), key: None, checked: None, enabled: *enabled },
            NItem::Sep => MItem::Sep,
            NItem::Sub { label, items, .. } => MItem::Sub { label: label.clone(), items: from_native(items) },
        })
        .collect()
}

/// The menu bar's state: the Mac's own menu, kept in step with the model.
#[derive(Default)]
pub struct MenuBar {
    #[cfg(target_os = "macos")]
    native: Option<native::NativeMenu>,
}

impl App {
    /// What the top bar's panels chevron lists: the panels that can be shown or hidden.
    pub(crate) fn panel_items(&self) -> Vec<MItem> {
        let t = |k: K| i18n::tr(self.settings.lang, k);
        let details_shown = self.settings.show_details && self.right_open;
        vec![
            ck(t(K::Sidebar), Action::ToggleSidebar, Some("Ctrl+Cmd+S"), self.left_open),
            ck(t(K::DetailsPanel), Action::ToggleDetails, Some("Ctrl+Cmd+I"), details_shown),
            MItem::Sep,
            a(t(K::TogglePanels), Action::TogglePanels, Some("Shift+Tab")),
            a(t(K::FullScreen), Action::Fullscreen, Some(FULL_SCREEN_KEY)),
        ]
    }

    /// The whole menu bar (the Mac's application menu is added by the native menu).
    pub(crate) fn menu_model(&self) -> Vec<(String, Vec<MItem>)> {
        let lang = self.settings.lang;
        let t = |k: K| i18n::tr(lang, k);
        let dots = |k: K| format!("{}…", t(k));
        let mac = cfg!(target_os = "macos");
        let st = &self.settings;

        // File.
        let mut file = vec![
            a(&dots(K::NewLibrary), Action::NewLibrary, Some("Cmd+N")),
            a(&dots(K::AddFolder), Action::AddFolder, Some("Shift+Cmd+N")),
            a(&dots(K::ImportFonts), Action::ImportFonts, Some("Shift+Cmd+I")),
            MItem::Sep,
            a(&dots(K::BrowseGoogle), Action::BrowseGoogle, Some("Alt+Cmd+G")),
            a(t(K::OpenAdobeFonts), Action::OpenAdobe, None),
            MItem::Sep,
            a(t(K::Rescan), Action::Rescan, Some("Cmd+R")),
            MItem::Sep,
            on(&dots(K::Print), Action::Print, Some("Cmd+P"), self.print.is_none()),
        ];
        if mac {
            file.extend([MItem::Sep, a(t(K::CloseWindow), Action::CloseWindow, Some("Cmd+W"))]);
        } else {
            file.extend([MItem::Sep, a(t(K::SettingsDots), Action::Settings, Some("Cmd+Comma")), MItem::Sep, a(t(K::QuitPlain), Action::Quit, Some("Cmd+Q"))]);
        }

        // Edit.
        let has_sel = self.selected.is_some();
        let edit = vec![a(t(K::SearchFonts), Action::FindFonts, Some("Cmd+F")), on(t(K::CopyFontName), Action::CopyFontName, Some("Shift+Cmd+C"), has_sel)];

        // View.
        let mode = st.view_mode;
        let presets = crate::presets(lang);
        let sample_label = |i: usize| -> String {
            match i {
                0 => t(K::Sentence).to_string(),
                1 => "Aa".to_string(),
                2 => format!("{} (ABC)", t(K::Uppercase)),
                3 => format!("{} (abc)", t(K::Lowercase)),
                _ => format!("{} (123)", t(K::Numbers)),
            }
        };
        let samples: Vec<MItem> = (0..5)
            .map(|i| {
                let showing = if i == 0 { self.preview == st.default_preview } else { self.preview == presets[i].1 };
                ck(&sample_label(i), Action::Sample(i), Some(["Alt+Cmd+1", "Alt+Cmd+2", "Alt+Cmd+3", "Alt+Cmd+4", "Alt+Cmd+5"][i]), showing)
            })
            .collect();
        let pages = [
            (DetailTab::Preview, t(K::TabPreview)),
            (DetailTab::Sizes, t(K::TabSizes)),
            (DetailTab::Glyphs, t(K::TabGlyphs)),
            (DetailTab::Features, t(K::TabFeatures)),
            (DetailTab::Info, t(K::TabInfo)),
        ];
        let mut view = vec![
            ck(t(K::ViewGrid), Action::Mode(ViewMode::Grid), Some("Cmd+1"), mode == ViewMode::Grid),
            ck(t(K::ViewSamples), Action::Mode(ViewMode::Samples), Some("Cmd+2"), mode == ViewMode::Samples),
            ck(t(K::ViewList), Action::Mode(ViewMode::List), Some("Cmd+3"), mode == ViewMode::List),
            MItem::Sep,
            sub(t(K::SampleText), samples),
            sub(
                t(K::SizeMenu),
                vec![
                    on(t(K::Bigger), Action::Bigger, Some("Cmd+="), self.size < mechanics::SIZE_MAX),
                    on(t(K::Smaller), Action::Smaller, Some("Cmd+-"), self.size > mechanics::SIZE_MIN),
                    a(t(K::DefaultSize), Action::DefaultSize, Some("Cmd+0")),
                ],
            ),
            MItem::Sep,
        ];
        view.extend(self.panel_items().into_iter().take(4));
        view.push(sub(t(K::DetailsPage), pages.iter().map(|(p, label)| ck(label, Action::Page(*p), None, self.detail_tab == *p)).collect()));
        view.extend([
            MItem::Sep,
            ck(t(K::AlwaysStyleBars), Action::StyleBars, None, st.style_bars_always),
            ck(t(K::ShowWaterfall), Action::Waterfall, None, st.show_waterfall),
            ck(t(K::ShowStyleCount), Action::StyleCount, None, st.show_style_count),
            sub(t(K::RowSpacing), [K::Compact, K::Regular, K::Roomy].iter().enumerate().map(|(i, k)| ck(t(*k), Action::Density(i), None, st.density == i)).collect()),
            MItem::Sep,
            sub(
                t(K::Appearance),
                vec![
                    ck(t(K::MatchSystem), Action::Theme(ThemeChoice::System), None, st.theme == ThemeChoice::System),
                    ck(t(K::Light), Action::Theme(ThemeChoice::Light), None, st.theme == ThemeChoice::Light),
                    ck(t(K::Dark), Action::Theme(ThemeChoice::Dark), None, st.theme == ThemeChoice::Dark),
                ],
            ),
            sub(t(K::Language), i18n::LANGS.iter().enumerate().map(|(i, l)| ck(l.name, Action::Lang(i), None, lang == i)).collect()),
            MItem::Sep,
            a(t(K::FullScreen), Action::Fullscreen, Some(FULL_SCREEN_KEY)),
        ]);

        // Go: the sidebar's places.
        let go_to = |label: &str, v: View, key: Option<&'static str>| ck(label, Action::Go(v), key, self.view == v);
        let mut go = vec![go_to(t(K::AllFonts), View::All, Some("Shift+Cmd+A"))];
        if st.show_favorites {
            go.push(go_to(t(K::Favorites), View::Favorites, Some("Shift+Cmd+F")));
        }
        go.push(MItem::Sep);
        go.push(go_to(t(K::System), View::Source(fonts::Source::System), None));
        go.push(go_to(t(K::Computer), View::Source(fonts::Source::Computer), None));
        go.push(go_to(t(K::User), View::Source(fonts::Source::User), None));
        if st.show_google {
            go.push(go_to(t(K::GoogleFonts), View::Source(fonts::Source::Google), None));
        }
        if st.show_adobe {
            go.push(go_to(t(K::AdobeFonts), View::Source(fonts::Source::Adobe), None));
        }
        if st.show_smart {
            go.push(MItem::Sep);
            go.push(sub(&crate::finder::sentence_case(t(K::SmartListsHead)), self.smart_lists().into_iter().map(|(v, name)| go_to(name, v, None)).collect()));
        }
        for (kind, head) in [(crate::libs::LibKind::Fcl, K::LibrariesHead), (crate::libs::LibKind::Folder, K::FoldersHead)] {
            let entries: Vec<MItem> = (0..self.libraries.len()).filter(|&i| self.libraries[i].kind == kind).map(|i| go_to(&self.libraries[i].name, View::Lib(i), None)).collect();
            if !entries.is_empty() {
                go.push(sub(&crate::finder::sentence_case(t(head)), entries));
            }
        }

        // Font: the selected family or style.
        let font = self.font_menu_items();

        // Tools.
        let mut tools = vec![
            a(&dots(K::AutoActivationTab), Action::AutoActivation, None),
            on(t(K::MissingTitle), Action::MissingFonts, None, !self.missing.names.is_empty()),
            MItem::Sep,
            ck(t(K::AllowAi), Action::AllowAi, None, st.ai_assistants),
            MItem::Sep,
            ck(t(K::RunInBackground), Action::KeepInMenuBar, None, st.background),
            ck(t(K::LaunchAtLogin), Action::OpenAtLogin, None, st.launch_at_login),
        ];
        if mac {
            tools.extend([MItem::Sep, a(t(K::OpenAccess), Action::Accessibility, None)]);
        }

        // Window.
        let window = vec![
            a(t(K::Minimize), Action::Minimize, Some("Cmd+M")),
            a(t(K::Zoom), Action::Zoom, None),
            MItem::Sep,
            a(t(K::GoogleFonts), Action::BrowseGoogle, None),
            on(t(K::MissingTitle), Action::MissingFonts, None, !self.missing.names.is_empty()),
            a(t(K::Settings), Action::Settings, None),
        ];

        // Help.
        let help = vec![a(t(K::KeyboardShortcuts), Action::Shortcuts, None), MItem::Sep, a(t(K::AboutApp), Action::About, None)];

        vec![
            (t(K::MenuFile).to_string(), file),
            (t(K::MenuEdit).to_string(), edit),
            (t(K::MenuView).to_string(), view),
            (t(K::MenuGo).to_string(), go),
            (t(K::MenuFont).to_string(), font),
            (t(K::MenuTools).to_string(), tools),
            (t(K::MenuWindow).to_string(), window),
            (t(K::MenuHelp).to_string(), help),
        ]
    }

    /// The Font menu: the selected family or style's commands (dimmed with nothing selected).
    fn font_menu_items(&self) -> Vec<MItem> {
        let t = |k: K| i18n::tr(self.settings.lang, k);
        let Some(row) = self.selected.filter(|r| match *r {
            Row::Family(f) => f < self.lib.families.len(),
            Row::Face(f, face) => f < self.lib.families.len() && face < self.lib.faces.len(),
        }) else {
            return [K::ActivateBtn, K::DeactivateBtn, K::ActivateTemp, K::AddFavorite, K::ExportBtn, K::ShowLocation]
                .iter()
                .map(|k| on(t(*k), Action::Font(FontCmd::Activate), None, false))
                .collect();
        };
        let f = self.font_facts(row);
        let any_on = f.files.iter().any(|p| self.active.contains(p) || self.temp_active.contains(p) || self.auto_on_now(p));
        let steps = matches!(row, Row::Family(fam) if self.lib.families[fam].faces.len() > 1);
        let target = self.target_app().map(|app| self.autoact.apps[app].def_name());
        let mut v = vec![
            on(t(K::ActivateBtn), Action::Font(FontCmd::Activate), Some("Cmd+E"), !f.files.is_empty() && !f.all_on),
            on(t(K::DeactivateBtn), Action::Font(FontCmd::Deactivate), Some("Shift+Cmd+E"), any_on),
            on(t(K::ActivateTemp), Action::Font(FontCmd::Temporarily), Some("Alt+Cmd+E"), !f.files.is_empty() && !f.all_on),
            MItem::Sep,
            a(if f.fav { t(K::RemoveFavorite) } else { t(K::AddFavorite) }, Action::Font(FontCmd::Favorite), Some("Cmd+D")),
        ];
        // Its smart lists and libraries: the right-click menu's own submenus.
        let (items, _) = self.font_menu_native(row);
        for it in &items {
            if let NItem::Sub { label, items, .. } = it {
                v.push(MItem::Sub { label: label.clone(), items: from_native(items) });
            }
        }
        v.extend([
            MItem::Sep,
            on(&format!("{}…", t(K::ExportBtn)), Action::Font(FontCmd::Export), None, !f.all.is_empty()),
            on(t(K::ShowLocation), Action::Font(FontCmd::Reveal), Some("Shift+Cmd+R"), !f.all.is_empty()),
            MItem::Sep,
            on(t(K::PrevStyle), Action::Font(FontCmd::Prev), Some("ArrowLeft"), steps),
            on(t(K::NextStyle), Action::Font(FontCmd::Next), Some("ArrowRight"), steps),
            MItem::Sep,
            on(&t(K::UseIn).replace("{app}", target.unwrap_or("…")), Action::Font(FontCmd::UseInApp), Some("Cmd+Enter"), target.is_some()),
            MItem::Sep,
            on(f.delete_label, Action::Font(FontCmd::Delete), None, !f.files.is_empty()),
        ]);
        v
    }

    /// Does a menu command.
    pub(crate) fn menu_action(&mut self, act: Action, ctx: &egui::Context) {
        match act {
            Action::About => self.about_open = true,
            Action::Settings => self.settings_open = true,
            Action::Shortcuts => self.shortcuts_open = true,
            Action::Quit => {
                // Really quits, also when the window would otherwise only go to the menu bar.
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::CloseWindow => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::Minimize => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            Action::Zoom => {
                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
            }
            Action::Fullscreen => {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            Action::NewLibrary => self.new_lib = Some(crate::libs::NewLib::library()),
            Action::AddFolder => self.new_lib = Some(crate::libs::NewLib::new(String::new())),
            Action::ImportFonts => self.import_dlg = Some(crate::importdlg::ImportDlg::default()),
            Action::BrowseGoogle => {
                self.gf.open = true;
                crate::gfonts::start_list(&self.gf.shared);
            }
            Action::OpenAdobe => crate::paths::open_external("https://fonts.adobe.com"),
            Action::Rescan => {
                self.rescan();
                self.cache.clear();
                self.selected = if self.lib.families.is_empty() { None } else { Some(Row::Family(0)) };
            }
            Action::Print => {
                if self.print.is_none() {
                    self.open_print();
                }
            }
            Action::FindFonts => ctx.memory_mut(|m| m.request_focus(egui::Id::unique(SEARCH_ID))),
            Action::CopyFontName => {
                if let Some(row) = self.selected {
                    let label = self.font_facts(row).label;
                    self.notice = Some(i18n::tr(self.settings.lang, K::Copied).replace("{v}", &label));
                    self.clip = Some(label);
                }
            }
            Action::Mode(m) => {
                self.settings.view_mode = m;
                self.settings.save();
            }
            Action::Sample(i) => {
                self.preview = if i == 0 { self.settings.default_preview.clone() } else { crate::presets(self.settings.lang)[i.min(4)].1.to_string() };
            }
            Action::Bigger => self.size = (self.size + mechanics::SIZE_STEP).min(mechanics::SIZE_MAX),
            Action::Smaller => self.size = (self.size - mechanics::SIZE_STEP).max(mechanics::SIZE_MIN),
            Action::DefaultSize => self.size = self.settings.default_size,
            Action::ToggleSidebar => self.left_open = !self.left_open,
            Action::ToggleDetails => {
                if self.settings.show_details && self.right_open {
                    self.right_open = false;
                } else {
                    self.show_details_panel();
                }
            }
            Action::TogglePanels => {
                if self.left_open || (self.settings.show_details && self.right_open) {
                    self.left_open = false;
                    self.right_open = false;
                } else {
                    self.left_open = true;
                    self.show_details_panel();
                }
            }
            Action::Page(p) => {
                self.detail_tab = p;
                self.show_details_panel();
            }
            Action::StyleBars => {
                self.settings.style_bars_always = !self.settings.style_bars_always;
                self.settings.save();
            }
            Action::Waterfall => {
                self.settings.show_waterfall = !self.settings.show_waterfall;
                self.settings.save();
            }
            Action::StyleCount => {
                self.settings.show_style_count = !self.settings.show_style_count;
                self.settings.save();
            }
            Action::Density(i) => {
                self.settings.density = i.min(2);
                self.settings.save();
            }
            Action::Theme(c) => {
                self.settings.theme = c;
                self.settings.save();
            }
            Action::Lang(i) => {
                if i != self.settings.lang && i < i18n::LANGS.len() {
                    self.settings.lang = i;
                    // The sample sentence follows the language, unless the person typed their own.
                    let new = i18n::tr(i, K::Pangram);
                    if i18n::is_sample(&self.preview) {
                        self.preview = new.to_string();
                    }
                    if i18n::is_sample(&self.settings.default_preview) {
                        self.settings.default_preview = new.to_string();
                    }
                    self.settings.save();
                }
            }
            Action::Go(v) => {
                self.view = v;
                if v == View::Source(fonts::Source::Google) && self.count(v) == 0 {
                    self.gf.open = true;
                    crate::gfonts::start_list(&self.gf.shared);
                }
            }
            Action::Font(cmd) => self.font_command(cmd),
            Action::AutoActivation => {
                self.settings_tab = crate::settings::SettingsTab::AutoActivation;
                self.settings_open = true;
            }
            Action::MissingFonts => {
                self.missing.open = true;
                self.missing.bring_front = 3;
            }
            Action::AllowAi => {
                self.settings.ai_assistants = !self.settings.ai_assistants;
                self.settings.save();
            }
            Action::KeepInMenuBar => {
                self.settings.background = !self.settings.background;
                self.settings.save();
            }
            Action::OpenAtLogin => {
                self.settings.launch_at_login = !self.settings.launch_at_login;
                crate::background::set_login_item(self.settings.launch_at_login);
                self.settings.save();
            }
            Action::Accessibility => crate::fcl::open_security(crate::fcl::Pane::Accessibility),
        }
    }

    /// The menu bar as text, one item a line with its keys, ticks and dimming (YAFONT_DUMP_MENU in
    /// test runs writes it, so every menu can be read back in every language).
    pub(crate) fn menu_text(&self) -> String {
        fn rec(items: &[MItem], depth: usize, lang: usize, out: &mut String) {
            for it in items {
                let pad = "  ".repeat(depth);
                match it {
                    MItem::Sep => out.push_str(&format!("{pad}---\n")),
                    MItem::Sub { label, items } => {
                        out.push_str(&format!("{pad}{label} ▸\n"));
                        rec(items, depth + 1, lang, out);
                    }
                    MItem::Act { label, key, checked, enabled, .. } => {
                        let tick = match checked {
                            Some(true) => "✓ ",
                            Some(false) => "  ",
                            None => "",
                        };
                        let keys = key.map(|k| format!("   [{}]", pretty_key(k, lang))).unwrap_or_default();
                        let dim = if *enabled { "" } else { "   (dimmed)" };
                        out.push_str(&format!("{pad}{tick}{label}{keys}{dim}\n"));
                    }
                }
            }
        }
        let lang = self.settings.lang;
        let mut out = String::new();
        for (title, items) in self.menu_model() {
            out.push_str(&format!("== {title}\n"));
            rec(&items, 1, lang, &mut out);
        }
        out
    }

    /// The details panel shown (switched on in the settings too, when it was off there).
    fn show_details_panel(&mut self) {
        if !self.settings.show_details {
            self.settings.show_details = true;
            self.settings.save();
        }
        self.right_open = true;
    }

    fn font_command(&mut self, cmd: FontCmd) {
        let Some(row) = self.selected else { return };
        let f = self.font_facts(row);
        let action = match cmd {
            FontCmd::Activate => Some(MenuAction::Activate(f.files)),
            FontCmd::Deactivate => Some(MenuAction::Deactivate(f.files)),
            FontCmd::Temporarily => Some(MenuAction::ActivateTemp(f.files)),
            FontCmd::Favorite => Some(MenuAction::Favorite(f.fam_name, !f.fav)),
            FontCmd::Export => Some(MenuAction::Export(f.label, f.all)),
            FontCmd::Reveal => f.all.first().map(|p| MenuAction::Reveal(p.clone())),
            FontCmd::Delete => Some(MenuAction::Confirm(Confirm::Trash { label: format!("“{}”", f.label), items: f.files })),
            FontCmd::Item(id) => self.font_menu_native(row).1.remove(&id),
            FontCmd::Prev | FontCmd::Next => {
                if let Row::Family(fam) = row {
                    self.step_style(fam, if cmd == FontCmd::Next { 1 } else { -1 });
                }
                None
            }
            FontCmd::UseInApp => {
                if let Some(app) = self.target_app() {
                    let face = match row {
                        Row::Family(fam) => self.family_face(fam),
                        Row::Face(_, face) => face,
                    };
                    App::activate_target_app(self.autoact.apps[app].def_bundle());
                    self.apply_to_app(app, face);
                }
                None
            }
        };
        if let Some(a) = action {
            self.run_menu_action(a);
        }
    }

    /// The keys of the menus (the Mac's menu bar takes the ones it shows first). Keys without ⌘,
    /// ⌃ or ⌥ (the arrows, ⇧⇥) wait while text is being typed.
    pub(crate) fn menu_shortcuts(&mut self, ctx: &egui::Context) {
        if self.confirm.is_some() || self.about_open || self.shortcuts_open {
            return;
        }
        let typing = ctx.text_edit_focused();
        // ⌘ and the "+" key (Spanish and other keyboards have it on its own) make the samples
        // bigger too, as ⌘= does.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Plus)) {
            self.menu_action(Action::Bigger, ctx);
            return;
        }
        let model = self.menu_model();
        let mut hits = vec![];
        for (_, items) in &model {
            collect_shortcuts(items, &mut hits);
        }
        // Shortcuts with more modifier keys first (⇧⌘E before ⌘E).
        hits.sort_by_key(|(k, _)| std::cmp::Reverse(k.matches('+').count()));
        for (k, act) in hits {
            if typing && !works_while_typing(k) {
                continue;
            }
            if let Some(sc) = parse_shortcut(k) {
                if ctx.input_mut(|i| i.consume_shortcut(&sc)) {
                    self.menu_action(act, ctx);
                    return;
                }
            }
        }
    }

    /// The menu bar inside the window (Windows and Linux; the Mac has its own at the top of the
    /// screen).
    pub(crate) fn menu_bar_in_window(&mut self, ui: &mut egui::Ui) {
        let model = self.menu_model();
        let lang = self.settings.lang;
        let mut chosen = None;
        egui::MenuBar::new().ui(ui, |ui| {
            for (title, items) in &model {
                ui.menu_button(title, |ui| draw_items(ui, items, lang, &mut chosen));
            }
        });
        if let Some(act) = chosen {
            let ctx = ui.ctx().clone();
            self.menu_action(act, &ctx);
        }
    }

    /// The Mac's menu bar: rebuilt when its items change, updated in place when only their names,
    /// ticks or dimming do; what was chosen in it is done here.
    pub(crate) fn poll_menu_bar(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        {
            let model = self.menu_model();
            let lang = self.settings.lang;
            let nm = self.menu.native.get_or_insert_with(|| native::NativeMenu::install(ctx));
            nm.sync(&model, lang);
            let ids: Vec<String> = std::mem::take(&mut *native::QUEUE.lock().unwrap());
            for id in ids {
                let act = self.menu.native.as_ref().and_then(|nm| nm.lookup(&id));
                if let Some(act) = act {
                    self.menu_action(act, ctx);
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = ctx;
    }

    /// About YA! Font, the same in every app of the family (asked for on 2026-12-29): a square
    /// window (`ABOUT_SIDE`), the app's icon at the top (`ABOUT_ICON` of the side), the logotype
    /// under it (`ABOUT_LOGO` of the side wide), then the version with its build ("Versión 1.0
    /// (Build A20261229-1)"), what the app does and its family, and Close at the foot.
    pub(crate) fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let pal = self.pal;
        let lang = self.settings.lang;
        let t = move |k: K| i18n::tr(lang, k);
        if self.about_icon.as_ref().map(|(d, _, _)| *d) != Some(pal.dark) {
            let px = 256;
            let rgba = crate::appicon::render(crate::appicon::Kind::App, px, pal.dark);
            let tex = ctx.load_texture("about-icon", egui::ColorImage::from_rgba_unmultiplied([px, px], &rgba), egui::TextureOptions::LINEAR);
            let logo = crate::appicon::logo(640, pal.dark).map(|(rgba, w, h)| {
                let tex = ctx.load_texture("about-logo", egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba), egui::TextureOptions::LINEAR);
                (tex, w as f32 / h.max(1) as f32)
            });
            self.about_icon = Some((pal.dark, tex, logo));
        }
        let icon = self.about_icon.as_ref().map(|(_, t, _)| t.id());
        let logo = self.about_icon.as_ref().and_then(|(_, _, l)| l.as_ref().map(|(t, a)| (t.id(), *a)));
        let mut close = false;
        let margin = ABOUT_MARGIN;
        let inner = ABOUT_SIDE - 2.0 * margin;
        let frame = egui::Frame::NONE.fill(crate::finder::card_fill(&pal)).corner_radius(14).stroke(Stroke::new(1.0, pal.line)).inner_margin(egui::Margin::same(margin as i8));
        let modal = egui::Modal::new(egui::Id::unique("yafont-about")).backdrop_color(Color32::from_black_alpha(120)).frame(frame).show(ctx, |ui| {
            // The window is as tall as it is wide: its content fills a square.
            ui.set_width(inner);
            ui.set_height(inner);
            ui.vertical_centered(|ui| {
                ui.add_space(6.0);
                if let Some(id) = icon {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(ABOUT_SIDE * ABOUT_ICON), Sense::hover());
                    ui.painter().image(id, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
                ui.add_space(4.0);
                // The logotype under the icon.
                match logo {
                    Some((id, aspect)) => {
                        let w = ABOUT_SIDE * ABOUT_LOGO;
                        let (r, _) = ui.allocate_exact_size(Vec2::new(w, w / aspect), Sense::hover());
                        ui.painter().image(id, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                    None => {
                        ui.label(egui::RichText::new(crate::brand::NAME).size(20.0).strong().color(pal.ink));
                    }
                }
                ui.add_space(6.0);
                ui.label(egui::RichText::new(t(K::VersionN).replace("{v}", &crate::brand::version_label())).size(12.0).color(pal.muted));
                ui.add_space(8.0);
                ui.label(egui::RichText::new(t(K::AboutText)).size(12.5).color(pal.ink));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(t(K::FamilyNote)).size(11.5).color(pal.muted));
                // Close at the window's foot.
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    if crate::oslook::default_button(ui, true, t(K::CloseBtn)).clicked() {
                        close = true;
                    }
                });
            });
        });
        if close || modal.should_close() {
            self.about_open = false;
        }
    }

    /// Keyboard Shortcuts: every command of the menu bar that has keys, menu by menu.
    pub(crate) fn shortcuts_window(&mut self, ctx: &egui::Context) {
        if !self.shortcuts_open {
            return;
        }
        let pal = self.pal;
        let lang = self.settings.lang;
        let t = move |k: K| i18n::tr(lang, k);
        let mut model = self.menu_model();
        if cfg!(target_os = "macos") {
            model.insert(0, (crate::brand::NAME.to_string(), vec![a(t(K::SettingsDots), Action::Settings, Some("Cmd+Comma")), a(t(K::HideApp), Action::About, Some("Cmd+H")), a(t(K::QuitApp), Action::Quit, Some("Cmd+Q"))]));
        }
        fn rows(items: &[MItem], prefix: &str, out: &mut Vec<(String, &'static str)>) {
            for it in items {
                match it {
                    MItem::Act { label, key: Some(k), .. } => out.push((format!("{prefix}{label}"), *k)),
                    MItem::Sub { label, items } => rows(items, &format!("{prefix}{label} ▸ "), out),
                    _ => {}
                }
            }
        }
        let mut close = false;
        let frame = egui::Frame::NONE.fill(crate::finder::card_fill(&pal)).corner_radius(14).stroke(Stroke::new(1.0, pal.line)).inner_margin(egui::Margin::same(20));
        let modal = egui::Modal::new(egui::Id::unique("yafont-shortcuts")).backdrop_color(Color32::from_black_alpha(120)).frame(frame).show(ctx, |ui| {
            ui.set_width(480.0);
            ui.label(egui::RichText::new(t(K::KeyboardShortcuts)).size(16.0).strong().color(pal.ink));
            ui.label(egui::RichText::new(t(K::ShortcutsNote)).size(11.5).color(pal.muted));
            ui.add_space(8.0);
            egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (title, items) in &model {
                    let mut list = Vec::new();
                    rows(items, "", &mut list);
                    if list.is_empty() {
                        continue;
                    }
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(title).size(12.0).strong().color(pal.muted));
                    for (label, k) in list {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
                        ui.painter().text(Pos2::new(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.5), pal.ink);
                        ui.painter().text(Pos2::new(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, pretty_key(k, lang), FontId::proportional(12.5), pal.muted);
                    }
                }
            });
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::oslook::default_button(ui, true, t(K::CloseBtn)).clicked() {
                    close = true;
                }
            });
        });
        if close || modal.should_close() {
            self.shortcuts_open = false;
        }
    }
}

/// The search field's id (⌘F puts the keyboard there).
pub const SEARCH_ID: &str = "yafont-search";

#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use muda::{accelerator::Accelerator, CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
    use std::sync::Mutex;

    /// The ids of the items chosen since the last frame.
    pub static QUEUE: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// One item of the menu, to change its name, tick or dimming in place.
    enum Handle {
        Item(MenuItem),
        Check(CheckMenuItem),
        Sub(Submenu),
    }

    pub struct NativeMenu {
        menu: Menu,
        handles: Vec<Handle>,
        actions: Vec<Action>,
        shape: String,
        state: String,
    }

    /// A key the menu shows: ⌘, ⌃ or ⌥ with a key (the arrows and ⇧⇥ stay with the window, where
    /// they move through text and fields).
    fn accelerator(key: Option<&'static str>) -> Option<Accelerator> {
        let k = key.filter(|k| (k.contains("Cmd") || k.contains("Ctrl") || k.contains("Alt")) && !k.contains("Tab") && !k.contains("Arrow"))?;
        k.replace("Cmd", "CmdOrCtrl").replace("Comma", ",").parse().ok()
    }

    /// What decides the menu's make-up (items, kinds and keys), and what only changes their names,
    /// ticks and dimming.
    fn signatures(model: &[(String, Vec<MItem>)]) -> (String, String) {
        fn rec(items: &[MItem], shape: &mut String, state: &mut String) {
            for it in items {
                match it {
                    MItem::Act { label, key, checked, enabled, .. } => {
                        shape.push(if checked.is_some() { 'c' } else { 'i' });
                        shape.push_str(key.unwrap_or(""));
                        shape.push(';');
                        state.push_str(label);
                        state.push(match checked {
                            Some(true) => '1',
                            Some(false) => '0',
                            None => '-',
                        });
                        state.push(if *enabled { 'e' } else { 'd' });
                    }
                    MItem::Sep => shape.push('|'),
                    MItem::Sub { label, items } => {
                        shape.push('{');
                        state.push_str(label);
                        state.push('{');
                        rec(items, shape, state);
                        shape.push('}');
                        state.push('}');
                    }
                }
            }
        }
        let (mut shape, mut state) = (String::new(), String::new());
        for (title, items) in model {
            shape.push('[');
            state.push_str(title);
            rec(items, &mut shape, &mut state);
        }
        (shape, state)
    }

    impl NativeMenu {
        pub fn install(ctx: &egui::Context) -> NativeMenu {
            let ctx2 = ctx.clone();
            muda::MenuEvent::set_event_handler(Some(move |e: muda::MenuEvent| {
                if let Ok(mut q) = QUEUE.lock() {
                    q.push(e.id.0.clone());
                }
                ctx2.request_repaint();
            }));
            NativeMenu { menu: Menu::new(), handles: vec![], actions: vec![], shape: String::new(), state: String::new() }
        }

        pub fn lookup(&self, id: &str) -> Option<Action> {
            let i: usize = id.strip_prefix("yf")?.parse().ok()?;
            self.actions.get(i).cloned()
        }

        /// Keeps the menu in step with the model.
        pub fn sync(&mut self, model: &[(String, Vec<MItem>)], lang: usize) {
            let (shape, state) = signatures(model);
            let shape = format!("{lang}:{shape}");
            if shape != self.shape {
                self.rebuild(model, lang);
                self.shape = shape;
                self.state = state;
            } else if state != self.state {
                self.update(model);
                self.state = state;
            }
        }

        fn add(&mut self, parent: &Submenu, items: &[MItem]) {
            for it in items {
                match it {
                    MItem::Sep => {
                        let _ = parent.append(&PredefinedMenuItem::separator());
                    }
                    MItem::Sub { label, items } => {
                        let s = Submenu::new(label, true);
                        self.handles.push(Handle::Sub(s.clone()));
                        self.add(&s, items);
                        let _ = parent.append(&s);
                    }
                    MItem::Act { label, act, key, checked, enabled } => {
                        let id = format!("yf{}", self.actions.len());
                        self.actions.push(act.clone());
                        match checked {
                            Some(on) => {
                                let item = CheckMenuItem::with_id(id, label, *enabled, *on, accelerator(*key));
                                let _ = parent.append(&item);
                                self.handles.push(Handle::Check(item));
                            }
                            None => {
                                let item = MenuItem::with_id(id, label, *enabled, accelerator(*key));
                                let _ = parent.append(&item);
                                self.handles.push(Handle::Item(item));
                            }
                        }
                    }
                }
            }
        }

        /// The same make-up: names, ticks, dimming and what each item does are brought up to date.
        fn update(&mut self, model: &[(String, Vec<MItem>)]) {
            fn rec(items: &[MItem], handles: &mut std::slice::Iter<Handle>, actions: &mut Vec<Action>) {
                for it in items {
                    match it {
                        MItem::Sep => {}
                        MItem::Sub { label, items } => {
                            if let Some(Handle::Sub(s)) = handles.next() {
                                if s.text() != *label {
                                    s.set_text(label);
                                }
                            }
                            rec(items, handles, actions);
                        }
                        MItem::Act { label, act, checked, enabled, .. } => {
                            actions.push(act.clone());
                            match handles.next() {
                                Some(Handle::Check(c)) => {
                                    if c.text() != *label {
                                        c.set_text(label);
                                    }
                                    c.set_enabled(*enabled);
                                    c.set_checked(checked.unwrap_or(false));
                                }
                                Some(Handle::Item(m)) => {
                                    if m.text() != *label {
                                        m.set_text(label);
                                    }
                                    m.set_enabled(*enabled);
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            let mut actions = Vec::new();
            let mut it = self.handles.iter();
            // The application menu's own items come first.
            let app_items = app_menu_items(0);
            rec(&app_items, &mut it, &mut actions);
            for (_, items) in model {
                if let Some(Handle::Sub(_)) = it.next() {}
                rec(items, &mut it, &mut actions);
            }
            self.actions = actions;
        }

        fn rebuild(&mut self, model: &[(String, Vec<MItem>)], lang: usize) {
            let t = |k: K| i18n::tr(lang, k);
            self.actions.clear();
            self.handles.clear();
            let menu = Menu::new();
            let app_menu = Submenu::new(crate::brand::NAME, true);
            let items = app_menu_items(lang);
            self.add(&app_menu, &items[..3]);
            let _ = app_menu.append(&PredefinedMenuItem::services(Some(t(K::Services))));
            let _ = app_menu.append(&PredefinedMenuItem::separator());
            let _ = app_menu.append(&PredefinedMenuItem::hide(Some(t(K::HideApp))));
            let _ = app_menu.append(&PredefinedMenuItem::hide_others(Some(t(K::HideOthers))));
            let _ = app_menu.append(&PredefinedMenuItem::show_all(Some(t(K::ShowAll))));
            let _ = app_menu.append(&PredefinedMenuItem::separator());
            self.add(&app_menu, &items[3..]);
            let _ = menu.append(&app_menu);
            let window_title = t(K::MenuWindow);
            let help_title = t(K::MenuHelp);
            for (title, items) in model {
                let s = Submenu::new(title, true);
                self.handles.push(Handle::Sub(s.clone()));
                self.add(&s, items);
                if title == window_title {
                    let _ = s.append(&PredefinedMenuItem::separator());
                    let _ = s.append(&PredefinedMenuItem::bring_all_to_front(Some(t(K::BringAllFront))));
                }
                let _ = menu.append(&s);
                if title == window_title {
                    s.set_as_windows_menu_for_nsapp();
                }
                if title == help_title {
                    s.set_as_help_menu_for_nsapp();
                }
            }
            menu.init_for_nsapp();
            self.menu = menu;
            // YAFONT_TEST_NATIVE_MENU (test runs): the menu bar as the system now holds it.
            if std::env::var_os("YAFONT_TEST_NATIVE_MENU").is_some() {
                eprintln!("{}", read_back());
            }
        }
    }

    /// Each menu of the application's menu bar with its number of items and its items' keys, read
    /// back from AppKit (a developer check that the Mac's own menu bar is the one YA! Font made).
    fn read_back() -> String {
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        let text = |s: *mut AnyObject| -> String {
            if s.is_null() {
                return String::new();
            }
            let c: *const std::os::raw::c_char = unsafe { msg_send![s, UTF8String] };
            if c.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(c) }.to_string_lossy().to_string() }
        };
        let mut out = String::from("native menu bar:");
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let main: *mut AnyObject = msg_send![app, mainMenu];
            if main.is_null() {
                return "native menu bar: none".into();
            }
            let n: isize = msg_send![main, numberOfItems];
            for i in 0..n {
                let item: *mut AnyObject = msg_send![main, itemAtIndex: i];
                let sub: *mut AnyObject = msg_send![item, submenu];
                if sub.is_null() {
                    continue;
                }
                let title = text(msg_send![sub, title]);
                let m: isize = msg_send![sub, numberOfItems];
                let mut keys = 0;
                for j in 0..m {
                    let it: *mut AnyObject = msg_send![sub, itemAtIndex: j];
                    if !text(msg_send![it, keyEquivalent]).is_empty() {
                        keys += 1;
                    }
                }
                out.push_str(&format!(" {title} ({m} items, {keys} keys);"));
            }
        }
        out
    }

    /// The application menu's own commands: About, Settings, and (after the system's Services,
    /// Hide and Show All) Quit. Separators split them where the system's items go.
    fn app_menu_items(lang: usize) -> Vec<MItem> {
        let t = |k: K| i18n::tr(lang, k);
        vec![
            a(t(K::AboutApp), Action::About, None),
            MItem::Sep,
            a(t(K::SettingsDots), Action::Settings, Some("Cmd+Comma")),
            MItem::Sep,
            a(t(K::QuitApp), Action::Quit, Some("Cmd+Q")),
        ]
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn keys_read_and_print() {
        let sc = super::parse_shortcut("Shift+Cmd+E").unwrap();
        assert!(sc.modifiers.shift && sc.modifiers.command);
        for k in ["Cmd+Comma", "Cmd+=", "Cmd+-", "Cmd+0", "Alt+Cmd+1", "Ctrl+Cmd+S", "Cmd+Enter", "ArrowLeft", "Shift+Tab", "F11"] {
            assert!(super::parse_shortcut(k).is_some(), "{k}");
        }
        if cfg!(target_os = "macos") {
            assert_eq!(super::pretty_key("Shift+Cmd+E", 1), "⇧⌘E");
            assert_eq!(super::pretty_key("Ctrl+Cmd+F", 1), "⌃⌘F");
        } else {
            assert_eq!(super::pretty_key("Shift+Cmd+E", 1), "Ctrl+Mayús+E");
        }
    }

    /// No two commands of the menu bar answer the same keys.
    #[test]
    fn no_key_is_used_twice() {
        let keys = [
            "Cmd+N", "Shift+Cmd+N", "Shift+Cmd+I", "Alt+Cmd+G", "Cmd+R", "Cmd+P", "Cmd+W", "Cmd+Comma", "Cmd+Q", "Cmd+F", "Shift+Cmd+C", "Cmd+1", "Cmd+2", "Cmd+3", "Alt+Cmd+1",
            "Alt+Cmd+2", "Alt+Cmd+3", "Alt+Cmd+4", "Alt+Cmd+5", "Cmd+=", "Cmd+-", "Cmd+0", "Ctrl+Cmd+S", "Ctrl+Cmd+I", "Shift+Tab", super::FULL_SCREEN_KEY, "Shift+Cmd+A", "Shift+Cmd+F",
            "Cmd+E", "Shift+Cmd+E", "Alt+Cmd+E", "Cmd+D", "Shift+Cmd+R", "ArrowLeft", "ArrowRight", "Cmd+Enter", "Cmd+M",
        ];
        let mut seen = std::collections::HashSet::new();
        for k in keys {
            // As the keyboard sends them on this system (⌘ is Ctrl off the Mac).
            let sys = if cfg!(target_os = "macos") { k.to_string() } else { k.replace("Ctrl+Cmd", "Cmd") };
            assert!(seen.insert(sys.clone()), "{sys} is used twice");
        }
    }
}
