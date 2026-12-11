use crate::theme;
use crate::{BUILD_NUMBER, RELEASE_CHANNEL};
use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use night_icons::{
    categories, Catalog, Direction, Effect, Glyph, LayerMode, Mode, Motion, Scale, Style, Weight,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};
const SEARCH_ID: &str = "symbol-search";
const BLOOD_RED: Color32 = Color32::from_rgb(193, 18, 31);
const ICE_ACCENT: Color32 = Color32::from_rgb(135, 220, 245);
#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
enum Accent {
    Ice,
    BloodRed,
}
impl Default for Accent {
    fn default() -> Self {
        Self::Ice
    }
}
impl Accent {
    fn color(self) -> Color32 {
        match self {
            Self::Ice => ICE_ACCENT,
            Self::BloodRed => BLOOD_RED,
        }
    }
    fn on_color(self) -> Color32 {
        match self {
            Self::Ice => Color32::from_rgb(12, 29, 36),
            Self::BloodRed => Color32::WHITE,
        }
    }
    fn hyperlink(self) -> Color32 {
        match self {
            Self::Ice => Color32::from_rgb(150, 231, 255),
            Self::BloodRed => Color32::from_rgb(255, 91, 97),
        }
    }
    fn selection_fill(self) -> Color32 {
        match self {
            Self::Ice => Color32::from_rgb(24, 54, 65),
            Self::BloodRed => Color32::from_rgb(57, 20, 25),
        }
    }
    fn hovered_fill(self) -> Color32 {
        match self {
            Self::Ice => Color32::from_rgb(34, 45, 51),
            Self::BloodRed => Color32::from_rgb(47, 39, 42),
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    favorites: HashSet<String>,
    tile: f32,
    macos_window_controls: bool,
    accent: Accent,
    reduce_motion: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            favorites: HashSet::new(),
            tile: 112.,
            macos_window_controls: cfg!(target_os = "macos"),
            accent: Accent::default(),
            reduce_motion: false,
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
    icon_indices: HashMap<&'static str, usize>,
    logo: TextureHandle,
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
    notice_shown: String,
    notice_since: Instant,
    ui_icons: HashMap<usize, TextureHandle>,
    variants: Option<(usize, Vec<&'static str>)>,
    focus_search: bool,
    reveal_selected: bool,
    grid_columns: usize,
    grid_offset: f32,
    grid_height: f32,
    #[cfg(target_os = "windows")]
    native_window_styled: bool,
}
fn rgb(a: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(a[0], a[1], a[2], a[3])
}
fn switch(ui: &mut egui::Ui, value: &mut bool, label: &str, accent: Accent) -> egui::Response {
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.), Sense::click());
    if response.clicked()
        || (response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Space)))
    {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, label)
    });

    let t = ui.ctx().animate_bool(response.id, *value);
    let track = Rect::from_center_size(
        Pos2::new(rect.right() - 24., rect.center().y),
        Vec2::new(46., 27.),
    );
    let active_track = if response.hovered() {
        accent.color().gamma_multiply(1.08)
    } else {
        accent.color()
    };
    let track_color = Color32::from_rgb(66, 67, 72).lerp_to_gamma(active_track, t);
    theme::focus_ring(ui, &response, rect, theme::RADIUS);
    ui.painter().rect_filled(track, 14., track_color);
    let knob_x = egui::lerp((track.left() + 13.5)..=(track.right() - 13.5), t);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, track.center().y), 10.5, Color32::WHITE);
    ui.painter().text(
        Pos2::new(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.),
        ui.visuals().text_color(),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn navigation_segment(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    icon: Option<&TextureHandle>,
    width: f32,
    accent: Accent,
) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, 32.), Sense::click());
    if response.clicked()
        || (response.has_focus()
            && ui.input(|input| {
                input.key_pressed(egui::Key::Space) || input.key_pressed(egui::Key::Enter)
            }))
    {
        response.mark_changed();
    }
    let fill = if selected {
        accent.color()
    } else if response.hovered() {
        Color32::from_rgb(42, 43, 48)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(theme::RADIUS), fill);
    theme::focus_ring(ui, &response, rect, theme::RADIUS);
    let text_color = if selected {
        accent.on_color()
    } else {
        ui.visuals().text_color()
    };
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(13.), text_color);
    let icon_width = icon.map_or(0., |_| 15.);
    let gap = if icon.is_some() { 6. } else { 0. };
    let start_x = rect.center().x - (icon_width + gap + galley.size().x) / 2.;
    if let Some(icon) = icon {
        let icon_rect = Rect::from_center_size(
            Pos2::new(start_x + icon_width / 2., rect.center().y),
            Vec2::splat(icon_width),
        );
        ui.painter().image(
            icon.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            text_color,
        );
    }
    ui.painter().galley(
        Pos2::new(
            start_x + icon_width + gap,
            rect.center().y - galley.size().y / 2.,
        ),
        galley,
        text_color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, label)
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn action_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<&TextureHandle>,
    enabled: bool,
) -> egui::Response {
    let button = if let Some(icon) = icon {
        egui::Button::image_and_text((icon.id(), Vec2::splat(15.)), label)
            .image_tint_follows_text_color(true)
    } else {
        egui::Button::new(label)
    }
    .corner_radius(egui::CornerRadius::same(10))
    .min_size(Vec2::new(0., 36.));
    ui.add_enabled(enabled, button)
}
fn sidebar_icon_names(label: &str) -> &'static [&'static str] {
    match label {
        "All Symbols" => &["square.grid.2x2", "square.grid.2x2.fill"],
        "Favorites" => &["star.fill", "star"],
        "What's New" => &["sparkles", "clock.badge"],
        "Draw" => &["pencil.tip", "pencil"],
        "Variable" => &["slider.horizontal.3", "slider.horizontal"],
        "Multicolor" => &["paintpalette.fill", "paintpalette"],
        "Communication" => &["bubble.left.and.bubble.right.fill", "bubble.left.fill"],
        "Weather" => &["cloud.sun.fill", "cloud.sun"],
        "Maps" => &["map.fill", "map"],
        "Objects & Tools" => &["wrench.and.screwdriver.fill", "wrench.and.screwdriver"],
        "Devices" => &["desktopcomputer", "iphone"],
        "Camera & Photos" => &["camera.fill", "camera"],
        "Gaming" => &["gamecontroller.fill", "gamecontroller"],
        "Connectivity" => &["antenna.radiowaves.left.and.right", "wifi"],
        "Transportation" => &["tram.fill", "car.fill"],
        "Automotive" => &["steeringwheel", "car.fill"],
        "Accessibility" => &["accessibility", "figure.roll"],
        "Privacy & Security" => &["lock.shield.fill", "lock.fill"],
        "Human" => &["person.fill", "person"],
        "Home" => &["house.fill", "house"],
        "Fitness" => &["figure.run", "figure.walk"],
        "Nature" => &["leaf.fill", "leaf"],
        "Editing" => &["slider.horizontal.3", "pencil"],
        "Text Formatting" => &["textformat", "text.alignleft"],
        "Media" => &["play.rectangle.fill", "play.fill"],
        "Keyboard" => &["keyboard.fill", "keyboard"],
        "Commerce" => &["cart.fill", "bag.fill"],
        "Time" => &["clock.fill", "clock"],
        "Health" => &["heart.fill", "cross.case.fill"],
        "Shapes" => &["square.on.circle.fill", "square.grid.2x2"],
        "Arrows" => &["arrow.up.left.and.arrow.down.right", "arrow.right"],
        _ => &["square.grid.2x2"],
    }
}
fn sidebar_item(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    icon: Option<&TextureHandle>,
    accent: Accent,
) -> egui::Response {
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.), Sense::click());
    let activate = response.clicked()
        || (response.has_focus()
            && ui.input(|input| {
                input.key_pressed(egui::Key::Space) || input.key_pressed(egui::Key::Enter)
            }));
    if activate {
        response.mark_changed();
    }
    let fill = if selected {
        accent.selection_fill()
    } else if response.hovered() {
        Color32::from_rgb(34, 35, 41)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(theme::RADIUS), fill);
    theme::focus_ring(ui, &response, rect, theme::RADIUS);
    let text_color = if selected {
        accent.color()
    } else {
        ui.visuals().text_color()
    };
    if let Some(icon) = icon {
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 16., rect.center().y),
            Vec2::splat(16.),
        );
        ui.painter().image(
            icon.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            text_color,
        );
    }
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(13.), text_color);
    ui.painter().galley(
        Pos2::new(rect.left() + 38., rect.center().y - galley.size().y / 2.),
        galley,
        text_color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, label)
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn accent_choice(ui: &mut egui::Ui, selected: bool, accent: Accent, label: &str) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(124., 36.), Sense::click());
    if response.clicked()
        || (response.has_focus()
            && ui.input(|input| {
                input.key_pressed(egui::Key::Space) || input.key_pressed(egui::Key::Enter)
            }))
    {
        response.mark_changed();
    }
    let fill = if selected {
        accent.selection_fill()
    } else if response.hovered() {
        Color32::from_rgb(42, 43, 48)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(10), fill);
    theme::focus_ring(ui, &response, rect, theme::RADIUS);
    let swatch = accent.color();
    let center = Pos2::new(rect.left() + 17., rect.center().y);
    ui.painter().circle_filled(center, 5.5, swatch);
    ui.painter().text(
        Pos2::new(rect.left() + 30., rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.),
        ui.visuals().text_color(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, selected, label)
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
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
fn app_icon() -> egui::IconData {
    let image = image::load_from_memory(include_bytes!("../assets/app-icon.png"))
        .expect("embedded app icon is a valid PNG")
        .to_rgba8();
    let (width, height) = image.dimensions();
    egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    }
}
fn app_logo(ctx: &egui::Context) -> TextureHandle {
    let image = image::load_from_memory(include_bytes!("../assets/app-icon.png"))
        .expect("embedded app icon is a valid PNG")
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    ctx.load_texture(
        "app-logo",
        egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
        TextureOptions::LINEAR,
    )
}
#[cfg(target_os = "windows")]
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut std::ffi::c_void,
        attribute: u32,
        value: *const std::ffi::c_void,
        size: u32,
    ) -> i32;
}
#[cfg(target_os = "windows")]
fn round_native_window(frame: &eframe::Frame) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = frame.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let preference = 3u32;
    // DWMWA_WINDOW_CORNER_PREFERENCE with DWMWCP_ROUNDSMALL.
    unsafe {
        DwmSetWindowAttribute(
            handle.hwnd.get() as *mut std::ffi::c_void,
            33,
            (&preference as *const u32).cast(),
            std::mem::size_of_val(&preference) as u32,
        );
    }
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut prefs: Prefs = cc
            .storage
            .and_then(|s| eframe::get_value(s, "night-prefs-v2"))
            .unwrap_or_default();
        prefs.tile = prefs.tile.clamp(104., 168.);
        let catalog = Catalog::new();
        let logo = app_logo(&cc.egui_ctx);
        let icon_indices = catalog
            .icons
            .iter()
            .enumerate()
            .map(|(index, icon)| (icon.name, index))
            .collect();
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
            icon_indices,
            logo,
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
            notice_shown: String::new(),
            notice_since: Instant::now(),
            ui_icons: HashMap::new(),
            variants: None,
            focus_search: false,
            reveal_selected: false,
            grid_columns: 1,
            grid_offset: 0.,
            grid_height: 0.,
            #[cfg(target_os = "windows")]
            native_window_styled: false,
        };
        a.theme(&cc.egui_ctx);
        a.refresh();
        a
    }
    fn theme(&mut self, ctx: &egui::Context) {
        let accent = self.prefs.accent;
        theme::apply(
            ctx,
            accent.selection_fill(),
            accent.color(),
            accent.hyperlink(),
            self.prefs.reduce_motion,
        );
        self.style.tint = [242, 242, 247, 255];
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
    fn symbol_thumb(&mut self, ctx: &egui::Context, names: &[&str]) -> Option<TextureHandle> {
        let id = names
            .iter()
            .find_map(|name| self.icon_indices.get(name).copied())
            .or_else(|| self.icon_indices.get("square.grid.2x2").copied())?;
        if let Some(t) = self.ui_icons.get(&id) {
            return Some(t.clone());
        }
        let style = Style::default();
        let glyph = self.catalog.glyph(self.catalog.icons.get(id)?, style)?;
        let px = glyph.render(40, style, rest(), 0.)?;
        let t = texture(ctx, "interface-icon", &px, 40);
        self.ui_icons.insert(id, t.clone());
        Some(t)
    }
    fn section_title(ui: &mut egui::Ui, label: &str, icon: Option<&TextureHandle>, size: f32) {
        ui.horizontal(|ui| {
            if let Some(icon) = icon {
                ui.add(
                    egui::Image::new((icon.id(), Vec2::splat(18.))).tint(ui.visuals().text_color()),
                );
            }
            ui.label(RichText::new(label).size(size).strong());
        });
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
        ui.horizontal(|ui| {
            let native = cfg!(target_os = "macos");
            // Leave room for the system's close, minimize and zoom buttons.
            ui.add_space(if native { 72. } else { 12. });
            if !native && self.prefs.macos_window_controls {
                Self::traffic_light(
                    ui,
                    "Close",
                    Color32::from_rgb(255, 95, 87),
                    egui::ViewportCommand::Close,
                );
                Self::traffic_light(
                    ui,
                    "Minimize",
                    Color32::from_rgb(254, 188, 46),
                    egui::ViewportCommand::Minimized(true),
                );
                let maximized = ui
                    .ctx()
                    .input(|input| input.viewport().maximized.unwrap_or(false));
                Self::traffic_light(
                    ui,
                    if maximized { "Restore" } else { "Zoom" },
                    Color32::from_rgb(40, 201, 64),
                    egui::ViewportCommand::Maximized(!maximized),
                );
                ui.add_space(14.);
            }
            let (logo_rect, logo_response) =
                ui.allocate_exact_size(Vec2::splat(28.), Sense::click_and_drag());
            ui.painter().image(
                self.logo.id(),
                logo_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                Color32::WHITE,
            );
            logo_response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "SFSymbols")
            });
            if logo_response.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if logo_response.double_clicked() {
                let maximized = ui
                    .ctx()
                    .input(|input| input.viewport().maximized.unwrap_or(false));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            ui.add_space(18.);
            ui.add_space(10.);
            // Leave a real, flexible hit area between navigation and controls:
            // frameless windows have no native titlebar drag surface.
            let trailing_width = if native || self.prefs.macos_window_controls {
                82.
            } else {
                232.
            };
            let drag_width = (ui.available_width() - trailing_width).max(0.);
            let (_, drag_region) =
                ui.allocate_exact_size(Vec2::new(drag_width, 34.), Sense::click_and_drag());
            if drag_region.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag_region.double_clicked() {
                let maximized = ui
                    .ctx()
                    .input(|input| input.viewport().maximized.unwrap_or(false));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !native && !self.prefs.macos_window_controls {
                    Self::window_control_button(ui, "Close", "×", egui::ViewportCommand::Close);
                    let maximized = ui
                        .ctx()
                        .input(|input| input.viewport().maximized.unwrap_or(false));
                    Self::window_control_button(
                        ui,
                        if maximized { "Restore" } else { "Maximize" },
                        if maximized { "❐" } else { "□" },
                        egui::ViewportCommand::Maximized(!maximized),
                    );
                    Self::window_control_button(
                        ui,
                        "Minimize",
                        "−",
                        egui::ViewportCommand::Minimized(true),
                    );
                }
                ui.add_space(8.);
                ui.weak(format!("{} symbols", self.catalog.icons.len()));
            });
        });
    }
    fn window_control_button(
        ui: &mut egui::Ui,
        label: &str,
        glyph: &str,
        command: egui::ViewportCommand,
    ) {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(42., 34.), Sense::click());
        let fill = if response.hovered() && label == "Close" {
            theme::DANGER
        } else if response.hovered() {
            Color32::from_rgb(53, 54, 60)
        } else {
            Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(theme::RADIUS_SMALL), fill);
        theme::focus_ring(ui, &response, rect, theme::RADIUS_SMALL);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            glyph,
            FontId::proportional(15.),
            ui.visuals().text_color(),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        if response.on_hover_text(label).clicked() {
            ui.ctx().send_viewport_cmd(command);
        }
    }
    fn traffic_light(
        ui: &mut egui::Ui,
        label: &str,
        color: Color32,
        command: egui::ViewportCommand,
    ) {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(20.), Sense::click());
        let center = rect.center();
        theme::focus_ring(ui, &response, rect, theme::RADIUS_LARGE);
        let fill = if response.hovered() {
            color.gamma_multiply(1.08)
        } else {
            color
        };
        ui.painter().circle_filled(center, 6.2, fill);
        ui.painter().circle_stroke(
            center,
            6.2,
            Stroke::new(0.6_f32, Color32::from_black_alpha(36)),
        );
        if response.hovered() {
            let glyph = match label {
                "Close" => "×",
                "Minimize" => "−",
                _ => "↗",
            };
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                glyph,
                FontId::proportional(10.),
                Color32::from_black_alpha(185),
            );
        }
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        if response.on_hover_text(label).clicked() {
            ui.ctx().send_viewport_cmd(command);
        }
    }
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let all_icon = self.symbol_thumb(ui.ctx(), sidebar_icon_names("All Symbols"));
        let favorites_icon = self.symbol_thumb(ui.ctx(), sidebar_icon_names("Favorites"));
        ui.spacing_mut().item_spacing.y = 6.;
        ui.add_space(12.);
        ui.label(
            RichText::new("Browse")
                .small()
                .strong()
                .color(theme::TEXT_SECONDARY),
        );
        let all_symbols = sidebar_item(
            ui,
            !self.only_favorites && self.category == 0,
            "All Symbols",
            all_icon.as_ref(),
            self.prefs.accent,
        );
        if all_symbols.clicked() || all_symbols.changed() {
            self.category = 0;
            self.only_favorites = false;
            self.page = Page::Library;
            self.refresh();
        }
        let favorite_label = format!("Favorites  ·  {}", self.prefs.favorites.len());
        let favorites = sidebar_item(
            ui,
            self.only_favorites,
            &favorite_label,
            favorites_icon.as_ref(),
            self.prefs.accent,
        );
        if favorites.clicked() || favorites.changed() {
            self.category = 0;
            self.only_favorites = true;
            self.page = Page::Library;
            self.refresh();
        }
        ui.add_space(12.);
        ui.label(
            RichText::new("Categories")
                .small()
                .strong()
                .color(theme::TEXT_SECONDARY),
        );
        for (i, n) in categories().lines().enumerate().skip(1) {
            let icon = self.symbol_thumb(ui.ctx(), sidebar_icon_names(n));
            let selected = !self.only_favorites && self.category == i;
            let response = sidebar_item(ui, selected, n, icon.as_ref(), self.prefs.accent);
            if response.clicked() || response.changed() {
                self.category = i;
                self.only_favorites = false;
                self.page = Page::Library;
                self.refresh();
            }
        }
    }
    fn style_controls(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Rendering").strong());
        egui::ComboBox::from_label("Mode")
            .selected_text(format!("{:?}", self.style.mode))
            .show_ui(ui, |ui| {
                for m in Mode::ALL {
                    ui.selectable_value(&mut self.style.mode, m, format!("{m:?}"));
                }
            });
        egui::ComboBox::from_label("Weight")
            .selected_text(format!("{:?}", self.style.weight))
            .show_ui(ui, |ui| {
                for w in Weight::ALL {
                    ui.selectable_value(&mut self.style.weight, w, format!("{w:?}"));
                }
            });
        ui.horizontal_wrapped(|ui| {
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
        egui::ComboBox::from_label("Effect")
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
            if self.catalog.find(&self.target_query).is_none() {
                ui.colored_label(theme::WARNING, "No symbol has that exact name.");
            }
            ui.weak(format!("Target: {}", self.catalog.icons[self.target].name));
        }
    }
    fn playback_controls(&mut self, ui: &mut egui::Ui) {
        let play_icon = if self.playing {
            self.symbol_thumb(ui.ctx(), &["pause.fill"])
        } else {
            self.symbol_thumb(ui.ctx(), &["play.fill"])
        };
        let replay_icon = self.symbol_thumb(
            ui.ctx(),
            &["arrow.counterclockwise", "arrow.uturn.backward"],
        );
        ui.horizontal_wrapped(|ui| {
            let label = if self.playing { "Pause" } else { "Play" };
            let primary = if let Some(icon) = play_icon.as_ref() {
                egui::Button::image_and_text((icon.id(), Vec2::splat(15.)), label)
                    .image_tint_follows_text_color(true)
            } else {
                egui::Button::new(label)
            }
            .corner_radius(egui::CornerRadius::same(11))
            .fill(self.prefs.accent.color())
            .min_size(Vec2::new(104., 36.));
            if ui.add(primary).clicked() {
                if !self.playing && self.progress >= 1. {
                    self.progress = 0.;
                }
                self.playing = !self.playing;
                self.last = Instant::now();
                self.notice = if self.playing {
                    "Animation playing".into()
                } else {
                    "Animation paused".into()
                };
                ui.ctx().request_repaint();
            }
            if action_button(ui, "Replay", replay_icon.as_ref(), true)
                .on_hover_text("Play again from the beginning")
                .clicked()
            {
                self.progress = 0.;
                self.playing = true;
                self.last = Instant::now();
                self.notice = "Animation replaying".into();
                ui.ctx().request_repaint();
            }
            ui.allocate_ui(Vec2::new(86., 36.), |ui| {
                switch(ui, &mut self.repeat, "Loop", self.prefs.accent);
            });
        });
        ui.horizontal(|ui| {
            ui.weak("Timeline");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(format!("{:.0}%", self.progress * 100.));
            });
        });
        let timeline = ui.add(egui::Slider::new(&mut self.progress, 0.0..=1.0).show_value(false));
        if timeline.dragged() || timeline.clicked() || (timeline.changed() && timeline.has_focus())
        {
            self.playing = false;
            self.notice = "Animation paused".into();
        }
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        let settings_icon = self.symbol_thumb(ui.ctx(), &["gearshape.fill", "gearshape", "gear"]);
        let accent_icon = self.symbol_thumb(ui.ctx(), &["paintpalette.fill", "paintpalette"]);
        let window_icon = self.symbol_thumb(ui.ctx(), &["macwindow", "rectangle.on.rectangle"]);
        let copy_icon = self.symbol_thumb(ui.ctx(), &["doc.on.doc", "document.on.document"]);
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(24.);
            Self::section_title(ui, "Settings", settings_icon.as_ref(), 28.);
            ui.weak("SFSymbols · By night");
            ui.add_space(20.);
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                Self::section_title(ui, "Accent color", accent_icon.as_ref(), 15.);
                ui.weak("Choose the highlight used throughout the app.");
                ui.add_space(4.);
                let mut choice = None;
                egui::Frame::new()
                    .fill(Color32::from_rgb(23, 24, 28))
                    .corner_radius(egui::CornerRadius::same(13))
                    .inner_margin(egui::Margin::same(3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let ice = accent_choice(
                                ui,
                                self.prefs.accent == Accent::Ice,
                                Accent::Ice,
                                "Ice",
                            );
                            if ice.clicked() || ice.changed() {
                                choice = Some(Accent::Ice);
                            }
                            let red = accent_choice(
                                ui,
                                self.prefs.accent == Accent::BloodRed,
                                Accent::BloodRed,
                                "Blood red",
                            );
                            if red.clicked() || red.changed() {
                                choice = Some(Accent::BloodRed);
                            }
                        });
                    });
                if let Some(accent) = choice {
                    self.prefs.accent = accent;
                    self.theme(ui.ctx());
                }
            });
            if !cfg!(target_os = "macos") {
            ui.add_space(10.);
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                Self::section_title(ui, "Window", window_icon.as_ref(), 15.);
                ui.add_space(4.);
                let response = switch(
                    ui,
                    &mut self.prefs.macos_window_controls,
                    "macOS window controls",
                    self.prefs.accent,
                );
                ui.weak("Switch on for macOS traffic lights; switch off for integrated window controls.");
                if response.changed() {
                    ui.ctx().request_repaint();
                }
            });
            }

            ui.add_space(10.);
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new("Motion").size(15.).strong());
                ui.add_space(4.);
                let response = switch(
                    ui,
                    &mut self.prefs.reduce_motion,
                    "Reduce motion",
                    self.prefs.accent,
                );
                ui.weak("Turns off interface transitions and stops animations from starting on their own.");
                if response.changed() {
                    self.theme(ui.ctx());
                }
            });

            egui::CollapsingHeader::new("MCP server")
                .id_salt("mcp-settings")
                .default_open(false)
                .show(ui, |ui| {
                ui.weak("This installation starts as a local stdio server. It uses the app’s exact path and opens no network port.");
                let config = std::env::current_exe().ok().map(|executable| {
                    serde_json::to_string_pretty(&serde_json::json!({
                        "mcpServers": {
                            "sfsymbols": {
                                "command": executable,
                                "args": ["--mcp"]
                            }
                        }
                    }))
                    .unwrap_or_default()
                });
                ui.add_space(6.);
                if let Some(config) = config {
                    let mut preview = config.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut preview)
                            .desired_rows(6)
                            .code_editor()
                            .interactive(false),
                    );
                    if action_button(ui, "Copy MCP configuration", copy_icon.as_ref(), true)
                        .clicked()
                    {
                        ui.ctx().copy_text(config);
                        self.notice = "MCP configuration copied".into();
                    }
                } else {
                    ui.colored_label(
                        theme::WARNING,
                        "The app path is unavailable. Restart SFSymbols and try again.",
                    );
                }
            });
            ui.add_space(18.);
            ui.label(RichText::new("About").size(15.).strong());
            ui.label(format!(
                "SFSymbols {} (build {BUILD_NUMBER}) · {RELEASE_CHANNEL}",
                env!("CARGO_PKG_VERSION")
            ));
            ui.weak("A local browser for SF Symbols and their animation data.");
            ui.weak("Independent project, not affiliated with or endorsed by Apple.");
            ui.add_space(12.);
            ui.label(RichText::new("Keyboard shortcuts").size(15.).strong());
            let key = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
            egui::Grid::new("shortcuts").num_columns(2).show(ui, |ui| {
                for (keys, action) in [
                    (format!("{key}F"), "Search"),
                    (format!("{key}1, {key}2"), "Library, Animation Studio"),
                    (format!("{key},"), "Settings"),
                    ("Arrows".into(), "Move through symbols"),
                    ("Enter".into(), "Open in Animation Studio"),
                    ("Space".into(), "Play or pause"),
                    (format!("{key}C"), "Copy symbol name"),
                    (format!("{key}D"), "Add or remove favorite"),
                    ("Esc".into(), "Clear search"),
                ] {
                    ui.monospace(keys);
                    ui.label(action);
                    ui.end_row();
                }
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
        let favorite_icon = if favorite {
            self.symbol_thumb(ui.ctx(), &["star.slash.fill", "star.fill"])
        } else {
            self.symbol_thumb(ui.ctx(), &["star.fill", "star"])
        };
        if action_button(
            ui,
            if favorite {
                "Remove from favorites"
            } else {
                "Add to favorites"
            },
            favorite_icon.as_ref(),
            true,
        )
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
                theme::WARNING,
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
        let copy_icon = self.symbol_thumb(ui.ctx(), &["doc.on.doc", "document.on.document"]);
        if action_button(ui, "Copy symbol name", copy_icon.as_ref(), true).clicked() {
            ui.ctx().copy_text(name.into());
            self.notice = "Symbol name copied".into();
        }
        let svg_icon = self.symbol_thumb(
            ui.ctx(),
            &["curlybraces", "chevron.left.forwardslash.chevron.right"],
        );
        if action_button(ui, "Copy SVG", svg_icon.as_ref(), !restricted).clicked() {
            let style = self.style;
            if let Some(g) = self.get_glyph(self.selected) {
                ui.ctx().copy_text(g.svg(style, 128));
                self.notice = "SVG copied".into();
            }
        }
        if self.variants.as_ref().map(|v| v.0) != Some(self.selected) {
            self.variants = Some((self.selected, self.catalog.variants(name)));
        }
        let variants = self
            .variants
            .as_ref()
            .map(|v| v.1.clone())
            .unwrap_or_default();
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
        ui.add_space(16.);
        let title = if self.only_favorites {
            "Favorites"
        } else {
            categories()
                .lines()
                .nth(self.category)
                .unwrap_or("All Symbols")
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(25.).strong());
            ui.weak(format!("{}", self.results.len()));
        });
        ui.add_space(6.);
        let search_icon = self.symbol_thumb(ui.ctx(), &["magnifyingglass"]);
        let browse_icon = self.symbol_thumb(ui.ctx(), sidebar_icon_names("All Symbols"));
        let clear_icon = self.symbol_thumb(ui.ctx(), &["xmark.circle.fill", "xmark"]);
        let copy_icon = self.symbol_thumb(ui.ctx(), &["doc.on.doc", "document.on.document"]);
        let studio_icon = self.symbol_thumb(ui.ctx(), &["sparkles", "play.rectangle.fill"]);
        let (changed, cleared) = egui::Frame::new()
            .fill(Color32::from_rgb(25, 26, 31))
            .stroke(Stroke::new(1_f32, Color32::from_rgb(48, 50, 57)))
            .corner_radius(egui::CornerRadius::same(16))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    if let Some(icon) = search_icon.as_ref() {
                        ui.add(
                            egui::Image::new((icon.id(), Vec2::splat(16.)))
                                .tint(Color32::from_gray(155)),
                        );
                    } else {
                        ui.label(RichText::new("⌕").color(Color32::from_gray(155)));
                    }
                    let clear_width = if self.query.is_empty() { 0. } else { 28. };
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .id(egui::Id::new(SEARCH_ID))
                            .hint_text("Search symbols")
                            .desired_width((ui.available_width() - clear_width - 8.).max(140.))
                            .frame(false),
                    );
                    if std::mem::take(&mut self.focus_search) {
                        edit.request_focus();
                    }
                    if edit.lost_focus()
                        && ui.input(|i| {
                            i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::ArrowDown)
                        })
                    {
                        self.reveal_selected = true;
                        if let Some(&first) = self.results.first() {
                            self.selected = first;
                            self.progress = 0.;
                        }
                    }
                    let clear_button = if let Some(icon) = clear_icon.as_ref() {
                        egui::Button::image((icon.id(), Vec2::splat(14.)))
                            .image_tint_follows_text_color(true)
                            .frame(false)
                            .min_size(Vec2::splat(24.))
                    } else {
                        egui::Button::new("×").frame(false)
                    };
                    let cleared = !self.query.is_empty()
                        && ui.add(clear_button).on_hover_text("Clear search").clicked();
                    (edit.changed(), cleared)
                })
            })
            .inner
            .inner;
        if cleared {
            self.query.clear();
        }
        if changed || cleared {
            self.refresh();
        }
        ui.add(egui::Slider::new(&mut self.prefs.tile, 104.0..=168.0).text("Grid size"));
        ui.separator();
        if self.results.is_empty() {
            let (title, detail) = if self.only_favorites {
                (
                    "No favorites yet",
                    "Add a symbol to Favorites to keep it close at hand.",
                )
            } else if self.query.is_empty() {
                (
                    "No symbols here",
                    "Choose another category to keep browsing.",
                )
            } else {
                ("No symbols found", "Try a different name or keyword.")
            };
            ui.vertical_centered(|ui| {
                ui.add_space(72.);
                ui.label(RichText::new(title).size(21.).strong());
                ui.weak(detail);
                ui.add_space(10.);
                if self.only_favorites {
                    if action_button(ui, "Browse all symbols", browse_icon.as_ref(), true).clicked()
                    {
                        self.only_favorites = false;
                        self.category = 0;
                        self.page = Page::Library;
                        self.refresh();
                    }
                } else if !self.query.is_empty()
                    && action_button(ui, "Clear search", clear_icon.as_ref(), true).clicked()
                {
                    self.query.clear();
                    self.refresh();
                }
            });
            return;
        }
        let width = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        let columns = ((width + gap) / (self.prefs.tile + gap)).floor().max(1.) as usize;
        let w = ((width - gap * (columns - 1) as f32) / columns as f32).max(60.);
        let h = self.prefs.tile;
        let results = self.results.clone();
        self.grid_columns = columns;
        let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if std::mem::take(&mut self.reveal_selected) {
            if let Some(index) = results.iter().position(|&id| id == self.selected) {
                let step = h + ui.spacing().item_spacing.y;
                let top = (index / columns) as f32 * step;
                if top < self.grid_offset {
                    area = area.vertical_scroll_offset(top);
                } else if top + h > self.grid_offset + self.grid_height {
                    area = area.vertical_scroll_offset(top + h - self.grid_height);
                }
            }
        }
        let output = area.show_rows(ui, h, results.len().div_ceil(columns), |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    for &id in results.iter().skip(row * columns).take(columns) {
                        let (r, response) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
                        let selected = id == self.selected;
                        let color = if selected {
                            ui.visuals().selection.bg_fill
                        } else if response.hovered() {
                            ui.visuals().widgets.hovered.bg_fill
                        } else {
                            ui.visuals().widgets.inactive.bg_fill
                        };
                        ui.painter().rect_filled(r, f32::from(theme::RADIUS), color);
                        theme::focus_ring(ui, &response, r, theme::RADIUS);
                        let name = self.catalog.icons[id].name;
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                true,
                                selected,
                                name,
                            )
                        });
                        let side = (h - 28.).min(w - 12.);
                        let icon_rect = Rect::from_center_size(
                            Pos2::new(r.center().x, r.top() + side / 2. + 4.),
                            Vec2::splat(side),
                        );
                        if selected && (self.playing || self.progress > 0.) {
                            self.frame(ui, icon_rect, id, self.motion, self.progress);
                        } else if let Some(t) = self.thumb(ui.ctx(), id) {
                            preview(ui.painter(), icon_rect, &t);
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
                            FontId::proportional(12.),
                            ui.visuals().text_color(),
                        );
                        if self.prefs.favorites.contains(name) {
                            ui.painter().text(
                                r.right_top() + Vec2::new(-7., 5.),
                                Align2::RIGHT_TOP,
                                "★",
                                FontId::proportional(12.),
                                theme::WARNING,
                            );
                        }
                        let response = response.on_hover_text(name);
                        if response.clicked() {
                            self.selected = id;
                            self.progress = 0.;
                            self.playing = false;
                        }
                        if response.double_clicked() {
                            self.open_studio(id);
                        }
                        response.context_menu(|ui| {
                            if action_button(ui, "Copy name", copy_icon.as_ref(), true).clicked() {
                                ui.ctx().copy_text(name.into());
                                ui.close_menu();
                            }
                            if action_button(ui, "Animation Studio", studio_icon.as_ref(), true)
                                .clicked()
                            {
                                self.open_studio(id);
                                ui.close_menu();
                            }
                            let favorite = self.prefs.favorites.contains(name);
                            let label = if favorite {
                                "Remove from favorites"
                            } else {
                                "Add to favorites"
                            };
                            if action_button(ui, label, None, true).clicked() {
                                self.toggle_favorite(id);
                                ui.close_menu();
                            }
                        });
                    }
                });
            }
        });
        self.grid_offset = output.state.offset.y;
        self.grid_height = output.inner_rect.height();
    }
    fn open_studio(&mut self, id: usize) {
        self.selected = id;
        self.page = Page::Showcase;
        self.progress = 0.;
        self.playing = !self.prefs.reduce_motion;
        self.last = Instant::now();
    }
    fn toggle_favorite(&mut self, id: usize) {
        let name = self.catalog.icons[id].name;
        if self.prefs.favorites.remove(name) {
            self.notice = "Removed from favorites".into();
        } else {
            self.prefs.favorites.insert(name.into());
            self.notice = "Added to favorites".into();
        }
        self.refresh();
    }
    fn toggle_playback(&mut self) {
        if !self.playing && self.progress >= 1. {
            self.progress = 0.;
        }
        self.playing = !self.playing;
        self.last = Instant::now();
        self.notice = if self.playing {
            "Animation playing".into()
        } else {
            "Animation paused".into()
        };
    }
    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let command = |key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
        let plain = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if command(Key::F) {
            self.page = Page::Library;
            self.focus_search = true;
        }
        if command(Key::Num1) {
            self.page = Page::Library;
        }
        if command(Key::Num2) {
            self.page = Page::Showcase;
        }
        if command(Key::Comma) {
            self.page = Page::Settings;
        }
        if command(Key::W) || command(Key::Q) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if plain(Key::F11) {
            let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!fullscreen));
        }
        let searching = ctx.memory(|m| m.has_focus(egui::Id::new(SEARCH_ID)));
        if !self.query.is_empty()
            && self.page == Page::Library
            && ctx.input(|i| i.key_pressed(Key::Escape))
        {
            self.query.clear();
            self.refresh();
        }
        // The remaining keys belong to whichever control has focus, if any.
        if searching || ctx.memory(|m| m.focused().is_some()) || self.page == Page::Settings {
            return;
        }
        if command(Key::D) {
            self.toggle_favorite(self.selected);
        }
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) {
            ctx.copy_text(self.catalog.icons[self.selected].name.into());
            self.notice = "Symbol name copied".into();
        }
        if plain(Key::Space) {
            self.toggle_playback();
        }
        if self.page != Page::Library {
            return;
        }
        if plain(Key::Enter) {
            self.open_studio(self.selected);
            return;
        }
        let columns = self.grid_columns as isize;
        for (key, step) in [
            (Key::ArrowLeft, -1),
            (Key::ArrowRight, 1),
            (Key::ArrowUp, -columns),
            (Key::ArrowDown, columns),
        ] {
            if plain(key) && !self.results.is_empty() {
                let next = match self.results.iter().position(|&i| i == self.selected) {
                    Some(at) => (at as isize + step).clamp(0, self.results.len() as isize - 1),
                    None => 0,
                };
                self.selected = self.results[next as usize];
                self.progress = 0.;
                self.playing = false;
                self.reveal_selected = true;
            }
        }
    }
    fn expire_notice(&mut self, ctx: &egui::Context) {
        const LIFETIME: std::time::Duration = std::time::Duration::from_secs(3);
        if self.notice != self.notice_shown {
            self.notice_shown = self.notice.clone();
            self.notice_since = Instant::now();
        }
        if !self.notice.is_empty() {
            let age = self.notice_since.elapsed();
            if age >= LIFETIME {
                self.notice.clear();
                self.notice_shown.clear();
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(LIFETIME - age);
            }
        }
    }
    fn studio(&mut self, ui: &mut egui::Ui) {
        let browse_icon = self.symbol_thumb(ui.ctx(), sidebar_icon_names("All Symbols"));
        let copy_icon = self.symbol_thumb(ui.ctx(), &["doc.on.doc", "document.on.document"]);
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
                if action_button(ui, "Browse symbols", browse_icon.as_ref(), true).clicked() {
                    self.page = Page::Library;
                }
                if action_button(ui, "Copy Rust code", copy_icon.as_ref(), true).clicked() {
                    ui.ctx().copy_text(
                        self.motion
                            .rust_snippet(self.catalog.icons[self.selected].name),
                    );
                    self.notice = "Animation code copied".into();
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
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(target_os = "windows")]
        if !self.native_window_styled {
            round_native_window(frame);
            self.native_window_styled = true;
        }
        self.live.clear();
        self.shortcuts(ctx);
        self.expire_notice(ctx);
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
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(17, 18, 22))
                    .inner_margin(egui::Margin::symmetric(8, 6)),
            )
            .show(ctx, |ui| {
                self.toolbar(ui);
            });
        let library_icon = self.symbol_thumb(ctx, &["square.grid.2x2", "square.grid.2x2.fill"]);
        let studio_icon =
            self.symbol_thumb(ctx, &["sparkles", "play.rectangle.fill", "play.rectangle"]);
        let settings_icon = self.symbol_thumb(ctx, &["gearshape.fill", "gearshape", "gear"]);
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(17, 18, 22))
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("By night").size(15.).strong());
                    ui.separator();
                    egui::Frame::new()
                        .fill(Color32::from_rgb(23, 24, 28))
                        .corner_radius(egui::CornerRadius::same(13))
                        .inner_margin(egui::Margin::same(3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (page, label, width, icon) in [
                                    (Page::Library, "Library", 84., library_icon.as_ref()),
                                    (
                                        Page::Showcase,
                                        "Animation Studio",
                                        132.,
                                        studio_icon.as_ref(),
                                    ),
                                ] {
                                    let response = navigation_segment(
                                        ui,
                                        self.page == page,
                                        label,
                                        icon,
                                        width,
                                        self.prefs.accent,
                                    );
                                    if response.clicked() || response.changed() {
                                        self.page = page;
                                    }
                                }
                            });
                        });
                    ui.add_space(4.);
                    ui.separator();
                    if self.playing {
                        ui.colored_label(
                            self.prefs.accent.color(),
                            format!("Playing · {:.0}%", self.progress * 100.),
                        );
                    } else {
                        ui.weak(&self.notice);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let settings = navigation_segment(
                            ui,
                            self.page == Page::Settings,
                            "Settings",
                            settings_icon.as_ref(),
                            96.,
                            self.prefs.accent,
                        );
                        if settings.clicked() || settings.changed() {
                            self.page = if self.page == Page::Settings {
                                Page::Library
                            } else {
                                Page::Settings
                            };
                        }
                    });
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
                    egui::ScrollArea::vertical()
                        .id_salt("inspector-scroll-v2")
                        .show(ui, |ui| self.inspector(ui));
                });
        }
        egui::CentralPanel::default().show(ctx, |ui| match self.page {
            Page::Library => self.library(ui),
            Page::Showcase => self.studio(ui),
            Page::Settings => self.settings(ui),
        });
        theme::resize_border(ctx);
        if self.playing {
            ctx.request_repaint();
        }
    }
    fn save(&mut self, s: &mut dyn eframe::Storage) {
        eframe::set_value(s, "night-prefs-v2", &self.prefs);
    }
}
pub fn run() -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280., 720.])
        .with_min_inner_size([900., 580.])
        .with_icon(app_icon())
        // Keep the old storage identity so favorites survive the rename.
        .with_app_id("sficons-by-night");
    let viewport = if cfg!(target_os = "macos") {
        viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
    } else {
        viewport.with_decorations(false)
    };
    eframe::run_native(
        "SFSymbols",
        eframe::NativeOptions {
            viewport,
            centered: true,
            persist_window: false,
            window_builder: Some(Box::new(|mut viewport| {
                let desired = Vec2::new(1280., 720.);
                if let (Some(position), Some(previous)) = (viewport.position, viewport.inner_size) {
                    viewport.position = Some(position + (previous - desired) / 2.);
                }
                viewport.inner_size = Some(desired);
                viewport
            })),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
