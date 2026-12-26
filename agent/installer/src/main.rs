#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ops;

use eframe::egui;
use egui::{Color32, Margin, RichText, Rounding, Stroke, Vec2, Visuals};
use std::sync::mpsc::{self, Receiver};

const BG: Color32 = Color32::from_rgb(0xFA, 0xF9, 0xF5);
const SURFACE: Color32 = Color32::from_rgb(0xF5, 0xF4, 0xED);
const RAISED: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xDC);
const OUTLINE: Color32 = Color32::from_rgb(0xDE, 0xDC, 0xD1);
const PRIMARY: Color32 = Color32::from_rgb(0x14, 0x14, 0x13);
const SUCCESS: Color32 = Color32::from_rgb(0x1F, 0x6E, 0x43);
const DANGER: Color32 = Color32::from_rgb(0xB3, 0x26, 0x1E);
const DANGER_CONTAINER: Color32 = Color32::from_rgb(0xF5, 0xE8, 0xE6);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(0x14, 0x14, 0x13);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x5E, 0x5D, 0x59);

enum WorkerMsg {
    Log(String),
    Done(Result<(), String>),
}

struct InstallerApp {
    logs: Vec<String>,
    busy: bool,
    status_ok: Option<bool>,
    rx: Option<Receiver<WorkerMsg>>,
}

impl InstallerApp {
    fn new(cc: &eframe::CreationContext<'_>, auto_install: bool, auto_uninstall: bool) -> Self {
        let mut visuals = Visuals::light();
        visuals.panel_fill = BG;
        visuals.window_fill = SURFACE;
        visuals.override_text_color = Some(TEXT_PRIMARY);
        cc.egui_ctx.set_visuals(visuals);

        let mut app = Self {
            logs: vec![
                "Ready to install Leash (24/7 Windows Service + Native Desktop App).".to_string(),
            ],
            busy: false,
            status_ok: None,
            rx: None,
        };
        if auto_install {
            app.start_task(true, cc.egui_ctx.clone());
        } else if auto_uninstall {
            app.start_task(false, cc.egui_ctx.clone());
        }
        app
    }

    fn start_task(&mut self, is_install: bool, ctx: egui::Context) {
        if self.busy {
            return;
        }
        if !ops::is_elevated() {
            let arg = if is_install { "--install" } else { "--uninstall" };
            match ops::relaunch_elevated(arg) {
                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(err) => {
                    self.status_ok = Some(false);
                    self.logs.push(format!("Error: {err}"));
                }
            }
            return;
        }

        self.busy = true;
        self.status_ok = None;
        self.logs.clear();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        std::thread::spawn(move || {
            let mut emit = |line: &str| {
                let _ = tx.send(WorkerMsg::Log(line.to_string()));
                ctx.request_repaint();
            };
            let res = if is_install {
                ops::install_all(&mut emit)
            } else {
                ops::uninstall_all(&mut emit)
            };
            let _ = tx.send(WorkerMsg::Done(res));
            ctx.request_repaint();
        });
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    WorkerMsg::Log(line) => self.logs.push(line),
                    WorkerMsg::Done(Ok(())) => {
                        self.busy = false;
                        self.status_ok = Some(true);
                    }
                    WorkerMsg::Done(Err(err)) => {
                        self.busy = false;
                        self.status_ok = Some(false);
                        self.logs.push(format!("ERROR: {err}"));
                    }
                }
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::same(20.0)))
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Leash Setup")
                        .size(22.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("Installs 24/7 Windows Service + Native Leash Desktop App in C:\\Program Files\\LaptopControl")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );

                ui.add_space(16.0);

                egui::Frame::none()
                    .fill(SURFACE)
                    .stroke(Stroke::new(1.0_f32, OUTLINE))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("What will be configured").size(13.0).strong().color(PRIMARY));
                        ui.add_space(6.0);
                        for item in [
                            "• Auto-start LaptopControlService at boot (before sign-in)",
                            "• Auto-restart on crash + Event ID 4625 logon auditing",
                            "• Private Windows Firewall rule on TCP 8443 (never Public)",
                            "• System tray helper auto-launch + Settings > Apps uninstaller",
                        ] {
                            ui.label(RichText::new(item).size(12.0).color(TEXT_SECONDARY));
                        }
                    });

                ui.add_space(14.0);

                egui::Frame::none()
                    .fill(RAISED)
                    .stroke(Stroke::new(1.0_f32, OUTLINE))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_min_height(140.0);
                        egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                            for line in &self.logs {
                                let color = if line.starts_with("ERROR:") {
                                    DANGER
                                } else if line.contains("complete!") {
                                    SUCCESS
                                } else {
                                    TEXT_PRIMARY
                                };
                                ui.label(RichText::new(line).size(11.5).color(color));
                            }
                        });
                    });

                ui.add_space(16.0);

                ui.horizontal(|ui| {
                    let install_btn = egui::Button::new(
                        RichText::new(if self.busy { "Working…" } else { "Install 24/7" })
                            .strong()
                            .color(BG),
                    )
                    .fill(PRIMARY)
                    .min_size(Vec2::new(190.0, 44.0))
                    .rounding(Rounding::same(12.0));

                    if ui.add_enabled(!self.busy, install_btn).clicked() {
                        self.start_task(true, ctx.clone());
                    }

                    ui.add_space(8.0);

                    let uninstall_btn = egui::Button::new(
                        RichText::new("Uninstall").strong().color(DANGER),
                    )
                    .fill(DANGER_CONTAINER)
                    .stroke(Stroke::new(1.0_f32, DANGER.linear_multiply(0.45)))
                    .min_size(Vec2::new(140.0, 44.0))
                    .rounding(Rounding::same(12.0));

                    if ui.add_enabled(!self.busy, uninstall_btn).clicked() {
                        self.start_task(false, ctx.clone());
                    }
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let cli_install = args.iter().any(|a| a == "--install");
    let cli_uninstall = args.iter().any(|a| a == "--uninstall");

    if (cli_install || cli_uninstall) && ops::is_elevated() {
        let mut printer = |line: &str| println!("{line}");
        let res = if cli_install {
            ops::install_all(&mut printer)
        } else {
            ops::uninstall_all(&mut printer)
        };
        if let Err(err) = res {
            eprintln!("ERROR: {err}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([460.0, 460.0])
            .with_resizable(false)
            .with_icon(std::sync::Arc::new(leash_window_icon()))
            .with_title("Leash Installer"),
        ..Default::default()
    };
    eframe::run_native(
        "Leash Installer",
        options,
        Box::new(move |cc| Ok(Box::new(InstallerApp::new(cc, cli_install, cli_uninstall)))),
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
