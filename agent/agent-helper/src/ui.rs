use crate::{draw_qr_code, theme, AppView, DashTab, LaptopControlApp, WizardStage, WorkerCommand};
use chrono::Utc;
use eframe::egui;
use egui::{Color32, Margin, RichText, Rounding, Stroke, Vec2};

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
        .rounding(Rounding::same(16.0))
        .inner_margin(Margin::same(18.0))
}

fn pill_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active { theme::RAISED } else { Color32::TRANSPARENT };
    let text_color = if active { theme::TEXT_PRIMARY } else { theme::TEXT_SECONDARY };
    let btn = egui::Button::new(RichText::new(label).size(12.5).color(text_color))
        .fill(fill)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(99.0))
        .min_size(Vec2::new(0.0, 30.0));
    ui.add(btn)
}

fn primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let fill = if enabled {
        theme::PRIMARY
    } else {
        theme::PRIMARY.linear_multiply(0.45)
    };
    let btn = egui::Button::new(RichText::new(label).size(13.0).color(theme::BG))
        .fill(fill)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(10.0))
        .min_size(Vec2::new(0.0, 36.0));
    ui.add_enabled(enabled, btn)
}

fn secondary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).size(13.0).color(theme::TEXT_PRIMARY))
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
        .rounding(Rounding::same(10.0))
        .min_size(Vec2::new(0.0, 36.0));
    ui.add_enabled(enabled, btn)
}

fn status_pill(ui: &mut egui::Ui, label: &str, active: bool) {
    let fill = if active { theme::RAISED } else { theme::SURFACE };
    egui::Frame::none()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(12.0).color(theme::TEXT_PRIMARY));
        });
}

fn hairline(ui: &mut egui::Ui) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top();
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, theme::OUTLINE),
    );
    ui.add_space(1.0);
}

pub fn render_app(app: &mut LaptopControlApp, ctx: &egui::Context) {
    // Top bar
    egui::TopBottomPanel::top("leash_top_bar")
        .frame(
            egui::Frame::none()
                .fill(theme::BG)
                .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
                .inner_margin(Margin::symmetric(24.0, 14.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                // Ink L badge
                egui::Frame::none()
                    .fill(theme::PRIMARY)
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(9.0, 4.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new("L").size(14.0).strong().color(theme::BG));
                    });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Leash: Laptop Control")
                        .size(14.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill_button(ui, "Dashboard", app.view == AppView::Dashboard).clicked() {
                        app.view = AppView::Dashboard;
                    }
                    ui.add_space(4.0);
                    if pill_button(ui, "Setup Wizard", app.view == AppView::Wizard).clicked() {
                        app.view = AppView::Wizard;
                    }
                });
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(theme::BG).inner_margin(Margin::same(24.0)))
        .show(ctx, |ui| {
            if let Some(notice) = &app.last_notice.clone() {
                egui::Frame::none()
                    .fill(theme::RAISED)
                    .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::symmetric(14.0, 8.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(notice).size(12.5).color(theme::TEXT_PRIMARY));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Dismiss").clicked() {
                                    app.last_notice = None;
                                }
                            });
                        });
                    });
                ui.add_space(12.0);
            }

            match app.view {
                AppView::Wizard => render_wizard(app, ui),
                AppView::Dashboard => render_dashboard(app, ui),
            }
        });

    // QR modal for Dashboard "Pair phone"
    if app.show_qr_modal {
        egui::Window::new("Scan with Leash")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(card_frame().stroke(Stroke::new(1.0_f32, theme::PRIMARY.linear_multiply(0.35))))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Scan with the Leash app")
                            .size(16.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(12.0);
                    draw_qr_code(ui, &app.qr_matrix, app.qr_size, 220.0);
                    ui.add_space(10.0);
                    let rem = app
                        .qr_expires_at
                        .map(|exp| (exp - Utc::now().timestamp()).max(0))
                        .unwrap_or(119);
                    ui.label(
                        RichText::new(format!("EXPIRES IN {:02}:{:02}", rem / 60, rem % 60))
                            .monospace()
                            .size(12.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if secondary_button(ui, "Refresh code", app.service_connected).clicked() {
                            let _ = app.cmd_tx.send(WorkerCommand::RefreshQr);
                        }
                        if primary_button(ui, "Done", true).clicked() {
                            app.show_qr_modal = false;
                        }
                    });
                });
            });
    }
}

