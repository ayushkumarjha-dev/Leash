#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ops;

use eframe::egui;
use egui::{
    Color32, FontData, FontDefinitions, FontFamily, Margin, RichText, Rounding, Stroke, Vec2,
    Visuals,
};
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

const BG: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xF5);
const SURFACE: Color32 = Color32::from_rgb(0xF5, 0xF4, 0xED);
const RAISED: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xDC);
const OUTLINE: Color32 = Color32::from_rgb(0xDE, 0xDC, 0xD1);
const CONTROL_BORDER: Color32 = Color32::from_rgb(0x7A, 0x79, 0x70);
const INK: Color32 = Color32::from_rgb(0x14, 0x14, 0x13);
const MUTED: Color32 = Color32::from_rgb(0x5E, 0x5D, 0x59);
const SUCCESS: Color32 = Color32::from_rgb(0x1F, 0x6E, 0x43);
const DANGER: Color32 = Color32::from_rgb(0xB3, 0x26, 0x1E);
const DANGER_BG: Color32 = Color32::from_rgb(0xF5, 0xE8, 0xE6);
const ERROR_BORDER: Color32 = Color32::from_rgb(0x9E, 0x3C, 0x36);

const LEASH_ICON_64_RGBA: &[u8] = include_bytes!("../../assets/leash-64.rgba");

const INTER_REGULAR: &[u8] =
    include_bytes!("../../../android/app/src/main/res/font/inter_regular.ttf");
const INTER_BOLD: &[u8] =
    include_bytes!("../../../android/app/src/main/res/font/inter_bold.ttf");
const SOURCE_SERIF_4: &[u8] = include_bytes!("../../fonts/SourceSerif4.ttf");
const JETBRAINS_MONO: &[u8] = include_bytes!("../../fonts/JetBrainsMono.ttf");

const FEATURE_CARDS: [(&str, &str); 4] = [
    ("Power control", "Lock, sleep, restart, shut down, or schedule timed actions from your phone."),
    ("Performance", "Monitor live CPU, RAM, battery, and temperature when supported."),
    ("Camera", "Capture on demand or after failed Windows sign-ins, with a laptop notice."),
    ("Security", "One paired phone only, Argon2-hashed PIN, signed commands, and encrypted storage."),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Welcome,
    Installing,
    InstallDone,
    AlreadyInstalled,
    UninstallConfirm,
    Uninstalling,
    UninstallDone,
    Error,
}

enum WorkerMsg {
    InstallProgress(f32, usize, String),
    InstallDone(Result<(), String>),
    UninstallProgress(f32, String),
    UninstallDone(Result<(), String>),
}

struct InstallerApp {
    screen: Screen,
    screen_entered: Instant,
    reduced_motion: bool,
    elevated_attempt_done: bool,
    target_progress: f32,
    display_progress: f32,
    revealed_cards: usize,
    card_revealed_at: [Option<Instant>; 4],
    status_line: String,
    error_message: Option<String>,
    last_op_was_install: bool,
    busy: bool,
    rx: Option<Receiver<WorkerMsg>>,
}

