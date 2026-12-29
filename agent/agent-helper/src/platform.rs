//! Windows 11 helpers: hardened System32 path resolution, DLL search hardening,
//! zeroization, direct Win32 LockWorkStation, verified rate-limited toast notices,
//! reduced-motion, High Contrast palette queries, and capture exclusion.

use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{compiler_fence, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TOAST_COOLDOWN: Duration = Duration::from_secs(5);
static LAST_ACTIVITY_TOAST: Mutex<Option<Instant>> = Mutex::new(None);
static TOAST_LOCK: Mutex<()> = Mutex::new(());

/// Overwrites a byte slice using volatile writes + compiler fence so the optimizer
/// cannot elide secret wiping before drop.
pub fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        unsafe {
            std::ptr::write_volatile(b, 0u8);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

/// Zeroizes the underlying UTF-8 bytes of a `String` and clears it.
pub fn zeroize_string(s: &mut String) {
    // SAFETY: writing ASCII NUL bytes keeps valid UTF-8 before clear().
    unsafe {
        let bytes = s.as_bytes_mut();
        zeroize_bytes(bytes);
    }
    s.clear();
}

/// Restricts default DLL loading strictly to `%SystemRoot%\System32`.
pub fn harden_dll_search_order() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn SetDefaultDllDirectories(directory_flags: u32) -> i32;
        }
        const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
        unsafe {
            let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        }
    }
}

/// Returns the canonical absolute Windows System32 directory via `GetSystemDirectoryW`.
pub fn system32_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
        }
        let mut buf = vec![0u16; 260];
        let mut len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
        if len as usize >= buf.len() {
            buf.resize(len as usize + 1, 0);
            len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
        }
        if len > 0 && (len as usize) < buf.len() {
            let dir = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
            if dir.is_absolute() && dir.is_dir() {
                return Ok(dir);
            }
        }
        if let Ok(root) = std::env::var("SystemRoot") {
            let fallback = PathBuf::from(root).join("System32");
            if fallback.is_absolute() && fallback.is_dir() {
                return Ok(fallback);
            }
        }
        Err("Could not resolve Windows System32 directory.".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("System32 is only available on Windows.".to_string())
    }
}

/// Resolves an executable strictly inside `%SystemRoot%\System32`.
/// Accepts a bare filename (e.g. `"cmd.exe"`) or safe relative subpath
/// (e.g. `"WindowsPowerShell\\v1.0\\powershell.exe"`), rejecting traversal.
pub fn system32_exe(rel_path: &str) -> Result<PathBuf, String> {
    if rel_path.trim().is_empty() {
        return Err("Empty executable name.".to_string());
    }
    let rel = Path::new(rel_path);
    if rel.is_absolute() {
        return Err("Executable path must be relative to System32.".to_string());
    }
    for comp in rel.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err("Invalid path component in System32 executable.".to_string()),
        }
    }
    let full = system32_dir()?.join(rel);
    if !full.is_absolute() {
        return Err("Resolved System32 path is not absolute.".to_string());
    }
    Ok(full)
}

