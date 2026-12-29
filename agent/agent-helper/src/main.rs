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
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tray::{build_tray_icon, TrayStatus};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

const LEASH_ICON_64_RGBA: &[u8] = include_bytes!("../../assets/leash-64.rgba");
static LEASH_HWND: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    ConnectingService,
    Terms,
    CloudAndPin,
    QrPairing,
    Connected,
    PinLock,
    Dashboard,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PendingTrayAction {
    PauseToggle,
    Quit,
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
    ClearUnlockToken,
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
    pub high_contrast: bool,
    last_system_theme: Option<egui::Theme>,
    last_window_focused: bool,
    capture_excluded: bool,
    pub service_connected: bool,
    pub service_error: Option<String>,
    pub laptop_name: String,
    pub status: TrayStatus,
    pub paused: bool,
    pub camera_enabled: bool,
    pub pin_set: bool,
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
    pub status_message: Option<String>,
    pub relay_status: String,
    pub relay_error: Option<String>,
    pub unlock_pin_input: String,
    pub show_unlock_pin: bool,
    pub show_pairing_code: bool,
    pub focus_screen_requested: bool,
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
    pub pending_tray_action: Option<PendingTrayAction>,
    pub hide_on_start: bool,
    pub quitting: bool,
    pub cmd_tx: Sender<WorkerCommand>,
    evt_rx: Receiver<WorkerEvent>,
    tray_icon: Option<TrayIcon>,
    pause_item: Option<MenuItem>,
    wake_stop: Arc<AtomicBool>,
}

impl Drop for LeashApp {
    fn drop(&mut self) {
        self.wake_stop.store(true, Ordering::SeqCst);
        self.zeroize_form_secrets();
        self.clear_qr_data();
    }
}

