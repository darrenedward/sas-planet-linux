use crate::app::App;
use eframe::egui::{self, RichText};

pub fn windows(ctx: &egui::Context, app: &mut App) {
    status_window(ctx, app);
    options_window(ctx, app);
}

fn status_window(ctx: &egui::Context, app: &mut App) {
    if !app.win.gps {
        return;
    }
    let mut open = true;
    egui::Window::new("GPS")
        .id(egui::Id::new("gps-window"))
        .open(&mut open)
        .default_width(330.0)
        .resizable(true)
        .show(ctx, |ui| {
            let Some(state) = app.gps_snapshot() else {
                ui.label("GPS service is not running.");
                return;
            };
            let (dot, label) = match (&state.status, state.fix.clone()) {
                (s, Some(f)) if s.is_live() && f.valid => {
                    (egui::Color32::from_rgb(30, 170, 60), s.label())
                }
                (s, _) if s.is_live() => (
                    egui::Color32::from_rgb(200, 120, 20),
                    format!("{} (no fix yet)", s.label()),
                ),
                (s, _) => (egui::Color32::from_rgb(200, 60, 60), s.label()),
            };
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 6.0, dot);
                ui.label(RichText::new(label).strong());
            });
            if state.is_stale(std::time::Duration::from_secs(5)) && state.status.is_live() {
                ui.colored_label(
                    egui::Color32::from_rgb(200, 120, 20),
                    "No sentences for 5 s: check the cable and baud rate",
                );
            }
            if let Some(fix) = state.fix.clone() {
                egui::Grid::new("gps-readout")
                    .num_columns(2)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("Position");
                        ui.label(RichText::new(fix.position().format()).monospace());
                        ui.end_row();
                        ui.label("SOG");
                        ui.label(match fix.sog_kn {
                            Some(v) => format!("{v:.2} kn  ({:.1} km/h)", v * 1.852),
                            None => "—".into(),
                        });
                        ui.end_row();
                        ui.label("COG");
                        ui.label(match fix.cog_deg {
                            Some(v) => format!("{v:.1}°"),
                            None => "—".into(),
                        });
                        ui.end_row();
                        ui.label("Altitude");
                        ui.label(
                            fix.altitude_m
                                .map(|a| format!("{a:.1} m"))
                                .unwrap_or_else(|| "—".into()),
                        );
                        ui.end_row();
                        ui.label("Satellites");
                        ui.label(
                            fix.satellites
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| "—".into()),
                        );
                        ui.end_row();
                        ui.label("HDOP");
                        ui.label(
                            fix.hdop
                                .map(|h| format!("{h:.1}"))
                                .unwrap_or_else(|| "—".into()),
                        );
                        ui.end_row();
                        ui.label("Fix");
                        ui.label(if fix.fix_type.is_empty() {
                            "—".into()
                        } else {
                            fix.fix_type.clone()
                        });
                        ui.end_row();
                        ui.label("Time (UTC)");
                        ui.label(fix.time.clone().unwrap_or_else(|| "—".into()));
                        ui.end_row();
                        ui.label("Trail points");
                        ui.label(state.trail_len.to_string());
                        ui.end_row();
                        ui.label("Sentences");
                        ui.label(format!(
                            "{} ({} valid)",
                            state.sentences, state.valid_sentences
                        ));
                        ui.end_row();
                        ui.label("Last raw");
                        ui.label(
                            state
                                .last_sentence
                                .map(|t| format!("{:.1}s ago", t.elapsed().as_secs_f64()))
                                .unwrap_or_else(|| "—".into()),
                        );
                        ui.end_row();
                        ui.label("Last valid");
                        ui.label(
                            state
                                .last_valid
                                .map(|t| format!("{:.1}s ago", t.elapsed().as_secs_f64()))
                                .unwrap_or_else(|| "—".into()),
                        );
                        ui.end_row();
                    });
                if let Some(raw) = &state.last_raw {
                    ui.label(RichText::new(raw).small().monospace().weak());
                }
                if let Some(err) = &state.last_error {
                    ui.colored_label(egui::Color32::from_rgb(180, 40, 40), err);
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                if state.status.is_live() {
                    if ui.button("Disconnect").clicked() {
                        app.gps_disconnect();
                    }
                } else if ui.button("Connect USB receiver").clicked() {
                    app.refresh_ports();
                    app.gps_connect(None, None);
                }
                if ui.button("Simulator").clicked() {
                    app.gps_simulate();
                }
                if ui.button("Clear GPS trail").clicked() {
                    app.gps_clear_track();
                }
                if ui.button("Options...").clicked() {
                    app.refresh_ports();
                    app.win.gps_options = true;
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Send NMEA");
                ui.add(
                    egui::TextEdit::singleline(&mut app.forms.nmea_out)
                        .desired_width(160.0)
                        .hint_text("$..*HH"),
                );
                if ui.button("Send").clicked() && !app.forms.nmea_out.trim().is_empty() {
                    let line = app.forms.nmea_out.trim().to_owned();
                    app.gps_send_nmea(&line); // G8 two-way
                }
            });
            ui.separator();
            ui.checkbox(&mut app.cfg.ui.show_gps_track, "Show GPS Track");
            ui.checkbox(&mut app.cfg.ui.follow_gps, "Follow GPS Position");
            ui.checkbox(&mut app.cfg.ui.centered_gps, "Centered GPS Position");
            ui.separator();
            ui.label(RichText::new("Persistent Track recording").strong());
            if app.recording_track.is_some() {
                if ui.button("Stop and save recording").clicked() {
                    app.stop_track_recording();
                }
            } else {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.forms.track_name)
                            .desired_width(170.0)
                            .hint_text("Track name"),
                    );
                    if ui.button("Start recording").clicked() {
                        app.start_track_recording();
                    }
                });
            }
            if ui.button("Manage Tracks…").clicked() {
                app.win.tracks = true;
            }
            ui.add_enabled_ui(state.fix.is_some() && state.status.is_live(), |ui| {
                if ui.button("Add mark at position").clicked() && state.status.is_live() {
                    if let Some(f) = state.fix {
                        app.open_mark_at(f.position());
                    }
                }
            });
        });
    if !open {
        app.win.gps = false;
    }
}