impl InstallerApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        auto_install: bool,
        auto_uninstall_prompt: bool,
        auto_uninstall_now: bool,
        elevated_attempt_done: bool,
    ) -> Self {
        install_fonts(&cc.egui_ctx);
        let mut visuals = Visuals::light();
        visuals.panel_fill = BG;
        visuals.window_fill = SURFACE;
        visuals.extreme_bg_color = BG;
        visuals.override_text_color = Some(INK);
        visuals.selection.bg_fill = RAISED;
        visuals.selection.stroke = Stroke::new(1.5_f32, INK);
        cc.egui_ctx.set_visuals(visuals);

        let reduced_motion = ops::reduced_motion_enabled();
        let initial_screen = if auto_uninstall_prompt {
            Screen::UninstallConfirm
        } else if ops::is_installed() && !auto_install && !auto_uninstall_now {
            Screen::AlreadyInstalled
        } else {
            Screen::Welcome
        };

        let mut app = Self {
            screen: initial_screen,
            screen_entered: Instant::now(),
            reduced_motion,
            elevated_attempt_done,
            target_progress: 0.0,
            display_progress: 0.0,
            revealed_cards: 0,
            card_revealed_at: [None; 4],
            status_line: String::new(),
            error_message: None,
            last_op_was_install: true,
            busy: false,
            rx: None,
        };

        if auto_install {
            app.start_install(cc.egui_ctx.clone());
        } else if auto_uninstall_now {
            app.start_uninstall(cc.egui_ctx.clone());
        }
        app
    }

    fn go_to(&mut self, screen: Screen) {
        self.screen = screen;
        self.screen_entered = Instant::now();
    }

    fn ensure_elevated_or_relaunch(&mut self, ctx: &egui::Context, flag: &str, is_install: bool) -> bool {
        if ops::is_elevated() {
            return true;
        }
        self.last_op_was_install = is_install;
        if self.elevated_attempt_done {
            // One-shot guard prevents infinite UAC relaunch loops (`SEC-31`).
            self.error_message = Some(
                "Administrator permission could not be verified. Please right-click Leash-Setup.exe and select Run as administrator.".to_string(),
            );
            self.go_to(Screen::Error);
            return false;
        }
        match ops::relaunch_elevated(flag) {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(err) => {
                self.error_message = Some(err);
                self.go_to(Screen::Error);
            }
        }
        false
    }

    fn start_install(&mut self, ctx: egui::Context) {
        if self.busy {
            return;
        }
        if !self.ensure_elevated_or_relaunch(&ctx, "--install", true) {
            return;
        }

        self.busy = true;
        self.last_op_was_install = true;
        self.error_message = None;
        self.target_progress = 0.04;
        self.display_progress = 0.04;
        self.revealed_cards = 0;
        self.card_revealed_at = [None; 4];
        self.status_line = "Starting installation…".to_string();
        self.go_to(Screen::Installing);

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let mut progress_cb = |pct: f32, cards: usize, line: &str| {
                let _ = tx.send(WorkerMsg::InstallProgress(pct, cards, line.to_string()));
                ctx.request_repaint();
            };
            let res = ops::install_all_with_progress(&mut progress_cb);
            let _ = tx.send(WorkerMsg::InstallDone(res));
            ctx.request_repaint();
        });
    }

    fn start_uninstall(&mut self, ctx: egui::Context) {
        if self.busy {
            return;
        }
        if !self.ensure_elevated_or_relaunch(&ctx, "--uninstall-now", false) {
            return;
        }

        self.busy = true;
        self.last_op_was_install = false;
        self.error_message = None;
        self.target_progress = 0.08;
        self.display_progress = 0.08;
        self.status_line = "Stopping Leash…".to_string();
        self.go_to(Screen::Uninstalling);

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let mut progress_cb = |pct: f32, line: &str| {
                let _ = tx.send(WorkerMsg::UninstallProgress(pct, line.to_string()));
                ctx.request_repaint();
            };
            let res = ops::uninstall_all_with_progress(&mut progress_cb);
            let _ = tx.send(WorkerMsg::UninstallDone(res));
            ctx.request_repaint();
        });
    }

    fn drain_messages(&mut self) {
        let mut msgs = Vec::new();
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                msgs.push(msg);
            }
        }
        for msg in msgs {
            match msg {
                WorkerMsg::InstallProgress(pct, cards, line) => {
                    self.target_progress = pct.clamp(0.0, 1.0);
                    for idx in 0..cards.min(4) {
                        if self.card_revealed_at[idx].is_none() {
                            self.card_revealed_at[idx] = Some(Instant::now());
                        }
                    }
                    self.revealed_cards = self.revealed_cards.max(cards.min(4));
                    self.status_line = line;
                }
                WorkerMsg::InstallDone(Ok(())) => {
                    self.busy = false;
                    self.target_progress = 1.0;
                    self.display_progress = 1.0;
                    for slot in &mut self.card_revealed_at {
                        if slot.is_none() {
                            *slot = Some(Instant::now());
                        }
                    }
                    self.revealed_cards = 4;
                    self.go_to(Screen::InstallDone);
                }
                WorkerMsg::InstallDone(Err(err)) => {
                    self.busy = false;
                    self.error_message = Some(err);
                    self.go_to(Screen::Error);
                }
                WorkerMsg::UninstallProgress(pct, line) => {
                    self.target_progress = pct.clamp(0.0, 1.0);
                    self.status_line = line;
                }
                WorkerMsg::UninstallDone(Ok(())) => {
                    self.busy = false;
                    self.target_progress = 1.0;
                    self.display_progress = 1.0;
                    self.go_to(Screen::UninstallDone);
                }
                WorkerMsg::UninstallDone(Err(err)) => {
                    self.busy = false;
                    self.error_message = Some(err);
                    self.go_to(Screen::Error);
                }
            }
        }
    }

    fn anim_factor(&self, start: Instant, duration_s: f32) -> f32 {
        if self.reduced_motion {
            return 1.0;
        }
        let t = (start.elapsed().as_secs_f32() / duration_s).clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_messages();

        if (self.display_progress - self.target_progress).abs() > 0.002 {
            if self.reduced_motion {
                self.display_progress = self.target_progress;
            } else {
                self.display_progress += (self.target_progress - self.display_progress) * 0.14;
            }
            ctx.request_repaint();
        }
        let page_t = self.anim_factor(self.screen_entered, 0.25);
        if page_t < 1.0 {
            ctx.request_repaint();
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::same(28.0)))
            .show(ctx, |ui| {
                // Brand row
                ui.horizontal(|ui| {
                    let mono = egui::Frame::none()
                        .fill(INK)
                        .rounding(Rounding::same(8.0))
                        .inner_margin(Margin::symmetric(9.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("L").family(bold_family()).size(14.0).color(BG));
                        });
                    ctx.accesskit_node_builder(mono.response.id, |b| b.set_hidden());
                    ui.add_space(6.0);
                    ui.label(RichText::new("Leash").family(bold_family()).size(15.0).color(INK));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("v{}", ops::APP_VERSION))
                                .family(mono_family())
                                .size(12.5)
                                .color(MUTED),
                        );
                    });
                });

                let slide_offset = (1.0 - page_t) * 10.0;
                ui.add_space(18.0 + slide_offset);

                match self.screen {
                    Screen::Welcome => {
                        heading(ui, ctx, "Leash.", "Your laptop, in your hand.");
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "Install the Leash background service and desktop app on this Windows 11 laptop. You will accept the terms, connect your Cloudflare relay, set a 6-digit PIN, and pair one Android phone on first launch.",
                            )
                            .size(14.0)
                            .color(MUTED),
                        );

                        ui.add_space(28.0);

                        egui::Frame::none()
                            .fill(SURFACE)
                            .stroke(Stroke::new(1.0_f32, OUTLINE))
                            .rounding(Rounding::same(16.0))
                            .inner_margin(Margin::same(16.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("One-time install includes")
                                        .family(bold_family())
                                        .size(13.5)
                                        .color(INK),
                                );
                                ui.add_space(6.0);
                                for line in [
                                    "Background service that starts with Windows",
                                    "Scoped private LocalSubnet firewall rule on port 8443",
                                    "Event ID 4625 failed sign-in auditing",
                                    "Protected ACL on C:\\ProgramData\\LaptopControl",
                                    "Uninstall option in Windows Installed apps",
                                ] {
                                    ui.label(RichText::new(format!("· {line}")).size(13.0).color(MUTED));
                                }
                            });

                        ui.add_space(28.0);
                        if primary_button(ui, "Install", true, ui.available_width()).clicked() {
                            self.start_install(ctx.clone());
                        }
                    }

                    Screen::Installing => {
                        heading(ui, ctx, "Installing.", "Setting up Leash on this laptop.");
                        ui.add_space(14.0);
                        progress_bar(ui, self.display_progress);
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&self.status_line).size(13.0).color(MUTED));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{:.0}%", self.display_progress * 100.0))
                                        .family(mono_family())
                                        .size(12.5)
                                        .color(INK),
                                );
                            });
                        });
                        ui.add_space(18.0);

                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for (idx, (title, desc)) in FEATURE_CARDS.iter().enumerate() {
                                let Some(revealed_at) = self.card_revealed_at[idx] else {
                                    continue;
                                };
                                let t = self.anim_factor(revealed_at, 0.28);
                                if t < 1.0 {
                                    ctx.request_repaint();
                                }
                                let alpha = (t * 255.0).round() as u8;
                                let bg = Color32::from_rgba_unmultiplied(
                                    SURFACE.r(),
                                    SURFACE.g(),
                                    SURFACE.b(),
                                    alpha,
                                );
                                let ink = Color32::from_rgba_unmultiplied(
                                    INK.r(),
                                    INK.g(),
                                    INK.b(),
                                    alpha,
                                );
                                let muted = Color32::from_rgba_unmultiplied(
                                    MUTED.r(),
                                    MUTED.g(),
                                    MUTED.b(),
                                    alpha,
                                );
                                let stroke = Color32::from_rgba_unmultiplied(
                                    OUTLINE.r(),
                                    OUTLINE.g(),
                                    OUTLINE.b(),
                                    alpha,
                                );
                                egui::Frame::none()
                                    .fill(bg)
                                    .stroke(Stroke::new(1.0_f32, stroke))
                                    .rounding(Rounding::same(16.0))
                                    .inner_margin(Margin::symmetric(16.0, 12.0))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(*title)
                                                .family(bold_family())
                                                .size(14.0)
                                                .color(ink),
                                        );
                                        ui.add_space(2.0);
                                        ui.label(RichText::new(*desc).size(12.5).color(muted));
                                    });
                                ui.add_space(8.0);
                            }
                        });
                    }

                    Screen::InstallDone => {
                        success_badge(ui, ctx);
                        ui.add_space(12.0);
                        heading(ui, ctx, "Installed.", "Leash is ready for first launch.");
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "The background service is running. Open Leash to review the terms, verify your Cloudflare relay, set your 6-digit PIN, and pair your phone.",
                            )
                            .size(14.0)
                            .color(MUTED),
                        );
                        ui.add_space(18.0);
                        progress_bar(ui, 1.0);
                        ui.add_space(24.0);
                        if primary_button(ui, "Open Leash", true, ui.available_width()).clicked() {
                            match ops::open_leash() {
                                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                                Err(err) => {
                                    self.error_message = Some(err);
                                    self.go_to(Screen::Error);
                                }
                            }
                        }
                    }

                    Screen::AlreadyInstalled => {
                        heading(ui, ctx, "Already installed.", "Leash is on this laptop.");
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "Uninstalling removes the background service, paired phone, PIN, relay token, certificates, and all captured photos stored on this laptop.",
                            )
                            .size(14.0)
                            .color(MUTED),
                        );
                        ui.add_space(26.0);
                        if danger_button(ui, "Uninstall", true, ui.available_width()).clicked() {
                            self.go_to(Screen::UninstallConfirm);
                        }
                    }

                    Screen::UninstallConfirm => {
                        heading(ui, ctx, "Uninstall Leash?", "This permanently clears all data.");
                        ui.add_space(12.0);
                        egui::Frame::none()
                            .fill(DANGER_BG)
                            .stroke(Stroke::new(1.5_f32, ERROR_BORDER))
                            .rounding(Rounding::same(16.0))
                            .inner_margin(Margin::same(16.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    RichText::new("The following will be removed permanently:")
                                        .family(bold_family())
                                        .size(13.5)
                                        .color(DANGER),
                                );
                                ui.add_space(6.0);
                                for item in [
                                    "Windows background service and startup helper",
                                    "Paired Android phone binding",
                                    "6-digit PIN hash and Cloudflare relay token",
                                    "TLS certificates and all encrypted photos",
                                ] {
                                    ui.label(RichText::new(format!("· {item}")).size(13.0).color(INK));
                                }
                            });
                        ui.add_space(24.0);
                        ui.horizontal(|ui| {
                            if secondary_button(ui, "Cancel", true, 140.0).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            ui.add_space(10.0);
                            if danger_button(ui, "Confirm uninstall", true, ui.available_width())
                                .clicked()
                            {
                                self.start_uninstall(ctx.clone());
                            }
                        });
                    }

                    Screen::Uninstalling => {
                        heading(ui, ctx, "Uninstalling.", "Removing Leash and stored secrets.");
                        ui.add_space(14.0);
                        progress_bar(ui, self.display_progress);
                        ui.add_space(8.0);
                        ui.label(RichText::new(&self.status_line).size(13.0).color(MUTED));
                    }

                    Screen::UninstallDone => {
                        success_badge(ui, ctx);
                        ui.add_space(12.0);
                        heading(ui, ctx, "Removed.", "Leash has been uninstalled.");
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "The service, pairing record, PIN, relay token, certificates, and photos have been removed from this laptop.",
                            )
                            .size(14.0)
                            .color(MUTED),
                        );
                        ui.add_space(24.0);
                        if primary_button(ui, "Close", true, ui.available_width()).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }

                    Screen::Error => {
                        heading(ui, ctx, "Something stopped.", "The action could not finish.");
                        ui.add_space(12.0);
                        let msg = self
                            .error_message
                            .as_deref()
                            .unwrap_or("An unexpected error occurred.");
                        let err_frame = egui::Frame::none()
                            .fill(DANGER_BG)
                            .stroke(Stroke::new(1.5_f32, ERROR_BORDER))
                            .rounding(Rounding::same(16.0))
                            .inner_margin(Margin::same(16.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                let l = ui.label(RichText::new(msg).size(13.0).color(DANGER));
                                ctx.accesskit_node_builder(l.id, |b| b.set_hidden());
                            });
                        ctx.accesskit_node_builder(err_frame.response.id, |b| {
                            b.set_role(egui::accesskit::Role::Alert);
                            b.set_live(egui::accesskit::Live::Assertive);
                            b.set_name(msg);
                        });
                        ui.add_space(22.0);
                        if primary_button(ui, "Retry", true, ui.available_width()).clicked() {
                            if self.last_op_was_install {
                                self.start_install(ctx.clone());
                            } else {
                                self.start_uninstall(ctx.clone());
                            }
                        }
                    }
                }
            });
    }
}