impl LeashApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        start_in_background: bool,
        wake_event: Option<WinHandle>,
    ) -> Self {
        let high_contrast = platform::high_contrast_enabled();
        theme::install_fonts(&cc.egui_ctx);
        theme::apply_theme(&cc.egui_ctx, high_contrast);
        if start_in_background {
            cc.egui_ctx
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        let menu = Menu::new();
        let open_item = MenuItem::new("&Open Leash", true, None);
        let pause_item = MenuItem::new("&Pause remote access", true, None);
        let quit_item = MenuItem::new("&Quit Leash", true, None);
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
        let wake_stop = Arc::new(AtomicBool::new(false));
        if let Some(handle) = wake_event {
            spawn_wake_event_listener(handle, wake_stop.clone(), evt_tx.clone(), cc.egui_ctx.clone());
        }
        spawn_tray_menu_watcher(
            open_menu_id,
            pause_menu_id,
            quit_menu_id,
            evt_tx.clone(),
            cc.egui_ctx.clone(),
        );
        spawn_ipc_worker(cmd_rx, evt_tx, cc.egui_ctx.clone());

        Self {
            screen: Screen::ConnectingService,
            screen_entered: Instant::now(),
            reduced_motion: platform::reduced_motion_enabled(),
            high_contrast,
            last_system_theme: cc.egui_ctx.system_theme(),
            last_window_focused: true,
            capture_excluded: false,
            service_connected: false,
            service_error: None,
            laptop_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows 11".to_string()),
            status: TrayStatus::Offline,
            paused: false,
            camera_enabled: true,
            pin_set: false,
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
            status_message: None,
            relay_status: "idle".to_string(),
            relay_error: None,
            unlock_pin_input: String::new(),
            show_unlock_pin: false,
            show_pairing_code: false,
            focus_screen_requested: true,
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
            pending_tray_action: None,
            hide_on_start: start_in_background,
            quitting: false,
            cmd_tx,
            evt_rx,
            tray_icon,
            pause_item: Some(pause_item),
            wake_stop,
        }
    }

    pub fn reset_sensitive_toggles(&mut self) {
        self.show_relay_token = false;
        self.show_pin = false;
        self.show_pin_confirm = false;
        self.show_unlock_pin = false;
        self.show_pairing_code = false;
    }

    pub fn zeroize_form_secrets(&mut self) {
        platform::zeroize_string(&mut self.relay_token_input);
        platform::zeroize_string(&mut self.pin_input);
        platform::zeroize_string(&mut self.pin_confirm_input);
        platform::zeroize_string(&mut self.unlock_pin_input);
    }

    pub fn clear_qr_data(&mut self) {
        platform::zeroize_string(&mut self.qr_payload);
        self.qr_matrix.clear();
        self.qr_size = 0;
        self.qr_expires_at = 0;
    }

    pub fn go_to(&mut self, screen: Screen) {
        if self.screen != screen {
            self.screen = screen;
            self.screen_entered = Instant::now();
            self.form_error = None;
            self.status_message = None;
            self.reset_sensitive_toggles();
            self.focus_screen_requested = true;
            if matches!(screen, Screen::PinLock | Screen::Connected | Screen::Dashboard) {
                self.clear_qr_data();
            }
        }
    }

    fn refresh_accessibility_prefs(&mut self, ctx: &egui::Context) {
        self.reduced_motion = platform::reduced_motion_enabled();
        let hc = platform::high_contrast_enabled();
        let sys_theme = ctx.system_theme();
        if hc != self.high_contrast || sys_theme != self.last_system_theme {
            self.high_contrast = hc;
            self.last_system_theme = sys_theme;
            theme::apply_theme(ctx, hc);
        }
    }

    fn sync_capture_exclusion(&mut self) {
        let should_exclude = matches!(
            self.screen,
            Screen::CloudAndPin | Screen::QrPairing | Screen::PinLock
        );
        if should_exclude != self.capture_excluded {
            let hwnd = find_own_leash_hwnd();
            if hwnd != 0 {
                platform::set_window_capture_excluded(hwnd, should_exclude);
                self.capture_excluded = should_exclude;
            }
        }
    }

    fn apply_service_state(&mut self, dto: HelperStateDto) {
        self.service_connected = true;
        self.service_error = None;
        self.laptop_name = dto.laptop_name;
        self.paused = dto.paused;
        self.camera_enabled = dto.camera_enabled;
        self.pin_set = dto.pin_set;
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

        // Only retain QR payload/matrix while actively pairing (`SEC-44`).
        let show_qr_allowed =
            self.paired_phone.is_none() && (!self.initial_routed || self.screen == Screen::QrPairing);
        if show_qr_allowed && !dto.qr_payload.is_empty() {
            if dto.qr_payload != self.qr_payload {
                platform::zeroize_string(&mut self.qr_payload);
                self.qr_payload = dto.qr_payload;
                let (m, s) = encode_qr(&self.qr_payload);
                self.qr_matrix = m;
                self.qr_size = s;
            }
            self.qr_expires_at = dto.qr_expires_at;
        } else if self.paired_phone.is_some() || self.screen == Screen::PinLock {
            self.clear_qr_data();
        }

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
            self.clear_qr_data();
            self.go_to(Screen::Connected);
        }

        // Iterate ALL recent activity entries newer than last_seen_activity_id (`SEC-08`).
        if !dto.recent_activity.is_empty() {
            let max_id = dto.recent_activity.iter().map(|e| e.id).max();
            if let Some(prev_id) = self.last_seen_activity_id {
                let mut unseen: Vec<_> = dto
                    .recent_activity
                    .into_iter()
                    .filter(|e| e.id > prev_id)
                    .collect();
                unseen.sort_by_key(|e| e.id);
                for entry in unseen {
                    let _ = platform::show_toast_notification(&entry.title, &entry.detail);
                }
            }
            if let Some(m) = max_id {
                self.last_seen_activity_id =
                    Some(self.last_seen_activity_id.map_or(m, |prev| prev.max(m)));
            }
        }

        self.update_tray();
    }

    pub fn lock_to_pin_if_ready(&mut self) {
        self.reset_sensitive_toggles();
        self.zeroize_form_secrets();
        self.clear_qr_data();
        self.pending_tray_action = None;
        if self.initial_routed && (self.paired_phone.is_some() || self.pin_set) {
            self.unlocked = false;
            self.pin_error = None;
            let _ = self.cmd_tx.send(WorkerCommand::ClearUnlockToken);
            self.go_to(Screen::PinLock);
        }
    }

    fn execute_pending_tray_action(&mut self, ctx: &egui::Context) {
        match self.pending_tray_action.take() {
            Some(PendingTrayAction::PauseToggle) => {
                if self.service_connected {
                    let _ = self.cmd_tx.send(WorkerCommand::SetPaused(!self.paused));
                }
            }
            Some(PendingTrayAction::Quit) => {
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            None => {}
        }
    }

    fn wake_window(&mut self, ctx: &egui::Context) {
        self.hide_on_start = false;
        self.refresh_accessibility_prefs(ctx);
        show_leash_window_win32();
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.sync_capture_exclusion();
    }

    fn drain_worker_events(&mut self, ctx: &egui::Context) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                WorkerEvent::State(dto) => self.apply_service_state(dto),
                WorkerEvent::Disconnected(msg) => {
                    self.service_connected = false;
                    self.service_error = Some(platform::sanitize_user_error(&msg));
                    self.update_tray();
                }
                WorkerEvent::TermsResult(Ok(())) => {
                    self.submitting = false;
                    self.go_to(Screen::CloudAndPin);
                }
                WorkerEvent::TermsResult(Err(err)) => {
                    self.submitting = false;
                    self.form_error = Some(platform::sanitize_user_error(&err));
                }
                WorkerEvent::SetupResult(Ok(())) => {
                    self.submitting = false;
                    self.zeroize_form_secrets();
                    self.unlocked = true;
                    self.go_to(Screen::QrPairing);
                }
                WorkerEvent::SetupResult(Err(err)) => {
                    self.submitting = false;
                    // Zeroize secrets on failure as well (`SEC-45`).
                    self.zeroize_form_secrets();
                    self.form_error = Some(platform::sanitize_user_error(&err));
                }
                WorkerEvent::PinResult(Ok(res)) => {
                    self.submitting = false;
                    self.pin_failed_attempts = res.failed_attempts;
                    self.pin_locked_until = res.locked_until_unix;
                    platform::zeroize_string(&mut self.unlock_pin_input);
                    if res.ok {
                        self.pin_error = None;
                        self.unlocked = true;
                        if self.pending_tray_action.is_some() {
                            self.execute_pending_tray_action(ctx);
                        } else {
                            self.go_to(Screen::Dashboard);
                        }
                    } else if res.retry_after_secs > 0 {
                        self.pin_error = Some(format!(
                            "Too many wrong attempts. Wait {} before trying again.",
                            format_lockout_mmss(res.retry_after_secs)
                        ));
                    } else {
                        let left = 5u32.saturating_sub(res.failed_attempts);
                        self.pin_error = Some(if left > 0 {
                            format!("Wrong PIN. {left} attempt(s) left before lockout.")
                        } else {
                            "Wrong PIN. Try again.".to_string()
                        });
                    }
                }
                WorkerEvent::PinResult(Err(err)) => {
                    self.submitting = false;
                    platform::zeroize_string(&mut self.unlock_pin_input);
                    self.pin_error = Some(platform::sanitize_user_error(&err));
                }
                WorkerEvent::WakeToPin => {
                    self.lock_to_pin_if_ready();
                    self.wake_window(ctx);
                }
                WorkerEvent::TrayPause => {
                    if !self.service_connected {
                        continue;
                    }
                    // Require PIN unlock before pausing/resuming when a PIN is configured (`SEC-44`).
                    if self.pin_set && !self.unlocked {
                        self.lock_to_pin_if_ready();
                        self.pending_tray_action = Some(PendingTrayAction::PauseToggle);
                        let verb = if self.paused { "resume" } else { "pause" };
                        self.status_message = Some(format!(
                            "Enter your PIN to {verb} remote access."
                        ));
                        self.wake_window(ctx);
                    } else {
                        let _ = self.cmd_tx.send(WorkerCommand::SetPaused(!self.paused));
                    }
                }
                WorkerEvent::TrayQuit => {
                    // Require PIN unlock before quitting when a PIN is configured (`SEC-44`).
                    if self.pin_set && !self.unlocked {
                        self.lock_to_pin_if_ready();
                        self.pending_tray_action = Some(PendingTrayAction::Quit);
                        self.status_message = Some("Enter your PIN to quit Leash.".to_string());
                        self.wake_window(ctx);
                    } else {
                        self.quitting = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
                WorkerEvent::ActionError(err) => {
                    self.form_error = Some(platform::sanitize_user_error(&err));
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
        if let Some(pause_item) = &self.pause_item {
            let label = if self.pin_set && !self.unlocked {
                if self.paused {
                    "&Open to resume remote access"
                } else {
                    "&Open to pause remote access"
                }
            } else if self.paused {
                "&Resume remote access"
            } else {
                "&Pause remote access"
            };
            pause_item.set_text(label);
        }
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
        let mut client = IpcClient::new();
        let mut last_paused = false;
        let mut last_camera_enabled = true;

        let poll_and_handle = |client: &mut IpcClient,
                               last_paused: &mut bool,
                               last_camera_enabled: &mut bool,
                               tx: &Sender<WorkerEvent>,
                               ctx: &egui::Context| {
            match client.fetch_state() {
                Ok(dto) => {
                    *last_paused = dto.paused;
                    *last_camera_enabled = dto.camera_enabled;
                    let _ = tx.send(WorkerEvent::State(dto));
                }
                Err(err) => {
                    let _ = tx.send(WorkerEvent::Disconnected(err));
                    ctx.request_repaint();
                    return;
                }
            }
            if let Ok((maybe_job, lock_screen)) = client.fetch_pending_capture() {
                // Re-verify pause/camera flags before executing lock or capture (`SEC-24`).
                if lock_screen && !*last_paused {
                    let _ = platform::show_toast_notification_required(
                        "Leash: locking screen",
                        "Remote lock requested from your phone",
                    );
                    if platform::lock_workstation() {
                        let _ = client.lock_ack();
                    }
                }
                if let Some(job) = maybe_job {
                    if !*last_paused && *last_camera_enabled {
                        let notice_title = if job.source == "wrong_password" {
                            "Leash: wrong password photo"
                        } else {
                            "Leash: photo requested"
                        };
                        let notice_shown =
                            platform::show_toast_notification_required(notice_title, &job.note);
                        match camera::capture_single_jpeg() {
                            Ok(mut jpeg) => {
                                if let Err(err) = client.upload_photo(
                                    &job.request_id,
                                    &job.source,
                                    &job.note,
                                    notice_shown,
                                    &jpeg,
                                ) {
                                    let _ = tx.send(WorkerEvent::ActionError(err));
                                }
                                platform::zeroize_bytes(&mut jpeg);
                            }
                            Err(reason) => {
                                let _ = client.report_camera_failed(&job.request_id, &reason);
                                let _ = tx.send(WorkerEvent::ActionError(reason));
                            }
                        }
                        if let Ok(dto) = client.fetch_state() {
                            *last_paused = dto.paused;
                            *last_camera_enabled = dto.camera_enabled;
                            let _ = tx.send(WorkerEvent::State(dto));
                        }
                    } else {
                        let _ = client.report_camera_failed(
                            &job.request_id,
                            "Camera capture skipped because Leash is paused or camera access is disabled.",
                        );
                    }
                }
            }
            ctx.request_repaint();
        };

        poll_and_handle(
            &mut client,
            &mut last_paused,
            &mut last_camera_enabled,
            &evt_tx,
            &ctx,
        );

        loop {
            match cmd_rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(WorkerCommand::PollNow) => poll_and_handle(
                    &mut client,
                    &mut last_paused,
                    &mut last_camera_enabled,
                    &evt_tx,
                    &ctx,
                ),
                Ok(WorkerCommand::AcceptTerms) => {
                    let res = client.accept_terms();
                    let _ = evt_tx.send(WorkerEvent::TermsResult(res));
                    poll_and_handle(
                        &mut client,
                        &mut last_paused,
                        &mut last_camera_enabled,
                        &evt_tx,
                        &ctx,
                    );
                }
                Ok(WorkerCommand::SetupRelayAndPin {
                    relay_url,
                    mut relay_token,
                    mut pin,
                }) => {
                    let res = client.setup_relay_and_pin(&relay_url, &relay_token, &pin);
                    platform::zeroize_string(&mut relay_token);
                    platform::zeroize_string(&mut pin);
                    let _ = evt_tx.send(WorkerEvent::SetupResult(res));
                    poll_and_handle(
                        &mut client,
                        &mut last_paused,
                        &mut last_camera_enabled,
                        &evt_tx,
                        &ctx,
                    );
                }
                Ok(WorkerCommand::VerifyPin(mut pin)) => {
                    let res = client.verify_pin(&pin);
                    platform::zeroize_string(&mut pin);
                    let _ = evt_tx.send(WorkerEvent::PinResult(res));
                    poll_and_handle(
                        &mut client,
                        &mut last_paused,
                        &mut last_camera_enabled,
                        &evt_tx,
                        &ctx,
                    );
                }
                Ok(WorkerCommand::ClearUnlockToken) => {
                    client.clear_unlock_token();
                }
                Ok(WorkerCommand::RefreshQr) => {
                    if let Err(err) = client.refresh_pairing() {
                        let _ = evt_tx.send(WorkerEvent::ActionError(err));
                    }
                    poll_and_handle(
                        &mut client,
                        &mut last_paused,
                        &mut last_camera_enabled,
                        &evt_tx,
                        &ctx,
                    );
                }
                Ok(WorkerCommand::SetPaused(paused)) => {
                    if let Err(err) = client.update_settings(Some(paused), None) {
                        let _ = evt_tx.send(WorkerEvent::ActionError(err));
                    }
                    poll_and_handle(
                        &mut client,
                        &mut last_paused,
                        &mut last_camera_enabled,
                        &evt_tx,
                        &ctx,
                    );
                }
                Err(mpsc::RecvTimeoutError::Timeout) => poll_and_handle(
                    &mut client,
                    &mut last_paused,
                    &mut last_camera_enabled,
                    &evt_tx,
                    &ctx,
                ),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

/// Formats lockout/countdown durations as `m:ss` (e.g. `600` -> `"10:00"`, `9` -> `"0:09"`).
pub fn format_lockout_mmss(total_secs: i64) -> String {
    let clamped = total_secs.max(0);
    let mins = clamped / 60;
    let secs = clamped % 60;
    format!("{mins}:{secs:02}")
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

        let focused = ctx.input(|i| i.focused);
        if focused && !self.last_window_focused {
            self.refresh_accessibility_prefs(ctx);
        }
        self.last_window_focused = focused;

        if self.hide_on_start {
            self.hide_on_start = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            hide_leash_window_win32();
        }

        self.sync_capture_exclusion();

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

/// RAII wrapper around a Win32 kernel `HANDLE` (`Mutex`, `Event`).
struct WinHandle(isize);

unsafe impl Send for WinHandle {}

impl Drop for WinHandle {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if self.0 != 0 {
            #[link(name = "kernel32")]
            extern "system" {
                fn CloseHandle(h_object: isize) -> i32;
            }
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn create_wake_event() -> Option<WinHandle> {
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(
            attrs: *const std::ffi::c_void,
            manual_reset: i32,
            initial_state: i32,
            name: *const u16,
        ) -> isize;
    }
    let wide: Vec<u16> = "Local\\LeashWakeEvent"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let h = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide.as_ptr()) };
    if h == 0 { None } else { Some(WinHandle(h)) }
}

#[cfg(not(target_os = "windows"))]
fn create_wake_event() -> Option<WinHandle> {
    None
}

fn spawn_wake_event_listener(
    event: WinHandle,
    stop: Arc<AtomicBool>,
    evt_tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    #[cfg(target_os = "windows")]
    std::thread::spawn(move || {
        #[link(name = "kernel32")]
        extern "system" {
            fn WaitForSingleObject(h_handle: isize, dw_milliseconds: u32) -> u32;
        }
        const WAIT_OBJECT_0: u32 = 0;
        while !stop.load(Ordering::SeqCst) {
            let wait = unsafe { WaitForSingleObject(event.0, 500) };
            if wait == WAIT_OBJECT_0 {
                let _ = evt_tx.send(WorkerEvent::WakeToPin);
                show_leash_window_win32();
                ctx.request_repaint();
            }
        }
    });
    #[cfg(not(target_os = "windows"))]
    let _ = (event, stop, evt_tx, ctx);
}

fn signal_existing_instance_to_wake() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenEventW(desired_access: u32, inherit_handle: i32, name: *const u16) -> isize;
            fn SetEvent(h_event: isize) -> i32;
            fn CloseHandle(h_object: isize) -> i32;
        }
        const EVENT_MODIFY_STATE: u32 = 0x0002;
        let wide: Vec<u16> = "Local\\LeashWakeEvent"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let h = OpenEventW(EVENT_MODIFY_STATE, 0, wide.as_ptr());
            if h != 0 {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
            }
        }
    }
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
            }
        } else {
            break;
        }
    });
}

