//! Leash Windows 11 desktop UI: accessible first-launch setup, 60s ISO-compliant QR ring
//! with manual pairing code fallback, PIN-locked later launches, and single-device dashboard.

use crate::{format_lockout_mmss, theme, LeashApp, Screen, WorkerCommand};
use chrono::Utc;
use eframe::egui;
use egui::accesskit::{Live, Role};
use egui::{Color32, Key, Margin, Pos2, RichText, Rounding, Stroke, Vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

// NOTE: Draft legal copy — requires formal legal review before public distribution (`A11Y-DSK-14`).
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
        "Leash reads live CPU usage, memory usage, battery level/charging state, uptime, and temperature (when reported by hardware sensors) and shares it with your paired phone over an encrypted connection.",
    ),
    (
        "4. Camera capture & notices",
        "Your paired phone may request a manual webcam photo, and Leash can capture a photo after a failed Windows sign-in (Event ID 4625) when enabled. Leash attempts to display a Windows notification on this laptop whenever a remote command or photo capture occurs and records whether the notice succeeded.",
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

pub const QR_TILE_PX: f32 = 264.0;

/// Computes exact dynamic quiet-zone padding in pixels guaranteeing >= 4.0 modules
/// on every side per ISO/IEC 18004 (`A11Y-DSK-11`).
pub fn qr_layout(module_count: usize, target_px: f32) -> (f32, f32) {
    if module_count == 0 {
        return (0.0, 0.0);
    }
    let total_modules = module_count as f32 + 8.0; // 4-module quiet zone on left & right
    let cell = (target_px / total_modules).max(1.0);
    let quiet = cell * 4.0;
    (quiet, cell)
}

pub fn render_app(app: &mut LeashApp, ctx: &egui::Context) {
    let p = theme::active_palette(ctx, app.high_contrast);
    let page_t = anim_ease(app.screen_entered, 0.25, app.reduced_motion);
    if page_t < 1.0 {
        ctx.request_repaint();
    }

    // Handle Escape to clear transient errors/status or cancel pending tray action (`A11Y-DSK-07`).
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.form_error = None;
        app.pin_error = None;
        app.status_message = None;
        app.pending_tray_action = None;
    }

    egui::TopBottomPanel::top("leash_brand_bar")
        .frame(
            egui::Frame::none()
                .fill(p.bg)
                .stroke(Stroke::new(1.0_f32, p.outline))
                .inner_margin(Margin::symmetric(24.0, 12.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                // Decorative monogram hidden from screen readers (`A11Y-DSK-03`).
                let mono = egui::Frame::none()
                    .fill(p.ink)
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(9.0, 4.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("L")
                                .family(theme::bold_family())
                                .size(14.0)
                                .color(p.on_ink),
                        );
                    });
                hide_from_a11y(ctx, mono.response.id);
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Leash")
                        .family(theme::bold_family())
                        .size(15.0)
                        .color(p.ink),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Distinct shapes + text labels so status is never color-only (`A11Y-DSK-10`).
                    let (icon, text, color) = if !app.service_connected {
                        ("▲", "Service offline", p.danger)
                    } else if app.paused {
                        ("❚❚", "Paused", p.warning)
                    } else {
                        ("●", "Service running", p.success)
                    };
                    status_pill(ui, &p, &format!("{icon} {text}"), color);
                });
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(p.bg).inner_margin(Margin::same(24.0)))
        .show(ctx, |ui| {
            // Single flattened ScrollArea (no nested scrolling) with keyboard scroll (`A11Y-DSK-07`, `08`).
            let scroll_out = egui::ScrollArea::vertical()
                .id_salt("main_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let slide_y = (1.0 - page_t) * 10.0;
                    ui.add_space(slide_y);

                    ui.vertical_centered(|ui| {
                        ui.set_max_width(640.0);
                        match app.screen {
                            Screen::ConnectingService => {
                                render_connecting_service(app, ui, ctx, &p)
                            }
                            Screen::Terms => render_terms(app, ui, ctx, &p),
                            Screen::CloudAndPin => render_cloud_and_pin(app, ui, ctx, &p),
                            Screen::QrPairing => render_qr_pairing(app, ui, ctx, &p),
                            Screen::Connected => render_connected(app, ui, ctx, &p),
                            Screen::PinLock => render_pin_lock(app, ui, ctx, &p),
                            Screen::Dashboard => render_dashboard(app, ui, &p),
                        }
                    });
                });

            apply_keyboard_scroll(ctx, scroll_out.id, scroll_out.inner_rect.height());
        });
}

