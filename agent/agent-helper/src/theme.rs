//! Leash warm-ivory & ink design system and typography for the Windows desktop app.

use egui::{Color32, FontData, FontDefinitions, FontFamily, Rounding, Stroke, Visuals};

pub const BG: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xF5); // #faf9f5 canvas
pub const SURFACE: Color32 = Color32::from_rgb(0xF5, 0xF4, 0xED); // #f5f4ed oat card
pub const RAISED: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xDC); // #e8e6dc strong surface
pub const OUTLINE: Color32 = Color32::from_rgb(0xDE, 0xDC, 0xD1); // #dedcd1 hairline
pub const STRONG_OUTLINE: Color32 = Color32::from_rgb(0xC2, 0xC0, 0xB6); // #c2c0b6 strong hairline
pub const INK: Color32 = Color32::from_rgb(0x14, 0x14, 0x13); // #141413 ink
pub const MUTED: Color32 = Color32::from_rgb(0x5E, 0x5D, 0x59); // #5e5d59 muted
pub const SUCCESS: Color32 = Color32::from_rgb(0x1F, 0x6E, 0x43);
pub const WARNING: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x00);
pub const DANGER: Color32 = Color32::from_rgb(0xB3, 0x26, 0x1E);
pub const DANGER_BG: Color32 = Color32::from_rgb(0xF5, 0xE8, 0xE6);

const INTER_REGULAR: &[u8] =
    include_bytes!("../../../android/app/src/main/res/font/inter_regular.ttf");
const INTER_BOLD: &[u8] =
    include_bytes!("../../../android/app/src/main/res/font/inter_bold.ttf");
const SOURCE_SERIF_4: &[u8] = include_bytes!("../../fonts/SourceSerif4.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../../fonts/JetBrainsMono.ttf");

pub fn bold_family() -> FontFamily {
    FontFamily::Name("inter_bold".into())
}

pub fn serif_family() -> FontFamily {
    FontFamily::Name("source_serif".into())
}

pub fn mono_family() -> FontFamily {
    FontFamily::Name("jetbrains_mono".into())
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("inter_regular".to_owned(), FontData::from_static(INTER_REGULAR));
    fonts
        .font_data
        .insert("inter_bold".to_owned(), FontData::from_static(INTER_BOLD));
    fonts
        .font_data
        .insert("source_serif".to_owned(), FontData::from_static(SOURCE_SERIF_4));
    fonts
        .font_data
        .insert("jetbrains_mono".to_owned(), FontData::from_static(JETBRAINS_MONO));

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter_regular".to_owned());
    fonts
        .families
        .insert(bold_family(), vec!["inter_bold".to_owned(), "inter_regular".to_owned()]);
    fonts
        .families
        .insert(serif_family(), vec!["source_serif".to_owned(), "inter_regular".to_owned()]);
    fonts
        .families
        .insert(mono_family(), vec!["jetbrains_mono".to_owned(), "inter_regular".to_owned()]);
    ctx.set_fonts(fonts);

    let mut visuals = Visuals::light();
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = Color32::WHITE;
    visuals.faint_bg_color = RAISED;
    visuals.override_text_color = Some(INK);
    visuals.selection.bg_fill = RAISED;
    visuals.selection.stroke = Stroke::new(1.5_f32, INK);

    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, OUTLINE);
    visuals.widgets.noninteractive.rounding = Rounding::same(16.0);

    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, STRONG_OUTLINE);
    visuals.widgets.inactive.rounding = Rounding::same(10.0);

    visuals.widgets.hovered.bg_fill = RAISED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, INK);
    visuals.widgets.hovered.rounding = Rounding::same(10.0);

    visuals.widgets.active.bg_fill = RAISED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, INK);
    visuals.widgets.active.rounding = Rounding::same(10.0);

    ctx.set_visuals(visuals);
}