/// Acquires a per-user Windows named mutex to enforce a single `Leash.exe` instance.
/// Properly closes the handle via RAII on drop and immediately on `ERROR_ALREADY_EXISTS`.
#[cfg(target_os = "windows")]
fn acquire_single_instance_mutex() -> Option<WinHandle> {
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
        let guard = WinHandle(h);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // `guard` drops here and calls CloseHandle cleanly (`SEC-51`).
            return None;
        }
        Some(guard)
    }
}

#[cfg(not(target_os = "windows"))]
fn acquire_single_instance_mutex() -> Option<WinHandle> {
    Some(WinHandle(0))
}

fn leash_window_icon() -> egui::IconData {
    egui::IconData {
        rgba: LEASH_ICON_64_RGBA.to_vec(),
        width: 64,
        height: 64,
    }
}

/// Locates this process's own `"Leash"` top-level window by verifying owning PID (`SEC-29`).
fn find_own_leash_hwnd() -> isize {
    #[cfg(target_os = "windows")]
    {
        let cached = LEASH_HWND.load(Ordering::Relaxed);
        if cached != 0 {
            #[link(name = "user32")]
            extern "system" {
                fn IsWindow(hwnd: isize) -> i32;
                fn GetWindowThreadProcessId(hwnd: isize, lpdw_process_id: *mut u32) -> u32;
            }
            let mut pid = 0u32;
            unsafe {
                if IsWindow(cached) != 0 {
                    GetWindowThreadProcessId(cached, &mut pid);
                    if pid == std::process::id() {
                        return cached;
                    }
                }
            }
            LEASH_HWND.store(0, Ordering::Relaxed);
        }

        struct SearchCtx {
            my_pid: u32,
            found: isize,
        }
        extern "system" fn enum_cb(hwnd: isize, lparam: isize) -> i32 {
            #[link(name = "user32")]
            extern "system" {
                fn GetWindowThreadProcessId(hwnd: isize, lpdw_process_id: *mut u32) -> u32;
                fn GetWindowTextW(hwnd: isize, lp_string: *mut u16, n_max_count: i32) -> i32;
            }
            let ctx = unsafe { &mut *(lparam as *mut SearchCtx) };
            let mut pid = 0u32;
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid == ctx.my_pid {
                    let mut buf = [0u16; 64];
                    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
                    if len > 0 && String::from_utf16_lossy(&buf[..len as usize]) == "Leash" {
                        ctx.found = hwnd;
                        return 0;
                    }
                }
            }
            1
        }
        #[link(name = "user32")]
        extern "system" {
            fn EnumWindows(
                lp_enum_func: extern "system" fn(isize, isize) -> i32,
                l_param: isize,
            ) -> i32;
        }
        let mut sctx = SearchCtx {
            my_pid: std::process::id(),
            found: 0,
        };
        unsafe {
            EnumWindows(enum_cb, &mut sctx as *mut SearchCtx as isize);
        }
        if sctx.found != 0 {
            LEASH_HWND.store(sctx.found, Ordering::Relaxed);
        }
        sctx.found
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
    }
}

