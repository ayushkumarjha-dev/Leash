//! System tray icon using the exact Leash logo (`assets/leash-32.rgba`)
//! with a compact status badge differentiated by both color and shape
//! (solid dot = Online, pause bars = Paused, hollow ring = Offline) and
//! a dark outer outline so it remains crisp on Windows light taskbars.

use tray_icon::Icon;

const LEASH_ICON_32_RGBA: &[u8] = include_bytes!("../../assets/leash-32.rgba");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayStatus {
    Online,
    Paused,
    Offline,
}

impl TrayStatus {
    pub fn dot_rgb(self) -> [u8; 3] {
        match self {
            TrayStatus::Online => [0x1F, 0x9D, 0x5A],
            TrayStatus::Paused => [0xA6, 0x68, 0x00], // darkened >= 3.6:1 on #FAF9F5
            TrayStatus::Offline => [0xC9, 0x3B, 0x32],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TrayStatus::Online => "Online",
            TrayStatus::Paused => "Paused",
            TrayStatus::Offline => "Offline",
        }
    }
}

/// Builds a crisp 32×32 Leash logo tray icon with a shape-and-color status badge.
pub fn build_tray_icon(status: TrayStatus) -> Icon {
    const SIZE: usize = 32;
    let mut rgba = LEASH_ICON_32_RGBA.to_vec();
    let dot = status.dot_rgb();
    let inner_ring = [0xFAu8, 0xF9, 0xF5];
    let outer_border = [0x14u8, 0x14, 0x13];

    let cx = 24i32;
    let cy = 24i32;
    for y in 16..SIZE as i32 {
        for x in 16..SIZE as i32 {
            let dx = x - cx;
            let dy = y - cy;
            let d2 = dx * dx + dy * dy;
            let i = (y as usize * SIZE + x as usize) * 4;
            if d2 <= 25 {
                rgba[i] = dot[0];
                rgba[i + 1] = dot[1];
                rgba[i + 2] = dot[2];
                rgba[i + 3] = 255;
            } else if d2 <= 36 {
                rgba[i] = inner_ring[0];
                rgba[i + 1] = inner_ring[1];
                rgba[i + 2] = inner_ring[2];
                rgba[i + 3] = 255;
            } else if d2 <= 49 {
                rgba[i] = outer_border[0];
                rgba[i + 1] = outer_border[1];
                rgba[i + 2] = outer_border[2];
                rgba[i + 3] = 255;
            }
        }
    }

    // Add non-color shape cue inside the badge (`A11Y-DSK-10`).
    match status {
        TrayStatus::Online => {
            // Solid filled green dot (already painted).
        }
        TrayStatus::Paused => {
            // Two crisp vertical pause bars in ivory.
            for dy in -2..=2 {
                for dx in [-2i32, 2i32] {
                    let px = (cx + dx) as usize;
                    let py = (cy + dy) as usize;
                    let i = (py * SIZE + px) * 4;
                    rgba[i] = inner_ring[0];
                    rgba[i + 1] = inner_ring[1];
                    rgba[i + 2] = inner_ring[2];
                    rgba[i + 3] = 255;
                }
            }
        }
        TrayStatus::Offline => {
            // Hollow center / X cue in ivory.
            for d in -2..=2 {
                for (dx, dy) in [(d, d), (d, -d)] {
                    let px = (cx + dx) as usize;
                    let py = (cy + dy) as usize;
                    let i = (py * SIZE + px) * 4;
                    rgba[i] = inner_ring[0];
                    rgba[i + 1] = inner_ring[1];
                    rgba[i + 2] = inner_ring[2];
                    rgba[i + 3] = 255;
                }
            }
        }
    }

    Icon::from_rgba(rgba, SIZE as u32, SIZE as u32).expect("valid 32x32 Leash tray icon")
}
