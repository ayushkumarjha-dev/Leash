//! Leash Windows 11 desktop UI: strict first-launch setup, 60s QR ring,
//! PIN-locked later launches, and single-device-only dashboard.

use crate::{theme, LeashApp, Screen, WorkerCommand};
use chrono::Utc;
use eframe::egui;
use egui::{Color32, Key, Margin, Pos2, RichText, Rounding, Stroke, Vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

const TERMS_SECTIONS: [(&str, &str); 7] = [
    (
        "1. Owner-only use",
        "Install and use Leash only on laptops and Android phones that you personally own or have explicit legal permission to manage. Unauthorized access to another person's device is prohibited.",
    ),
    (
        "2. Remote power control",
        "Once paired, your phone can send signed commands to lock, sleep, restart, shut down, or schedule a timed restart or shutdown on this laptop. Sleeping or powered-off laptops cannot receive commands.",
    ),
    (
        "3. Performance data",
        "Leash reads live CPU usage, memory usage, battery level/charging state, uptime, and temperature (when reported by hardware sensors) and shares it with your paired phone over your encrypted connection.",
    ),
    (
        "4. Camera capture & notices",
        "Your paired phone may request a manual webcam photo, and Leash can capture a photo after a failed Windows sign-in (Event ID 4625) when enabled. Leash displays a Windows notification on this laptop whenever a remote command or photo capture occurs.",
    ),
    (
        "5. Data storage & relay",
        "Your 6-digit PIN is hashed with Argon2id before saving. Captured photos are encrypted at rest on this laptop. Your Cloudflare relay URL and token are stored locally inside C:\\ProgramData\\LaptopControl and used only to maintain an outbound WebSocket relay. The relay token alone cannot send control commands.",
    ),
    (
        "6. One paired phone only",
        "Each laptop installation binds permanently to one Android phone. The background service rejects every additional pairing request. To pair a different phone, you must uninstall and reinstall Leash on Windows.",
    ),
    (
        "7. Deletion & forgotten PIN",
        "Uninstalling Leash from this installer or Windows Installed apps permanently deletes the background service, pairing record, PIN hash, relay token, certificates, and encrypted photos stored on this laptop. If you forget your 6-digit PIN, uninstall and reinstall Leash to reset.",
    ),
];

pub fn render_app(app: &mut LeashApp, ctx: &egui::Context) {
    let page_t = anim_ease(app.screen_entered, 0.25, app.reduced_motion);
    if page_t < 1.0 {
        ctx.request_repaint();
    }

    egui::TopBottomPanel::top("leash_brand_bar")
        .frame(
            egui::Frame::none()
                .fill(theme::BG)
                .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
                .inner_margin(Margin::symmetric(28.0, 14.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                egui::Frame::none()
                    .fill(theme::INK)
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(9.0, 4.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("L")
                                .family(theme::bold_family())
                                .size(14.0)
                                .color(theme::BG),
                        );
                    });
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Leash")
                        .family(theme::bold_family())
                        .size(15.0)
                        .color(theme::INK),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (icon, text, color) = if !app.service_connected {
                        ("!", "Service offline", theme::DANGER)
                    } else if app.paused {
                        ("||", "Paused", theme::WARNING)
                    } else {
                        ("•", "Service running", theme::SUCCESS)
                    };
                    status_pill(ui, &format!("{icon} {text}"), color);
                });
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(theme::BG).inner_margin(Margin::same(28.0)))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let slide_y = (1.0 - page_t) * 10.0;
                ui.add_space(slide_y);

                ui.vertical_centered(|ui| {
                    ui.set_max_width(640.0);
                    match app.screen {
                        Screen::ConnectingService => render_connecting_service(app, ui, ctx),
                        Screen::Terms => render_terms(app, ui, ctx),
                        Screen::CloudAndPin => render_cloud_and_pin(app, ui, ctx),
                        Screen::QrPairing => render_qr_pairing(app, ui, ctx),
                        Screen::Connected => render_connected(app, ui, ctx),
                        Screen::PinLock => render_pin_lock(app, ui, ctx),
                        Screen::Dashboard => render_dashboard(app, ui),
                    }
                });
            });
        });
}

