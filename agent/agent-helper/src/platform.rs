//! Windows 11 helpers: non-blocking toast notifications and reduced-motion check.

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