fn heading(ui: &mut egui::Ui, ctx: &egui::Context, lead: &str, serif_tail: &str) {
    let full = format!("{lead} {serif_tail}");
    let resp = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let l1 = ui.label(RichText::new(lead).family(bold_family()).size(22.0).color(INK));
            let l2 = ui.label(RichText::new(serif_tail).family(serif_family()).size(22.0).color(INK));
            ctx.accesskit_node_builder(l1.id, |b| b.set_hidden());
            ctx.accesskit_node_builder(l2.id, |b| b.set_hidden());
        })
        .response;
    ctx.accesskit_node_builder(resp.id, |b| {
        b.set_role(egui::accesskit::Role::Heading);
        b.set_name(full);
    });
}

fn progress_bar(ui: &mut egui::Ui, fraction: f32) {
    let f = fraction.clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width(), 10.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(99.0), RAISED);
    ui.painter()
        .rect_stroke(rect, Rounding::same(99.0), Stroke::new(1.0_f32, CONTROL_BORDER));
    let fill_w = (rect.width() * f).max(if f > 0.0 { 10.0 } else { 0.0 });
    let fill_rect = egui::Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
    ui.painter().rect_filled(fill_rect, Rounding::same(99.0), INK);
}

fn success_badge(ui: &mut egui::Ui, ctx: &egui::Context) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::hover());
    ctx.accesskit_node_builder(resp.id, |b| b.set_hidden());
    let center = rect.center();
    ui.painter().circle_filled(center, 20.0, RAISED);
    ui.painter().circle_stroke(center, 19.5, Stroke::new(1.0_f32, SUCCESS));
    let p1 = egui::pos2(center.x - 7.0, center.y + 0.5);
    let p2 = egui::pos2(center.x - 2.0, center.y + 5.5);
    let p3 = egui::pos2(center.x + 8.0, center.y - 5.5);
    ui.painter().line_segment([p1, p2], Stroke::new(2.2_f32, SUCCESS));
    ui.painter().line_segment([p2, p3], Stroke::new(2.2_f32, SUCCESS));
}

