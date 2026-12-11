use crate::{theme, update};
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
    sync::mpsc::{self, Receiver},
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
enum Updater {
    Idle,
    Busy(&'static str, Receiver<Updater>),
    UpToDate,
    Available(update::Update),
    Done(String),
    Failed(String),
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
    updater: Updater,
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
        accent.selection_fill()
    } else if response.hovered() {
        theme::HOVER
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
    .min_size(Vec2::new(0., 34.));
    ui.add_enabled(enabled, button)
}
fn primary_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<&TextureHandle>,
    width: f32,
    accent: Accent,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 34.), Sense::click());
    let fill = if response.hovered() {
        accent.color().gamma_multiply(1.08)
    } else {
        accent.color()
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(theme::RADIUS), fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(2.),
            egui::CornerRadius::same(theme::RADIUS_SMALL),
            Stroke::new(2_f32, accent.on_color()),
            egui::StrokeKind::Inside,
        );
    }
    let color = accent.on_color();
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(13.), color);
    let x = rect.center().x - (20. + galley.size().x) / 2.;
    if let Some(icon) = icon {
        ui.painter().image(
            icon.id(),
            Rect::from_center_size(Pos2::new(x + 7., rect.center().y), Vec2::splat(13.)),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            color,
        );
    }
    ui.painter().galley(
        Pos2::new(x + 20., rect.center().y - galley.size().y / 2.),
        galley,
        color,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::FAINT)
        .corner_radius(egui::CornerRadius::same(theme::RADIUS_LARGE))
        .inner_margin(egui::Margin::same(16))
        .show(ui, add);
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
            updater: Updater::Idle,
            focus_search: false,
            reveal_selected: false,
            grid_columns: 1,
            grid_offset: 0.,
            grid_height: 0.,
            #[cfg(target_os = "windows")]
            native_window_styled: false,
        };
        theme::load_system_font(&cc.egui_ctx);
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
        let native = cfg!(target_os = "macos");
        let lights = !native && self.prefs.macos_window_controls;
        // The whole bar drags the window; controls laid over it take priority.
        let (bar, drag) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 36.),
            Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let maximized = ui
            .ctx()
            .input(|input| input.viewport().maximized.unwrap_or(false));
        if drag.double_clicked() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        // On macOS the system draws its own buttons in this space.
        let mut x = bar.left() + if native { 76. } else { 8. };
        if lights {
            let area = Rect::from_min_size(Pos2::new(x, bar.top()), Vec2::new(76., 36.));
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(area).layout(layout), |ui| {
                ui.spacing_mut().item_spacing.x = 4.;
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
                Self::traffic_light(
                    ui,
                    if maximized { "Restore" } else { "Zoom" },
                    Color32::from_rgb(40, 201, 64),
                    egui::ViewportCommand::Maximized(!maximized),
                );
            });
            x += 84.;
        }
        let logo = Rect::from_center_size(Pos2::new(x + 13., bar.center().y), Vec2::splat(24.));
        ui.painter().image(
            self.logo.id(),
            logo,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            Color32::WHITE,
        );
        ui.painter().text(
            Pos2::new(x + 34., bar.center().y),
            Align2::LEFT_CENTER,
            "SFSymbols",
            FontId::proportional(14.),
            theme::TEXT,
        );

        let library_icon = self.symbol_thumb(ui.ctx(), sidebar_icon_names("All Symbols"));
        let studio_icon = self.symbol_thumb(ui.ctx(), &["play.rectangle.fill", "play.fill"]);
        let settings_icon = self.symbol_thumb(ui.ctx(), &["gearshape.fill", "gearshape", "gear"]);
        let tabs = Rect::from_center_size(bar.center(), Vec2::new(96. + 148. + 10., 36.));
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(tabs).layout(layout), |ui| {
            egui::Frame::new()
                .fill(theme::SUNKEN)
                .corner_radius(egui::CornerRadius::same(theme::RADIUS_LARGE))
                .inner_margin(egui::Margin::same(2))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    for (page, label, width, icon) in [
                        (Page::Library, "Library", 96., library_icon.as_ref()),
                        (
                            Page::Showcase,
                            "Animation Studio",
                            148.,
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

        let end = Rect::from_min_max(Pos2::new(tabs.right(), bar.top()), bar.max);
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(end).layout(layout), |ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            if !native && !lights {
                Self::window_control_button(ui, "Close", egui::ViewportCommand::Close);
                Self::window_control_button(
                    ui,
                    if maximized { "Restore" } else { "Maximize" },
                    egui::ViewportCommand::Maximized(!maximized),
                );
                Self::window_control_button(ui, "Minimize", egui::ViewportCommand::Minimized(true));
                ui.add_space(8.);
            }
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
    }
    fn window_control_button(ui: &mut egui::Ui, label: &str, command: egui::ViewportCommand) {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(40., 32.), Sense::click());
        let fill = if response.hovered() && label == "Close" {
            theme::DANGER
        } else if response.hovered() {
            theme::HOVER
        } else {
            Color32::TRANSPARENT
        };
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(theme::RADIUS_SMALL), fill);
        theme::focus_ring(ui, &response, rect, theme::RADIUS_SMALL);
        let c = rect.center();
        let stroke = Stroke::new(1.2_f32, theme::TEXT);
        let painter = ui.painter();
        match label {
            "Close" => {
                painter.line_segment([c + Vec2::new(-4.5, -4.5), c + Vec2::new(4.5, 4.5)], stroke);
                painter.line_segment([c + Vec2::new(-4.5, 4.5), c + Vec2::new(4.5, -4.5)], stroke);
            }
            "Minimize" => {
                painter.line_segment([c + Vec2::new(-5., 0.), c + Vec2::new(5., 0.)], stroke);
            }
            _ => {
                painter.rect_stroke(
                    Rect::from_center_size(c, Vec2::splat(9.)),
                    egui::CornerRadius::same(1),
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
        }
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
        ui.horizontal(|ui| {
            let label = if self.playing { "Pause" } else { "Play" };
            let primary = primary_button(ui, label, play_icon.as_ref(), 104., self.prefs.accent);
            if primary.clicked() {
                self.toggle_playback();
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
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.allocate_ui(Vec2::new(86., 34.), |ui| {
                    switch(ui, &mut self.repeat, "Loop", self.prefs.accent);
                });
            });
        });
        let percent = format!("{:.0}%", self.progress * 100.);
        let timeline = ui
            .scope(|ui| {
                ui.spacing_mut().slider_width = ui.available_width() - 8.;
                ui.add(egui::Slider::new(&mut self.progress, 0.0..=1.0).show_value(false))
                    .on_hover_text(percent)
            })
            .inner;
        if timeline.dragged() || timeline.clicked() || (timeline.changed() && timeline.has_focus())
        {
            self.playing = false;
            self.notice = "Animation paused".into();
        }
    }
    fn settings(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width().min(620.);
                let inset = (ui.available_width() - width) / 2.;
                ui.horizontal(|ui| {
                    ui.add_space(inset);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        self.settings_body(ui);
                    });
                });
            });
    }
    /// Network and disk work runs off the interface thread.
    fn background(
        &mut self,
        ctx: &egui::Context,
        label: &'static str,
        work: impl FnOnce() -> Updater + Send + 'static,
    ) {
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(work());
            ctx.request_repaint();
        });
        self.updater = Updater::Busy(label, receive);
    }
    fn updates(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Updates").size(15.).strong());
        ui.add_space(4.);
        let mut check = false;
        let mut fetch = None;
        match &self.updater {
            Updater::Idle => {
                ui.weak("SFSymbols only goes online when you ask it to.");
                check = action_button(ui, "Check for updates", None, true).clicked();
            }
            Updater::Busy(label, _) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(*label);
                });
            }
            Updater::UpToDate => {
                ui.label("You have the newest version.");
                check = action_button(ui, "Check again", None, true).clicked();
            }
            Updater::Available(found) => {
                ui.label(format!("Version {} is available.", found.version));
                if action_button(ui, "Download and install", None, true).clicked() {
                    fetch = Some(found.version.clone());
                }
            }
            Updater::Done(message) => {
                ui.label(message);
            }
            Updater::Failed(message) => {
                ui.colored_label(theme::WARNING, message);
                check = action_button(ui, "Try again", None, true).clicked();
            }
        }
        if check {
            self.background(ui.ctx(), "Checking…", || match update::check() {
                Ok(Some(found)) => Updater::Available(found),
                Ok(None) => Updater::UpToDate,
                Err(message) => Updater::Failed(message),
            });
        }
        if fetch.is_some() {
            if let Updater::Available(found) = std::mem::replace(&mut self.updater, Updater::Idle) {
                self.background(
                    ui.ctx(),
                    "Downloading…",
                    move || match update::download(&found).and_then(|path| update::install(&path)) {
                        Ok(next) => Updater::Done(next.into()),
                        Err(message) => Updater::Failed(message),
                    },
                );
            }
        }
    }
    fn settings_body(&mut self, ui: &mut egui::Ui) {
        let accent_icon = self.symbol_thumb(ui.ctx(), &["paintpalette.fill", "paintpalette"]);
        let window_icon = self.symbol_thumb(ui.ctx(), &["macwindow", "rectangle.on.rectangle"]);
        let copy_icon = self.symbol_thumb(ui.ctx(), &["doc.on.doc", "document.on.document"]);
        ui.add_space(24.);
        ui.label(RichText::new("Settings").size(24.).strong());
        ui.weak("SFSymbols · By night");
        ui.add_space(20.);
        card(ui, |ui| {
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
                        let ice =
                            accent_choice(ui, self.prefs.accent == Accent::Ice, Accent::Ice, "Ice");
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
            card(ui, |ui| {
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
        card(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("Motion").size(15.).strong());
            ui.add_space(4.);
            let response = switch(
                ui,
                &mut self.prefs.reduce_motion,
                "Reduce motion",
                self.prefs.accent,
            );
            ui.weak(
                "Turns off interface transitions and stops animations from starting on their own.",
            );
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
        ui.add_space(10.);
        card(ui, |ui| {
            ui.set_min_width(ui.available_width());
            self.updates(ui);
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
        let key = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl+"
        };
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
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.);
        let i = &self.catalog.icons[self.selected];
        let name = i.name;
        let category = i.category();
        let since = i.since;
        let restricted = i.restricted();
        let favorite = self.prefs.favorites.contains(name);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (star, color, label) = if favorite {
                    ("★", theme::WARNING, "Remove from favorites")
                } else {
                    ("☆", theme::TEXT_SECONDARY, "Add to favorites")
                };
                let button = egui::Button::new(RichText::new(star).size(18.).color(color))
                    .frame(false)
                    .min_size(Vec2::splat(30.));
                let response = ui.add(button).on_hover_text(label);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
                });
                if response.clicked() {
                    self.toggle_favorite(self.selected);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(name).size(18.).strong()).wrap());
                });
            });
        });
        ui.label(
            RichText::new(format!("{category}  ·  {since}"))
                .size(12.)
                .color(theme::TEXT_SECONDARY),
        );
        if self.page == Page::Library {
            let width = ui.available_width();
            let side = width.min(240.);
            let (card, _) = ui.allocate_exact_size(Vec2::new(width, side), Sense::hover());
            ui.painter()
                .rect_filled(card, f32::from(theme::RADIUS_LARGE), theme::SUNKEN);
            let m = if self.playing || self.progress > 0. {
                self.motion
            } else {
                rest()
            };
            let r = Rect::from_center_size(card.center(), Vec2::splat(side - 24.));
            self.frame(ui, r, self.selected, m, self.progress);
        }
        let copy_icon = self.symbol_thumb(ui.ctx(), &["doc.on.doc", "document.on.document"]);
        let svg_icon = self.symbol_thumb(
            ui.ctx(),
            &["curlybraces", "chevron.left.forwardslash.chevron.right"],
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.);
            if action_button(ui, "Copy name", copy_icon.as_ref(), true).clicked() {
                ui.ctx().copy_text(name.into());
                self.notice = "Symbol name copied".into();
            }
            if action_button(ui, "Copy SVG", svg_icon.as_ref(), !restricted).clicked() {
                let style = self.style;
                if let Some(g) = self.get_glyph(self.selected) {
                    ui.ctx().copy_text(g.svg(style, 128));
                    self.notice = "SVG copied".into();
                }
            }
        });
        if restricted {
            ui.colored_label(
                theme::WARNING,
                "Restricted Apple symbol; inspect usage terms.",
            );
        }
        if self.page == Page::Library {
            ui.separator();
            self.playback_controls(ui);
            ui.separator();
            egui::CollapsingHeader::new("Appearance").show(ui, |ui| {
                self.style_controls(ui);
            });
            egui::CollapsingHeader::new("Animation settings").show(ui, |ui| {
                self.motion_controls(ui);
            });
        }
        let variants = self.catalog.variants(name);
        if !variants.is_empty() {
            ui.separator();
            ui.label(RichText::new("Variants").strong());
            for n in variants {
                if ui.link(n).clicked() {
                    if let Some(&i) = self.icon_indices.get(n) {
                        self.selected = i;
                        self.progress = 0.;
                    }
                }
            }
        }
        if let Some(g) = self.get_glyph(self.selected) {
            let detail = format!(
                "{} layers  ·  {} animation groups{}",
                g.layers.len(),
                g.groups,
                if g.exact {
                    "  ·  annotated"
                } else {
                    "  ·  merged"
                }
            );
            ui.separator();
            ui.label(
                RichText::new(detail)
                    .size(11.5)
                    .color(theme::TEXT_SECONDARY),
            );
        }
        ui.add_space(12.);
    }
    fn library(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.);
        let title = if self.only_favorites {
            "Favorites"
        } else if self.category == 0 {
            "All Symbols"
        } else {
            categories()
                .lines()
                .nth(self.category)
                .unwrap_or("All Symbols")
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(24.).strong());
            ui.label(RichText::new(format!("{}", self.results.len())).color(theme::TEXT_SECONDARY));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().slider_width = 100.;
                ui.add(egui::Slider::new(&mut self.prefs.tile, 104.0..=168.0).show_value(false))
                    .on_hover_text("Grid size");
                ui.label(RichText::new("Size").size(12.).color(theme::TEXT_SECONDARY));
            });
        });
        ui.add_space(2.);
        let search_icon = self.symbol_thumb(ui.ctx(), &["magnifyingglass"]);
        let browse_icon = self.symbol_thumb(ui.ctx(), sidebar_icon_names("All Symbols"));
        let clear_icon = self.symbol_thumb(ui.ctx(), &["xmark.circle.fill", "xmark"]);
        let copy_icon = self.symbol_thumb(ui.ctx(), &["doc.on.doc", "document.on.document"]);
        let studio_icon = self.symbol_thumb(ui.ctx(), &["sparkles", "play.rectangle.fill"]);
        let (changed, cleared) = egui::Frame::new()
            .fill(Color32::from_rgb(25, 26, 31))
            .stroke(Stroke::new(1_f32, Color32::from_rgb(48, 50, 57)))
            .corner_radius(egui::CornerRadius::same(theme::RADIUS_LARGE))
            .inner_margin(egui::Margin::symmetric(12, 7))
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
        ui.add_space(4.);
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
                            theme::HOVER
                        } else {
                            theme::FAINT
                        };
                        let radius = egui::CornerRadius::same(theme::RADIUS_LARGE);
                        ui.painter().rect_filled(r, radius, color);
                        if selected {
                            ui.painter().rect_stroke(
                                r,
                                radius,
                                ui.visuals().selection.stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                        theme::focus_ring(ui, &response, r, theme::RADIUS_LARGE);
                        let name = self.catalog.icons[id].name;
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                true,
                                selected,
                                name,
                            )
                        });
                        let side = (h - 36.).min(w - 20.);
                        let icon_rect = Rect::from_center_size(
                            Pos2::new(r.center().x, r.top() + side / 2. + 10.),
                            Vec2::splat(side),
                        );
                        if selected && (self.playing || self.progress > 0.) {
                            self.frame(ui, icon_rect, id, self.motion, self.progress);
                        } else if let Some(t) = self.thumb(ui.ctx(), id) {
                            preview(ui.painter(), icon_rect, &t);
                            self.live.push(t);
                        }
                        let ink = if selected {
                            theme::TEXT
                        } else {
                            theme::TEXT_SECONDARY
                        };
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            name.to_string(),
                            FontId::proportional(11.5),
                            ink,
                        );
                        job.wrap = egui::text::TextWrapping::truncate_at_width(w - 16.);
                        let galley = ui.painter().layout_job(job);
                        ui.painter().galley(
                            Pos2::new(
                                r.center().x - galley.size().x / 2.,
                                r.bottom() - 9. - galley.size().y,
                            ),
                            galley,
                            ink,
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
        let copy_icon = self.symbol_thumb(ui.ctx(), &["doc.on.doc", "document.on.document"]);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(14.);
                let width = ui.available_width();
                let height = (ui.ctx().screen_rect().height() * 0.38).clamp(200., 340.);
                let (card, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
                ui.painter()
                    .rect_filled(card, f32::from(theme::RADIUS_LARGE), theme::SUNKEN);
                let motion = if self.playing || self.progress > 0. {
                    self.motion
                } else {
                    rest()
                };
                let side = (height - 40.).min(width - 24.);
                let r = Rect::from_center_size(card.center(), Vec2::splat(side));
                self.frame(ui, r, self.selected, motion, self.progress);
                ui.add_space(4.);
                self.playback_controls(ui);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Effects").size(15.).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(ui, "Copy Rust code", copy_icon.as_ref(), true).clicked() {
                            ui.ctx().copy_text(
                                self.motion
                                    .rust_snippet(self.catalog.icons[self.selected].name),
                            );
                            self.notice = "Animation code copied".into();
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(8.);
                    for effect in Effect::ALL
                        .into_iter()
                        .filter(|effect| *effect != Effect::None)
                    {
                        let fill = if self.motion.effect == effect {
                            self.prefs.accent.selection_fill()
                        } else {
                            theme::CONTROL
                        };
                        let chip = egui::Button::new(effect.label()).fill(fill);
                        if ui.add_sized([132., 32.], chip).clicked() {
                            self.motion.effect = effect;
                            self.progress = 0.;
                            self.playing = true;
                            self.last = Instant::now();
                            ui.ctx().request_repaint();
                        }
                    }
                });
                ui.add_space(8.);
                egui::CollapsingHeader::new("Animation settings")
                    .id_salt("studio-motion")
                    .show(ui, |ui| self.motion_controls(ui));
            });
    }
    fn toast(&self, ctx: &egui::Context) {
        if self.notice.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::new("toast"))
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0., -18.))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.add(egui::Label::new(self.notice.as_str()).extend());
                });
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
        if let Updater::Busy(_, result) = &self.updater {
            if let Ok(next) = result.try_recv() {
                self.updater = next;
            }
        }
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
                    .fill(theme::BACKGROUND)
                    .inner_margin(egui::Margin::symmetric(8, 8)),
            )
            .show(ctx, |ui| {
                self.toolbar(ui);
            });
        if self.page != Page::Settings {
            egui::SidePanel::left("sidebar")
                .default_width(188.)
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
        self.toast(ctx);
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