fn render_wizard(app: &mut LaptopControlApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.set_max_width(640.0);

            // Step pills
            ui.horizontal(|ui| {
                let active_idx = match app.wizard_stage {
                    WizardStage::Cloud => 0,
                    WizardStage::Connecting => 1,
                    WizardStage::Qr => 2,
                };
                for (idx, label) in ["1 Cloud details", "2 Connecting", "3 Pair phone"]
                    .iter()
                    .enumerate()
                {
                    if pill_button(ui, label, idx == active_idx).clicked() {
                        app.wizard_stage = match idx {
                            0 => WizardStage::Cloud,
                            1 => WizardStage::Connecting,
                            _ => WizardStage::Qr,
                        };
                    }
                    ui.add_space(6.0);
                }
            });

            ui.add_space(16.0);

            match app.wizard_stage {
                WizardStage::Cloud => {
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Connect the cloud. Enter your Cloudflare relay details.")
                                .size(20.0)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.add_space(14.0);

                        ui.label(RichText::new("Relay URL").size(12.0).color(theme::TEXT_SECONDARY));
                        ui.add_space(4.0);
                        ui.add_sized(
                            [ui.available_width(), 34.0],
                            egui::TextEdit::singleline(&mut app.relay_url_input)
                                .hint_text("https://laptopcontrol-relay.workers.dev"),
                        );
                        ui.add_space(12.0);

                        ui.label(RichText::new("Relay token").size(12.0).color(theme::TEXT_SECONDARY));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [ui.available_width() - 74.0, 34.0],
                                egui::TextEdit::singleline(&mut app.relay_token_input)
                                    .password(!app.show_token)
                                    .hint_text("Enter your RELAY_TOKEN secret"),
                            );
                            let lbl = if app.show_token { "Hide" } else { "Show" };
                            if secondary_button(ui, lbl, true).clicked() {
                                app.show_token = !app.show_token;
                            }
                        });

                        ui.add_space(16.0);
                        hairline(ui);
                        ui.add_space(12.0);

                        let can_connect = app.service_connected
                            && app.relay_url_input.trim().starts_with("https://")
                            && app.relay_token_input.trim().len() >= 8;

                        ui.horizontal(|ui| {
                            if secondary_button(ui, "Use local network only", app.service_connected)
                                .clicked()
                            {
                                let _ = app
                                    .cmd_tx
                                    .send(WorkerCommand::SetRelay(String::new(), String::new()));
                                app.wizard_stage = WizardStage::Qr;
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if primary_button(ui, "Connect", can_connect).clicked() {
                                    let _ = app.cmd_tx.send(WorkerCommand::SetRelay(
                                        app.relay_url_input.trim().to_string(),
                                        app.relay_token_input.trim().to_string(),
                                    ));
                                    app.wizard_stage = WizardStage::Connecting;
                                }
                            });
                        });
                    });
                }
                WizardStage::Connecting => {
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let connected = app.service_connected && app.relay_active_url.is_some();
                        ui.label(
                            RichText::new(if connected {
                                "Connecting. Relay configured."
                            } else {
                                "Connecting. Registering Cloudflare relay."
                            })
                            .size(20.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                        );
                        ui.add_space(12.0);
                        for (row, done) in [
                            ("Reach relay", app.service_connected),
                            ("Check token", connected),
                            ("Register device", connected),
                        ] {
                            hairline(ui);
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(row).size(13.5).color(theme::TEXT_PRIMARY));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        status_pill(
                                            ui,
                                            if done { "Done" } else { "Waiting" },
                                            done,
                                        );
                                    },
                                );
                            });
                            ui.add_space(8.0);
                        }
                        hairline(ui);
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            if secondary_button(ui, "Edit details", true).clicked() {
                                app.wizard_stage = WizardStage::Cloud;
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if primary_button(ui, "Continue to QR", true).clicked() {
                                    app.wizard_stage = WizardStage::Qr;
                                }
                            });
                        });
                    });
                }
                WizardStage::Qr => {
                    card_frame().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("Device connected. Scan with the Leash app.")
                                    .size(20.0)
                                    .strong()
                                    .color(theme::TEXT_PRIMARY),
                            );
                            ui.add_space(16.0);
                            draw_qr_code(ui, &app.qr_matrix, app.qr_size, 220.0);
                            ui.add_space(10.0);
                            let rem = app
                                .qr_expires_at
                                .map(|exp| (exp - Utc::now().timestamp()).max(0))
                                .unwrap_or(119);
                            ui.label(
                                RichText::new(format!("EXPIRES IN {:02}:{:02}", rem / 60, rem % 60))
                                    .monospace()
                                    .size(12.0)
                                    .color(theme::TEXT_SECONDARY),
                            );
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                if secondary_button(ui, "Refresh code", app.service_connected)
                                    .clicked()
                                {
                                    let _ = app.cmd_tx.send(WorkerCommand::RefreshQr);
                                }
                                if primary_button(ui, "Open dashboard", true).clicked() {
                                    app.view = AppView::Dashboard;
                                }
                            });
                        });
                    });
                }
            }
        });
    });
}