fn render_connecting_service(app: &mut LeashApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    ui.add_space(40.0);
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        heading(ui, "Starting Leash.", "Connecting to the background service.");
        ui.add_space(12.0);
        if let Some(err) = &app.service_error {
            error_banner(ui, err);
            ui.add_space(14.0);
            if primary_button(ui, "Retry", !app.submitting, false, ui.available_width()).clicked() {
                let _ = app.cmd_tx.send(WorkerCommand::PollNow);
            }
        } else {
            ui.horizontal(|ui| {
                pulse_dot(ui, theme::INK, app.reduced_motion, ctx);
                ui.label(
                    RichText::new("Waiting for the Leash service on this laptop…")
                        .size(13.5)
                        .color(theme::MUTED),
                );
            });
        }
    });
}

fn render_terms(app: &mut LeashApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            status_pill(ui, "DRAFT FOR REVIEW", theme::WARNING);
            ui.label(
                RichText::new("Step 1 of 3")
                    .family(theme::mono_family())
                    .size(11.0)
                    .color(theme::MUTED),
            );
        });
        ui.add_space(10.0);
        heading(ui, "Terms & conditions.", "Please read before using Leash.");
        ui.add_space(14.0);

        egui::Frame::none()
            .fill(theme::BG)
            .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt("terms_scroll")
                    .max_height(260.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(
                                "Draft legal text — review and customize before distributing publicly.",
                            )
                            .size(11.5)
                            .italics()
                            .color(theme::MUTED),
                        );
                        ui.add_space(10.0);
                        for (idx, (title, body)) in TERMS_SECTIONS.iter().enumerate() {
                            if idx > 0 {
                                hairline(ui);
                                ui.add_space(8.0);
                            }
                            ui.label(
                                RichText::new(*title)
                                    .family(theme::bold_family())
                                    .size(13.0)
                                    .color(theme::INK),
                            );
                            ui.add_space(3.0);
                            ui.label(RichText::new(*body).size(12.5).color(theme::MUTED));
                            ui.add_space(10.0);
                        }
                    });
            });

        ui.add_space(14.0);
        ui.checkbox(
            &mut app.terms_checked,
            RichText::new("I accept these terms and confirm I own this laptop.")
                .size(13.5)
                .color(theme::INK),
        );

        if let Some(err) = &app.form_error {
            ui.add_space(10.0);
            error_banner(ui, err);
        }

        ui.add_space(16.0);
        let can_continue = app.service_connected && app.terms_checked && !app.submitting;
        let enter_pressed = ctx.input(|i| i.key_pressed(Key::Enter));
        let label = if app.submitting {
            "Saving…"
        } else if app.form_error.is_some() {
            "Retry"
        } else {
            "Continue"
        };
        if primary_button(ui, label, can_continue, app.submitting, ui.available_width()).clicked()
            || (can_continue && enter_pressed)
        {
            app.submitting = true;
            app.form_error = None;
            let _ = app.cmd_tx.send(WorkerCommand::AcceptTerms);
        }

        if !app.terms_checked {
            ui.add_space(6.0);
            ui.label(
                RichText::new("Check \"I accept\" above to enable Continue.")
                    .size(12.0)
                    .color(theme::MUTED),
            );
        } else if !app.service_connected {
            ui.add_space(6.0);
            ui.label(
                RichText::new("Waiting for the Leash background service to come online.")
                    .size(12.0)
                    .color(theme::DANGER),
            );
        }
    });
}

