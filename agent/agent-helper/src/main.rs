#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod ipc_client;
mod platform;
mod theme;
mod tray;
mod ui;

use chrono::{Local, TimeZone, Utc};
use eframe::egui;
use ipc_client::{HelperStateDto, IpcClient, PinVerifyDto};
use qrcode::QrCode;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const WAKE_PORT: u16 = 48445;
const LEASH_ICON_64_RGBA: &[u8] = include_bytes!("../../assets/leash-64.rgba");
use tray::{build_tray_icon, TrayStatus};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    ConnectingService,
    Terms,
    CloudAndPin,
    QrPairing,
    Connected,
    PinLock,
    Dashboard,
}

#[derive(Clone)]
pub struct PairedPhone {
    pub name: String,
    pub model: String,
    pub online: bool,
    pub last_seen_label: String,
    pub connection_label: String,
}

pub enum WorkerCommand {
    PollNow,
    AcceptTerms,
    SetupRelayAndPin {
        relay_url: String,
        relay_token: String,
        pin: String,
    },
    VerifyPin(String),
    RefreshQr,
    SetPaused(bool),
}

enum WorkerEvent {
    State(HelperStateDto),
    Disconnected(String),
    TermsResult(Result<(), String>),
    SetupResult(Result<(), String>),
    PinResult(Result<PinVerifyDto, String>),
    WakeToPin,
    TrayPause,
    TrayQuit,
    ActionError(String),
}

pub struct LeashApp {
    pub screen: Screen,
    pub screen_entered: Instant,
    pub reduced_motion: bool,
    pub service_connected: bool,
    pub service_error: Option<String>,
    pub laptop_name: String,
    pub status: TrayStatus,
    pub paused: bool,
    pub relay_url_input: String,
    pub relay_token_input: String,
    pub show_relay_token: bool,
    pub pin_input: String,
    pub pin_confirm_input: String,
    pub show_pin: bool,
    pub show_pin_confirm: bool,
    pub terms_checked: bool,
    pub submitting: bool,
    pub form_error: Option<String>,
    pub relay_status: String,
    pub relay_error: Option<String>,
    pub unlock_pin_input: String,
    pub show_unlock_pin: bool,
    pub unlock_focus_requested: bool,
    pub pin_failed_attempts: u32,
    pub pin_locked_until: i64,
    pub pin_error: Option<String>,
    pub initial_routed: bool,
    pub unlocked: bool,
    pub paired_phone: Option<PairedPhone>,
    pub qr_payload: String,
    pub qr_expires_at: i64,
    pub qr_matrix: Vec<bool>,
    pub qr_size: usize,
    pub last_rotated_for_exp: Option<i64>,
    pub last_seen_activity_id: Option<i64>,
    pub hide_on_start: bool,
    pub quitting: bool,
    pub cmd_tx: Sender<WorkerCommand>,
    evt_rx: Receiver<WorkerEvent>,
    tray_icon: Option<TrayIcon>,
}