fn apply_keyboard_scroll(ctx: &egui::Context, scroll_id: egui::Id, viewport_h: f32) {
    // Only intercept navigation keys when no text input has keyboard focus.
    if ctx.wants_keyboard_input() {
        return;
    }
    let delta = ctx.input(|i| {
        if i.key_pressed(Key::ArrowDown) {
            Some(48.0)
        } else if i.key_pressed(Key::ArrowUp) {
            Some(-48.0)
        } else if i.key_pressed(Key::PageDown) {
            Some((viewport_h * 0.85).max(160.0))
        } else if i.key_pressed(Key::PageUp) {
            Some(-(viewport_h * 0.85).max(160.0))
        } else if i.key_pressed(Key::Home) {
            Some(f32::NEG_INFINITY)
        } else if i.key_pressed(Key::End) {
            Some(f32::INFINITY)
        } else {
            None
        }
    });
    if let Some(d) = delta {
        if let Some(mut state) = egui::scroll_area::State::load(ctx, scroll_id) {
            if d.is_infinite() {
                state.offset.y = if d.is_sign_negative() { 0.0 } else { 1.0e6 };
            } else {
                state.offset.y = (state.offset.y + d).max(0.0);
            }
            state.store(ctx, scroll_id);
        }
    }
}

fn render_connecting_service(
    app: &mut LeashApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
) {
    ui.add_space(32.0);
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        heading(ui, ctx, p, "Starting Leash.", "Connecting to the background service.");
        ui.add_space(12.0);
        if let Some(err) = &app.service_error {
            error_banner(ui, ctx, p, err);
            ui.add_space(14.0);
            let resp = primary_button(
                ui,
                ctx,
                p,
                "Retry",
                !app.submitting,
                false,
                ui.available_width(),
            );
            if app.focus_screen_requested {
                resp.request_focus();
                app.focus_screen_requested = false;
            }
            if resp.clicked() {
                let _ = app.cmd_tx.send(WorkerCommand::PollNow);
            }
        } else {
            ui.horizontal(|ui| {
                pulse_dot(ui, ctx, p.ink, app.reduced_motion);
                let status_resp = ui.label(
                    RichText::new("Waiting for the Leash service on this laptop…")
                        .size(14.0)
                        .color(p.muted),
                );
                set_polite_status(ctx, status_resp.id, "Waiting for the Leash service on this laptop");
            });
        }
    });
}

fn render_terms(
    app: &mut LeashApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            status_pill(ui, p, "Draft for review", p.warning);
            ui.label(
                RichText::new("Step 1 of 3")
                    .family(theme::mono_family())
                    .size(12.5)
                    .color(p.muted),
            );
        });
        ui.add_space(10.0);
        heading(ui, ctx, p, "Terms & conditions.", "Please read before using Leash.");
        ui.add_space(14.0);

        // Flattened directly inside the main scroll area (no nested scrolling `A11Y-DSK-08`).
        egui::Frame::none()
            .fill(p.bg)
            .stroke(Stroke::new(1.0_f32, p.outline))
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(
                        "Draft legal text — review and customize before distributing publicly.",
                    )
                    .size(12.5)
                    .italics()
                    .color(p.muted),
                );
                ui.add_space(10.0);
                for (idx, (title, body)) in TERMS_SECTIONS.iter().enumerate() {
                    if idx > 0 {
                        hairline(ui, p);
                        ui.add_space(8.0);
                    }
                    let sub_h = ui.label(
                        RichText::new(*title)
                            .family(theme::bold_family())
                            .size(14.0)
                            .color(p.ink),
                    );
                    ctx.accesskit_node_builder(sub_h.id, |b| {
                        b.set_role(Role::Heading);
                        b.set_name(*title);
                    });
                    ui.add_space(3.0);
                    ui.label(RichText::new(*body).size(14.0).color(p.muted));
                    ui.add_space(10.0);
                }
            });

        ui.add_space(14.0);
        let cb_resp = ui.checkbox(
            &mut app.terms_checked,
            RichText::new("I accept these terms and confirm I own this laptop.")
                .size(14.0)
                .color(p.ink),
        );
        if app.focus_screen_requested {
            cb_resp.request_focus();
            app.focus_screen_requested = false;
        }

        if let Some(err) = &app.form_error {
            ui.add_space(10.0);
            error_banner(ui, ctx, p, err);
        }

        ui.add_space(16.0);
        let can_continue = app.service_connected && app.terms_checked && !app.submitting;
        let label = if app.submitting {
            "Saving…"
        } else if app.form_error.is_some() {
            "Retry"
        } else {
            "Continue"
        };
        let btn_resp = primary_button(
            ui,
            ctx,
            p,
            label,
            can_continue,
            app.submitting,
            ui.available_width(),
        );
        if btn_resp.clicked() {
            app.submitting = true;
            app.form_error = None;
            let _ = app.cmd_tx.send(WorkerCommand::AcceptTerms);
        }

        if !app.terms_checked {
            ui.add_space(6.0);
            let helper = ui.label(
                RichText::new("Check \"I accept\" above to enable Continue.")
                    .size(12.5)
                    .color(p.muted),
            );
            link_described_by(ctx, btn_resp.id, helper.id);
        } else if !app.service_connected {
            ui.add_space(6.0);
            let helper = ui.label(
                RichText::new("Waiting for the Leash background service to come online.")
                    .size(12.5)
                    .color(p.danger),
            );
            link_described_by(ctx, btn_resp.id, helper.id);
        }
    });
}