/// Locks the interactive Windows workstation directly via Win32 `LockWorkStation()`.
pub fn lock_workstation() -> bool {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        extern "system" {
            fn LockWorkStation() -> i32;
        }
        unsafe { LockWorkStation() != 0 }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Excludes or allows a top-level HWND from screen capture / screenshots (`SEC-45`).
/// Gracefully ignores errors on older Windows builds that do not support `WDA_EXCLUDEFROMCAPTURE`.
pub fn set_window_capture_excluded(hwnd: isize, exclude: bool) {
    #[cfg(target_os = "windows")]
    {
        if hwnd == 0 {
            return;
        }
        #[link(name = "user32")]
        extern "system" {
            fn SetWindowDisplayAffinity(hwnd: isize, dw_affinity: u32) -> i32;
        }
        const WDA_NONE: u32 = 0x0000_0000;
        const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
        unsafe {
            let _ = SetWindowDisplayAffinity(
                hwnd,
                if exclude {
                    WDA_EXCLUDEFROMCAPTURE
                } else {
                    WDA_NONE
                },
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (hwnd, exclude);
    }
}

/// Shows a rate-limited Windows toast notification (max 1 activity toast per 5 seconds)
/// and returns whether Windows actually accepted the notification.
pub fn show_toast_notification(title: &str, body: &str) -> bool {
    if !allow_activity_toast(Instant::now()) {
        return false;
    }
    show_toast_sync(title, body)
}

/// Shows a mandatory security toast notification (e.g. camera capture or remote lock)
/// synchronously and returns the real delivery status (`notice_shown`).
/// Serialized with a mutex so we never spawn unbounded PowerShell processes.
pub fn show_toast_notification_required(title: &str, body: &str) -> bool {
    if let Ok(mut guard) = LAST_ACTIVITY_TOAST.lock() {
        *guard = Some(Instant::now());
    }
    show_toast_sync(title, body)
}

fn allow_activity_toast(now: Instant) -> bool {
    let Ok(mut last) = LAST_ACTIVITY_TOAST.lock() else {
        return false;
    };
    if let Some(prev) = *last {
        if now.duration_since(prev) < TOAST_COOLDOWN {
            return false;
        }
    }
    *last = Some(now);
    true
}

fn show_toast_sync(title: &str, body: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let _serial = match TOAST_LOCK.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        let Ok(ps_exe) = system32_exe(r"WindowsPowerShell\v1.0\powershell.exe") else {
            return false;
        };
        let title_esc = xml_escape(title);
        let body_esc = xml_escape(body);
        let script = r#"
$ErrorActionPreference = 'Stop'
try {
    [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
    [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
    $xml = New-Object Windows.Data.Xml.Dom.XmlDocument
    $t = $env:LC_TOAST_TITLE
    $b = $env:LC_TOAST_BODY
    $xml.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$t</text><text>$b</text></binding></visual></toast>")
    $toast = New-Object Windows.UI.Notifications.ToastNotification $xml
    [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Leash.Desktop').Show($toast)
    Write-Output 'TOAST_OK'
} catch {
    exit 1
}
"#;
        match std::process::Command::new(ps_exe)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .env("LC_TOAST_TITLE", title_esc)
            .env("LC_TOAST_BODY", body_esc)
            .output()
        {
            Ok(out) => {
                out.status.success() && String::from_utf8_lossy(&out.stdout).contains("TOAST_OK")
            }
            Err(_) => false,
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, body);
        false
    }
}

#[cfg(target_os = "windows")]
#[link(name = "user32")]
extern "system" {
    fn SystemParametersInfoW(
        ui_action: u32,
        ui_param: u32,
        pv_param: *mut std::ffi::c_void,
        f_win_ini: u32,
    ) -> i32;
}

pub fn reduced_motion_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        let mut enabled: i32 = 1;
        unsafe {
            // SPI_GETCLIENTAREAANIMATION = 0x1042
            if SystemParametersInfoW(
                0x1042,
                0,
                &mut enabled as *mut i32 as *mut std::ffi::c_void,
                0,
            ) != 0
            {
                return enabled == 0;
            }
        }
    }
    false
}

/// Queries Windows High Contrast / Contrast Theme state via `SPI_GETHIGHCONTRAST`.
pub fn high_contrast_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct HighContrastW {
            cb_size: u32,
            dw_flags: u32,
            lpsz_default_scheme: *mut u16,
        }
        const SPI_GETHIGHCONTRAST: u32 = 0x0042;
        const HCF_HIGHCONTRASTON: u32 = 0x0000_0001;
        let mut hc = HighContrastW {
            cb_size: std::mem::size_of::<HighContrastW>() as u32,
            dw_flags: 0,
            lpsz_default_scheme: std::ptr::null_mut(),
        };
        unsafe {
            if SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                hc.cb_size,
                &mut hc as *mut HighContrastW as *mut std::ffi::c_void,
                0,
            ) != 0
            {
                return (hc.dw_flags & HCF_HIGHCONTRASTON) != 0;
            }
        }
    }
    false
}

/// Reads an RGB color from Windows `GetSysColor` for High Contrast theme mapping.
pub fn get_sys_color(index: i32) -> Option<(u8, u8, u8)> {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetSysColor(n_index: i32) -> u32;
        }
        let colorref = unsafe { GetSysColor(index) };
        let r = (colorref & 0xFF) as u8;
        let g = ((colorref >> 8) & 0xFF) as u8;
        let b = ((colorref >> 16) & 0xFF) as u8;
        Some((r, g, b))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = index;
        None
    }
}

