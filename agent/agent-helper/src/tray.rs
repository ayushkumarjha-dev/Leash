//! Dynamic RGBA icon generators for the Windows system tray icon.

use tray_icon::Icon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayStatus {
    Online,
    Paused,
    Offline,
}

impl TrayStatus {
    pub fn dot_rgb(self) -> [u8; 3] {
        match self {
            TrayStatus::Online => [0x3D, 0xDC, 0x97],
            TrayStatus::Paused => [0xFF, 0xB8, 0x4D],
            TrayStatus::Offline => [0xFF, 0x5C, 0x6C],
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

/// Generates a crisp 32x32 RGBA laptop-themed tray icon with a colored status dot.
pub fn build_tray_icon(status: TrayStatus) -> Icon {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    let primary = [0x4Du8, 0xA3, 0xFF];
    let surface = [0x14u8, 0x1B, 0x23];
    let dot = status.dot_rgb();

    let set_px = |buf: &mut [u8], x: usize, y: usize, rgb: [u8; 3], a: u8| {
        if x < SIZE && y < SIZE {
            let i = (y * SIZE + x) * 4;
            buf[i] = rgb[0];
            buf[i + 1] = rgb[1];
            buf[i + 2] = rgb[2];
            buf[i + 3] = a;
        }
    };

    // Rounded dark background tile
    for y in 2..30 {
        for x in 2..30 {
            let dx = if x < 6 { 6 - x } else if x > 25 { x - 25 } else { 0 };
            let dy = if y < 6 { 6 - y } else if y > 25 { y - 25 } else { 0 };
            if dx * dx + dy * dy <= 16 {
                set_px(&mut rgba, x, y, surface, 255);
            }
        }
    }

    // Laptop screen border
    for x in 6..26 {
        set_px(&mut rgba, x, 8, primary, 255);
        set_px(&mut rgba, x, 9, primary, 255);
        set_px(&mut rgba, x, 19, primary, 255);
        set_px(&mut rgba, x, 20, primary, 255);
    }
    for y in 8..21 {
        set_px(&mut rgba, 6, y, primary, 255);
        set_px(&mut rgba, 7, y, primary, 255);
        set_px(&mut rgba, 24, y, primary, 255);
        set_px(&mut rgba, 25, y, primary, 255);
    }

    // Laptop base line
    for x in 4..28 {
        set_px(&mut rgba, x, 23, primary, 255);
        set_px(&mut rgba, x, 24, primary, 255);
    }

    // Status dot in top-right corner
    let cx = 24i32;
    let cy = 8i32;
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let d2 = (x - cx) * (x - cx) + (y - cy) * (y - cy);
            if d2 <= 20 {
                set_px(&mut rgba, x as usize, y as usize, dot, 255);
            } else if d2 <= 30 {
                set_px(&mut rgba, x as usize, y as usize, surface, 255);
            }
        }
    }

    Icon::from_rgba(rgba, SIZE as u32, SIZE as u32).expect("valid 32x32 tray icon")
}