fn paint_focus_ring(ui: &egui::Ui, resp: &egui::Response) {
    if resp.has_focus() {
        ui.painter()
            .rect_stroke(resp.rect.expand(3.0), Rounding::same(12.0), Stroke::new(2.0_f32, INK));
    }
}

fn primary_button(ui: &mut egui::Ui, label: &str, enabled: bool, width: f32) -> egui::Response {
    let (fill, text_color, stroke) = if enabled {
        (INK, BG, Stroke::NONE)
    } else {
        (RAISED, MUTED, Stroke::new(1.0_f32, CONTROL_BORDER))
    };
    let btn = egui::Button::new(RichText::new(label).family(bold_family()).size(14.0).color(text_color))
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(10.0))
        .min_size(Vec2::new(width, 46.0));
    let resp = ui.add_enabled(enabled, btn);
    paint_focus_ring(ui, &resp);
    resp
}

fn secondary_button(ui: &mut egui::Ui, label: &str, enabled: bool, width: f32) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).family(bold_family()).size(13.5).color(INK))
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, CONTROL_BORDER))
        .rounding(Rounding::same(10.0))
        .min_size(Vec2::new(width, 46.0));
    let resp = ui.add_enabled(enabled, btn);
    paint_focus_ring(ui, &resp);
    resp
}