fn render_cloud_and_pin(
    app: &mut LeashApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
) {
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Step 2 of 3")
                .family(theme::mono_family())
                .size(12.5)
                .color(p.muted),
        );
        ui.add_space(8.0);
        heading(ui, ctx, p, "Connect & protect.", "Enter your Cloudflare relay and set a PIN.");
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Leash checks your relay URL and token before moving on. Your 6-digit PIN locks this desktop app on future launches.",
            )
            .size(14.0)
            .color(p.muted),
        );
        ui.add_space(16.0);

        let url_trimmed = app.relay_url_input.trim().to_string();
        let token_trimmed = app.relay_token_input.trim().to_string();
        let url_valid = url_trimmed.starts_with("https://") && url_trimmed.len() >= 12;
        let token_valid = token_trimmed.len() >= 6;
        let pin_valid =
            app.pin_input.len() == 6 && app.pin_input.bytes().all(|b| b.is_ascii_digit());
        let confirm_valid = pin_valid && app.pin_confirm_input == app.pin_input;
        let ready =
            app.service_connected && url_valid && token_valid && confirm_valid && !app.submitting;
        let mut submit_via_enter = false;

        // Relay URL
        let url_label = field_label(ui, p, "Cloudflare Relay URL");
        let url_hint = "https://laptopcontrol-relay.workers.dev";
        let url_resp = ui
            .add_sized(
                [ui.available_width(), 44.0],
                egui::TextEdit::singleline(&mut app.relay_url_input)
                    .interactive(!app.submitting)
                    .hint_text(RichText::new(url_hint).color(p.muted)),
            )
            .labelled_by(url_label.id);
        set_input_a11y(ctx, url_resp.id, "Cloudflare Relay URL", url_hint);
        paint_focus_ring(ui, &url_resp, p);
        if app.focus_screen_requested {
            url_resp.request_focus();
            app.focus_screen_requested = false;
        }
        if url_resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            submit_via_enter = true;
        }
        if !app.relay_url_input.is_empty() && !url_valid {
            let err_resp =
                inline_error(ui, ctx, p, "Enter a full Cloudflare Worker URL starting with https://");
            link_described_by(ctx, url_resp.id, err_resp.id);
        }
        ui.add_space(12.0);

        // Relay token
        let token_label = field_label(ui, p, "Relay token");
        let token_hint = "Enter your RELAY_TOKEN secret";
        let mut token_resp_id = None;
        ui.horizontal(|ui| {
            let resp = ui
                .add_sized(
                    [(ui.available_width() - 92.0).max(140.0), 44.0],
                    egui::TextEdit::singleline(&mut app.relay_token_input)
                        .interactive(!app.submitting)
                        .password(!app.show_relay_token)
                        .hint_text(RichText::new(token_hint).color(p.muted)),
                )
                .labelled_by(token_label.id);
            set_input_a11y(ctx, resp.id, "Relay token", token_hint);
            paint_focus_ring(ui, &resp, p);
            if resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                submit_via_enter = true;
            }
            token_resp_id = Some(resp.id);
            let (toggle_text, toggle_a11y) = if app.show_relay_token {
                ("Hide", "Hide relay token")
            } else {
                ("Show", "Show relay token")
            };
            let t_resp = secondary_button(ui, ctx, p, toggle_text, !app.submitting, 82.0);
            ctx.accesskit_node_builder(t_resp.id, |b| b.set_name(toggle_a11y));
            if t_resp.clicked() {
                app.show_relay_token = !app.show_relay_token;
            }
        });
        if !app.relay_token_input.is_empty() && !token_valid {
            let err_resp =
                inline_error(ui, ctx, p, "Relay token looks too short (at least 6 characters).");
            if let Some(id) = token_resp_id {
                link_described_by(ctx, id, err_resp.id);
            }
        }
        ui.add_space(12.0);
        hairline(ui, p);
        ui.add_space(12.0);

        // 6-digit PIN
        let pin_label = field_label(ui, p, "6-digit PIN");
        let pin_hint = "Enter 6 digits";
        let mut pin_resp_id = None;
        ui.horizontal(|ui| {
            let resp = ui
                .add_sized(
                    [(ui.available_width() - 92.0).max(140.0), 44.0],
                    egui::TextEdit::singleline(&mut app.pin_input)
                        .interactive(!app.submitting)
                        .password(!app.show_pin)
                        .char_limit(6)
                        .hint_text(RichText::new(pin_hint).color(p.muted)),
                )
                .labelled_by(pin_label.id);
            set_input_a11y(ctx, resp.id, "6-digit PIN", pin_hint);
            paint_focus_ring(ui, &resp, p);
            if resp.changed() {
                app.pin_input.retain(|c| c.is_ascii_digit());
            }
            if resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                submit_via_enter = true;
            }
            pin_resp_id = Some(resp.id);
            let (toggle_text, toggle_a11y) = if app.show_pin {
                ("Hide", "Hide 6-digit PIN")
            } else {
                ("Show", "Show 6-digit PIN")
            };
            let t_resp = secondary_button(ui, ctx, p, toggle_text, !app.submitting, 82.0);
            ctx.accesskit_node_builder(t_resp.id, |b| b.set_name(toggle_a11y));
            if t_resp.clicked() {
                app.show_pin = !app.show_pin;
            }
        });
        if !app.pin_input.is_empty() && !pin_valid {
            let err_resp = inline_error(ui, ctx, p, "PIN must be exactly 6 digits.");
            if let Some(id) = pin_resp_id {
                link_described_by(ctx, id, err_resp.id);
            }
        }
        ui.add_space(12.0);

        // Confirm PIN
        let confirm_label = field_label(ui, p, "Confirm PIN");
        let confirm_hint = "Re-enter your 6-digit PIN";
        let mut confirm_resp_id = None;
        ui.horizontal(|ui| {
            let resp = ui
                .add_sized(
                    [(ui.available_width() - 92.0).max(140.0), 44.0],
                    egui::TextEdit::singleline(&mut app.pin_confirm_input)
                        .interactive(!app.submitting)
                        .password(!app.show_pin_confirm)
                        .char_limit(6)
                        .hint_text(RichText::new(confirm_hint).color(p.muted)),
                )
                .labelled_by(confirm_label.id);
            set_input_a11y(ctx, resp.id, "Confirm PIN", confirm_hint);
            paint_focus_ring(ui, &resp, p);
            if resp.changed() {
                app.pin_confirm_input.retain(|c| c.is_ascii_digit());
            }
            if resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                submit_via_enter = true;
            }
            confirm_resp_id = Some(resp.id);
            let (toggle_text, toggle_a11y) = if app.show_pin_confirm {
                ("Hide", "Hide confirm PIN")
            } else {
                ("Show", "Show confirm PIN")
            };
            let t_resp = secondary_button(ui, ctx, p, toggle_text, !app.submitting, 82.0);
            ctx.accesskit_node_builder(t_resp.id, |b| b.set_name(toggle_a11y));
            if t_resp.clicked() {
                app.show_pin_confirm = !app.show_pin_confirm;
            }
        });
        if !app.pin_confirm_input.is_empty() && !confirm_valid {
            let err_resp = inline_error(ui, ctx, p, "Both PIN entries must match.");
            if let Some(id) = confirm_resp_id {
                link_described_by(ctx, id, err_resp.id);
            }
        }

        if let Some(err) = &app.form_error {
            ui.add_space(12.0);
            error_banner(ui, ctx, p, err);
        }

        ui.add_space(18.0);
        let btn_label = if app.submitting {
            "Checking relay…"
        } else if app.form_error.is_some() {
            "Retry"
        } else {
            "Continue"
        };
        let btn_resp = primary_button(
            ui,
            ctx,
            p,
            btn_label,
            ready,
            app.submitting,
            ui.available_width(),
        );
        if btn_resp.clicked() || (ready && submit_via_enter) {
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
            let helper = ui.label(RichText::new(reason).size(12.5).color(p.muted));
            link_described_by(ctx, btn_resp.id, helper.id);
        }
    });
}