fn render_cloud_and_pin(app: &mut LeashApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("STEP 2 OF 3")
                .family(theme::mono_family())
                .size(11.0)
                .color(theme::MUTED),
        );
        ui.add_space(8.0);
        heading(ui, "Connect & protect.", "Enter your Cloudflare relay and set a PIN.");
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Leash checks your relay URL and token before moving on. Your 6-digit PIN locks this desktop app on future launches.",
            )
            .size(12.5)
            .color(theme::MUTED),
        );
        ui.add_space(16.0);

        let url_trimmed = app.relay_url_input.trim().to_string();
        let token_trimmed = app.relay_token_input.trim().to_string();
        let url_valid = url_trimmed.starts_with("https://") && url_trimmed.len() >= 12;
        let token_valid = token_trimmed.len() >= 6;
        let pin_valid =
            app.pin_input.len() == 6 && app.pin_input.bytes().all(|b| b.is_ascii_digit());
        let confirm_valid = pin_valid && app.pin_confirm_input == app.pin_input;

        // Relay URL
        field_label(ui, "Cloudflare Relay URL");
        ui.add_sized(
            [ui.available_width(), 44.0],
            egui::TextEdit::singleline(&mut app.relay_url_input)
                .interactive(!app.submitting)
                .hint_text("https://laptopcontrol-relay.workers.dev"),
        );
        if !app.relay_url_input.is_empty() && !url_valid {
            inline_error(ui, "Enter a full Cloudflare Worker URL starting with https://");
        }
        ui.add_space(12.0);

        // Relay token
        field_label(ui, "Relay token");
        ui.horizontal(|ui| {
            ui.add_sized(
                [(ui.available_width() - 88.0).max(160.0), 44.0],
                egui::TextEdit::singleline(&mut app.relay_token_input)
                    .interactive(!app.submitting)
                    .password(!app.show_relay_token)
                    .hint_text("Enter your RELAY_TOKEN secret"),
            );
            let toggle = if app.show_relay_token { "Hide" } else { "Show" };
            if secondary_button(ui, toggle, !app.submitting, 80.0).clicked() {
                app.show_relay_token = !app.show_relay_token;
            }
        });
        if !app.relay_token_input.is_empty() && !token_valid {
            inline_error(ui, "Relay token looks too short (at least 6 characters).");
        }
        ui.add_space(12.0);
        hairline(ui);
        ui.add_space(12.0);

        // 6-digit PIN
        field_label(ui, "6-digit PIN");
        ui.horizontal(|ui| {
            let resp = ui.add_sized(
                [(ui.available_width() - 88.0).max(160.0), 44.0],
                egui::TextEdit::singleline(&mut app.pin_input)
                    .interactive(!app.submitting)
                    .password(!app.show_pin)
                    .char_limit(6)
                    .hint_text("000000"),
            );
            if resp.changed() {
                app.pin_input.retain(|c| c.is_ascii_digit());
            }
            let toggle = if app.show_pin { "Hide" } else { "Show" };
            if secondary_button(ui, toggle, !app.submitting, 80.0).clicked() {
                app.show_pin = !app.show_pin;
            }
        });
        if !app.pin_input.is_empty() && !pin_valid {
            inline_error(ui, "PIN must be exactly 6 digits.");
        }
        ui.add_space(12.0);

        // Confirm PIN
        field_label(ui, "Confirm PIN");
        ui.horizontal(|ui| {
            let resp = ui.add_sized(
                [(ui.available_width() - 88.0).max(160.0), 44.0],
                egui::TextEdit::singleline(&mut app.pin_confirm_input)
                    .interactive(!app.submitting)
                    .password(!app.show_pin_confirm)
                    .char_limit(6)
                    .hint_text("Re-enter your 6-digit PIN"),
            );
            if resp.changed() {
                app.pin_confirm_input.retain(|c| c.is_ascii_digit());
            }
            let toggle = if app.show_pin_confirm { "Hide" } else { "Show" };
            if secondary_button(ui, toggle, !app.submitting, 80.0).clicked() {
                app.show_pin_confirm = !app.show_pin_confirm;
            }
        });
        if !app.pin_confirm_input.is_empty() && !confirm_valid {
            inline_error(ui, "Both PIN entries must match.");
        }

        if let Some(err) = &app.form_error {
            ui.add_space(12.0);
            error_banner(ui, err);
        }

        ui.add_space(18.0);
        let ready =
            app.service_connected && url_valid && token_valid && confirm_valid && !app.submitting;
        let enter_pressed = ctx.input(|i| i.key_pressed(Key::Enter));
        let btn_label = if app.submitting {
            "Checking relay…"
        } else if app.form_error.is_some() {
            "Retry"
        } else {
            "Continue"
        };
        if primary_button(ui, btn_label, ready, app.submitting, ui.available_width()).clicked()
            || (ready && enter_pressed)
        {
            app.submitting = true;
            app.form_error = None;
            let _ = app.cmd_tx.send(WorkerCommand::SetupRelayAndPin {
                relay_url: url_trimmed,
                relay_token: token_trimmed,
                pin: app.pin_input.clone(),
            });
        }

        if !ready && !app.submitting {
            let reason = if !app.service_connected {
                "Waiting for the Leash background service."
            } else if !url_valid {
                "Enter a valid https:// Cloudflare relay URL to continue."
            } else if !token_valid {
                "Enter your relay token to continue."
            } else if !pin_valid {
                "Enter a 6-digit numeric PIN to continue."
            } else {
                "Confirm PIN must match your 6-digit PIN."
            };
            ui.add_space(6.0);
            ui.label(RichText::new(reason).size(12.0).color(theme::MUTED));
        }
    });
}