impl LeashApp {
    fn new(cc: &eframe::CreationContext<'_>, start_in_background: bool) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        if start_in_background {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        let menu = Menu::new();
        let open_item = MenuItem::new("Open Leash", true, None);
        let pause_item = MenuItem::new("Pause remote access", true, None);
        let quit_item = MenuItem::new("Quit Leash", true, None);
        let _ = menu.append(&open_item);
        let _ = menu.append(&pause_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Leash · Connecting…")
            .with_icon(build_tray_icon(TrayStatus::Offline))
            .build()
            .ok();

        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();
        let open_menu_id = open_item.id().clone();
        let pause_menu_id = pause_item.id().clone();
        let quit_menu_id = quit_item.id().clone();
        spawn_wake_listener(evt_tx.clone(), cc.egui_ctx.clone());
        spawn_tray_menu_watcher(open_menu_id, pause_menu_id, quit_menu_id, evt_tx.clone(), cc.egui_ctx.clone());
        spawn_ipc_worker(cmd_rx, evt_tx, cc.egui_ctx.clone());

        Self {
            screen: Screen::ConnectingService,
            screen_entered: Instant::now(),
            reduced_motion: platform::reduced_motion_enabled(),
            service_connected: false,
            service_error: None,
            laptop_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows 11".to_string()),
            status: TrayStatus::Offline,
            paused: false,
            relay_url_input: String::new(),
            relay_token_input: String::new(),
            show_relay_token: false,
            pin_input: String::new(),
            pin_confirm_input: String::new(),
            show_pin: false,
            show_pin_confirm: false,
            terms_checked: false,
            submitting: false,
            form_error: None,
            relay_status: "idle".to_string(),
            relay_error: None,
            unlock_pin_input: String::new(),
            show_unlock_pin: false,
            unlock_focus_requested: false,
            pin_failed_attempts: 0,
            pin_locked_until: 0,
            pin_error: None,
            initial_routed: false,
            unlocked: false,
            paired_phone: None,
            qr_payload: String::new(),
            qr_expires_at: 0,
            qr_matrix: Vec::new(),
            qr_size: 0,
            last_rotated_for_exp: None,
            last_seen_activity_id: None,
            hide_on_start: start_in_background,
            quitting: false,
            cmd_tx,
            evt_rx,
            tray_icon,
        }
    }

    pub fn go_to(&mut self, screen: Screen) {
        if self.screen != screen {
            self.screen = screen;
            self.screen_entered = Instant::now();
            self.form_error = None;
            if screen == Screen::PinLock {
                self.unlock_focus_requested = true;
            }
        }
    }

    fn apply_service_state(&mut self, dto: HelperStateDto) {
        self.service_connected = true;
        self.service_error = None;
        self.laptop_name = dto.laptop_name;
        self.paused = dto.paused;
        self.relay_status = dto.relay_status;
        self.relay_error = dto.relay_error;
        self.pin_failed_attempts = dto.pin_failed_attempts;
        self.pin_locked_until = self.pin_locked_until.max(dto.pin_locked_until);

        if self.relay_url_input.is_empty() {
            if let Some(url) = &dto.relay_url {
                self.relay_url_input = url.clone();
            }
        }

        let now = Utc::now().timestamp();
        let conn_label = match dto.connection_type.as_str() {
            "cloud" => "Cloud relay",
            "local" => "Local Wi-Fi",
            _ => {
                if dto.relay_url.is_some() {
                    "Cloud relay (waiting for check-in)"
                } else {
                    "Local Wi-Fi (waiting for check-in)"
                }
            }
        };

        let incoming_phone = dto.paired_devices.into_iter().next().map(|d| {
            let online = now - d.last_seen <= 90;
            let model = if d.device_model.trim().is_empty() {
                "Android device".to_string()
            } else {
                d.device_model
            };
            PairedPhone {
                name: d.device_name,
                model,
                online,
                last_seen_label: format_last_seen(d.last_seen),
                connection_label: conn_label.to_string(),
            }
        });
        let had_phone = self.paired_phone.is_some();
        self.paired_phone = incoming_phone;

        if dto.qr_payload != self.qr_payload {
            self.qr_payload = dto.qr_payload;
            if self.qr_payload.is_empty() {
                self.qr_matrix.clear();
                self.qr_size = 0;
            } else {
                let (m, s) = encode_qr(&self.qr_payload);
                self.qr_matrix = m;
                self.qr_size = s;
            }
        }
        self.qr_expires_at = dto.qr_expires_at;

        // Route on initial load from persisted backend state.
        if !self.initial_routed {
            self.initial_routed = true;
            if dto.setup_complete && dto.pin_set && self.paired_phone.is_some() {
                self.go_to(Screen::PinLock);
            } else if !dto.terms_accepted {
                self.go_to(Screen::Terms);
            } else if !dto.pin_set || dto.relay_url.is_none() {
                self.go_to(Screen::CloudAndPin);
            } else if self.paired_phone.is_some() {
                self.unlocked = true;
                self.go_to(Screen::Dashboard);
            } else {
                self.go_to(Screen::QrPairing);
            }
        } else if self.screen == Screen::QrPairing && !had_phone && self.paired_phone.is_some() {
            self.unlocked = true;
            self.go_to(Screen::Connected);
        }

        // Notify via Windows toast when a brand-new activity entry arrives after initial load.
        if let Some(newest) = dto.recent_activity.first() {
            if let Some(prev_id) = self.last_seen_activity_id {
                if newest.id > prev_id {
                    platform::show_toast_notification(&newest.title, &newest.detail);
                }
            }
            self.last_seen_activity_id = Some(newest.id);
        }

        self.update_tray();
    }

    pub fn lock_to_pin_if_ready(&mut self) {
        if self.initial_routed && self.paired_phone.is_some() {
            self.unlocked = false;
            self.unlock_pin_input.clear();
            self.pin_error = None;
            self.go_to(Screen::PinLock);
        }
    }

    fn drain_worker_events(&mut self, ctx: &egui::Context) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::State(dto) => self.apply_service_state(dto),
                WorkerEvent::Disconnected(msg) => {
                    self.service_connected = false;
                    self.service_error = Some(msg);
                    self.update_tray();
                }
                WorkerEvent::TermsResult(Ok(())) => {
                    self.submitting = false;
                    self.go_to(Screen::CloudAndPin);
                }
                WorkerEvent::TermsResult(Err(err)) => {
                    self.submitting = false;
                    self.form_error = Some(err);
                }
                WorkerEvent::SetupResult(Ok(())) => {
                    self.submitting = false;
                    self.relay_token_input.clear();
                    self.pin_input.clear();
                    self.pin_confirm_input.clear();
                    self.go_to(Screen::QrPairing);
                }
                WorkerEvent::SetupResult(Err(err)) => {
                    self.submitting = false;
                    self.form_error = Some(err);
                }
                WorkerEvent::PinResult(Ok(res)) => {
                    self.submitting = false;
                    self.pin_failed_attempts = res.failed_attempts;
                    self.pin_locked_until = res.locked_until_unix;
                    if res.ok {
                        self.unlock_pin_input.clear();
                        self.pin_error = None;
                        self.unlocked = true;
                        self.go_to(Screen::Dashboard);
                    } else if res.retry_after_secs > 0 {
                        self.pin_error = Some(format!(
                            "Too many wrong attempts. Wait {} seconds before trying again.",
                            res.retry_after_secs
                        ));
                    } else {
                        let left = 5u32.saturating_sub(res.failed_attempts);
                        self.pin_error = Some(if left > 0 {
                            format!("Wrong PIN. {left} attempt(s) before lockout.")
                        } else {
                            "Wrong PIN. Try again.".to_string()
                        });
                    }
                }
                WorkerEvent::PinResult(Err(err)) => {
                    self.submitting = false;
                    self.pin_error = Some(err);
                }
                WorkerEvent::WakeToPin => {
                    self.hide_on_start = false;
                    self.lock_to_pin_if_ready();
                    show_leash_window_win32();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                WorkerEvent::TrayPause => {
                    if self.service_connected {
                        let _ = self.cmd_tx.send(WorkerCommand::SetPaused(!self.paused));
                    }
                }
                WorkerEvent::TrayQuit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                WorkerEvent::ActionError(err) => {
                    self.form_error = Some(err);
                }
            }
        }
    }

    fn update_tray(&mut self) {
        self.status = if !self.service_connected {
            TrayStatus::Offline
        } else if self.paused {
            TrayStatus::Paused
        } else {
            TrayStatus::Online
        };
        if let Some(icon) = &self.tray_icon {
            let _ = icon.set_icon(Some(build_tray_icon(self.status)));
            let label = if !self.service_connected {
                "Service offline"
            } else {
                self.status.label()
            };
            let _ = icon.set_tooltip(Some(format!("Leash · {label}")));
        }
    }
}

