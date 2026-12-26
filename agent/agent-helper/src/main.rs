#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod ipc_client;
mod platform;
mod theme;
mod tray;
mod ui;

use chrono::{Local, TimeZone, Utc};
use eframe::egui;
use egui::{Color32, Margin, RichText, Rounding, Stroke, Vec2};
use ipc_client::{HelperStateDto, IpcClient};
use qrcode::QrCode;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use tray::{build_tray_icon, TrayStatus};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppView {
    Wizard,
    Dashboard,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WizardStage {
    Cloud,
    Connecting,
    Qr,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DashTab {
    Overview,
    Devices,
    Activity,
    Settings,
}

#[derive(Clone)]
struct ActivityItem {
    title: String,
    detail: String,
    time: String,
    is_alert: bool,
}

#[derive(Clone)]
struct PairedPhone {
    id: String,
    name: String,
    last_seen: String,
    fingerprint_short: String,
}

enum WorkerCommand {
    PollNow,
    RefreshQr,
    RevokeDevice(String),
    SetPaused(bool),
    SetCameraEnabled(bool),
    SetRelay(String, String),
}

enum WorkerEvent {
    State(HelperStateDto),
    Disconnected(String),
    ActionNotice(String),
}

struct LaptopControlApp {
    service_connected: bool,
    service_error: Option<String>,
    laptop_name: String,
    cert_fingerprint: String,
    status: TrayStatus,
    paused: bool,
    camera_enabled: bool,
    launch_at_startup: bool,
    local_addr: String,
    tailscale_addr: Option<String>,
    relay_url_input: String,
    relay_token_input: String,
    relay_active_url: Option<String>,
    show_token: bool,
    view: AppView,
    wizard_stage: WizardStage,
    dash_tab: DashTab,
    show_qr_modal: bool,
    auto_routed: bool,
    quitting: bool,
    cpu_pct: f32,
    ram_pct: f32,
    ram_used_gb: f32,
    ram_total_gb: f32,
    battery_str: String,
    battery_sub: String,
    temp_str: String,
    temp_sub: String,
    telemetry_summary: String,
    scheduled_summary: Option<String>,
    paired_phones: Vec<PairedPhone>,
    qr_payload: String,
    qr_expires_at: Option<i64>,
    qr_matrix: Vec<bool>,
    qr_size: usize,
    activity: Vec<ActivityItem>,
    last_seen_activity_id: Option<i64>,
    last_notice: Option<String>,
    cmd_tx: Sender<WorkerCommand>,
    evt_rx: Receiver<WorkerEvent>,
    tray_icon: Option<TrayIcon>,
    menu_open_id: tray_icon::menu::MenuId,
    menu_pause_id: tray_icon::menu::MenuId,
    menu_quit_id: tray_icon::menu::MenuId,
}

impl LaptopControlApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply_theme(&cc.egui_ctx);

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
        let repaint_ctx = cc.egui_ctx.clone();
        spawn_ipc_worker(cmd_rx, evt_tx, repaint_ctx);

        let fallback_qr = "lc://pair?host=Laptop&token=SERVICE-OFFLINE&fp=UNAVAILABLE".to_string();
        let (qr_matrix, qr_size) = encode_qr(&fallback_qr);

        Self {
            service_connected: false,
            service_error: Some("Waiting for agent-service on 127.0.0.1:8444…".to_string()),
            laptop_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows 11".to_string()),
            cert_fingerprint: "Start agent-service to load certificate".to_string(),
            status: TrayStatus::Offline,
            paused: false,
            camera_enabled: true,
            launch_at_startup: platform::is_startup_enabled(),
            local_addr: "127.0.0.1:8443".to_string(),
            tailscale_addr: None,
            relay_url_input: String::new(),
            relay_token_input: String::new(),
            relay_active_url: None,
            show_token: false,
            view: AppView::Dashboard,
            wizard_stage: WizardStage::Cloud,
            dash_tab: DashTab::Overview,
            show_qr_modal: false,
            auto_routed: false,
            quitting: false,
            cpu_pct: 0.0,
            ram_pct: 0.0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            battery_str: "—".to_string(),
            battery_sub: "Reading…".to_string(),
            temp_str: "Unavailable".to_string(),
            temp_sub: "Sensor missing".to_string(),
            telemetry_summary: "Waiting for telemetry…".to_string(),
            scheduled_summary: None,
            paired_phones: Vec::new(),
            qr_payload: fallback_qr,
            qr_expires_at: None,
            qr_matrix,
            qr_size,
            activity: Vec::new(),
            last_seen_activity_id: None,
            last_notice: None,
            cmd_tx,
            evt_rx,
            tray_icon,
            menu_open_id: open_item.id().clone(),
            menu_pause_id: pause_item.id().clone(),
            menu_quit_id: quit_item.id().clone(),
        }
    }

    fn apply_service_state(&mut self, dto: HelperStateDto) {
        self.service_connected = true;
        self.service_error = None;
        self.laptop_name = dto.laptop_name;
        self.cert_fingerprint = dto.cert_fingerprint;
        self.paused = dto.paused;
        self.camera_enabled = dto.camera_enabled;
        self.local_addr = dto.local_address;
        self.tailscale_addr = dto.tailscale_address;
        if self.relay_url_input.is_empty() {
            if let Some(r) = &dto.relay_url {
                self.relay_url_input = r.clone();
            }
        }
        self.relay_active_url = dto.relay_url;

        let (battery_str, battery_sub, battery_text) = match &dto.telemetry.battery {
            Some(b) => {
                let sub = if b.is_charging { "Charging" } else { "On battery" };
                (format!("{}%", b.percent), sub.to_string(), format!("{}% {}", b.percent, sub))
            }
            None => ("N/A".to_string(), "AC / Desktop".to_string(), "N/A".to_string()),
        };
        let (temp_str, temp_sub, temp_text) = match dto.telemetry.temperature_celsius {
            Some(t) => (format!("{t:.0}°C"), "Nominal".to_string(), format!("{t:.0}°C")),
            None => ("Unavailable".to_string(), "Sensor missing".to_string(), "Unavailable".to_string()),
        };
        self.cpu_pct = dto.telemetry.cpu_percent;
        self.ram_pct = dto.telemetry.ram_percent;
        self.ram_used_gb = dto.telemetry.ram_used_gb;
        self.ram_total_gb = dto.telemetry.ram_total_gb;
        self.battery_str = battery_str;
        self.battery_sub = battery_sub;
        self.temp_str = temp_str;
        self.temp_sub = temp_sub;
        self.telemetry_summary = format!(
            "CPU {:.0}% · RAM {:.0}% ({:.1}/{:.0} GB) · Battery {} · Temp {}",
            dto.telemetry.cpu_percent,
            dto.telemetry.ram_percent,
            dto.telemetry.ram_used_gb,
            dto.telemetry.ram_total_gb,
            battery_text,
            temp_text
        );
        if !self.auto_routed {
            self.auto_routed = true;
            if self.relay_active_url.is_none() && dto.paired_devices.is_empty() {
                self.view = AppView::Wizard;
            } else {
                self.view = AppView::Dashboard;
            }
        }

        self.scheduled_summary = dto.scheduled_power.map(|s| {
            let remaining = (s.execute_at_unix - Utc::now().timestamp()).max(0);
            format!(
                "Scheduled {} in {:02}:{:02}",
                s.action,
                remaining / 60,
                remaining % 60
            )
        });

        self.paired_phones = dto
            .paired_devices
            .into_iter()
            .map(|d| PairedPhone {
                id: d.device_id,
                name: d.device_name,
                last_seen: format_relative_unix(d.last_seen),
                fingerprint_short: d.key_preview,
            })
            .collect();

        if dto.qr_payload != self.qr_payload {
            self.qr_payload = dto.qr_payload;
            let (m, s) = encode_qr(&self.qr_payload);
            self.qr_matrix = m;
            self.qr_size = s;
        }
        self.qr_expires_at = Some(dto.qr_expires_at);

        // Notify via Windows toast when a brand-new activity item arrives after initial load.
        if let Some(newest) = dto.recent_activity.first() {
            if let Some(prev_id) = self.last_seen_activity_id {
                if newest.id > prev_id {
                    self.last_notice = Some(format!("Notice: {}", newest.title));
                    platform::show_toast_notification(&newest.title, &newest.detail);
                }
            }
            self.last_seen_activity_id = Some(newest.id);
        }

        self.activity = dto
            .recent_activity
            .into_iter()
            .map(|e| ActivityItem {
                title: e.title,
                detail: e.detail,
                time: format_unix_clock(e.timestamp),
                is_alert: e.is_alert,
            })
            .collect();

        self.update_tray();
    }

    fn drain_worker_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::State(dto) => self.apply_service_state(dto),
                WorkerEvent::Disconnected(msg) => {
                    self.service_connected = false;
                    self.service_error = Some(msg);
                    self.update_tray();
                }
                WorkerEvent::ActionNotice(msg) => {
                    self.last_notice = Some(msg);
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
                "Service offline".to_string()
            } else {
                self.status.label().to_string()
            };
            let _ = icon.set_tooltip(Some(format!("LaptopControl · {label}")));
        }
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.menu_open_id {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            } else if event.id == self.menu_pause_id {
                if self.service_connected {
                    let _ = self.cmd_tx.send(WorkerCommand::SetPaused(!self.paused));
                }
            } else if event.id == self.menu_quit_id {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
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
                        "LaptopControl: locking screen",
                        "Remote lock requested from phone",
                    );
                    #[cfg(target_os = "windows")]
                    {
                        let _ = std::process::Command::new("rundll32.exe")
                            .args(["user32.dll,LockWorkStation"])
                            .status();
                    }
                }
                if let Some(job) = maybe_job {
                    // Always show a visible Windows notice whenever a photo capture runs.
                    let notice_title = if job.source == "wrong_password" {
                        "LaptopControl: wrong password photo"
                    } else {
                        "LaptopControl: photo requested"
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
                                let _ = tx.send(WorkerEvent::ActionNotice(err));
                            }
                        }
                        Err(reason) => {
                            let _ = client.report_camera_failed(&job.request_id, &reason);
                            let _ = tx.send(WorkerEvent::ActionNotice(format!("Camera failed: {reason}")));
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
            match cmd_rx.recv_timeout(Duration::from_secs(2)) {
                Ok(WorkerCommand::PollNow) => emit_state(&client, &evt_tx, &ctx),
                Ok(WorkerCommand::RefreshQr) => {
                    if let Err(err) = client.refresh_pairing() {
                        let _ = evt_tx.send(WorkerEvent::ActionNotice(err));
                    }
                    emit_state(&client, &evt_tx, &ctx);
                }
                Ok(WorkerCommand::RevokeDevice(id)) => {
                    if let Err(err) = client.revoke_device(&id) {
                        let _ = evt_tx.send(WorkerEvent::ActionNotice(err));
                    }
                    emit_state(&client, &evt_tx, &ctx);
                }
                Ok(WorkerCommand::SetPaused(paused)) => {
                    if let Err(err) = client.update_settings(Some(paused), None) {
                        let _ = evt_tx.send(WorkerEvent::ActionNotice(err));
                    }
                    emit_state(&client, &evt_tx, &ctx);
                }
                Ok(WorkerCommand::SetCameraEnabled(enabled)) => {
                    if let Err(err) = client.update_settings(None, Some(enabled)) {
                        let _ = evt_tx.send(WorkerEvent::ActionNotice(err));
                    }
                    emit_state(&client, &evt_tx, &ctx);
                }
                Ok(WorkerCommand::SetRelay(url, token)) => {
                    match client.update_relay(&url, &token) {
                        Ok(()) => {
                            let _ = evt_tx.send(WorkerEvent::ActionNotice(
                                "Cloudflare Worker relay updated".to_string(),
                            ));
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::ActionNotice(err));
                        }
                    }
                    emit_state(&client, &evt_tx, &ctx);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => emit_state(&client, &evt_tx, &ctx),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

fn format_unix_clock(ts: i64) -> String {
    Utc.timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.with_timezone(&Local).format("%I:%M %p").to_string())
        .unwrap_or_else(|| "—".to_string())
}

fn format_relative_unix(ts: i64) -> String {
    let diff = (Utc::now().timestamp() - ts).max(0);
    if diff < 60 {
        "Just now".to_string()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        format!("{}h ago", diff / 3600)
    } else {
        format!("{}d ago", diff / 86_400)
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

fn status_colors(status: TrayStatus) -> (Color32, Color32) {
    match status {
        TrayStatus::Online => (theme::SUCCESS, theme::SUCCESS_CONTAINER),
        TrayStatus::Paused => (theme::WARNING, theme::WARNING_CONTAINER),
        TrayStatus::Offline => (theme::DANGER, theme::DANGER_CONTAINER),
    }
}

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
        .rounding(Rounding::same(16.0))
        .inner_margin(Margin::same(14.0))
}

impl eframe::App for LaptopControlApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_worker_events();
        self.handle_tray_events(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        ui::render_app(self, ctx);
    }
}
fn draw_qr_code(ui: &mut egui::Ui, matrix: &[bool], size: usize, target_px: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(target_px), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(12.0), Color32::WHITE);
    if size == 0 || matrix.len() < size * size {
        return;
    }
    let quiet = 12.0;
    let inner = (target_px - quiet * 2.0).max(1.0);
    let cell = inner / size as f32;
    for y in 0..size {
        for x in 0..size {
            if matrix[y * size + x] {
                let x0 = (rect.left() + quiet + x as f32 * cell).floor();
                let y0 = (rect.top() + quiet + y as f32 * cell).floor();
                let x1 = (rect.left() + quiet + (x + 1) as f32 * cell).ceil();
                let y1 = (rect.top() + quiet + (y + 1) as f32 * cell).ceil();
                painter.rect_filled(
                    egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1)),
                    0.0,
                    Color32::BLACK,
                );
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let start_in_background = std::env::args().any(|a| a == "--background");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 680.0])
            .with_min_inner_size([900.0, 600.0])
            .with_visible(!start_in_background)
            .with_icon(std::sync::Arc::new(leash_window_icon()))
            .with_title("Leash"),
        ..Default::default()
    };
    eframe::run_native(
        "Leash",
        options,
        Box::new(|cc| Ok(Box::new(LaptopControlApp::new(cc)))),
    )
}

fn leash_window_icon() -> egui::IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let i = (y * size + x) * 4;
            let is_l = (x >= 9 && x <= 13 && y >= 7 && y <= 24)
                || (y >= 20 && y <= 24 && x >= 9 && x <= 23);
            let is_dot = ((x as i32 - 22).pow(2) + (y as i32 - 10).pow(2)) <= 6;
            if is_l || is_dot {
                rgba[i] = 0xFA;
                rgba[i + 1] = 0xF9;
                rgba[i + 2] = 0xF5;
                rgba[i + 3] = 0xFF;
            } else {
                rgba[i] = 0x14;
                rgba[i + 1] = 0x14;
                rgba[i + 2] = 0x13;
                rgba[i + 3] = 0xFF;
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