fn render_qr_pairing(app: &mut LeashApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let now = Utc::now().timestamp();
    let remaining = if app.qr_expires_at > 0 {
        (app.qr_expires_at - now).clamp(0, 60)
    } else {
        0
    };
    let progress = remaining as f32 / 60.0;
    // Repaint smoothly for countdown ring and waiting pulse.
    ctx.request_repaint_after(std::time::Duration::from_millis(250));

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("STEP 3 OF 3")
                    .family(theme::mono_family())
                    .size(11.0)
                    .color(theme::MUTED),
            );
            ui.add_space(8.0);
            heading(ui, "Pair your phone.", "Scan this code in the Leash Android app.");
            ui.add_space(16.0);

            if !app.service_connected || app.relay_status == "offline" {
                let msg = if !app.service_connected {
                    "Background service is offline. Reconnecting automatically…"
                } else {
                    app.relay_error
                        .as_deref()
                        .unwrap_or("Cloudflare relay is offline. Reconnecting automatically…")
                };
                error_banner(ui, msg);
                ui.add_space(12.0);
            }

            // White QR tile
            draw_qr_code(ui, &app.qr_matrix, app.qr_size, 224.0);
            ui.add_space(14.0);

            // 60-second circular countdown ring + mono label
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 210.0).max(0.0) * 0.5);
                draw_countdown_ring(ui, progress, 36.0);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("EXPIRES IN 00:{remaining:02}"))
                            .family(theme::mono_family())
                            .size(13.0)
                            .color(if remaining <= 10 {
                                theme::DANGER
                            } else {
                                theme::INK
                            }),
                    );
                    ui.label(
                        RichText::new("Rotates automatically every 60s")
                            .size(11.5)
                            .color(theme::MUTED),
                    );
                });
            });

            ui.add_space(14.0);
            hairline(ui);
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 210.0).max(0.0) * 0.5);
                pulse_dot(ui, theme::INK, app.reduced_motion, ctx);
                ui.label(
                    RichText::new("Waiting for your Android phone…")
                        .size(13.0)
                        .color(theme::MUTED),
                );
            });

            if !app.service_connected || app.relay_status == "offline" {
                ui.add_space(14.0);
                if primary_button(ui, "Retry connection", true, false, 200.0).clicked() {
                    let _ = app.cmd_tx.send(WorkerCommand::PollNow);
                }
            }
        });
    });
}

