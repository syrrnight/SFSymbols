use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use night_icons::{
    Catalog, Direction, Effect, Glyph, LayerMode, Mode, Motion, Scale, Style, Weight, CATEGORIES,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    favorites: HashSet<String>,
    dark: bool,
    tile: f32,
    macos_controls: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            favorites: HashSet::new(),
            dark: false,
            tile: 112.,
            macos_controls: false,
        }
    }
}
#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Library,
    Showcase,
    Settings,
}
struct App {
    catalog: Catalog,
    prefs: Prefs,
    page: Page,
    category: usize,
    only_favorites: bool,
    query: String,
    results: Vec<usize>,
    selected: usize,
    target: usize,
    target_query: String,
    style: Style,
    motion: Motion,
    progress: f32,
    playing: bool,
    repeat: bool,
    last: Instant,
    cache: HashMap<(usize, Style), TextureHandle>,
    glyphs: HashMap<(usize, Weight, Scale), Glyph>,
    live: Vec<TextureHandle>,
    notice: String,
    custom_titlebar_active: bool,
}
fn rgb(a: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(a[0], a[1], a[2], a[3])
}
fn texture(ctx: &egui::Context, name: &str, pixels: &[u8], size: usize) -> TextureHandle {
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_premultiplied([size, size], pixels),
        TextureOptions::LINEAR,
    )
}
fn preview(p: &egui::Painter, rect: Rect, t: &TextureHandle) {
    p.image(
        t.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
        Color32::WHITE,
    );
}
fn rest() -> Motion {
    Motion {
        effect: Effect::None,
        ..Motion::default()
    }
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let prefs: Prefs = cc
            .storage
            .and_then(|s| eframe::get_value(s, "night-prefs-v2"))
            .unwrap_or_default();
        let catalog = Catalog::new();
        let find = |name: &str| {
            catalog
                .icons
                .iter()
                .position(|i| i.name == name)
                .unwrap_or(0)
        };
        let selected = find("bell.badge.fill");
        let target = find("bell.slash.fill");
        let mut a = Self {
            catalog,
            prefs,
            page: Page::Library,
            category: 0,
            only_favorites: false,
            query: String::new(),
            results: vec![],
            selected,
            target,
            target_query: "bell.slash.fill".into(),
            style: Style::default(),
            motion: Motion::default(),
            progress: 0.,
            playing: false,
            repeat: true,
            last: Instant::now(),
            cache: HashMap::new(),
            glyphs: HashMap::new(),
            live: vec![],
            notice: String::new(),
            custom_titlebar_active: false,
        };
        a.theme(&cc.egui_ctx);
        a.refresh();
        a
    }
    fn theme(&mut self, ctx: &egui::Context) {
        let dark = self.prefs.dark;
        let mut s = (*ctx.style()).clone();
        s.spacing.item_spacing = Vec2::new(10., 10.);
        s.spacing.button_padding = Vec2::new(12., 8.);
        s.visuals = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let v = &mut s.visuals;
        v.panel_fill = if dark {
            Color32::from_rgb(26, 26, 29)
        } else {
            Color32::from_rgb(250, 250, 252)
        };
        v.window_fill = if dark {
            Color32::from_rgb(35, 35, 39)
        } else {
            Color32::WHITE
        };
        v.extreme_bg_color = if dark {
            Color32::from_rgb(22, 22, 25)
        } else {
            Color32::from_rgb(242, 242, 247)
        };
        v.widgets.inactive.bg_fill = if dark {
            Color32::from_rgb(39, 39, 43)
        } else {
            Color32::from_rgb(239, 239, 244)
        };
        v.widgets.hovered.bg_fill = if dark {
            Color32::from_rgb(53, 53, 59)
        } else {
            Color32::from_rgb(225, 225, 233)
        };
        v.selection.bg_fill = if dark {
            Color32::from_rgb(27, 76, 134)
        } else {
            Color32::from_rgb(193, 222, 255)
        };
        v.selection.stroke = Stroke::new(1_f32, Color32::from_rgb(10, 132, 255));
        v.widgets.noninteractive.bg_stroke = Stroke::new(
            1_f32,
            if dark {
                Color32::from_rgb(52, 52, 57)
            } else {
                Color32::from_rgb(221, 221, 226)
            },
        );
        v.window_corner_radius = egui::CornerRadius::same(12);
        v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(8);
        v.widgets.inactive.corner_radius = egui::CornerRadius::same(8);
        v.widgets.hovered.corner_radius = egui::CornerRadius::same(8);
        v.widgets.active.corner_radius = egui::CornerRadius::same(8);
        v.widgets.open.corner_radius = egui::CornerRadius::same(8);
        self.style.tint = if dark {
            [242, 242, 247, 255]
        } else {
            [35, 35, 40, 255]
        };
        ctx.set_style(s);
        self.cache.clear();
    }
    fn refresh(&mut self) {
        self.results = self.catalog.search(&self.query, self.category);
        if self.only_favorites {
            self.results
                .retain(|&i| self.prefs.favorites.contains(self.catalog.icons[i].name));
        }
    }
    fn get_glyph(&mut self, id: usize) -> Option<&Glyph> {
        let k = (id, self.style.weight, self.style.scale);
        if !self.glyphs.contains_key(&k) {
            if self.glyphs.len() >= 256 {
                self.glyphs.clear();
            }
            let g = self
                .catalog
                .glyph(self.catalog.icons.get(id)?, self.style)?;
            self.glyphs.insert(k, g);
        }
        self.glyphs.get(&k)
    }
    fn thumb(&mut self, ctx: &egui::Context, id: usize) -> Option<TextureHandle> {
        let key = (id, self.style);
        if let Some(t) = self.cache.get(&key) {
            return Some(t.clone());
        }
        if self.cache.len() >= 512 {
            self.cache.clear();
        }
        let s = self.style;
        let px = self.get_glyph(id)?.render(112, s, rest(), 0.)?;
        let t = texture(ctx, "symbol-thumb", &px, 112);
        self.cache.insert(key, t.clone());
        Some(t)
    }
    fn frame(&mut self, ui: &egui::Ui, r: Rect, id: usize, m: Motion, p: f32) {
        let style = self.style;
        let size = (r.width() * ui.ctx().pixels_per_point())
            .round()
            .clamp(64., 300.) as u32;
        let target = self.target;
        let px = if matches!(m.effect, Effect::Replace | Effect::MagicReplace) {
            let Some(g) = self.get_glyph(id).cloned() else {
                return;
            };
            let Some(t) = self.get_glyph(target) else {
                return;
            };
            g.replace(t, size, style, m, p, m.effect == Effect::MagicReplace)
        } else {
            self.get_glyph(id).and_then(|g| g.render(size, style, m, p))
        };
        let Some(px) = px else {
            return;
        };
        let t = texture(ui.ctx(), "motion-frame", &px, size as usize);
        preview(ui.painter(), r, &t);
        self.live.push(t);
    }
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(5.);
        ui.horizontal(|ui| {
            if self.prefs.macos_controls {
                Self::window_button(
                    ui,
                    "Close",
                    Color32::from_rgb(255, 95, 87),
                    "×",
                    egui::ViewportCommand::Close,
                );
                Self::window_button(
                    ui,
                    "Minimize",
                    Color32::from_rgb(254, 188, 46),
                    "−",
                    egui::ViewportCommand::Minimized(true),
                );
                let maximized = ui
                    .ctx()
                    .input(|input| input.viewport().maximized.unwrap_or(false));
                Self::window_button(
                    ui,
                    "Zoom",
                    Color32::from_rgb(40, 200, 64),
                    if maximized { "−" } else { "+" },
                    egui::ViewportCommand::Maximized(!maximized),
                );
                ui.add_space(5.);
            }
            let title = ui.add(
                egui::Label::new(RichText::new("SFSymbols").size(21.).strong())
                    .sense(Sense::click_and_drag()),
            );
            if title.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            ui.separator();
            ui.selectable_value(&mut self.page, Page::Library, "Library");
            ui.selectable_value(&mut self.page, Page::Showcase, "Animation Studio");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.selectable_value(&mut self.page, Page::Settings, "Settings");
                ui.weak(format!("{} symbols", self.catalog.icons.len()));
            });
        });
        ui.add_space(5.);
    }
    fn window_button(
        ui: &mut egui::Ui,
        label: &str,
        color: Color32,
        symbol: &str,
        command: egui::ViewportCommand,
    ) {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(14.), Sense::click());
        ui.painter().circle_filled(rect.center(), 6.5, color);
        if response.hovered() {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                symbol,
                FontId::proportional(10.),
                Color32::from_rgb(80, 45, 40),
            );
        }
        if response.clicked() {
            ui.ctx().send_viewport_cmd(command);
        }
        response.on_hover_text(label);
    }
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.);
        ui.label(
            RichText::new("LIBRARY")
                .small()
                .strong()
                .color(Color32::GRAY),
        );
        if ui
            .selectable_label(!self.only_favorites && self.category == 0, "All Symbols")
            .clicked()
        {
            self.category = 0;
            self.only_favorites = false;
            self.page = Page::Library;
            self.refresh();
        }
        if ui
            .selectable_label(
                self.only_favorites,
                format!("Favorites  ·  {}", self.prefs.favorites.len()),
            )
            .clicked()
        {
            self.category = 0;
            self.only_favorites = true;
            self.page = Page::Library;
            self.refresh();
        }
        ui.add_space(12.);
        ui.label(
            RichText::new("CATEGORIES")
                .small()
                .strong()
                .color(Color32::GRAY),
        );
        for (i, n) in CATEGORIES.lines().enumerate().skip(1) {
            if ui
                .selectable_label(!self.only_favorites && self.category == i, n)
                .clicked()
            {
                self.category = i;
                self.only_favorites = false;
                self.page = Page::Library;
                self.refresh();
            }
        }
    }
    fn style_controls(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Rendering").strong());
        egui::ComboBox::from_id_salt("render-mode")
            .selected_text(format!("{:?}", self.style.mode))
            .show_ui(ui, |ui| {
                for m in Mode::ALL {
                    ui.selectable_value(&mut self.style.mode, m, format!("{m:?}"));
                }
            });
        egui::ComboBox::from_id_salt("weight")
            .selected_text(format!("{:?}", self.style.weight))
            .show_ui(ui, |ui| {
                for w in Weight::ALL {
                    ui.selectable_value(&mut self.style.weight, w, format!("{w:?}"));
                }
            });
        ui.horizontal(|ui| {
            for s in Scale::ALL {
                ui.selectable_value(&mut self.style.scale, s, format!("{s:?}"));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Tint");
            let mut c = rgb(self.style.tint);
            if ui.color_edit_button_srgba(&mut c).changed() {
                self.style.tint = c.to_srgba_unmultiplied();
            }
            ui.label("Palette");
            let mut c = rgb(self.style.accent);
            if ui.color_edit_button_srgba(&mut c).changed() {
                self.style.accent = c.to_srgba_unmultiplied();
            }
            let mut c = rgb(self.style.tertiary);
            if ui.color_edit_button_srgba(&mut c).changed() {
                self.style.tertiary = c.to_srgba_unmultiplied();
            }
        });
    }
    fn motion_controls(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("motion-effect")
            .selected_text(self.motion.effect.label())
            .show_ui(ui, |ui| {
                for e in Effect::ALL {
                    ui.selectable_value(&mut self.motion.effect, e, e.label());
                }
            });
        ui.horizontal_wrapped(|ui| {
            for (l, n) in [
                (LayerMode::Whole, "Whole"),
                (LayerMode::Together, "By layer"),
                (LayerMode::Sequential, "Sequential"),
            ] {
                ui.selectable_value(&mut self.motion.layers, l, n);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (d, n) in [
                (Direction::Up, "Up"),
                (Direction::Down, "Down"),
                (Direction::Left, "Left"),
                (Direction::Right, "Right"),
            ] {
                ui.selectable_value(&mut self.motion.direction, d, n);
            }
        });
        ui.add(egui::Slider::new(&mut self.motion.speed, 0.1..=3.).text("Speed"));
        ui.add(egui::Slider::new(&mut self.motion.intensity, 0.1..=2.).text("Intensity"));
        ui.add(egui::Slider::new(&mut self.motion.delay, 0.0..=0.75).text("Layer delay"));
        ui.checkbox(&mut self.motion.spring, "Spring physics");
        ui.checkbox(&mut self.motion.reverse_order, "Reverse layer order");
        ui.checkbox(&mut self.repeat, "Loop playback");
        if matches!(self.motion.effect, Effect::Replace | Effect::MagicReplace) {
            ui.label("Replacement symbol");
            if ui.text_edit_singleline(&mut self.target_query).changed() {
                if let Some(i) = self
                    .catalog
                    .icons
                    .iter()
                    .position(|i| i.name == self.target_query)
                {
                    self.target = i;
                }
            }
            ui.weak(format!("Target: {}", self.catalog.icons[self.target].name));
        }
        if ui.button("Copy Rust animation code").clicked() {
            ui.ctx().copy_text(
                self.motion
                    .rust_snippet(self.catalog.icons[self.selected].name),
            );
            self.notice = "Animation configuration copied".into();
        }
    }
    fn playback_controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.playing { "Pause" } else { "Play" })
                .clicked()
            {
                if !self.playing && self.progress >= 1. {
                    self.progress = 0.;
                }
                self.playing = !self.playing;
                self.last = Instant::now();
                ui.ctx().request_repaint();
            }
            if ui.button("Replay").clicked() {
                self.progress = 0.;
                self.playing = true;
                self.last = Instant::now();
                ui.ctx().request_repaint();
            }
            if ui.button("Reset").clicked() {
                self.playing = false;
                self.progress = 0.;
                ui.ctx().request_repaint();
            }
            ui.checkbox(&mut self.repeat, "Loop");
        });
        if ui
            .add(
                egui::Slider::new(&mut self.progress, 0.0..=1.0)
                    .text("Timeline")
                    .fixed_decimals(2),
            )
            .changed()
        {
            self.playing = false;
        }
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(28.);
            ui.heading("Settings");
            ui.label(RichText::new("SFSymbols").size(17.).strong());
            ui.add_space(14.);

            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Appearance").strong());
                ui.add_space(4.);
                let mut appearance_changed = false;
                ui.horizontal(|ui| {
                    appearance_changed |= ui
                        .selectable_value(&mut self.prefs.dark, false, "Light")
                        .changed();
                    appearance_changed |= ui
                        .selectable_value(&mut self.prefs.dark, true, "Dark")
                        .changed();
                });
                if appearance_changed {
                    self.theme(ui.ctx());
                }
                ui.weak("Choose the look used across the symbol library.");
            });

            ui.add_space(10.);
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Window").strong());
                ui.add_space(4.);
                let changed = ui.checkbox(
                    &mut self.prefs.macos_controls,
                    "Use macOS-style window controls",
                );
                ui.weak("Meld the close, minimize, and zoom buttons into the title bar.");
                if changed.changed() {
                    ui.ctx().request_repaint();
                }
            });

            ui.add_space(10.);
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Local MCP connection").strong());
                ui.weak("Runs on this device over stdio. It opens no network port.");
                let executable = std::env::current_exe()
                    .unwrap_or_default()
                    .display()
                    .to_string();
                let mut config = serde_json::to_string_pretty(&serde_json::json!({
                    "mcpServers": {
                        "sfsymbols": {
                            "command": executable,
                            "args": ["--mcp"]
                        }
                    }
                }))
                .unwrap_or_default();
                ui.add_space(6.);
                ui.add(
                    egui::TextEdit::multiline(&mut config)
                        .desired_rows(6)
                        .code_editor()
                        .interactive(false),
                );
                if ui.button("Copy MCP configuration").clicked() {
                    ui.ctx().copy_text(config);
                    self.notice = "Local MCP configuration copied".into();
                }
            });

            ui.add_space(10.);
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("About").strong());
                ui.label(RichText::new("SFSymbols").size(18.).strong());
                ui.weak("By night edition");
                ui.weak("A local browser for SF Symbols and their animation data.");
            });
        });
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.);
        ui.heading("Inspector");
        let i = &self.catalog.icons[self.selected];
        let name = i.name;
        let category = i.category();
        let since = i.since;
        let restricted = i.restricted();
        ui.label(RichText::new(name).size(17.).strong());
        ui.weak(format!("{category}  ·  {since}"));
        if self.page == Page::Library {
            let side = ui.available_width().min(260.);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            ui.painter()
                .rect_filled(r, 14., ui.visuals().extreme_bg_color);
            self.frame(
                ui,
                r,
                self.selected,
                if self.playing || self.progress > 0. {
                    self.motion
                } else {
                    rest()
                },
                self.progress,
            );
        }
        let favorite = self.prefs.favorites.contains(name);
        if ui
            .button(if favorite {
                "Remove from favorites"
            } else {
                "Add to favorites"
            })
            .clicked()
        {
            if favorite {
                self.prefs.favorites.remove(name);
            } else {
                self.prefs.favorites.insert(name.into());
            }
            self.refresh();
        }
        if let Some(g) = self.get_glyph(self.selected) {
            ui.weak(format!(
                "{} layers  ·  {} animation groups{}",
                g.layers.len(),
                g.groups,
                if g.exact {
                    "  ·  annotated"
                } else {
                    "  ·  merged"
                }
            ));
        }
        if restricted {
            ui.colored_label(
                Color32::from_rgb(255, 159, 10),
                "Restricted Apple symbol; inspect usage terms.",
            );
        }
        if self.page == Page::Library {
            ui.add_space(4.);
            self.playback_controls(ui);
            ui.separator();
            egui::CollapsingHeader::new("Appearance").show(ui, |ui| {
                self.style_controls(ui);
            });
            egui::CollapsingHeader::new("Animation settings").show(ui, |ui| {
                self.motion_controls(ui);
            });
            ui.separator();
        }
        if ui.button("Copy symbol name").clicked() {
            ui.ctx().copy_text(name.into());
        }
        if ui
            .add_enabled(!restricted, egui::Button::new("Copy SVG"))
            .clicked()
        {
            let style = self.style;
            if let Some(g) = self.get_glyph(self.selected) {
                ui.ctx().copy_text(g.svg(style, 128));
                self.notice = "SVG copied".into();
            }
        }
        let variants = self.catalog.variants(name);
        if !variants.is_empty() {
            ui.separator();
            ui.label("Variants");
            for n in variants {
                if ui.link(n).clicked() {
                    if let Some(i) = self.catalog.icons.iter().position(|x| x.name == n) {
                        self.selected = i;
                        self.progress = 0.;
                    }
                }
            }
        }
    }
    fn library(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.);
        ui.heading(if self.only_favorites {
            "Favorites"
        } else {
            CATEGORIES
                .lines()
                .nth(self.category)
                .unwrap_or("All Symbols")
        });
        ui.weak(format!("{} matches", self.results.len()));
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Search symbols by name or keyword")
                        .desired_width((ui.available_width() - 84.).max(100.)),
                )
                .changed()
            {
                self.refresh();
            }
            if ui.button("Clear").clicked() {
                self.query.clear();
                self.refresh();
            }
        });
        ui.add(egui::Slider::new(&mut self.prefs.tile, 88.0..=168.0).text("Grid size"));
        ui.separator();
        let width = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        let columns = ((width + gap) / (self.prefs.tile + gap)).floor().max(1.) as usize;
        let w = ((width - gap * (columns - 1) as f32) / columns as f32).max(60.);
        let h = self.prefs.tile;
        let results = self.results.clone();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, h, results.len().div_ceil(columns), |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        for &id in results.iter().skip(row * columns).take(columns) {
                            let (r, response) =
                                ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                            let selected = id == self.selected;
                            let color = if selected {
                                ui.visuals().selection.bg_fill
                            } else if response.hovered() {
                                ui.visuals().widgets.hovered.bg_fill
                            } else {
                                ui.visuals().widgets.inactive.bg_fill
                            };
                            ui.painter().rect_filled(r, 10., color);
                            let name = self.catalog.icons[id].name;
                            if let Some(t) = self.thumb(ui.ctx(), id) {
                                let side = (h - 28.).min(w - 12.);
                                preview(
                                    ui.painter(),
                                    Rect::from_center_size(
                                        Pos2::new(r.center().x, r.top() + side / 2. + 4.),
                                        Vec2::splat(side),
                                    ),
                                    &t,
                                );
                                self.live.push(t);
                            }
                            let cap = ((w - 14.) / 5.6).max(3.) as usize;
                            let label = if name.len() > cap {
                                format!("{}…", name.chars().take(cap - 1).collect::<String>())
                            } else {
                                name.to_string()
                            };
                            ui.painter().text(
                                Pos2::new(r.center().x, r.bottom() - 13.),
                                Align2::CENTER_CENTER,
                                label,
                                FontId::proportional(11.5),
                                ui.visuals().text_color(),
                            );
                            if self.prefs.favorites.contains(name) {
                                ui.painter().text(
                                    r.right_top() + Vec2::new(-7., 5.),
                                    Align2::RIGHT_TOP,
                                    "★",
                                    FontId::proportional(12.),
                                    Color32::from_rgb(255, 159, 10),
                                );
                            }
                            let response = response.on_hover_text(name);
                            if response.clicked() {
                                self.selected = id;
                                self.progress = 0.;
                                self.playing = false;
                            }
                            if response.double_clicked() {
                                self.page = Page::Showcase;
                                self.playing = true;
                                self.last = Instant::now();
                            }
                            response.context_menu(|ui| {
                                if ui.button("Copy name").clicked() {
                                    ui.ctx().copy_text(name.into());
                                    ui.close_menu();
                                }
                                if ui.button("Animation Studio").clicked() {
                                    self.selected = id;
                                    self.page = Page::Showcase;
                                    self.playing = true;
                                    ui.close_menu();
                                }
                            });
                        }
                    });
                }
            });
    }
    fn studio(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.);
        ui.horizontal(|ui| {
            let side = 132.;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            ui.painter()
                .rect_filled(rect, 20., ui.visuals().extreme_bg_color);
            let motion = if self.playing || self.progress > 0. {
                self.motion
            } else {
                rest()
            };
            self.frame(ui, rect, self.selected, motion, self.progress);
            ui.vertical(|ui| {
                ui.heading("Animation Studio");
                ui.label(
                    RichText::new(self.catalog.icons[self.selected].name)
                        .size(19.)
                        .strong(),
                );
                ui.weak(self.motion.effect.label());
                self.playback_controls(ui);
                if ui.button("Browse symbols").clicked() {
                    self.page = Page::Library;
                }
            });
        });
        ui.separator();
        ui.label(RichText::new("Effects").strong());
        ui.weak("Choose an effect to preview it on this symbol.");
        ui.horizontal_wrapped(|ui| {
            for effect in Effect::ALL
                .into_iter()
                .filter(|effect| *effect != Effect::None)
            {
                if ui
                    .selectable_label(self.motion.effect == effect, effect.label())
                    .clicked()
                {
                    self.motion.effect = effect;
                    self.progress = 0.;
                    self.playing = true;
                    self.last = Instant::now();
                    ui.ctx().request_repaint();
                }
            }
        });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.live.clear();
        if self.custom_titlebar_active != self.prefs.macos_controls {
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(
                !self.prefs.macos_controls,
            ));
            self.custom_titlebar_active = self.prefs.macos_controls;
        }
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        if self.playing {
            let count = self.get_glyph(self.selected).map(|g| g.groups).unwrap_or(1);
            self.progress += dt / self.motion.duration(count);
            if self.progress >= 1. {
                if self.repeat {
                    self.progress = self.progress.fract();
                } else {
                    self.progress = 1.;
                    self.playing = false;
                }
            }
        }
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| self.toolbar(ui));
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.weak("Local outline catalog • independent viewer");
                ui.separator();
                ui.weak(&self.notice);
            });
        });
        if self.page != Page::Settings {
            egui::SidePanel::left("sidebar")
                .default_width(176.)
                .min_width(140.)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.sidebar(ui));
                });
            egui::SidePanel::right("inspector")
                .default_width(290.)
                .min_width(250.)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
                });
        }
        egui::CentralPanel::default().show(ctx, |ui| match self.page {
            Page::Library => self.library(ui),
            Page::Showcase => self.studio(ui),
            Page::Settings => self.settings(ui),
        });
        if self.playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
    fn save(&mut self, s: &mut dyn eframe::Storage) {
        eframe::set_value(s, "night-prefs-v2", &self.prefs);
    }
}
pub fn run() -> eframe::Result<()> {
    eframe::run_native(
        "SFSymbols",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1360., 850.])
                .with_min_inner_size([900., 580.])
                // Keep the old storage identity so favorites survive the rename.
                .with_app_id("sficons-by-night"),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