fn spawn_ipc_worker(
    cmd_rx: Receiver<WorkerCommand>,
    evt_tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    std::thread::spawn(move || {
        let client = IpcClient::new();
        let emit_state = |client: &IpcClient, tx: &Sender<WorkerEvent>, ctx: &egui::Context| {
            match client.fetch_state() {
                Ok(dto) => {
                    let _ = tx.send(WorkerEvent::State(dto));
                }
                Err(err) => {
                    let _ = tx.send(WorkerEvent::Disconnected(err));
                }
            }
            if let Ok((maybe_job, lock_screen)) = client.fetch_pending_capture() {
                if lock_screen {
                    platform::show_toast_notification(
                        "Leash: locking screen",
                        "Remote lock requested from your phone",
                    );
                    #[cfg(target_os = "windows")]
                    {
                        let _ = std::process::Command::new("rundll32.exe")
                            .args(["user32.dll,LockWorkStation"])
                            .status();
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
                            if let Err(err) = client.upload_photo(
                                &job.request_id,
                                &job.source,
                                &job.note,
                                true,
                                &jpeg,
                            ) {
                                let _ = tx.send(WorkerEvent::ActionError(err));
                            }
                        }
                        Err(reason) => {
                            let _ = client.report_camera_failed(&job.request_id, &reason);
                            let _ = tx.send(WorkerEvent::ActionError(format!(
                                "Camera capture failed: {reason}"
                            )));
                        }
                    }
                    if let Ok(dto) = client.fetch_state() {
                        let _ = tx.send(WorkerEvent::State(dto));
                    }
                }
            }
            ctx.request_repaint();
        };

        emit_state(&client, &evt_tx, &ctx);

        loop {
            match cmd_rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(WorkerCommand::PollNow) => emit_state(&client, &evt_tx, &ctx),
                Ok(WorkerCommand::AcceptTerms) => {
                    let res = client.accept_terms();
                    let _ = evt_tx.send(WorkerEvent::TermsResult(res));
                    emit_state(&client, &evt_tx, &ctx);
                }
                Ok(WorkerCommand::SetupRelayAndPin {
                    relay_url,
                    relay_token,
                    pin,
                }) => {
                    let res = client.setup_relay_and_pin(&relay_url, &relay_token, &pin);
                    let _ = evt_tx.send(WorkerEvent::SetupResult(res));
                    emit_state(&client, &evt_tx, &ctx);
                }
                Ok(WorkerCommand::VerifyPin(pin)) => {
                    let res = client.verify_pin(&pin);
                    let _ = evt_tx.send(WorkerEvent::PinResult(res));
                    ctx.request_repaint();
                }
                Ok(WorkerCommand::RefreshQr) => {
                    if let Err(err) = client.refresh_pairing() {
                        let _ = evt_tx.send(WorkerEvent::ActionError(err));
                    }
                    emit_state(&client, &evt_tx, &ctx);
                }
                Ok(WorkerCommand::SetPaused(paused)) => {
                    if let Err(err) = client.update_settings(Some(paused), None) {
                        let _ = evt_tx.send(WorkerEvent::ActionError(err));
                    }
                    emit_state(&client, &evt_tx, &ctx);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => emit_state(&client, &evt_tx, &ctx),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

fn format_last_seen(ts: i64) -> String {
    let diff = (Utc::now().timestamp() - ts).max(0);
    if diff < 30 {
        "Just now".to_string()
    } else if diff < 60 {
        format!("{diff}s ago")
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        let clock = Utc
            .timestamp_opt(ts, 0)
            .single()
            .map(|dt| dt.with_timezone(&Local).format("%I:%M %p").to_string())
            .unwrap_or_default();
        format!("{}h ago ({clock})", diff / 3600)
    } else {
        Utc.timestamp_opt(ts, 0)
            .single()
            .map(|dt| dt.with_timezone(&Local).format("%b %d, %I:%M %p").to_string())
            .unwrap_or_else(|| format!("{}d ago", diff / 86_400))
    }
}

fn encode_qr(payload: &str) -> (Vec<bool>, usize) {
    match QrCode::new(payload.as_bytes()) {
        Ok(code) => {
            let width = code.width();
            let colors = code.to_colors();
            let matrix = colors
                .into_iter()
                .map(|c| c == qrcode::Color::Dark)
                .collect();
            (matrix, width)
        }
        Err(_) => (vec![], 0),
    }
}

impl eframe::App for LeashApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_worker_events(ctx);

        if self.hide_on_start {
            self.hide_on_start = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            hide_leash_window_win32();
        }

        // Auto-rotate QR code once every 60 seconds when expired on the QR screen.
        if self.screen == Screen::QrPairing && self.service_connected && self.qr_expires_at > 0 {
            let now = Utc::now().timestamp();
            if now >= self.qr_expires_at && self.last_rotated_for_exp != Some(self.qr_expires_at) {
                self.last_rotated_for_exp = Some(self.qr_expires_at);
                let _ = self.cmd_tx.send(WorkerCommand::RefreshQr);
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            // Hide and re-lock the UI window to PIN without stopping background IPC,
            // camera capture, power locking, or LeashService's Cloudflare relay.
            self.lock_to_pin_if_ready();
            hide_leash_window_win32();
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        ui::render_app(self, ctx);
    }
}

fn spawn_wake_listener(evt_tx: Sender<WorkerEvent>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind(("127.0.0.1", WAKE_PORT)) else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
            let mut buf = [0u8; 32];
            if let Ok(n) = s.read(&mut buf) {
                if std::str::from_utf8(&buf[..n]).unwrap_or("").trim() == "WAKE_SHOW_PIN" {
                    let _ = evt_tx.send(WorkerEvent::WakeToPin);
                    // Un-hide immediately on the wake thread because eframe pauses update()
                    // while the HWND is hidden with SW_HIDE.
                    show_leash_window_win32();
                    ctx.request_repaint();
                }
            }
        }
    });
}

fn spawn_tray_menu_watcher(
    open_id: tray_icon::menu::MenuId,
    pause_id: tray_icon::menu::MenuId,
    quit_id: tray_icon::menu::MenuId,
    evt_tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    // Runs independently of egui's frame loop so tray Open / Pause / Quit always work even when hidden.
    std::thread::spawn(move || loop {
        if let Ok(event) = MenuEvent::receiver().recv() {
            if event.id == open_id {
                let _ = evt_tx.send(WorkerEvent::WakeToPin);
                show_leash_window_win32();
                ctx.request_repaint();
            } else if event.id == pause_id {
                let _ = evt_tx.send(WorkerEvent::TrayPause);
                ctx.request_repaint();
            } else if event.id == quit_id {
                let _ = evt_tx.send(WorkerEvent::TrayQuit);
                show_leash_window_win32();
                ctx.request_repaint();
                break;
            }
        } else {
            break;
        }
    });
}

fn signal_existing_instance_to_wake() {
    if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", WAKE_PORT)) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
        let _ = stream.write_all(b"WAKE_SHOW_PIN\n");
    }
}