fn render_qr_pairing(
    app: &mut LeashApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
) {
    let now = Utc::now().timestamp();
    let remaining = if app.qr_expires_at > 0 {
        (app.qr_expires_at - now).clamp(0, 60)
    } else {
        0
    };
    let progress = remaining as f32 / 60.0;
    // Throttle repainting to 1000ms under reduced motion (`A11Y-DSK-13`).
    let repaint_ms = if app.reduced_motion { 1000 } else { 250 };
    ctx.request_repaint_after(std::time::Duration::from_millis(repaint_ms));

    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Step 3 of 3")
                    .family(theme::mono_family())
                    .size(12.5)
                    .color(p.muted),
            );
            ui.add_space(8.0);
            heading(ui, ctx, p, "Pair your phone.", "Scan this code in the Leash Android app.");
            ui.add_space(16.0);

            if !app.service_connected || app.relay_status == "offline" {
                let msg = if !app.service_connected {
                    "Background service is offline. Reconnecting automatically…"
                } else {
                    app.relay_error
                        .as_deref()
                        .unwrap_or("Cloudflare relay is offline. Reconnecting automatically…")
                };
                error_banner(ui, ctx, p, msg);
                ui.add_space(12.0);
            }

            if let Some(status) = &app.status_message {
                status_banner(ui, ctx, p, status);
                ui.add_space(10.0);
            }

            // Accessible white QR tile with >= 4.0-module ISO/IEC 18004 quiet zone (`A11Y-DSK-04`, `11`).
            let tile_px = ui.available_width().min(QR_TILE_PX).max(196.0);
            let qr_desc = if app.qr_size > 0 {
                format!(
                    "QR code to pair your Android phone with Leash. Expires in {} seconds. Use Copy pairing code below if you prefer manual pairing.",
                    remaining
                )
            } else {
                "Generating pairing QR code.".to_string()
            };
            draw_qr_code(ui, ctx, p, &app.qr_matrix, app.qr_size, tile_px, &qr_desc);
            ui.add_space(14.0);

            // 60-second circular countdown ring + mono label
            ui.horizontal(|ui| {
                let row_offset = (ui.available_width() - 240.0).max(0.0) * 0.5;
                ui.add_space(row_offset);
                draw_countdown_ring(ui, ctx, p, progress, 36.0);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    let countdown_label = format!("Expires in {}", format_lockout_mmss(remaining));
                    let timer_resp = ui.label(
                        RichText::new(&countdown_label)
                            .family(theme::mono_family())
                            .size(13.0)
                            .color(if remaining <= 10 { p.danger } else { p.ink }),
                    );
                    if remaining == 60 || remaining == 30 || remaining == 10 {
                        set_polite_status(ctx, timer_resp.id, &countdown_label);
                    }
                    ui.label(
                        RichText::new("Rotates automatically every 60s")
                            .size(12.5)
                            .color(p.muted),
                    );
                });
            });

            ui.add_space(14.0);

            // Accessible manual pairing fallback & refresh (`A11Y-DSK-04`, `A11Y-DSK-11`).
            let has_code = !app.qr_payload.is_empty();
            ui.horizontal_wrapped(|ui| {
                let copy_resp = secondary_button(
                    ui,
                    ctx,
                    p,
                    "Copy pairing code",
                    has_code && app.service_connected,
                    160.0,
                );
                if app.focus_screen_requested {
                    copy_resp.request_focus();
                    app.focus_screen_requested = false;
                }
                if copy_resp.clicked() {
                    ctx.copy_text(app.qr_payload.clone());
                    app.status_message = Some("Pairing code copied to clipboard.".to_string());
                }

                let (toggle_text, toggle_a11y) = if app.show_pairing_code {
                    ("Hide code", "Hide pairing code")
                } else {
                    ("Show code", "Show pairing code")
                };
                let reveal_resp =
                    secondary_button(ui, ctx, p, toggle_text, has_code, 110.0);
                ctx.accesskit_node_builder(reveal_resp.id, |b| b.set_name(toggle_a11y));
                if reveal_resp.clicked() {
                    app.show_pairing_code = !app.show_pairing_code;
                }

                if secondary_button(
                    ui,
                    ctx,
                    p,
                    "Refresh QR code",
                    app.service_connected,
                    148.0,
                )
                .clicked()
                {
                    let _ = app.cmd_tx.send(WorkerCommand::RefreshQr);
                    app.status_message = Some("Requested a fresh pairing code.".to_string());
                }
            });

            if app.show_pairing_code && has_code {
                ui.add_space(10.0);
                egui::Frame::none()
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0_f32, p.control_border))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(Margin::symmetric(12.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let mut code_display = app.qr_payload.clone();
                        let code_resp = ui.add_sized(
                            [ui.available_width(), 56.0],
                            egui::TextEdit::multiline(&mut code_display)
                                .font(egui::FontId::new(12.5, theme::mono_family()))
                                .interactive(true),
                        );
                        ctx.accesskit_node_builder(code_resp.id, |b| {
                            b.set_name("Manual pairing URI");
                            b.set_read_only();
                        });
                    });
            }

            ui.add_space(14.0);
            hairline(ui, p);
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                let row_offset = (ui.available_width() - 250.0).max(0.0) * 0.5;
                ui.add_space(row_offset);
                pulse_dot(ui, ctx, p.ink, app.reduced_motion);
                ui.label(
                    RichText::new("Waiting for your Android phone…")
                        .size(14.0)
                        .color(p.muted),
                );
            });

            if !app.service_connected || app.relay_status == "offline" {
                ui.add_space(14.0);
                if primary_button(ui, ctx, p, "Retry connection", true, false, 200.0).clicked() {
                    let _ = app.cmd_tx.send(WorkerCommand::PollNow);
                }
            }
        });
    });
}