/// Escapes XML special characters and strips XML 1.0 invalid control characters
/// (`\x00-\x08`, `\x0B`, `\x0C`, `\x0E-\x1F`, `\u{FFFE}`, `\u{FFFF}`) so toast XML
/// cannot be silently corrupted.
pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        if (code <= 0x08)
            || code == 0x0B
            || code == 0x0C
            || (0x0E..=0x1F).contains(&code)
            || code == 0xFFFE
            || code == 0xFFFF
        {
            continue;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Maps raw technical error messages (URLs, tokens, `ureq`, MSMF, COM errors)
/// into plain-language, non-sensitive recovery guidance.
pub fn sanitize_user_error(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("connection refused")
        || lower.contains("os error 10061")
        || lower.contains("cannot reach")
    {
        return "Cannot reach the Leash background service. Make sure Leash is running and try again.".to_string();
    }
    if lower.contains("timed out") || lower.contains("timeout") {
        return "The request timed out. Check your internet connection or background service and try again.".to_string();
    }
    if lower.contains("redirect") {
        return "Unexpected redirect from the background service was blocked for security.".to_string();
    }
    if lower.contains("too large") || lower.contains("size limit") {
        return "The background service returned an unexpectedly large response.".to_string();
    }
    if lower.contains("401") || lower.contains("unauthorized") || lower.contains("unlock") {
        return "Your session is locked or expired. Enter your 6-digit PIN to continue.".to_string();
    }
    if lower.contains("429") || lower.contains("locked") {
        return "Too many wrong PIN attempts. Wait for the countdown to finish before trying again.".to_string();
    }
    if lower.contains("token not found") || lower.contains("helper.token") {
        return "Background service credentials could not be found. Reinstall Leash or restart the service.".to_string();
    }
    if lower.contains("http://") || lower.contains("https://") || lower.contains("x-helper-token") || lower.contains("x-unlock-token") || lower.contains("127.0.0.1") {
        return "The request could not be completed by the background service. Check service status and try again.".to_string();
    }
    // Trim overly long technical details and strip control chars.
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .take(180)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "An unexpected error occurred. Please try again.".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeroize_wipes_bytes_and_string() {
        let mut bytes = vec![0x41u8, 0x42, 0x43, 0x7F];
        zeroize_bytes(&mut bytes);
        assert!(bytes.iter().all(|&b| b == 0));

        let mut secret = String::from("123456-super-secret");
        zeroize_string(&mut secret);
        assert!(secret.is_empty());
        assert_eq!(secret.len(), 0);
    }

    #[test]
    fn xml_escape_strips_invalid_controls_and_escapes_entities() {
        let input = "Hi\x00\x01\x08\x0B\x0C\x0E\x1F <tag attr=\"x\" & 'y'>\nline2\u{FFFE}\u{FFFF}";
        let escaped = xml_escape(input);
        assert_eq!(escaped, "Hi &lt;tag attr=&quot;x&quot; &amp; &apos;y&apos;&gt;\nline2");
        assert!(!escaped.chars().any(|c| {
            let code = c as u32;
            code <= 0x08 || code == 0x0B || code == 0x0C || (0x0E..=0x1F).contains(&code)
        }));
    }

    #[test]
    fn system32_exe_rejects_traversal_and_resolves_absolute() {
        assert!(system32_exe("").is_err());
        assert!(system32_exe(r"..\cmd.exe").is_err());
        assert!(system32_exe(r"C:\Windows\System32\cmd.exe").is_err());
        #[cfg(target_os = "windows")]
        {
            let p = system32_exe("cmd.exe").expect("cmd.exe path");
            assert!(p.is_absolute());
            assert!(p.to_string_lossy().to_ascii_lowercase().contains("system32"));
            assert!(p.to_string_lossy().to_ascii_lowercase().ends_with("cmd.exe"));
        }
    }

    #[test]
    fn sanitize_user_error_hides_urls_and_tokens() {
        let raw = "http://127.0.0.1:8444/internal/state failed with X-Helper-Token=abc123";
        let clean = sanitize_user_error(raw);
        assert!(!clean.contains("127.0.0.1"));
        assert!(!clean.contains("abc123"));
        assert!(!clean.contains("X-Helper-Token"));

        let refused = sanitize_user_error("transport error: connection refused (os error 10061)");
        assert!(refused.contains("background service"));
    }

    #[test]
    fn toast_rate_limiter_enforces_cooldown() {
        let t0 = Instant::now();
        if let Ok(mut last) = LAST_ACTIVITY_TOAST.lock() {
            *last = None;
        }
        assert!(allow_activity_toast(t0));
        assert!(!allow_activity_toast(t0 + Duration::from_secs(2)));
        assert!(allow_activity_toast(t0 + Duration::from_secs(6)));
    }
}