fn render_connected(app: &mut LeashApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let phone_name = app
        .paired_phone
        .as_ref()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "your Android device".to_string());
    let phone_model = app
        .paired_phone
        .as_ref()
        .map(|p| p.model.clone())
        .unwrap_or_default();

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            success_badge(ui);
            ui.add_space(14.0);
            heading(ui, "Connected.", &format!("Successfully connected to {phone_name}."));
            if !phone_model.is_empty() && phone_model != phone_name {
                ui.add_space(6.0);
                ui.label(RichText::new(phone_model).size(13.5).color(theme::MUTED));
            }
            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    "Your laptop is now permanently paired with this single phone. Confirm with your fingerprint on Android to finish opening the app.",
                )
                .size(13.0)
                .color(theme::MUTED),
            );
            ui.add_space(24.0);
            let enter = ctx.input(|i| i.key_pressed(Key::Enter));
            if primary_button(ui, "Continue to Dashboard", true, false, 260.0).clicked() || enter {
                app.go_to(Screen::Dashboard);
            }
            ui.add_space(8.0);
        });
    });
}

fn render_pin_lock(app: &mut LeashApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    let now = Utc::now().timestamp();
    let lock_remaining = (app.pin_locked_until - now).max(0);
    let is_locked = lock_remaining > 0;
    if is_locked {
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }

    ui.add_space(24.0);
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            heading(ui, "Enter your PIN.", "Unlock Leash on this laptop.");
            ui.add_space(6.0);
            ui.label(
                RichText::new("Enter your 6-digit PIN to view your connected phone.")
                    .size(13.0)
                    .color(theme::MUTED),
            );
            ui.add_space(20.0);

            ui.horizontal(|ui| {
                let field_w = (ui.available_width() - 92.0).max(160.0);
                let resp = ui.add_sized(
                    [field_w, 46.0],
                    egui::TextEdit::singleline(&mut app.unlock_pin_input)
                        .interactive(!is_locked && !app.submitting)
                        .password(!app.show_unlock_pin)
                        .char_limit(6)
                        .hint_text("6-digit PIN"),
                );
                if app.unlock_focus_requested {
                    resp.request_focus();
                    app.unlock_focus_requested = false;
                }
                if resp.changed() {
                    app.unlock_pin_input.retain(|c| c.is_ascii_digit());
                    app.pin_error = None;
                }
                let toggle = if app.show_unlock_pin { "Hide" } else { "Show" };
                if secondary_button(ui, toggle, !is_locked && !app.submitting, 82.0).clicked() {
                    app.show_unlock_pin = !app.show_unlock_pin;
                }
            });

            if is_locked {
                ui.add_space(12.0);
                error_banner(
                    ui,
                    &format!(
                        "Too many wrong attempts ({}). Try again in 00:{:02}.",
                        app.pin_failed_attempts, lock_remaining
                    ),
                );
            } else if let Some(err) = &app.pin_error {
                ui.add_space(12.0);
                error_banner(ui, err);
            }

            ui.add_space(18.0);
            let pin_ready = app.unlock_pin_input.len() == 6
                && app.unlock_pin_input.bytes().all(|b| b.is_ascii_digit())
                && !is_locked
                && !app.submitting
                && app.service_connected;
            let enter = ctx.input(|i| i.key_pressed(Key::Enter));
            let label = if app.submitting { "Verifying…" } else { "Unlock" };
            if primary_button(ui, label, pin_ready, app.submitting, ui.available_width()).clicked()
                || (pin_ready && enter)
            {
                app.submitting = true;
                app.pin_error = None;
                let _ = app
                    .cmd_tx
                    .send(WorkerCommand::VerifyPin(app.unlock_pin_input.clone()));
            }

            if !pin_ready && !app.submitting {
                ui.add_space(6.0);
                let hint = if !app.service_connected {
                    "Waiting for the Leash background service."
                } else if is_locked {
                    "Temporarily locked after 5 failed attempts."
                } else {
                    "Enter all 6 digits to unlock."
                };
                ui.label(RichText::new(hint).size(12.0).color(theme::MUTED));
            }

            ui.add_space(16.0);
            hairline(ui);
            ui.add_space(12.0);
            ui.label(
                RichText::new("Forgot your PIN? Uninstall and reinstall Leash to reset.")
                    .size(12.0)
                    .color(theme::MUTED),
            );
        });
    });
}