fn render_connected(
    app: &mut LeashApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
) {
    let phone_name = app
        .paired_phone
        .as_ref()
        .map(|ph| ph.name.clone())
        .unwrap_or_else(|| "your Android device".to_string());
    let phone_model = app
        .paired_phone
        .as_ref()
        .map(|ph| ph.model.clone())
        .unwrap_or_default();

    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            success_badge(ui, ctx, p);
            ui.add_space(14.0);
            heading(
                ui,
                ctx,
                p,
                "Connected.",
                &format!("Successfully connected to {phone_name}."),
            );
            if !phone_model.is_empty() && phone_model != phone_name {
                ui.add_space(6.0);
                ui.label(RichText::new(phone_model).size(14.0).color(p.muted));
            }
            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    "Your laptop is now permanently paired with this single phone. Confirm with your fingerprint on Android to finish opening the app.",
                )
                .size(14.0)
                .color(p.muted),
            );
            ui.add_space(24.0);
            let resp = primary_button(ui, ctx, p, "Continue to Dashboard", true, false, 260.0);
            if app.focus_screen_requested {
                resp.request_focus();
                app.focus_screen_requested = false;
            }
            if resp.clicked() {
                app.go_to(Screen::Dashboard);
            }
            ui.add_space(8.0);
        });
    });
}