/// Acquires a per-user Windows named mutex to enforce a single `Leash.exe` instance.
/// Returns `Some(handle)` if this process owns the lock, or `None` if already running.
#[cfg(target_os = "windows")]
fn acquire_single_instance_mutex() -> Option<usize> {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(
            attrs: *const std::ffi::c_void,
            initial_owner: i32,
            name: *const u16,
        ) -> isize;
        fn GetLastError() -> u32;
    }
    const ERROR_ALREADY_EXISTS: u32 = 183;
    let wide: Vec<u16> = "Local\\LeashDesktopSingleInstance"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, wide.as_ptr());
        if h == 0 {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(h as usize)
    }
}

#[cfg(not(target_os = "windows"))]
fn acquire_single_instance_mutex() -> Option<usize> {
    Some(1)
}

fn leash_window_icon() -> egui::IconData {
    egui::IconData {
        rgba: LEASH_ICON_64_RGBA.to_vec(),
        width: 64,
        height: 64,
    }
}

fn show_leash_window_win32() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        extern "system" {
            fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
            fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
            fn SetForegroundWindow(hwnd: isize) -> i32;
        }
        const SW_RESTORE: i32 = 9;
        let title: Vec<u16> = "Leash".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if hwnd != 0 {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(hwnd);
            }
        }
    }
}

