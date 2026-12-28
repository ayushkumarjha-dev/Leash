//! System tray icon using the exact Leash logo (`assets/leash-32.rgba`)
//! with a compact status dot for Online / Paused / Offline.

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
            TrayStatus::Paused => [0xD9, 0x8A, 0x16],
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

/// Builds a crisp 32×32 Leash logo tray icon with a tiny bottom-right status dot.
pub fn build_tray_icon(status: TrayStatus) -> Icon {
    const SIZE: usize = 32;
    let mut rgba = LEASH_ICON_32_RGBA.to_vec();
    let dot = status.dot_rgb();
    let ring = [0xFAu8, 0xF9, 0xF5];

    let cx = 25i32;
    let cy = 25i32;
    for y in 18..SIZE as i32 {
        for x in 18..SIZE as i32 {
            let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
            let i = (y as usize * SIZE + x as usize) * 4;
            if d2 <= 16 {
                rgba[i] = dot[0];
                rgba[i + 1] = dot[1];
                rgba[i + 2] = dot[2];
                rgba[i + 3] = 255;
            } else if d2 <= 28 {
                rgba[i] = ring[0];
                rgba[i + 1] = ring[1];
                rgba[i + 2] = ring[2];
                rgba[i + 3] = 255;
            }
        }
    }

    Icon::from_rgba(rgba, SIZE as u32, SIZE as u32).expect("valid 32x32 Leash tray icon")
}