fn render_pin_lock(
    app: &mut LeashApp,
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
) {
    let now = Utc::now().timestamp();
    let lock_remaining = (app.pin_locked_until - now).max(0);
    let is_locked = lock_remaining > 0;
    if is_locked {
        ctx.request_repaint_after(std::time::Duration::from_millis(if app.reduced_motion {
            1000
        } else {
            500
        }));
    }

    ui.add_space(24.0);
    card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            heading(ui, ctx, p, "Enter your PIN.", "Unlock Leash on this laptop.");
            ui.add_space(6.0);
            ui.label(
                RichText::new("Enter your 6-digit PIN to view your connected phone.")
                    .size(14.0)
                    .color(p.muted),
            );
            if let Some(status) = &app.status_message {
                ui.add_space(10.0);
                status_banner(ui, ctx, p, status);
            }
            ui.add_space(18.0);

            let pin_label = field_label(ui, p, "Unlock PIN");
            let pin_hint = "6-digit PIN";
            let mut submit_via_enter = false;
            let mut pin_resp_id = None;
            ui.horizontal(|ui| {
                let field_w = (ui.available_width() - 92.0).max(140.0);
                let resp = ui
                    .add_sized(
                        [field_w, 46.0],
                        egui::TextEdit::singleline(&mut app.unlock_pin_input)
                            .interactive(!is_locked && !app.submitting)
                            .password(!app.show_unlock_pin)
                            .char_limit(6)
                            .hint_text(RichText::new(pin_hint).color(p.muted)),
                    )
                    .labelled_by(pin_label.id);
                set_input_a11y(ctx, resp.id, "Unlock PIN", pin_hint);
                paint_focus_ring(ui, &resp, p);
                if app.focus_screen_requested {
                    resp.request_focus();
                    app.focus_screen_requested = false;
                }
                if resp.changed() {
                    app.unlock_pin_input.retain(|c| c.is_ascii_digit());
                    app.pin_error = None;
                }
                if resp.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)) {
                    submit_via_enter = true;
                }
                pin_resp_id = Some(resp.id);
                let (toggle_text, toggle_a11y) = if app.show_unlock_pin {
                    ("Hide", "Hide unlock PIN")
                } else {
                    ("Show", "Show unlock PIN")
                };
                let t_resp = secondary_button(
                    ui,
                    ctx,
                    p,
                    toggle_text,
                    !is_locked && !app.submitting,
                    82.0,
                );
                ctx.accesskit_node_builder(t_resp.id, |b| b.set_name(toggle_a11y));
                if t_resp.clicked() {
                    app.show_unlock_pin = !app.show_unlock_pin;
                }
            });

            if is_locked {
                ui.add_space(12.0);
                let err_resp = error_banner(
                    ui,
                    ctx,
                    p,
                    &format!(
                        "Too many wrong attempts ({}). Try again in {}.",
                        app.pin_failed_attempts,
                        format_lockout_mmss(lock_remaining)
                    ),
                );
                if let Some(id) = pin_resp_id {
                    link_described_by(ctx, id, err_resp.id);
                }
            } else if let Some(err) = &app.pin_error {
                ui.add_space(12.0);
                let err_resp = error_banner(ui, ctx, p, err);
                if let Some(id) = pin_resp_id {
                    link_described_by(ctx, id, err_resp.id);
                }
            }

            ui.add_space(18.0);
            let pin_ready = app.unlock_pin_input.len() == 6
                && app.unlock_pin_input.bytes().all(|b| b.is_ascii_digit())
                && !is_locked
                && !app.submitting
                && app.service_connected;
            let label = if app.submitting { "Verifying…" } else { "Unlock" };
            let btn_resp = primary_button(
                ui,
                ctx,
                p,
                label,
                pin_ready,
                app.submitting,
                ui.available_width(),
            );
            if btn_resp.clicked() || (pin_ready && submit_via_enter) {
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
                let helper = ui.label(RichText::new(hint).size(12.5).color(p.muted));
                link_described_by(ctx, btn_resp.id, helper.id);
            }

            ui.add_space(16.0);
            hairline(ui, p);
            ui.add_space(12.0);
            ui.label(
                RichText::new("Forgot your PIN? Uninstall and reinstall Leash to reset.")
                    .size(12.5)
                    .color(p.muted),
            );
        });
    });
}

fn render_dashboard(app: &mut LeashApp, ui: &mut egui::Ui, p: &theme::Palette) {
    let ctx = ui.ctx().clone();
    ui.add_space(12.0);
    heading(ui, &ctx, p, "Leash.", &format!("Paired phone on {}.", app.laptop_name));
    ui.add_space(16.0);

    match &app.paired_phone {
        Some(phone) => {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&phone.name)
                                .family(theme::bold_family())
                                .size(22.0)
                                .color(p.ink),
                        );
                        ui.add_space(2.0);
                        ui.label(RichText::new(&phone.model).size(14.0).color(p.muted));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (icon, label, color) = if phone.online {
                            ("●", "Online", p.success)
                        } else {
                            ("▲", "Offline", p.muted)
                        };
                        status_pill(ui, p, &format!("{icon} {label}"), color);
                    });
                });

                ui.add_space(16.0);
                detail_row(ui, p, "Device name", &phone.name);
                detail_row(ui, p, "Model", &phone.model);
                detail_row(
                    ui,
                    p,
                    "Status",
                    if phone.online { "Online" } else { "Offline" },
                );
                detail_row(ui, p, "Last seen", &phone.last_seen_label);
                detail_row(ui, p, "Connection type", &phone.connection_label);
            });
        }
        None => {
            card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("No phone connected yet.")
                        .family(theme::bold_family())
                        .size(16.0)
                        .color(p.ink),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Waiting for device state from the background service.")
                        .size(14.0)
                        .color(p.muted),
                );
            });
        }
    }

    ui.add_space(14.0);
    egui::Frame::none()
        .fill(p.raised)
        .stroke(Stroke::new(1.0_f32, p.outline))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(
                    "One phone only. To change phones, uninstall and reinstall Leash on Windows.",
                )
                .size(13.0)
                .color(p.muted),
            );
        });
}

