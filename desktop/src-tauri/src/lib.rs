mod camera;
mod ipc_client;
mod platform;

use ipc_client::{HelperStateDto, IpcClient};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

#[tauri::command]
fn fetch_state() -> Result<HelperStateDto, String> {
    IpcClient::new().fetch_state()
}

#[tauri::command]
fn save_relay(relay_url: String, relay_token: String) -> Result<HelperStateDto, String> {
    let client = IpcClient::new();
    client.update_relay(&relay_url, &relay_token)?;
    client.fetch_state()
}

#[tauri::command]
fn refresh_qr() -> Result<HelperStateDto, String> {
    let client = IpcClient::new();
    client.refresh_pairing()?;
    client.fetch_state()
}

#[tauri::command]
fn revoke_device(device_id: String) -> Result<HelperStateDto, String> {
    let client = IpcClient::new();
    client.revoke_device(&device_id)?;
    client.fetch_state()
}

#[tauri::command]
fn update_settings(paused: Option<bool>, camera_enabled: Option<bool>) -> Result<HelperStateDto, String> {
    let client = IpcClient::new();
    client.update_settings(paused, camera_enabled)?;
    client.fetch_state()
}

#[tauri::command]
fn get_startup_enabled() -> bool {
    platform::is_startup_enabled()
}

#[tauri::command]
fn set_startup_enabled(enable: bool) -> Result<bool, String> {
    platform::set_startup_enabled(enable)?;
    Ok(platform::is_startup_enabled())
}

fn spawn_session_worker() {
    std::thread::spawn(|| {
        let client = IpcClient::new();
        loop {
            if let Ok((maybe_job, lock_screen)) = client.poll_pending_camera() {
                if lock_screen {
                    platform::show_toast_notification(
                        "Leash: workstation locked",
                        "Locked from your paired Android phone",
                    );
                    #[cfg(target_os = "windows")]
                    {
                        let _ = std::process::Command::new("rundll32.exe")
                            .args(["user32.dll,LockWorkStation"])
                            .spawn();
                    }
                }
                if let Some(job) = maybe_job {
                    let notice_title = if job.source == "wrong_password" {
                        "Leash: wrong password photo"
                    } else {
                        "Leash: photo requested"
                    };
                    platform::show_toast_notification(notice_title, &job.note);
                    match camera::capture_single_jpeg() {
                        Ok(jpeg) => {
                            let _ = client.upload_photo(
                                &job.request_id,
                                &job.source,
                                &job.note,
                                true,
                                &jpeg,
                            );
                        }
                        Err(reason) => {
                            let _ = client.report_camera_failed(&job.request_id, &reason);
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let start_in_background = std::env::args().any(|a| a == "--background");

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            fetch_state,
            save_relay,
            refresh_qr,
            revoke_device,
            update_settings,
            get_startup_enabled,
            set_startup_enabled
        ])
        .setup(move |app| {
            spawn_session_worker();

            if start_in_background {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            let show_item = MenuItem::with_id(app, "show", "Open Leash Dashboard", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Leash", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            TrayIconBuilder::new()
                .menu(&menu)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                })
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Leash Tauri application");
}
