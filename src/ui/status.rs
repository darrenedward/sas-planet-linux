use crate::app::App;
use crate::geo::mercator;
use eframe::egui::{self, Layout, RichText, Ui};

/// Bottom line in SAS.Planet's style: `z12  Downloaded 0 (0.0 KB)  Queue 0`.
pub fn bar(ui: &mut Ui, app: &App) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("z{}", app.viewport.level())).strong().monospace());
        ui.separator();
        ui.label(format!("Downloaded {} ({})", app.loader.from_network, kbytes(app.loader.downloaded_bytes)));
        ui.label(format!("Queue {}", app.loader.pending_len()));
        if let Some(e) = &app.loader.last_error {
            ui.separator();
            ui.label(RichText::new(e).small().color(egui::Color32::from_rgb(180, 40, 40))).on_hover_text("Last tile error");
        }
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let s = &app.sources[app.base];
            ui.label(RichText::new(format!("{} · {}", s.name, s.credit)).weak());
            ui.separator();
            if let Some(state) = app.gps_status() {
                ui.label(RichText::new(format!("GPS: {}", state.label())).monospace().small());
                ui.separator();
            }
            if let Some(destination) = app.navigation.destination {
                let gps_position = app.fresh_gps_position();
                if let Some((distance, bearing)) = app.navigation.destination_metrics(gps_position) {
                    let eta = app.gps_fix().and_then(|fix| fix.sog_kn).filter(|sog| *sog > 0.1)
                        .map(|sog| format!(" · ETA {:.0} min", distance / (sog as f64 * 0.514_444) / 60.0));
                    ui.label(RichText::new(format!(
                        "NAV {} · {:.0}°{}",
                        crate::gps::format_distance(distance),
                        bearing,
                        eta.unwrap_or_default()
                    )).monospace().small());
                } else {
                    ui.label(RichText::new(format!("NAV {}", destination.format())).monospace().small());
                }
                ui.separator();
            }
            if let Some(anchor) = app.navigation.anchor {
                let color = if anchor.alarmed { egui::Color32::from_rgb(220, 30, 30) } else { egui::Color32::from_rgb(35, 145, 75) };
                ui.label(RichText::new(if anchor.alarmed { "ANCHOR ALARM" } else { "ANCHOR WATCH" }).color(color).strong().small());
                ui.separator();
            }
            if let Some(sel) = &app.selection {
                ui.label(RichText::new(sel.describe()).monospace().small()).on_hover_text("Selection");
                ui.separator();
            }
            if let Some(m) = app.mouse {
                let mpp = mercator::metres_per_pixel(m.lat, app.viewport.level()) / app.viewport.scale() as f64;
                ui.label(RichText::new(format!("X {:.5}  Y {:.5}  {:.2} m/px", m.lon, m.lat, mpp)).monospace().small());
                ui.separator();
            }
            // Always-visible warning when tile fetching is restricted, so
            // a blank map in Cache/Local mode is never a mystery.
            let mode = app.download_mode();
            if mode != crate::sources::DownloadMode::CacheAndInternet {
                let (text, color) = match mode {
                    crate::sources::DownloadMode::LocalOnly => {
                        ("Source: Local only", egui::Color32::from_rgb(220, 80, 60))
                    }
                    crate::sources::DownloadMode::CacheOnly => {
                        ("Source: Cache only", egui::Color32::from_rgb(200, 130, 30))
                    }
                    crate::sources::DownloadMode::InternetOnly => {
                        ("Source: Internet only", egui::Color32::from_rgb(200, 130, 30))
                    }
                    crate::sources::DownloadMode::CacheAndInternet => unreachable!(),
                };
                ui.label(RichText::new(text).small().strong().color(color))
                    .on_hover_text("Online tile fetching is restricted in this mode — switch via the Source menu (Alt+B for Internet & Cache)");
                ui.separator();
            }
            if app.cfg.ui.debug_info {
                ui.label(RichText::new(format!(
                    "tiles {} drawn {} scaled {} missing · gpu {} · cache {} · {}",
                    app.stats.drawn,
                    app.stats.fallback,
                    app.stats.missing,
                    app.textures.len(),
                    app.loader.from_cache,
                    app.download_mode().label()
                )).small());
                ui.separator();
            }
            if let Some((msg, _)) = &app.notice {
                ui.label(RichText::new(msg).small().color(egui::Color32::from_rgb(30, 110, 200)));
            }
        });
    });
}

fn kbytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

/// Scale legend in the bottom-left corner of the map: `1 km ▬▬▬`.
pub fn scale_legend(ui: &egui::Ui, app: &App, origin: egui::Pos2, area: egui::Vec2) {
    let Some(m) = app.mouse.or(Some(app.viewport.center)) else { return };
    let mpp = mercator::metres_per_pixel(m.lat, app.viewport.level()) / app.viewport.scale() as f64;
    let (metres, px) = nice_length(mpp, 110.0);
    let pos = origin + egui::vec2(12.0, area.y - 26.0);
    let painter = ui.painter();
    painter.rect_filled(egui::Rect::from_min_size(pos - egui::vec2(4.0, 2.0), egui::vec2(px + 8.0, 22.0)), 3.0, egui::Color32::from_white_alpha(190));
    painter.line_segment([pos, pos + egui::vec2(px, 0.0)], egui::Stroke::new(2.0, egui::Color32::BLACK));
    painter.line_segment([pos, pos + egui::vec2(0.0, -5.0)], egui::Stroke::new(1.5, egui::Color32::BLACK));
    painter.line_segment([pos + egui::vec2(px, 0.0), pos + egui::vec2(px, -5.0)], egui::Stroke::new(1.5, egui::Color32::BLACK));
    painter.text(pos + egui::vec2(px / 2.0, -8.0), egui::Align2::CENTER_BOTTOM, crate::gps::format_distance(metres), egui::FontId::proportional(12.0), egui::Color32::BLACK);
}

/// A 1/2/5×10ⁿ length near `target_px` pixels, with its pixel width.
fn nice_length(m_per_px: f64, target_px: f32) -> (f64, f32) {
    let target = m_per_px * target_px as f64;
    let pow = 10f64.powf(target.log10().floor());
    for mult in [1.0, 2.0, 5.0, 10.0] {
        let d = pow * mult;
        if d >= target {
            return (d, (d / m_per_px) as f32);
        }
    }
    (target, target_px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_lengths_round() {
        assert_eq!(nice_length(38.0, 110.0), (5000.0, 131.578_95));
        let (m, px) = nice_length(1.2, 110.0);
        assert_eq!(m, 200.0);
        assert!((px - 166.66).abs() < 0.1);
    }
}
