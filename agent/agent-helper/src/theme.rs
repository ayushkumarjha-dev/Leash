//! Leash warm-ivory & ink editorial palette for the Windows tray helper.

use egui::{Color32, Stroke, Visuals};

pub const BG: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xF5); // #faf9f5 canvas
pub const SURFACE: Color32 = Color32::from_rgb(0xF5, 0xF4, 0xED); // #f5f4ed oat card
pub const RAISED: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xDC); // #e8e6dc strong surface
pub const OUTLINE: Color32 = Color32::from_rgb(0xDE, 0xDC, 0xD1); // #dedcd1 hairline
pub const PRIMARY: Color32 = Color32::from_rgb(0x14, 0x14, 0x13); // #141413 ink
pub const PRIMARY_CONTAINER: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xDC);
pub const SUCCESS: Color32 = Color32::from_rgb(0x1F, 0x6E, 0x43);
pub const SUCCESS_CONTAINER: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xDC);
pub const WARNING: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x00);
pub const WARNING_CONTAINER: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xDC);
pub const DANGER: Color32 = Color32::from_rgb(0xB3, 0x26, 0x1E);
pub const DANGER_CONTAINER: Color32 = Color32::from_rgb(0xF5, 0xE8, 0xE6);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0x14, 0x14, 0x13); // #141413 ink
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x5E, 0x5D, 0x59); // #5e5d59 muted

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::light();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BG;
    visuals.faint_bg_color = RAISED;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.selection.bg_fill = RAISED;
    visuals.selection.stroke = Stroke::new(1.0_f32, PRIMARY);

    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, OUTLINE);
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(16.0);

    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, OUTLINE);
    visuals.widgets.inactive.rounding = egui::Rounding::same(10.0);

    visuals.widgets.hovered.bg_fill = RAISED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, PRIMARY);
    visuals.widgets.hovered.rounding = egui::Rounding::same(10.0);

    visuals.widgets.active.bg_fill = RAISED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, PRIMARY);
    visuals.widgets.active.rounding = egui::Rounding::same(10.0);

    ctx.set_visuals(visuals);
}