fn render_dashboard(app: &mut LeashApp, ui: &mut egui::Ui) {
    ui.add_space(12.0);
    heading(ui, "Leash.", &format!("Paired phone on {}.", app.laptop_name));
    ui.add_space(16.0);

    match &app.paired_phone {
        Some(phone) => {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&phone.name)
                                .family(theme::bold_family())
                                .size(22.0)
                                .color(theme::INK),
                        );
                        ui.add_space(2.0);
                        ui.label(RichText::new(&phone.model).size(13.5).color(theme::MUTED));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (icon, label, color) = if phone.online {
                            ("•", "Online", theme::SUCCESS)
                        } else {
                            ("!", "Offline", theme::MUTED)
                        };
                        status_pill(ui, &format!("{icon} {label}"), color);
                    });
                });

                ui.add_space(16.0);
                detail_row(ui, "Device name", &phone.name);
                detail_row(ui, "Model", &phone.model);
                detail_row(
                    ui,
                    "Status",
                    if phone.online { "Online" } else { "Offline" },
                );
                detail_row(ui, "Last seen", &phone.last_seen_label);
                detail_row(ui, "Connection type", &phone.connection_label);
            });
        }
        None => {
            card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("No phone connected yet.")
                        .family(theme::bold_family())
                        .size(16.0)
                        .color(theme::INK),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Waiting for device state from the background service.")
                        .size(13.0)
                        .color(theme::MUTED),
                );
            });
        }
    }

    ui.add_space(14.0);
    egui::Frame::none()
        .fill(theme::RAISED)
        .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(
                    "One phone only. To change phones, uninstall and reinstall Leash on Windows.",
                )
                .size(12.5)
                .color(theme::MUTED),
            );
        });
}

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
        .rounding(Rounding::same(16.0))
        .inner_margin(Margin::same(24.0))
}

fn heading(ui: &mut egui::Ui, lead: &str, serif_tail: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            RichText::new(lead)
                .family(theme::bold_family())
                .size(22.0)
                .color(theme::INK),
        );
        ui.label(
            RichText::new(serif_tail)
                .family(theme::serif_family())
                .size(22.0)
                .color(theme::INK),
        );
    });
}

fn field_label(ui: &mut egui::Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .family(theme::bold_family())
            .size(12.5)
            .color(theme::INK),
    );
    ui.add_space(4.0);
}

fn inline_error(ui: &mut egui::Ui, message: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(message).size(12.0).color(theme::DANGER));
}

fn error_banner(ui: &mut egui::Ui, message: &str) {
    egui::Frame::none()
        .fill(theme::DANGER_BG)
        .stroke(Stroke::new(1.0_f32, theme::DANGER.linear_multiply(0.35)))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(message).size(12.5).color(theme::DANGER));
        });
}

fn status_pill(ui: &mut egui::Ui, label: &str, accent: Color32) {
    egui::Frame::none()
        .fill(theme::RAISED)
        .stroke(Stroke::new(1.0_f32, theme::OUTLINE))
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.5).color(accent));
        });
}

fn detail_row(ui: &mut egui::Ui, label: &str, value: &str) {
    hairline(ui);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(theme::MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .family(theme::bold_family())
                    .size(13.0)
                    .color(theme::INK),
            );
        });
    });
    ui.add_space(10.0);
}

fn hairline(ui: &mut egui::Ui) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top();
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, theme::OUTLINE),
    );
}

