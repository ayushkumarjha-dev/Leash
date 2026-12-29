//! Leash warm-ivory & ink design system with WCAG 2.2 AA contrast tokens,
//! dark mode, Windows High Contrast palette mapping, accessible scrollbars,
//! and typography for the Windows desktop app.

use crate::platform;
use egui::{Color32, FontData, FontDefinitions, FontFamily, Rounding, Stroke, Visuals};

// Light palette tokens (aligned with shared design tokens).
pub const BG: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xF5); // #faf9f5 canvas
pub const SURFACE: Color32 = Color32::from_rgb(0xF5, 0xF4, 0xED); // #f5f4ed oat card
pub const RAISED: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xDC); // #e8e6dc strong surface
pub const OUTLINE: Color32 = Color32::from_rgb(0xDE, 0xDC, 0xD1); // #dedcd1 decorative divider
pub const CONTROL_BORDER: Color32 = Color32::from_rgb(0x7A, 0x79, 0x70); // #7a7970 (>=3.6:1 on light surfaces)
pub const INK: Color32 = Color32::from_rgb(0x14, 0x14, 0x13); // #141413 ink
pub const MUTED: Color32 = Color32::from_rgb(0x5E, 0x5D, 0x59); // #5e5d59 muted (>=5.27:1 on light surfaces)
pub const SUCCESS: Color32 = Color32::from_rgb(0x1F, 0x6E, 0x43); // #1f6e43
pub const WARNING: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x00); // #8a5a00
pub const DANGER: Color32 = Color32::from_rgb(0xB3, 0x26, 0x1E); // #b3261e
pub const DANGER_BG: Color32 = Color32::from_rgb(0xF5, 0xE8, 0xE6); // #f5e8e6
pub const ERROR_BORDER: Color32 = Color32::from_rgb(0x9E, 0x3C, 0x36); // #9e3c36 (>=3.4:1 on #f5e8e6)
pub const LOADING_BTN_BG: Color32 = Color32::from_rgb(0x30, 0x30, 0x2E); // #30302e opaque (12.55:1 w/ #faf9f5)

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub input_bg: Color32,
    pub outline: Color32,
    pub control_border: Color32,
    pub ink: Color32,
    pub on_ink: Color32,
    pub muted: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub danger_bg: Color32,
    pub error_border: Color32,
    pub focus_ring: Color32,
    pub loading_btn_bg: Color32,
    pub disabled_btn_bg: Color32,
    pub disabled_btn_fg: Color32,
}

impl Palette {
    pub fn light() -> Self {
        Self {
            bg: BG,
            surface: SURFACE,
            raised: RAISED,
            input_bg: Color32::WHITE,
            outline: OUTLINE,
            control_border: CONTROL_BORDER,
            ink: INK,
            on_ink: BG,
            muted: MUTED,
            success: SUCCESS,
            warning: WARNING,
            danger: DANGER,
            danger_bg: DANGER_BG,
            error_border: ERROR_BORDER,
            focus_ring: INK,
            loading_btn_bg: LOADING_BTN_BG,
            disabled_btn_bg: RAISED,
            disabled_btn_fg: MUTED,
        }
    }

