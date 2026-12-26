//! Color palette & visual theme matching the Android Material 3 dark design system.

use egui::{Color32, Stroke, Visuals};

pub const BG: Color32 = Color32::from_rgb(0x0B, 0x0F, 0x14);
pub const SURFACE: Color32 = Color32::from_rgb(0x14, 0x1B, 0x23);
pub const RAISED: Color32 = Color32::from_rgb(0x1C, 0x25, 0x30);
pub const OUTLINE: Color32 = Color32::from_rgb(0x28, 0x33, 0x41);
pub const PRIMARY: Color32 = Color32::from_rgb(0x4D, 0xA3, 0xFF);
pub const PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0x17, 0x32, 0x4F);
pub const SUCCESS: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x97);
pub const SUCCESS_CONTAINER: Color32 = Color32::from_rgb(0x11, 0x35, 0x29);
pub const WARNING: Color32 = Color32::from_rgb(0xFF, 0xB8, 0x4D);
pub const WARNING_CONTAINER: Color32 = Color32::from_rgb(0x3B, 0x2B, 0x11);
pub const DANGER: Color32 = Color32::from_rgb(0xFF, 0x5C, 0x6C);
pub const DANGER_CONTAINER: Color32 = Color32::from_rgb(0x3D, 0x1A, 0x20);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xF2, 0xF5, 0xF8);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x9A, 0xA8, 0xB7);

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BG;
    visuals.faint_bg_color = RAISED;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = PRIMARY_CONTAINER;
    visuals.selection.stroke = Stroke::new(1.0_f32, PRIMARY);

    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, OUTLINE);
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(12.0);

    visuals.widgets.inactive.bg_fill = RAISED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, OUTLINE);
    visuals.widgets.inactive.rounding = egui::Rounding::same(12.0);

    visuals.widgets.hovered.bg_fill = PRIMARY_CONTAINER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, PRIMARY);
    visuals.widgets.hovered.rounding = egui::Rounding::same(12.0);

    visuals.widgets.active.bg_fill = PRIMARY;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, PRIMARY);
    visuals.widgets.active.rounding = egui::Rounding::same(12.0);

    ctx.set_visuals(visuals);
}