fn options_window(ctx: &egui::Context, app: &mut App) {
    if !app.win.gps_options {
        return;
    }
    let mut open = true;
    egui::Window::new("GPS Options")
        .id(egui::Id::new("gps-options"))
        .open(&mut open)
        .default_width(360.0)
        .show(ctx, |ui| {
            ui.label(RichText::new("USB serial receiver").strong());
            ui.horizontal(|ui| {
                ui.label("Device");
                egui::ComboBox::from_id_salt("gps-device")
                    .selected_text(app.forms.gps_device.clone())
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                app.forms.gps_device == "Auto",
                                "Auto (first USB serial device)",
                            )
                            .clicked()
                        {
                            app.forms.gps_device = "Auto".into();
                        }
                        for p in &app.forms.ports {
                            if ui
                                .selectable_label(
                                    app.forms.gps_device == p.name,
                                    format!("{}  ({})", p.name, p.description),
                                )
                                .clicked()
                            {
                                app.forms.gps_device = p.name.clone();
                            }
                        }
                    });
                if ui.small_button("Refresh").clicked() {
                    app.refresh_ports();
                }
            });
            ui.horizontal(|ui| {
                ui.label("or type a device");
                ui.add(
                    egui::TextEdit::singleline(&mut app.forms.gps_device)
                        .desired_width(180.0)
                        .hint_text("/dev/ttyUSB0 or Auto"),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Baud");
                egui::ComboBox::from_id_salt("gps-baud")
                    .selected_text(app.forms.gps_baud.clone())
                    .show_ui(ui, |ui| {
                        for b in [
                            "Auto", "1200", "2400", "4800", "9600", "14400", "19200", "28800",
                            "38400", "57600", "115200",
                        ] {
                            // G2
                            if ui.selectable_label(app.forms.gps_baud == b, b).clicked() {
                                app.forms.gps_baud = b.into();
                            }
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut app.forms.gps_baud)
                        .desired_width(70.0)
                        .hint_text("Auto"),
                );
            });
            ui.label(RichText::new("NMEA over UDP").weak());
            ui.horizontal(|ui| {
                ui.label("Port");
                let mut text = app.forms.gps_udp.clone();
                let resp = ui.add(egui::TextEdit::singleline(&mut text).desired_width(80.0));
                if resp.changed() {
                    app.forms.gps_udp = text;
                }
                if ui.button("Listen").clicked() {
                    if let Ok(port) = app.forms.gps_udp.trim().parse::<u16>() {
                        app.gps_listen_udp(port);
                        app.cfg.gps.udp_port = Some(port);
                    }
                }
                if ui.button("Stop").clicked() {
                    app.gps_disconnect();
                }
            });
            if ui
                .checkbox(
                    &mut app.cfg.gps.auto_connect,
                    "Connect automatically at start",
                )
                .changed()
            {
                app.gps_apply_config();
                let _ = app.cfg.save();
            }
            if ui
                .checkbox(&mut app.cfg.gps.log, "Log NMEA sentences to file")
                .changed()
            {
                app.gps_apply_config(); // B2: live, like original SAS.Planet NMEAlog
                let _ = app.cfg.save();
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Apply").clicked() {
                    app.cfg.gps.device =
                        (app.forms.gps_device != "Auto").then(|| app.forms.gps_device.clone());
                    app.cfg.gps.baud = app.forms.gps_baud.parse::<u32>().ok();
                    let _ = app.cfg.save();
                    app.gps_apply_config();
                    if !app.gps_live() {
                        app.gps_connect(None, None);
                    }
                    app.win.gps_options = false;
                }
                if ui.button("Close").clicked() {
                    app.win.gps_options = false;
                }
            });
            if app.forms.ports.is_empty() {
                ui.label(
                    RichText::new(
                        "No USB serial devices detected. Plug the receiver in and press Refresh.",
                    )
                    .small()
                    .weak(),
                );
            }
        });
    if !open {
        app.win.gps_options = false;
    }
}