fn hide_leash_window_win32() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        extern "system" {
            fn FindWindowW(class_name: *const u16, window_name: *const u16) -> isize;
            fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
        }
        const SW_HIDE: i32 = 0;
        let title: Vec<u16> = "Leash".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if hwnd != 0 {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

fn set_windows_app_id() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "shell32")]
        extern "system" {
            fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
        }
        let id: Vec<u16> = "Leash.Desktop".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(id.as_ptr());
        }
    }
}

fn main() -> eframe::Result<()> {
    set_windows_app_id();
    let start_in_background = std::env::args().any(|a| a == "--background");

    // Enforce single instance: duplicate `--background` exits silently;
    // interactive launch wakes the existing instance straight to the PIN screen.
    let _instance_guard = match acquire_single_instance_mutex() {
        Some(handle) => handle,
        None => {
            if !start_in_background {
                signal_existing_instance_to_wake();
            }
            return Ok(());
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([960.0, 660.0])
            .with_min_inner_size([720.0, 560.0])
            .with_visible(!start_in_background)
            .with_icon(std::sync::Arc::new(leash_window_icon()))
            .with_title("Leash"),
        ..Default::default()
    };
    eframe::run_native(
        "Leash",
        options,
        Box::new(move |cc| Ok(Box::new(LeashApp::new(cc, start_in_background)))),
    )
}
