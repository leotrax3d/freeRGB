//! Visual identity of the native GUI. Mirrors the design tokens of the former
//! Tauri/web desktop app (`apps/desktop/src/styles/globals.css`) so the native
//! client looks the same: black canvas, neutral surfaces, green accent.

use eframe::egui::{self, Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// `--color-bg`
pub const BG: Color32 = hex(0x000000);
/// `--color-surface`
pub const SURFACE: Color32 = hex(0x212121);
/// `--color-surface-raised`
pub const SURFACE_RAISED: Color32 = hex(0x303030);
/// `--color-surface-sunken`
pub const SURFACE_SUNKEN: Color32 = hex(0x171717);
/// `--color-border` (white at 8 %)
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
/// `--color-border-strong` (white at 16 %)
pub const BORDER_STRONG: Color32 = Color32::from_rgba_premultiplied(41, 41, 41, 41);
/// `--color-text`
pub const TEXT: Color32 = hex(0xececec);
/// `--color-text-muted`
pub const TEXT_MUTED: Color32 = hex(0xb4b4b4);
/// `--color-text-subtle`
pub const TEXT_SUBTLE: Color32 = hex(0x8f8f8f);
/// `--color-accent`
pub const ACCENT: Color32 = hex(0x10a37f);
/// Healthy/connected accent.
pub const GOOD: Color32 = ACCENT;
/// `--color-warning`
pub const WARN: Color32 = hex(0xf59e0b);
/// `--color-danger-text`
pub const BAD: Color32 = hex(0xf87171);
/// Translucent accent fill for selected areas.
pub const SELECTION: Color32 = Color32::from_rgba_premultiplied(4, 41, 32, 64);

/// `--radius-control`
pub const RADIUS_CONTROL: f32 = 10.0;
/// `--radius-card`
pub const RADIUS_CARD: f32 = 14.0;

/// Semibold Inter, used for headings and strong text (`font-semibold`).
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Embeds Inter (the web app's `--font-sans`), keeping egui's defaults as
/// fallback for symbols and scripts Inter lacks.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")).into(),
    );
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "inter".into());
    }
    let mut bold = vec!["inter-semibold".to_owned()];
    bold.extend(fallback);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), bold);
    ctx.set_fonts(fonts);
}

/// Installs the shared style on the egui context (call once on startup).
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    v.window_rounding = Rounding::same(RADIUS_CARD);
    v.menu_rounding = Rounding::same(RADIUS_CONTROL);
    v.extreme_bg_color = SURFACE_SUNKEN;
    v.faint_bg_color = SURFACE;
    v.code_bg_color = SURFACE_SUNKEN;
    v.hyperlink_color = hex(0x60a5fa);
    v.warn_fg_color = WARN;
    v.error_fg_color = BAD;
    v.override_text_color = None;
    // Slider fill (`bg-text` rail) and text selection share this colour.
    v.selection.bg_fill = Color32::from_rgba_premultiplied(160, 160, 160, 170);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    let radius = Rounding::same(RADIUS_CONTROL);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = SURFACE;
    w.noninteractive.weak_bg_fill = SURFACE;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MUTED);
    // bg_fill = slider thumbs / checkbox boxes (outlined by fg_stroke); weak_bg_fill = buttons.
    w.inactive.bg_fill = SURFACE_RAISED;
    w.inactive.weak_bg_fill = SURFACE_RAISED;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.5_f32, TEXT);
    w.hovered.bg_fill = hex(0x3a3a3a);
    w.hovered.weak_bg_fill = hex(0x3a3a3a);
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.hovered.expansion = 0.0;
    w.active.bg_fill = Color32::WHITE;
    w.active.weak_bg_fill = hex(0x3a3a3a);
    w.active.bg_stroke = Stroke::NONE;
    w.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.open.weak_bg_fill = SURFACE_RAISED;
    w.open.bg_stroke = Stroke::new(1.0_f32, BORDER_STRONG);
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        state.rounding = radius;
    }
    v.slider_trailing_fill = true;

    let mut style = egui::Style {
        visuals: v,
        ..Default::default()
    };
    // Type scale: caption 12 / small 13 / body 14 / title 16 / section 20 / page 28.
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(12.0)),
        (TextStyle::Body, FontId::proportional(14.0)),
        (TextStyle::Button, FontId::proportional(14.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
        (TextStyle::Heading, semibold(20.0)),
    ]
    .into();
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(16.0, 9.0);
    // 20 px row => 16 px slider thumb (`size-4`), 6 px rail (`h-1.5`).
    style.spacing.interact_size.y = 20.0;
    style.spacing.slider_rail_height = 6.0;
    style.spacing.combo_height = 300.0;
    ctx.set_style(style);
}