fn card_frame(p: &theme::Palette) -> egui::Frame {
    egui::Frame::none()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.outline))
        .rounding(Rounding::same(16.0))
        .inner_margin(Margin::same(24.0))
}

fn heading(ui: &mut egui::Ui, ctx: &egui::Context, p: &theme::Palette, lead: &str, serif_tail: &str) {
    let full = format!("{lead} {serif_tail}");
    let resp = ui
        .horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let l1 = ui.label(
                RichText::new(lead)
                    .family(theme::bold_family())
                    .size(22.0)
                    .color(p.ink),
            );
            let l2 = ui.label(
                RichText::new(serif_tail)
                    .family(theme::serif_family())
                    .size(22.0)
                    .color(p.ink),
            );
            hide_from_a11y(ctx, l1.id);
            hide_from_a11y(ctx, l2.id);
        })
        .response;
    ctx.accesskit_node_builder(resp.id, |b| {
        b.set_role(Role::Heading);
        b.set_name(full);
    });
}

fn field_label(ui: &mut egui::Ui, p: &theme::Palette, label: &str) -> egui::Response {
    let resp = ui.label(
        RichText::new(label)
            .family(theme::bold_family())
            .size(13.0)
            .color(p.ink),
    );
    ui.add_space(4.0);
    resp
}

fn inline_error(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
    message: &str,
) -> egui::Response {
    ui.add_space(4.0);
    let resp = ui.label(RichText::new(message).size(12.5).color(p.danger));
    set_polite_status(ctx, resp.id, message);
    resp
}

fn error_banner(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
    message: &str,
) -> egui::Response {
    let inner = egui::Frame::none()
        .fill(p.danger_bg)
        .stroke(Stroke::new(1.5_f32, p.error_border))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let r = ui.label(RichText::new(message).size(13.0).color(p.danger));
            hide_from_a11y(ctx, r.id);
        });
    ctx.accesskit_node_builder(inner.response.id, |b| {
        b.set_role(Role::Alert);
        b.set_live(Live::Assertive);
        b.set_name(message);
    });
    inner.response
}

fn status_banner(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
    message: &str,
) -> egui::Response {
    let inner = egui::Frame::none()
        .fill(p.raised)
        .stroke(Stroke::new(1.0_f32, p.control_border))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(14.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let r = ui.label(RichText::new(message).size(13.0).color(p.ink));
            hide_from_a11y(ctx, r.id);
        });
    set_polite_status(ctx, inner.response.id, message);
    inner.response
}

fn status_pill(ui: &mut egui::Ui, p: &theme::Palette, label: &str, accent: Color32) {
    egui::Frame::none()
        .fill(p.raised)
        .stroke(Stroke::new(1.0_f32, p.control_border))
        .rounding(Rounding::same(99.0))
        .inner_margin(Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(12.5).color(accent));
        });
}

fn detail_row(ui: &mut egui::Ui, p: &theme::Palette, label: &str, value: &str) {
    hairline(ui, p);
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(label).size(14.0).color(p.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .family(theme::bold_family())
                    .size(14.0)
                    .color(p.ink),
            );
        });
    });
    ui.add_space(10.0);
}

fn hairline(ui: &mut egui::Ui, p: &theme::Palette) {
    let rect = ui.available_rect_before_wrap();
    let y = rect.top();
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, p.outline),
    );
}

fn paint_focus_ring(ui: &egui::Ui, resp: &egui::Response, p: &theme::Palette) {
    if resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(3.0),
            Rounding::same(12.0),
            Stroke::new(2.0_f32, p.focus_ring),
        );
    }
}