fn show_leash_window_win32() {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "user32")]
        extern "system" {
            fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
            fn SetForegroundWindow(hwnd: isize) -> i32;
        }
        const SW_RESTORE: i32 = 9;
        let hwnd = find_own_leash_hwnd();
        if hwnd != 0 {
            unsafe {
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
            fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
        }
        const SW_HIDE: i32 = 0;
        let hwnd = find_own_leash_hwnd();
        if hwnd != 0 {
            unsafe {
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
        let id: Vec<u16> = "Leash.Desktop"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let hr = unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
        if hr != 0 {
            eprintln!("SetCurrentProcessExplicitAppUserModelID returned HRESULT 0x{hr:08X}");
        }
    }
}

fn main() -> eframe::Result<()> {
    platform::harden_dll_search_order();
    set_windows_app_id();
    let start_in_background = std::env::args().any(|a| a == "--background");

    // Enforce single instance: duplicate `--background` exits silently;
    // interactive launch wakes the existing instance via per-session event.
    let _instance_guard = match acquire_single_instance_mutex() {
        Some(handle) => handle,
        None => {
            if !start_in_background {
                signal_existing_instance_to_wake();
            }
            return Ok(());
        }
    };

    let wake_event = create_wake_event();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([880.0, 620.0])
            .with_min_inner_size([420.0, 420.0])
            .with_visible(!start_in_background)
            .with_icon(std::sync::Arc::new(leash_window_icon()))
            .with_title("Leash"),
        ..Default::default()
    };
    eframe::run_native(
        "Leash",
        options,
        Box::new(move |cc| Ok(Box::new(LeashApp::new(cc, start_in_background, wake_event)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_lockout_uses_mmss() {
        assert_eq!(format_lockout_mmss(600), "10:00");
        assert_eq!(format_lockout_mmss(65), "1:05");
        assert_eq!(format_lockout_mmss(9), "0:09");
        assert_eq!(format_lockout_mmss(0), "0:00");
        assert_eq!(format_lockout_mmss(-12), "0:00");
    }

    #[test]
    fn pairing_toggles_and_qr_reset_on_lock() {
        let (cmd_tx, _cmd_rx) = mpsc::channel();
        let (_evt_tx, evt_rx) = mpsc::channel();
        let mut app = LeashApp {
            screen: Screen::QrPairing,
            screen_entered: Instant::now(),
            reduced_motion: true,
            high_contrast: false,
            last_system_theme: None,
            last_window_focused: true,
            capture_excluded: false,
            service_connected: true,
            service_error: None,
            laptop_name: "TestPC".to_string(),
            status: TrayStatus::Online,
            paused: false,
            camera_enabled: true,
            pin_set: true,
            relay_url_input: "https://example.workers.dev".to_string(),
            relay_token_input: "relay-secret".to_string(),
            show_relay_token: true,
            pin_input: "123456".to_string(),
            pin_confirm_input: "123456".to_string(),
            show_pin: true,
            show_pin_confirm: true,
            terms_checked: true,
            submitting: false,
            form_error: None,
            status_message: None,
            relay_status: "online".to_string(),
            relay_error: None,
            unlock_pin_input: "654321".to_string(),
            show_unlock_pin: true,
            show_pairing_code: true,
            focus_screen_requested: false,
            pin_failed_attempts: 0,
            pin_locked_until: 0,
            pin_error: None,
            initial_routed: true,
            unlocked: true,
            paired_phone: None,
            qr_payload: "leash://pair?token=secret".to_string(),
            qr_expires_at: 99999,
            qr_matrix: vec![true, false, false, true],
            qr_size: 2,
            last_rotated_for_exp: None,
            last_seen_activity_id: None,
            pending_tray_action: Some(PendingTrayAction::Quit),
            hide_on_start: false,
            quitting: false,
            cmd_tx,
            evt_rx,
            tray_icon: None,
            pause_item: None,
            wake_stop: Arc::new(AtomicBool::new(false)),
        };

        app.lock_to_pin_if_ready();
        assert_eq!(app.screen, Screen::PinLock);
        assert!(!app.unlocked);
        assert!(!app.show_relay_token);
        assert!(!app.show_pin);
        assert!(!app.show_pin_confirm);
        assert!(!app.show_unlock_pin);
        assert!(!app.show_pairing_code);
        assert!(app.relay_token_input.is_empty());
        assert!(app.pin_input.is_empty());
        assert!(app.pin_confirm_input.is_empty());
        assert!(app.unlock_pin_input.is_empty());
        assert!(app.qr_payload.is_empty());
        assert!(app.qr_matrix.is_empty());
        assert_eq!(app.qr_size, 0);
        assert!(app.pending_tray_action.is_none());
    }
}
