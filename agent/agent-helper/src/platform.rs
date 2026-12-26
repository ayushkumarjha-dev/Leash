//! Windows 11 helpers: HKCU Run start-up registration and non-blocking toast notifications.

#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const VALUE_NAME: &str = "LaptopControlHelper";

pub fn is_startup_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("reg")
            .args(["query", RUN_KEY, "/v", VALUE_NAME])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn set_startup_enabled(enable: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if enable {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let quoted = format!("\"{}\" --background", exe.display());
            let out = std::process::Command::new("reg")
                .args([
                    "add", RUN_KEY, "/v", VALUE_NAME, "/t", "REG_SZ", "/d", &quoted, "/f",
                ])
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        } else {
            let out = std::process::Command::new("reg")
                .args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"])
                .output()
                .map_err(|e| e.to_string())?;
            // Exit code 1 can simply mean the value was already absent.
            if out.status.success() || out.status.code() == Some(1) {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enable;
        Err("startup toggle is only supported on Windows".to_string())
    }
}

/// Shows a Windows toast notification on a detached background thread.
/// Text is XML-escaped and passed via environment variables (no script injection).
pub fn show_toast_notification(title: &str, body: &str) {
    #[cfg(target_os = "windows")]
    {
        let title = xml_escape(title);
        let body = xml_escape(body);
        std::thread::spawn(move || {
            let script = r#"
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] | Out-Null
$xml = New-Object Windows.Data.Xml.Dom.XmlDocument
$t = $env:LC_TOAST_TITLE
$b = $env:LC_TOAST_BODY
$xml.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$t</text><text>$b</text></binding></visual></toast>")
$toast = New-Object Windows.UI.Notifications.ToastNotification $xml
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Leash.Desktop').Show($toast)
"#;
            let _ = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
                .env("LC_TOAST_TITLE", title)
                .env("LC_TOAST_BODY", body)
                .output();
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, body);
    }
}

pub fn reduced_motion_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        extern "system" {
            fn SystemParametersInfoW(
                ui_action: u32,
                ui_param: u32,
                pv_param: *mut i32,
                f_win_ini: u32,
            ) -> i32;
        }
        let mut enabled: i32 = 1;
        unsafe {
            // SPI_GETCLIENTAREAANIMATION = 0x1042
            if SystemParametersInfoW(0x1042, 0, &mut enabled, 0) != 0 {
                return enabled == 0;
            }
        }
    }
    false
}

#[cfg(target_os = "windows")]
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