fn render_dashboard(app: &mut LaptopControlApp, ui: &mut egui::Ui) {
    ui.horizontal_top(|ui| {
        // 180px Sidebar
        ui.allocate_ui_with_layout(
            Vec2::new(180.0, ui.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.label(
                    RichText::new("Leash")
                        .size(14.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(&app.laptop_name)
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
                ui.add_space(14.0);

                for (tab, label) in [
                    (DashTab::Overview, "Overview"),
                    (DashTab::Devices, "Devices"),
                    (DashTab::Activity, "Activity"),
                    (DashTab::Settings, "Settings"),
                ] {
                    if pill_button(ui, label, app.dash_tab == tab).clicked() {
                        app.dash_tab = tab;
                    }
                    ui.add_space(4.0);
                }

                ui.add_space(24.0);
                hairline(ui);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Local: {}", app.local_addr))
                        .size(11.0)
                        .color(theme::TEXT_SECONDARY),
                );
            },
        );

        ui.add_space(16.0);

        // Vertical hairline divider
        let rect = ui.available_rect_before_wrap();
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() - 8.0, rect.top()),
                egui::pos2(rect.left() - 8.0, rect.bottom()),
            ],
            Stroke::new(1.0_f32, theme::OUTLINE),
        );

        // Main dashboard pane
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.set_width(ui.available_width());

            if !app.service_connected {
                card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Leash service offline.")
                            .size(18.0)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            app.service_error
                                .as_deref()
                                .unwrap_or("Start LaptopControlService (agent-service.exe)."),
                        )
                        .size(13.0)
                        .color(theme::TEXT_SECONDARY),
                    );
                    ui.add_space(12.0);
                    if primary_button(ui, "Retry connection", true).clicked() {
                        let _ = app.cmd_tx.send(WorkerCommand::PollNow);
                    }
                });
                return;
            }

            match app.dash_tab {
                DashTab::Overview => render_overview(app, ui),
                DashTab::Devices => render_devices(app, ui),
                DashTab::Activity => render_activity(app, ui),
                DashTab::Settings => render_settings(app, ui),
            }
        });
    });
}

fn render_overview(app: &mut LaptopControlApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Leash. Your laptop is online.")
                    .size(22.0)
                    .strong()
                    .color(theme::TEXT_PRIMARY),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                status_pill(ui, if app.paused { "Paused" } else { "Online" }, true);
                let conn = if app.relay_active_url.is_some() {
                    "Cloud relay"
                } else {
                    "Local Wi-Fi"
                };
                status_pill(ui, conn, false);
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, "Pair phone", true).clicked() {
                app.show_qr_modal = true;
                let _ = app.cmd_tx.send(WorkerCommand::RefreshQr);
            }
            ui.add_space(8.0);
            let pause_lbl = if app.paused {
                "Resume remote access"
            } else {
                "Pause remote access"
            };
            if secondary_button(ui, pause_lbl, true).clicked() {
                let _ = app.cmd_tx.send(WorkerCommand::SetPaused(!app.paused));
            }
        });
    });

    ui.add_space(18.0);

    // 4 flat oat performance cards
    let metrics = [
        ("CPU", format!("{:.0}%", app.cpu_pct), "Live usage"),
        (
            "RAM",
            format!("{:.0}%", app.ram_pct),
            &format!("{:.1} / {:.0} GB", app.ram_used_gb, app.ram_total_gb),
        ),
        ("Battery", app.battery_str.clone(), app.battery_sub.as_str()),
        ("Temperature", app.temp_str.clone(), app.temp_sub.as_str()),
    ];
    ui.columns(4, |cols| {
        for (i, (label, val, sub)) in metrics.iter().enumerate() {
            card_frame().show(&mut cols[i], |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(*label).size(12.0).color(theme::TEXT_SECONDARY));
                ui.add_space(6.0);
                ui.label(
                    RichText::new(val)
                        .size(22.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.label(RichText::new(*sub).size(11.5).color(theme::TEXT_SECONDARY));
            });
        }
    });

    ui.add_space(20.0);

    // Hairline rows
    let phone_sub = app
        .paired_phones
        .first()
        .map(|p| format!("{} · Key {}", p.name, p.fingerprint_short))
        .unwrap_or_else(|| "None paired".to_string());
    let phone_right = app
        .paired_phones
        .first()
        .map(|p| format!("Last seen {}", p.last_seen))
        .unwrap_or_else(|| "—".to_string());
    let relay_sub = app
        .relay_active_url
        .clone()
        .unwrap_or_else(|| "Not configured (Local Wi-Fi only)".to_string());

    for (title, detail, right) in [
        ("Paired phone", phone_sub.as_str(), phone_right.as_str()),
        (
            "Cloudflare relay",
            relay_sub.as_str(),
            if app.relay_active_url.is_some() {
                "Connected"
            } else {
                "Local"
            },
        ),
    ] {
        hairline(ui);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).size(13.5).strong().color(theme::TEXT_PRIMARY));
                ui.label(RichText::new(detail).size(12.0).color(theme::TEXT_SECONDARY));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(right).size(12.0).color(theme::TEXT_SECONDARY));
            });
        });
        ui.add_space(10.0);
    }

    for ev in app.activity.iter().take(2) {
        hairline(ui);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(&ev.title)
                        .size(13.5)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(&ev.detail)
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(&ev.time)
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                );
            });
        });
        ui.add_space(10.0);
    }
}

