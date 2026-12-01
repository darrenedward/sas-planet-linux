use crate::app::App;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::f32::consts::TAU;
use std::time::Duration;

const COMPASS_SIZE: Vec2 = Vec2::new(112.0, 112.0);
const COMPASS_RADIUS: f32 = 43.0;

/// Show the optional on-map compass. The receiver currently exposes course over
/// ground, not a dedicated vessel heading, so the moving pointer is labelled
/// `COG` and is hidden when the GPS fix is stale or unavailable.
pub fn show(ctx: &egui::Context, app: &App) {
    let top_inset = (ctx.available_rect().top() - ctx.screen_rect().top()).max(0.0) + 10.0;
    let dark = ctx.style().visuals.dark_mode;
    let text = if dark {
        Color32::from_rgb(232, 240, 250)
    } else {
        Color32::from_rgb(30, 42, 55)
    };
    let muted = if dark {
        Color32::from_rgb(160, 180, 200)
    } else {
        Color32::from_rgb(90, 105, 120)
    };
    let north = if dark {
        Color32::from_rgb(255, 112, 112)
    } else {
        Color32::from_rgb(190, 38, 38)
    };
    let course = fresh_course(app);

    egui::Area::new(egui::Id::new("compass-overlay"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, top_inset))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new("COMPASS").small().strong().color(text));
                        let (rect, _) = ui.allocate_exact_size(COMPASS_SIZE, Sense::hover());
                        paint_rose(ui, rect, course, text, muted, north);
                        let label = course
                            .map(|heading| format!("COG {:03.0}°", normalize(heading)))
                            .unwrap_or_else(|| "NO GPS COG".to_owned());
                        ui.label(
                            egui::RichText::new(label)
                                .small()
                                .monospace()
                                .color(course.map(|_| text).unwrap_or(muted)),
                        );
                    });
                });
        });
}

fn fresh_course(app: &App) -> Option<f32> {
    let snapshot = app.gps_snapshot()?;
    if !snapshot.status.is_live() || snapshot.is_stale(Duration::from_secs(5)) {
        return None;
    }
    snapshot
        .fix
        .filter(|fix| fix.valid)
        .and_then(|fix| fix.cog_deg)
        .map(normalize)
}

fn normalize(degrees: f32) -> f32 {
    degrees.rem_euclid(360.0)
}

fn paint_rose(
    ui: &egui::Ui,
    rect: Rect,
    course: Option<f32>,
    text: Color32,
    muted: Color32,
    north: Color32,
) {
    let painter = ui.painter();
    let center = rect.center();
    painter.circle_filled(center, COMPASS_RADIUS + 5.0, ui.visuals().extreme_bg_color);
    painter.circle_stroke(center, COMPASS_RADIUS + 5.0, Stroke::new(1.0, muted));
    painter.circle_stroke(center, COMPASS_RADIUS, Stroke::new(1.0, muted));

    for index in 0..16 {
        let angle = index as f32 * TAU / 16.0;
        let outer = compass_point(center, COMPASS_RADIUS - 2.0, angle);
        let inner_radius = if index % 4 == 0 { COMPASS_RADIUS - 9.0 } else { COMPASS_RADIUS - 5.0 };
        let inner = compass_point(center, inner_radius, angle);
        painter.line_segment(
            [inner, outer],
            Stroke::new(if index % 4 == 0 { 1.5 } else { 1.0 }, muted),
        );
    }

    painter.text(
        Pos2::new(center.x, center.y - COMPASS_RADIUS - 15.0),
        Align2::CENTER_CENTER,
        "N",
        FontId::proportional(12.0),
        north,
    );
    painter.text(
        Pos2::new(center.x + COMPASS_RADIUS + 14.0, center.y),
        Align2::CENTER_CENTER,
        "E",
        FontId::proportional(11.0),
        text,
    );
    painter.text(
        Pos2::new(center.x, center.y + COMPASS_RADIUS + 14.0),
        Align2::CENTER_CENTER,
        "S",
        FontId::proportional(11.0),
        text,
    );
    painter.text(
        Pos2::new(center.x - COMPASS_RADIUS - 14.0, center.y),
        Align2::CENTER_CENTER,
        "W",
        FontId::proportional(11.0),
        text,
    );

    if let Some(course) = course {
        let angle = course.to_radians();
        let tip = compass_point(center, COMPASS_RADIUS - 12.0, angle);
        let tail = compass_point(center, 18.0, angle + std::f32::consts::PI);
        painter.line_segment([tail, tip], Stroke::new(2.5, north));
        painter.circle_filled(center, 3.0, north);
    } else {
        painter.circle_filled(center, 3.0, muted);
    }
}

fn compass_point(center: Pos2, radius: f32, angle_from_north: f32) -> Pos2 {
    Pos2::new(
        center.x + angle_from_north.sin() * radius,
        center.y - angle_from_north.cos() * radius,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compass_angles_start_at_north_and_turn_clockwise() {
        let center = Pos2::new(10.0, 10.0);
        assert_eq!(compass_point(center, 5.0, 0.0), Pos2::new(10.0, 5.0));
        assert!((compass_point(center, 5.0, 90.0_f32.to_radians()).x - 15.0).abs() < 1e-5);
        assert!((compass_point(center, 5.0, 180.0_f32.to_radians()).y - 15.0).abs() < 1e-5);
    }

    #[test]
    fn course_normalization_wraps_to_compass_range() {
        assert_eq!(normalize(-10.0), 350.0);
        assert_eq!(normalize(370.0), 10.0);
    }
}