fn primary_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
    label: &str,
    enabled: bool,
    loading: bool,
    width: f32,
) -> egui::Response {
    let (fill, text_color, stroke) = if enabled {
        (p.ink, p.on_ink, Stroke::NONE)
    } else if loading {
        // Opaque high-contrast loading background (`12.55:1` on light theme, `A11Y-DSK-06`).
        (p.loading_btn_bg, p.on_ink, Stroke::NONE)
    } else {
        (
            p.disabled_btn_bg,
            p.disabled_btn_fg,
            Stroke::new(1.0_f32, p.control_border),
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
    let resp = ui.add_enabled(enabled, btn);
    paint_focus_ring(ui, &resp, p);
    if loading {
        ctx.accesskit_node_builder(resp.id, |b| b.set_busy());
    }
    resp
}

fn secondary_button(
    ui: &mut egui::Ui,
    _ctx: &egui::Context,
    p: &theme::Palette,
    label: &str,
    enabled: bool,
    width: f32,
) -> egui::Response {
    let btn = egui::Button::new(
        RichText::new(label)
            .family(theme::bold_family())
            .size(13.5)
            .color(if enabled { p.ink } else { p.muted }),
    )
    .fill(p.surface)
    .stroke(Stroke::new(1.0_f32, p.control_border))
    .rounding(Rounding::same(10.0))
    .min_size(Vec2::new(width, 44.0));
    let resp = ui.add_enabled(enabled, btn);
    paint_focus_ring(ui, &resp, p);
    resp
}

fn draw_qr_code(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
    matrix: &[bool],
    size: usize,
    target_px: f32,
    accessible_desc: &str,
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(target_px), egui::Sense::hover());
    ctx.accesskit_node_builder(resp.id, |b| {
        b.set_role(Role::Image);
        b.set_name(accessible_desc);
    });
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(14.0), Color32::WHITE);
    painter.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, p.control_border));
    if size == 0 || matrix.len() < size * size {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Generating QR…",
            egui::FontId::proportional(14.0),
            theme::MUTED,
        );
        return;
    }
    let (quiet, cell) = qr_layout(size, target_px);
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

fn draw_countdown_ring(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    p: &theme::Palette,
    fraction: f32,
    size: f32,
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    hide_from_a11y(ctx, resp.id);
    let center = rect.center();
    let radius = size * 0.42;
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(3.0_f32, p.control_border));
    let frac = fraction.clamp(0.0, 1.0);
    if frac <= 0.001 {
        return;
    }
    let color = if frac <= (10.0 / 60.0) {
        p.danger
    } else {
        p.ink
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

fn pulse_dot(ui: &mut egui::Ui, ctx: &egui::Context, color: Color32, reduced_motion: bool) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
    hide_from_a11y(ctx, resp.id);
    let t = if reduced_motion {
        0.5
    } else {
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
        (ctx.input(|i| i.time) as f32 * 3.0).sin() * 0.5 + 0.5
    };
    let radius = 3.5 + t * 2.0;
    // Min alpha >= 0.55 so contrast stays >= 3.0:1 (`A11Y-DSK-06`).
    let alpha = ((0.55 + t * 0.45) * 255.0).round() as u8;
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    ui.painter().circle_filled(rect.center(), radius, fill);
}

fn success_badge(ui: &mut egui::Ui, ctx: &egui::Context, p: &theme::Palette) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(48.0), egui::Sense::hover());
    hide_from_a11y(ctx, resp.id);
    let center = rect.center();
    ui.painter().circle_filled(center, 24.0, p.raised);
    ui.painter()
        .circle_stroke(center, 23.0, Stroke::new(1.5_f32, p.success));
    let p1 = Pos2::new(center.x - 9.0, center.y + 0.5);
    let p2 = Pos2::new(center.x - 2.5, center.y + 7.0);
    let p3 = Pos2::new(center.x + 10.0, center.y - 6.5);
    ui.painter()
        .line_segment([p1, p2], Stroke::new(2.5_f32, p.success));
    ui.painter()
        .line_segment([p2, p3], Stroke::new(2.5_f32, p.success));
}

fn set_input_a11y(ctx: &egui::Context, id: egui::Id, name: &str, placeholder: &str) {
    ctx.accesskit_node_builder(id, |b| {
        b.set_name(name);
        b.set_placeholder(placeholder);
    });
}

fn set_polite_status(ctx: &egui::Context, id: egui::Id, message: &str) {
    ctx.accesskit_node_builder(id, |b| {
        b.set_role(Role::Status);
        b.set_live(Live::Polite);
        b.set_name(message);
    });
}

fn link_described_by(ctx: &egui::Context, target_id: egui::Id, desc_id: egui::Id) {
    ctx.accesskit_node_builder(target_id, |b| {
        b.push_described_by(desc_id.value().into());
    });
}

fn hide_from_a11y(ctx: &egui::Context, id: egui::Id) {
    ctx.accesskit_node_builder(id, |b| {
        b.set_hidden();
    });
}

fn anim_ease(start: std::time::Instant, duration_s: f32, reduced: bool) -> f32 {
    if reduced {
        return 1.0;
    }
    let t = (start.elapsed().as_secs_f32() / duration_s).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_quiet_zone_meets_iso_18004_four_modules() {
        for modules in [21usize, 29, 49, 53, 57] {
            let (quiet, cell) = qr_layout(modules, QR_TILE_PX);
            assert!(cell > 0.0);
            assert!(
                quiet / cell >= 3.999,
                "modules={modules} quiet/cell={}",
                quiet / cell
            );
            let total_used = quiet * 2.0 + modules as f32 * cell;
            assert!((total_used - QR_TILE_PX).abs() < 0.01);
        }
        assert_eq!(qr_layout(0, QR_TILE_PX), (0.0, 0.0));
    }
}