fn render_devices(app: &mut LaptopControlApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Devices. Manage paired phones.")
                .size(20.0)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, "Pair new phone", true).clicked() {
                app.show_qr_modal = true;
                let _ = app.cmd_tx.send(WorkerCommand::RefreshQr);
            }
        });
    });
    ui.add_space(14.0);

    if app.paired_phones.is_empty() {
        hairline(ui);
        ui.add_space(16.0);
        ui.label(RichText::new("No paired phones yet.").size(13.0).color(theme::TEXT_SECONDARY));
    } else {
        let mut to_revoke = None;
        for phone in &app.paired_phones {
            hairline(ui);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&phone.name).size(14.0).strong().color(theme::TEXT_PRIMARY));
                    ui.label(
                        RichText::new(format!(
                            "Last seen {} · Key {}",
                            phone.last_seen, phone.fingerprint_short
                        ))
                        .size(12.0)
                        .color(theme::TEXT_SECONDARY),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if secondary_button(ui, "Revoke", true).clicked() {
                        to_revoke = Some(phone.id.clone());
                    }
                });
            });
            ui.add_space(10.0);
        }
        if let Some(id) = to_revoke {
            let _ = app.cmd_tx.send(WorkerCommand::RevokeDevice(id));
        }
    }
}

fn render_activity(app: &mut LaptopControlApp, ui: &mut egui::Ui) {
    ui.label(
        RichText::new("Activity. Recent commands and photos.")
            .size(20.0)
            .strong()
            .color(theme::TEXT_PRIMARY),
    );
    ui.add_space(14.0);
    if app.activity.is_empty() {
        hairline(ui);
        ui.add_space(16.0);
        ui.label(RichText::new("No recent events yet.").size(13.0).color(theme::TEXT_SECONDARY));
    } else {
        for item in &app.activity {
            hairline(ui);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&item.title)
                            .size(13.5)
                            .strong()
                            .color(theme::TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(&item.detail)
                            .size(12.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(&item.time)
                            .size(12.0)
                            .color(theme::TEXT_SECONDARY),
                    );
                });
            });
            ui.add_space(10.0);
        }
    }
}

fn render_settings(app: &mut LaptopControlApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Settings. Relay and security preferences.")
                .size(20.0)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if secondary_button(ui, "Edit relay details", true).clicked() {
                app.wizard_stage = WizardStage::Cloud;
                app.view = AppView::Wizard;
            }
        });
    });
    ui.add_space(14.0);

    hairline(ui);
    ui.add_space(10.0);
    let mut cam = app.camera_enabled;
    if ui
        .checkbox(&mut cam, "Camera capture enabled (shows Windows notice)")
        .changed()
    {
        app.camera_enabled = cam;
        let _ = app.cmd_tx.send(WorkerCommand::SetCameraEnabled(cam));
    }
    ui.add_space(10.0);

    hairline(ui);
    ui.add_space(10.0);
    let mut startup = app.launch_at_startup;
    if ui
        .checkbox(&mut startup, "Start Leash silently in tray at Windows sign-in")
        .changed()
    {
        match crate::platform::set_startup_enabled(startup) {
            Ok(()) => app.launch_at_startup = startup,
            Err(e) => app.last_notice = Some(format!("Startup update failed: {e}")),
        }
    }
    ui.add_space(10.0);

    hairline(ui);
    ui.add_space(10.0);
    let mut paused = app.paused;
    if ui.checkbox(&mut paused, "Pause remote access").changed() {
        app.paused = paused;
        let _ = app.cmd_tx.send(WorkerCommand::SetPaused(paused));
    }
}
