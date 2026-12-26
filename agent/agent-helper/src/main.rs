#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod ipc_client;
mod platform;
mod theme;
mod tray;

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
        let open_item = MenuItem::new("Open LaptopControl", true, None);
        let pause_item = MenuItem::new("Pause remote access", true, None);
        let quit_item = MenuItem::new("Quit", true, None);
        let _ = menu.append(&open_item);
        let _ = menu.append(&pause_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("LaptopControl · Connecting…")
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

        let battery_text = match &dto.telemetry.battery {
            Some(b) => {
                let chg = if b.is_charging { " charging" } else { "" };
                format!("{}%{chg}", b.percent)
            }
            None => "N/A".to_string(),
        };
        let temp_text = match dto.telemetry.temperature_celsius {
            Some(t) => format!("{t:.0}°C"),
            None => "Unavailable".to_string(),
        };
        self.telemetry_summary = format!(
            "CPU {:.0}% · RAM {:.0}% ({:.1}/{:.0} GB) · Battery {} · Temp {}",
            dto.telemetry.cpu_percent,
            dto.telemetry.ram_percent,
            dto.telemetry.ram_used_gb,
            dto.telemetry.ram_total_gb,
            battery_text,
            temp_text
        );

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

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::BG).inner_margin(Margin::same(16.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Header
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("LaptopControl")
                                    .size(20.0)
                                    .strong()
                                    .color(theme::TEXT_PRIMARY),
                            );
                            ui.label(
                                RichText::new(format!("{} · Windows 11 Agent", self.laptop_name))
                                    .size(12.0)
                                    .color(theme::TEXT_SECONDARY),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (fg, bg) = status_colors(self.status);
                            let status_text = if !self.service_connected {
                                "Service off"
                            } else {
                                self.status.label()
                            };
                            egui::Frame::none()
                                .fill(bg)
                                .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.45)))
                                .rounding(Rounding::same(12.0))
                                .inner_margin(Margin::symmetric(10.0, 5.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("● {status_text}"))
                                            .size(12.0)
                                            .strong()
                                            .color(fg),
                                    );
                                });
                        });
                    });

                    ui.add_space(12.0);

                    if !self.service_connected {
                        if let Some(err) = &self.service_error {
                            egui::Frame::none()
                                .fill(theme::DANGER_CONTAINER)
                                .stroke(Stroke::new(1.0_f32, theme::DANGER.linear_multiply(0.4)))
                                .rounding(Rounding::same(12.0))
                                .inner_margin(Margin::symmetric(12.0, 10.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        RichText::new("agent-service not connected")
                                            .size(12.0)
                                            .strong()
                                            .color(theme::DANGER),
                                    );
                                    ui.label(
                                        RichText::new(format!("Start agent-service.exe to enable live QR pairing, revocation, and remote access. ({err})"))
                                            .size(11.0)
                                            .color(theme::TEXT_SECONDARY),
                                    );
                                    ui.add_space(6.0);
                                    if ui.button("Retry connection").clicked() {
                                        let _ = self.cmd_tx.send(WorkerCommand::PollNow);
                                    }
                                });
                            ui.add_space(10.0);
                        }
                    }

                    if let Some(notice) = &self.last_notice {
                        egui::Frame::none()
                            .fill(theme::PRIMARY_CONTAINER)
                            .stroke(Stroke::new(1.0_f32, theme::PRIMARY.linear_multiply(0.4)))
                            .rounding(Rounding::same(12.0))
                            .inner_margin(Margin::symmetric(12.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(notice).size(12.0).color(theme::TEXT_PRIMARY));
                            });
                        ui.add_space(10.0);
                    }

                    if let Some(sched) = &self.scheduled_summary {
                        egui::Frame::none()
                            .fill(theme::WARNING_CONTAINER)
                            .stroke(Stroke::new(1.0_f32, theme::WARNING.linear_multiply(0.45)))
                            .rounding(Rounding::same(12.0))
                            .inner_margin(Margin::symmetric(12.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(sched).size(12.0).strong().color(theme::WARNING));
                            });
                        ui.add_space(10.0);
                    }

                    // Connection & telemetry card
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Connection")
                                .size(13.0)
                                .strong()
                                .color(theme::PRIMARY),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("Local: {}", self.local_addr))
                                .size(12.0)
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(&self.telemetry_summary)
                                .size(11.0)
                                .color(theme::TEXT_SECONDARY),
                        );
                        ui.add_space(8.0);
                        let pause_label = if self.paused {
                            "Resume remote access"
                        } else {
                            "Pause remote access"
                        };
                        let pause_color = if self.paused {
                            theme::SUCCESS
                        } else {
                            theme::WARNING
                        };
                        if ui
                            .add_enabled(
                                self.service_connected,
                                egui::Button::new(RichText::new(pause_label).strong().color(theme::BG))
                                    .fill(pause_color)
                                    .min_size(Vec2::new(ui.available_width(), 36.0))
                                    .rounding(Rounding::same(10.0)),
                            )
                            .clicked()
                        {
                            let _ = self.cmd_tx.send(WorkerCommand::SetPaused(!self.paused));
                        }
                    });

                    ui.add_space(12.0);

                    // Cloudflare Worker Relay card
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Cloudflare Worker Relay")
                                .size(13.0)
                                .strong()
                                .color(theme::PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(match &self.relay_active_url {
                                Some(u) => format!("Active: {u}"),
                                None => "Not configured (LAN/USB only)".to_string(),
                            })
                            .size(11.0)
                            .color(if self.relay_active_url.is_some() {
                                theme::SUCCESS
                            } else {
                                theme::TEXT_SECONDARY
                            }),
                        );
                        ui.add_space(6.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.relay_url_input)
                                .hint_text("https://laptopcontrol-relay.xxx.workers.dev")
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.relay_token_input)
                                .hint_text("RELAY_TOKEN secret")
                                .password(true)
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(6.0);
                        if ui
                            .add_enabled(
                                self.service_connected,
                                egui::Button::new(RichText::new("Save & Connect Relay").strong()),
                            )
                            .clicked()
                        {
                            let _ = self.cmd_tx.send(WorkerCommand::SetRelay(
                                self.relay_url_input.clone(),
                                self.relay_token_input.clone(),
                            ));
                        }
                    });

                    ui.add_space(12.0);

                    // Paired phones card
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Paired phones")
                                .size(13.0)
                                .strong()
                                .color(theme::PRIMARY),
                        );
                        ui.add_space(6.0);
                        if self.paired_phones.is_empty() {
                            ui.label(
                                RichText::new("No phone paired. Scan the QR code below.")
                                    .size(12.0)
                                    .color(theme::TEXT_SECONDARY),
                            );
                        } else {
                            for phone in self.paired_phones.clone() {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&phone.name).size(14.0).strong());
                                        ui.label(
                                            RichText::new(format!(
                                                "Last seen {} · Key {}",
                                                phone.last_seen, phone.fingerprint_short
                                            ))
                                            .size(11.0)
                                            .color(theme::TEXT_SECONDARY),
                                        );
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("Revoke").color(theme::DANGER).strong(),
                                                )
                                                .fill(theme::DANGER_CONTAINER)
                                                .stroke(Stroke::new(1.0_f32, theme::DANGER.linear_multiply(0.4)))
                                                .rounding(Rounding::same(10.0)),
                                            )
                                            .clicked()
                                        {
                                            let _ = self.cmd_tx.send(WorkerCommand::RevokeDevice(phone.id));
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                            }
                        }
                    });

                    ui.add_space(12.0);

                    // Pairing QR code card
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Pairing QR code")
                                    .size(13.0)
                                    .strong()
                                    .color(theme::PRIMARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add_enabled(self.service_connected, egui::Button::new("Refresh"))
                                    .clicked()
                                {
                                    let _ = self.cmd_tx.send(WorkerCommand::RefreshQr);
                                }
                                if ui
                                    .add_enabled(self.service_connected, egui::Button::new("Copy URI"))
                                    .clicked()
                                {
                                    ui.ctx().copy_text(self.qr_payload.clone());
                                    self.last_notice = Some("Copied pairing URI to clipboard".to_string());
                                }
                            });
                        });
                        ui.add_space(8.0);
                        ui.vertical_centered(|ui| {
                            draw_qr_code(ui, &self.qr_matrix, self.qr_size, 200.0);
                        });
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                                ui.label(RichText::new("One-time pairing token").size(13.0).strong());
                                ui.add_space(4.0);
                                let expiry_text = match self.qr_expires_at {
                                    Some(exp) => {
                                        let rem = (exp - Utc::now().timestamp()).max(0);
                                        if rem > 0 {
                                            format!("Expires in {rem}s")
                                        } else {
                                            "Expired — refresh token".to_string()
                                        }
                                    }
                                    None => "Waiting for service…".to_string(),
                                };
                                ui.label(
                                    RichText::new(expiry_text)
                                        .size(11.0)
                                        .color(theme::WARNING),
                                );
                                ui.add_space(4.0);
                                let fp_short = if self.cert_fingerprint.len() > 23 {
                                    format!("{}…", &self.cert_fingerprint[..23])
                                } else {
                                    self.cert_fingerprint.clone()
                                };
                                ui.label(
                                    RichText::new(format!("Cert: {fp_short}"))
                                        .size(10.0)
                                        .color(theme::TEXT_SECONDARY),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("Pinned TLS · No public port")
                                        .size(11.0)
                                        .color(theme::SUCCESS),
                                );
                            });
                    });

                    ui.add_space(12.0);

                    // Preferences card (camera synced with service, real Windows Run startup key)
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Preferences")
                                .size(13.0)
                                .strong()
                                .color(theme::PRIMARY),
                        );
                        ui.add_space(6.0);
                        let mut cam = self.camera_enabled;
                        if ui
                            .add_enabled(
                                self.service_connected,
                                egui::Checkbox::new(&mut cam, "Camera capture enabled (shows notice)"),
                            )
                            .changed()
                        {
                            self.camera_enabled = cam;
                            let _ = self.cmd_tx.send(WorkerCommand::SetCameraEnabled(cam));
                        }
                        let mut startup = self.launch_at_startup;
                        if ui
                            .checkbox(&mut startup, "Launch tray helper at Windows sign-in")
                            .changed()
                        {
                            match platform::set_startup_enabled(startup) {
                                Ok(()) => {
                                    self.launch_at_startup = startup;
                                    self.last_notice = Some(if startup {
                                        "Enabled launch at Windows sign-in".to_string()
                                    } else {
                                        "Disabled launch at Windows sign-in".to_string()
                                    });
                                }
                                Err(err) => {
                                    self.last_notice = Some(format!("Startup setting failed: {err}"));
                                }
                            }
                        }
                    });

                    ui.add_space(12.0);

                    // Recent activity card
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Recent activity")
                                .size(13.0)
                                .strong()
                                .color(theme::PRIMARY),
                        );
                        ui.add_space(6.0);
                        if self.activity.is_empty() {
                            ui.label(
                                RichText::new("No recent events yet.")
                                    .size(12.0)
                                    .color(theme::TEXT_SECONDARY),
                            );
                        } else {
                            for item in &self.activity {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&item.title)
                                            .size(12.0)
                                            .strong()
                                            .color(if item.is_alert {
                                                theme::DANGER
                                            } else {
                                                theme::TEXT_PRIMARY
                                            }),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(&item.time)
                                                .size(11.0)
                                                .color(theme::TEXT_SECONDARY),
                                        );
                                    });
                                });
                                ui.label(
                                    RichText::new(&item.detail)
                                        .size(11.0)
                                        .color(theme::TEXT_SECONDARY),
                                );
                                ui.add_space(6.0);
                            }
                        }
                    });
                });
            });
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
            .with_inner_size([410.0, 720.0])
            .with_min_inner_size([360.0, 560.0])
            .with_visible(!start_in_background)
            .with_title("Leash"),
        ..Default::default()
    };
    eframe::run_native(
        "Leash",
        options,
        Box::new(|cc| Ok(Box::new(LaptopControlApp::new(cc)))),
    )
}
