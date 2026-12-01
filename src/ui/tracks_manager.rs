use crate::app::App;
use eframe::egui::{self, RichText};

pub fn show(ctx: &egui::Context, app: &mut App) {
    if !app.win.tracks {
        return;
    }
    let tracks = app.cfg.tracks.clone();
    let mut open = true;
    egui::Window::new("Tracks")
        .id(egui::Id::new("tracks-manager"))
        .open(&mut open)
        .default_width(590.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Tracks");
                ui.label(RichText::new("Recorded movement history").weak());
            });
            if let Some(index) = app.recording_track {
                if let Some(track) = tracks.get(index) {
                    ui.colored_label(
                        egui::Color32::from_rgb(190, 40, 40),
                        format!("Recording: {}", track.name),
                    );
                    if app.recording_trimmed {
                        ui.label("Keeping the most recent 10,000 points");
                    }
                }
                if ui.button("Stop recording").clicked() {
                    app.stop_track_recording();
                }
            } else {
                ui.horizontal(|ui| {
                    ui.label("New Track");
                    ui.add(
                        egui::TextEdit::singleline(&mut app.forms.track_name)
                            .desired_width(180.0)
                            .hint_text("Track name"),
                    );
                    if ui.button("Start recording").clicked() {
                        app.start_track_recording();
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Export all as GPX…").clicked() {
                    app.win.export_gpx = true;
                }
            });
            ui.separator();
            if tracks.is_empty() {
                ui.label("No saved Tracks yet. Start recording from a fresh GPS fix.");
            }
            egui::ScrollArea::vertical()
                .max_height(430.0)
                .show(ui, |ui| {
                    for (index, track) in tracks.iter().enumerate() {
                        let stats = crate::app::tracks::track_stats(track);
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                let mut name = track.name.clone();
                                if ui
                                    .add(egui::TextEdit::singleline(&mut name).desired_width(180.0))
                                    .changed()
                                {
                                    if let Some(saved) = app.cfg.tracks.get_mut(index) {
                                        saved.name = name;
                                    }
                                }
                                let is_recording = app.recording_track == Some(index);
                                if is_recording {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(190, 40, 40),
                                        "Recording",
                                    );
                                }
                                if ui
                                    .button(if track.visible { "Hide" } else { "Show" })
                                    .clicked()
                                {
                                    if let Some(saved) = app.cfg.tracks.get_mut(index) {
                                        saved.visible = !saved.visible;
                                    }
                                }
                                if ui
                                    .add_enabled(
                                        stats.point_count >= 2,
                                        egui::Button::new("Convert to Route"),
                                    )
                                    .clicked()
                                {
                                    app.convert_track_to_route(index);
                                }
                                if ui.button("Delete").clicked() {
                                    app.delete_track(index);
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!("{} points", stats.point_count));
                                ui.separator();
                                ui.label(crate::gps::format_distance(stats.distance_m));
                                ui.separator();
                                ui.label(
                                    stats
                                        .duration_s
                                        .map(format_duration)
                                        .unwrap_or_else(|| "duration —".into()),
                                );
                                ui.separator();
                                ui.label(
                                    stats
                                        .average_speed_kn
                                        .map(|speed| format!("avg {speed:.1} kn"))
                                        .unwrap_or_else(|| "avg speed —".into()),
                                );
                            });
                            ui.label(
                                RichText::new(format!("{} segments", track.segments.len()))
                                    .small()
                                    .weak(),
                            );
                        });
                    }
                });
        });
    if !open {
        app.win.tracks = false;
    }
}

fn format_duration(seconds: i64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours} h {minutes} min")
    } else {
        format!("{minutes} min")
    }
}
