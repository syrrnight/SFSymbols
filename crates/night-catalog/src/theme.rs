//! Design tokens and the shared egui style. Colors, radii and motion live here.
use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke, StrokeKind, Vec2};

pub const BACKGROUND: Color32 = Color32::from_rgb(26, 27, 29);
pub const CHROME: Color32 = Color32::from_rgb(32, 33, 35);
pub const PANE: Color32 = Color32::from_rgb(20, 21, 23);
pub const SUNKEN: Color32 = Color32::from_rgb(18, 19, 21);
pub const FAINT: Color32 = Color32::from_rgb(36, 37, 40);
pub const SURFACE: Color32 = Color32::from_rgb(31, 32, 34);
pub const CONTROL: Color32 = Color32::from_rgb(44, 45, 48);
pub const HOVER: Color32 = Color32::from_rgb(51, 52, 56);
pub const SEPARATOR: Color32 = Color32::from_rgb(59, 60, 63);
pub const TEXT: Color32 = Color32::from_rgb(234, 234, 236);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(165, 166, 171);
pub const WARNING: Color32 = Color32::from_rgb(255, 159, 10);
pub const DANGER: Color32 = Color32::from_rgb(190, 34, 44);

pub const RADIUS_SMALL: u8 = 6;
pub const RADIUS: u8 = 8;
pub const RADIUS_LARGE: u8 = 12;

/// Seconds for hover, selection and switch transitions.
pub const MOTION: f32 = 0.14;
/// Width of the invisible resize border around the frameless window.
const RESIZE_MARGIN: f32 = 5.;

pub fn apply(
    ctx: &egui::Context,
    selection: Color32,
    accent: Color32,
    hyperlink: Color32,
    reduce_motion: bool,
) {
    let mut s = (*ctx.style()).clone();
    s.spacing.item_spacing = Vec2::new(8., 8.);
    s.spacing.button_padding = Vec2::new(10., 5.);
    s.animation_time = if reduce_motion { 0. } else { MOTION };
    s.visuals = egui::Visuals::dark();
    let v = &mut s.visuals;
    v.override_text_color = Some(TEXT);
    v.panel_fill = BACKGROUND;
    v.window_fill = SURFACE;
    v.extreme_bg_color = SUNKEN;
    v.faint_bg_color = FAINT;
    v.code_bg_color = FAINT;
    v.hyperlink_color = hyperlink;
    v.selection.bg_fill = selection;
    v.selection.stroke = Stroke::new(1_f32, accent);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, SEPARATOR);
    v.widgets.inactive.bg_fill = CONTROL;
    v.widgets.inactive.weak_bg_fill = CONTROL;
    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.active.bg_fill = selection;
    v.widgets.active.weak_bg_fill = selection;
    v.window_corner_radius = CornerRadius::same(RADIUS_LARGE);
    v.menu_corner_radius = CornerRadius::same(RADIUS);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(RADIUS);
    }
    ctx.set_style(s);
}

/// Prefer the platform's own interface typeface, read from the local system.
/// The bundled fonts stay as fallbacks, and are used alone if none is found.
pub fn load_system_font(ctx: &egui::Context) {
    let candidates: &[&str] = if cfg!(target_os = "macos") {
        &["/System/Library/Fonts/SFNS.ttf"]
    } else if cfg!(windows) {
        &["C:\\Windows\\Fonts\\segoeui.ttf"]
    } else {
        &[
            "/usr/share/fonts/truetype/inter/Inter-Regular.ttf",
            "/usr/share/fonts/inter/Inter-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        ]
    };
    let Some(bytes) = candidates.iter().find_map(|path| std::fs::read(path).ok()) else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("system".into(), egui::FontData::from_owned(bytes).into());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "system".into());
    ctx.set_fonts(fonts);
}

/// Keyboard focus indicator for the custom-painted controls.
pub fn focus_ring(ui: &egui::Ui, response: &egui::Response, rect: Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(2_f32, ui.visuals().selection.stroke.color),
            StrokeKind::Inside,
        );
    }
}

/// Frameless windows have no system resize border, so provide one.
/// macOS keeps its native frame and is excluded.
pub fn resize_border(ctx: &egui::Context) {
    use egui::viewport::ResizeDirection as Dir;
    use egui::CursorIcon as Cursor;
    if cfg!(target_os = "macos") {
        return;
    }
    let (screen, pointer, pressed, fixed) = ctx.input(|i| {
        (
            i.screen_rect(),
            i.pointer.hover_pos(),
            i.pointer.primary_pressed(),
            i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false),
        )
    });
    let Some(p) = pointer else {
        return;
    };
    if fixed {
        return;
    }
    let left = p.x <= screen.left() + RESIZE_MARGIN;
    let right = p.x >= screen.right() - RESIZE_MARGIN;
    let top = p.y <= screen.top() + RESIZE_MARGIN;
    let bottom = p.y >= screen.bottom() - RESIZE_MARGIN;
    let hit = match (left, right, top, bottom) {
        (true, _, true, _) => Some((Dir::NorthWest, Cursor::ResizeNorthWest)),
        (_, true, true, _) => Some((Dir::NorthEast, Cursor::ResizeNorthEast)),
        (true, _, _, true) => Some((Dir::SouthWest, Cursor::ResizeSouthWest)),
        (_, true, _, true) => Some((Dir::SouthEast, Cursor::ResizeSouthEast)),
        (true, ..) => Some((Dir::West, Cursor::ResizeWest)),
        (_, true, ..) => Some((Dir::East, Cursor::ResizeEast)),
        (_, _, true, _) => Some((Dir::North, Cursor::ResizeNorth)),
        (_, _, _, true) => Some((Dir::South, Cursor::ResizeSouth)),
        _ => None,
    };
    if let Some((direction, cursor)) = hit {
        ctx.set_cursor_icon(cursor);
        if pressed {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }
}