    pub fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x14, 0x14, 0x13),
            surface: Color32::from_rgb(0x1E, 0x1E, 0x1C),
            raised: Color32::from_rgb(0x28, 0x28, 0x25),
            input_bg: Color32::from_rgb(0x19, 0x19, 0x17),
            outline: Color32::from_rgb(0x3B, 0x3A, 0x36),
            control_border: Color32::from_rgb(0x8E, 0x8C, 0x84), // >=4.5:1 on dark surfaces
            ink: Color32::from_rgb(0xFA, 0xF9, 0xF5),
            on_ink: Color32::from_rgb(0x14, 0x14, 0x13),
            muted: Color32::from_rgb(0xC2, 0xC0, 0xB6), // >=8.4:1 on dark surfaces
            success: Color32::from_rgb(0x6C, 0xD3, 0x98),
            warning: Color32::from_rgb(0xF6, 0xC8, 0x68),
            danger: Color32::from_rgb(0xFF, 0x9B, 0x93),
            danger_bg: Color32::from_rgb(0x38, 0x1B, 0x19),
            error_border: Color32::from_rgb(0xFF, 0x9B, 0x93),
            focus_ring: Color32::from_rgb(0xFA, 0xF9, 0xF5),
            loading_btn_bg: Color32::from_rgb(0xD8, 0xD6, 0xCC),
            disabled_btn_bg: Color32::from_rgb(0x28, 0x28, 0x25),
            disabled_btn_fg: Color32::from_rgb(0xC2, 0xC0, 0xB6),
        }
    }

    pub fn high_contrast() -> Self {
        // Win32 GetSysColor indices
        const COLOR_WINDOW: i32 = 5;
        const COLOR_WINDOWTEXT: i32 = 8;
        const COLOR_HIGHLIGHT: i32 = 13;
        const COLOR_HIGHLIGHTTEXT: i32 = 14;
        const COLOR_BTNFACE: i32 = 15;
        const COLOR_GRAYTEXT: i32 = 17;
        const COLOR_BTNTEXT: i32 = 18;

        let win_bg = sys_color_or(COLOR_WINDOW, Color32::BLACK);
        let win_fg = sys_color_or(COLOR_WINDOWTEXT, Color32::WHITE);
        let hi_bg = sys_color_or(COLOR_HIGHLIGHT, Color32::from_rgb(0x1A, 0xEB, 0xFF));
        let hi_fg = sys_color_or(COLOR_HIGHLIGHTTEXT, Color32::BLACK);
        let btn_bg = sys_color_or(COLOR_BTNFACE, Color32::BLACK);
        let btn_fg = sys_color_or(COLOR_BTNTEXT, Color32::WHITE);
        let muted_fg = sys_color_or(COLOR_GRAYTEXT, Color32::from_rgb(0x3F, 0xF2, 0x3F));

        Self {
            bg: win_bg,
            surface: btn_bg,
            raised: btn_bg,
            input_bg: win_bg,
            outline: win_fg,
            control_border: win_fg,
            ink: win_fg,
            on_ink: hi_fg,
            muted: btn_fg,
            success: win_fg,
            warning: hi_bg,
            danger: hi_bg,
            danger_bg: btn_bg,
            error_border: hi_bg,
            focus_ring: hi_bg,
            loading_btn_bg: hi_bg,
            disabled_btn_bg: btn_bg,
            disabled_btn_fg: muted_fg,
        }
    }
}

fn sys_color_or(index: i32, fallback: Color32) -> Color32 {
    platform::get_sys_color(index)
        .map(|(r, g, b)| Color32::from_rgb(r, g, b))
        .unwrap_or(fallback)
}

pub fn active_palette(ctx: &egui::Context, high_contrast: bool) -> Palette {
    if high_contrast {
        Palette::high_contrast()
    } else if ctx.system_theme() == Some(egui::Theme::Dark) {
        Palette::dark()
    } else {
        Palette::light()
    }
}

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

pub fn install_fonts(ctx: &egui::Context) {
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
}

pub fn apply_theme(ctx: &egui::Context, high_contrast: bool) {
    let p = active_palette(ctx, high_contrast);
    let mut visuals = if high_contrast || ctx.system_theme() == Some(egui::Theme::Dark) {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.input_bg;
    visuals.faint_bg_color = p.raised;
    visuals.override_text_color = Some(p.ink);
    visuals.selection.bg_fill = p.raised;
    visuals.selection.stroke = Stroke::new(1.5_f32, p.focus_ring);

    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.outline);
    visuals.widgets.noninteractive.rounding = Rounding::same(16.0);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.ink);

    visuals.widgets.inactive.bg_fill = p.surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.control_border);
    visuals.widgets.inactive.rounding = Rounding::same(10.0);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.ink);

    visuals.widgets.hovered.bg_fill = p.raised;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, p.focus_ring);
    visuals.widgets.hovered.rounding = Rounding::same(10.0);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, p.ink);

    visuals.widgets.active.bg_fill = p.raised;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.focus_ring);
    visuals.widgets.active.rounding = Rounding::same(10.0);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.ink);

    visuals.widgets.open.bg_fill = p.raised;
    visuals.widgets.open.bg_stroke = Stroke::new(1.5_f32, p.focus_ring);
    visuals.widgets.open.rounding = Rounding::same(10.0);

    let mut style = (*ctx.style()).clone();
    style.visuals = visuals;
    // Target size >= 28px height & 18px checkbox icon (`A11Y-DSK-09`).
    style.spacing.interact_size.y = 28.0;
    style.spacing.icon_width = 18.0;
    style.spacing.icon_width_inner = 10.0;
    // Accessible solid always-visible scrollbar (`A11Y-DSK-09`).
    let mut scroll = egui::style::ScrollStyle::solid();
    scroll.bar_width = 14.0;
    scroll.handle_min_length = 32.0;
    scroll.bar_inner_margin = 4.0;
    scroll.bar_outer_margin = 2.0;
    scroll.dormant_background_opacity = 0.25;
    scroll.active_background_opacity = 0.45;
    scroll.interact_background_opacity = 0.7;
    scroll.dormant_handle_opacity = 0.65;
    scroll.active_handle_opacity = 0.85;
    scroll.interact_handle_opacity = 1.0;
    style.spacing.scroll = scroll;
    ctx.set_style(style);
}