fn danger_button(ui: &mut egui::Ui, label: &str, enabled: bool, width: f32) -> egui::Response {
    let (fill, text_color, stroke) = if enabled {
        (DANGER, BG, Stroke::NONE)
    } else {
        (RAISED, MUTED, Stroke::new(1.0_f32, CONTROL_BORDER))
    };
    let btn = egui::Button::new(RichText::new(label).family(bold_family()).size(14.0).color(text_color))
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(10.0))
        .min_size(Vec2::new(width, 46.0));
    let resp = ui.add_enabled(enabled, btn);
    paint_focus_ring(ui, &resp);
    resp
}

fn bold_family() -> FontFamily {
    FontFamily::Name("inter_bold".into())
}

fn serif_family() -> FontFamily {
    FontFamily::Name("source_serif".into())
}

fn mono_family() -> FontFamily {
    FontFamily::Name("jetbrains_mono".into())
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("inter_regular".to_owned(), FontData::from_static(INTER_REGULAR));
    fonts
        .font_data
        .insert("inter_bold".to_owned(), FontData::from_static(INTER_BOLD));
    fonts
        .font_data
        .insert("source_serif".to_owned(), FontData::from_static(SOURCE_SERIF_4));
    fonts
        .font_data
        .insert("jetbrains_mono".to_owned(), FontData::from_static(JETBRAINS_MONO));

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter_regular".to_owned());
    fonts
        .families
        .insert(bold_family(), vec!["inter_bold".to_owned(), "inter_regular".to_owned()]);
    fonts
        .families
        .insert(serif_family(), vec!["source_serif".to_owned(), "inter_regular".to_owned()]);
    fonts
        .families
        .insert(mono_family(), vec!["jetbrains_mono".to_owned(), "inter_regular".to_owned()]);

    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    ops::harden_dll_search_order();
    let args: Vec<String> = std::env::args().collect();
    let cli_install = args.iter().any(|a| a == "--install");
    let cli_uninstall = args.iter().any(|a| a == "--uninstall");
    let cli_uninstall_now = args.iter().any(|a| a == "--uninstall-now");
    let elevated_attempt = args.iter().any(|a| a == "--elevated-attempt");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([520.0, 560.0])
            .with_min_inner_size([420.0, 420.0])
            .with_resizable(true)
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: LEASH_ICON_64_RGBA.to_vec(),
                width: 64,
                height: 64,
            }))
            .with_title("Leash Installer"),
        ..Default::default()
    };
    eframe::run_native(
        "Leash Installer",
        options,
        Box::new(move |cc| {
            Ok(Box::new(InstallerApp::new(
                cc,
                cli_install,
                cli_uninstall,
                cli_uninstall_now,
                elevated_attempt,
            )))
        }),
    )
}