fn primary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    loading: bool,
    width: f32,
) -> egui::Response {
    let (fill, text_color, stroke) = if enabled {
        (theme::INK, theme::BG, Stroke::NONE)
    } else if loading {
        (theme::INK.linear_multiply(0.75), theme::BG, Stroke::NONE)
    } else {
        (
            theme::RAISED,
            theme::MUTED,
            Stroke::new(1.0_f32, theme::OUTLINE),
        )
    };
    let btn = egui::Button::new(
        RichText::new(label)
            .family(theme::bold_family())
            .size(14.0)
            .color(text_color),
    )
    .fill(fill)
    .stroke(stroke)
    .rounding(Rounding::same(10.0))
    .min_size(Vec2::new(width, 46.0));
    ui.add_enabled(enabled, btn)
}

fn secondary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    width: f32,
) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .family(theme::bold_family())
            .size(13.0)
            .color(theme::INK),
    )
    .fill(theme::SURFACE)
    .stroke(Stroke::new(1.0_f32, theme::STRONG_OUTLINE))
    .rounding(Rounding::same(10.0))
    .min_size(Vec2::new(width, 44.0));
    ui.add_enabled(enabled, btn)
}

fn draw_qr_code(ui: &mut egui::Ui, matrix: &[bool], size: usize, target_px: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(target_px), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(14.0), Color32::WHITE);
    painter.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, theme::OUTLINE));
    if size == 0 || matrix.len() < size * size {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Generating QR…",
            egui::FontId::proportional(13.0),
            theme::MUTED,
        );
        return;
    }
    let quiet = 14.0;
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
                    egui::Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)),
                    0.0,
                    Color32::BLACK,
                );
            }
        }
    }
}

fn draw_countdown_ring(ui: &mut egui::Ui, fraction: f32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let center = rect.center();
    let radius = size * 0.42;
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(3.0_f32, theme::RAISED));
    let frac = fraction.clamp(0.0, 1.0);
    if frac <= 0.001 {
        return;
    }
    let color = if frac <= (10.0 / 60.0) {
        theme::DANGER
    } else {
        theme::INK
    };
    let segments = ((frac * 48.0).ceil() as usize).max(2);
    let mut pts = Vec::with_capacity(segments + 1);
    for i in 0..=segments {
        let angle = -FRAC_PI_2 + (TAU * frac * (i as f32 / segments as f32));
        pts.push(Pos2::new(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    painter.add(egui::Shape::line(pts, Stroke::new(3.0_f32, color)));
}

fn pulse_dot(ui: &mut egui::Ui, color: Color32, reduced_motion: bool, ctx: &egui::Context) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
    let t = if reduced_motion {
        0.5
    } else {
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
        (ctx.input(|i| i.time) as f32 * 3.0).sin() * 0.5 + 0.5
    };
    let radius = 3.5 + t * 2.0;
    let alpha = ((0.45 + t * 0.55) * 255.0).round() as u8;
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    ui.painter().circle_filled(rect.center(), radius, fill);
}

fn success_badge(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), egui::Sense::hover());
    let center = rect.center();
    ui.painter().circle_filled(center, 24.0, theme::RAISED);
    ui.painter()
        .circle_stroke(center, 23.0, Stroke::new(1.5_f32, theme::SUCCESS));
    let p1 = Pos2::new(center.x - 9.0, center.y + 0.5);
    let p2 = Pos2::new(center.x - 2.5, center.y + 7.0);
    let p3 = Pos2::new(center.x + 10.0, center.y - 6.5);
    ui.painter()
        .line_segment([p1, p2], Stroke::new(2.5_f32, theme::SUCCESS));
    ui.painter()
        .line_segment([p2, p3], Stroke::new(2.5_f32, theme::SUCCESS));
}

fn anim_ease(start: std::time::Instant, duration_s: f32, reduced: bool) -> f32 {
    if reduced {
        return 1.0;
    }
    let t = (start.elapsed().as_secs_f32() / duration_s).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}
