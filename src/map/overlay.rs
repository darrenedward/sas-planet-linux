use super::viewport::Viewport;
use crate::config::Mark;
use crate::geo::LonLat;
use crate::gps::Fix;
use crate::import::{ImportedArea, ImportedPath};
use crate::navigation_objects::{Route, Track};
use crate::pois::Poi;
use eframe::egui::{self, Color32, Pos2, Shape, Stroke};

const TRAIL: Color32 = Color32::from_rgb(0, 170, 255);
const BOAT: Color32 = Color32::from_rgb(255, 60, 60);
const MARK: Color32 = Color32::from_rgb(255, 200, 0);

/// Everything drawn above the tile layers.
pub struct Overlays<'a> {
    pub origin: Pos2,
    pub trail: &'a [LonLat],
    pub fix: Option<Fix>,
    pub marks: &'a [Mark],
    pub routes: &'a [Route],
    pub draft_route: Option<&'a Route>,
    pub draft_route_index: Option<usize>,
    pub tracks: &'a [Track],
    pub focused_poi: Option<&'a Poi>,
    pub paths: &'a [ImportedPath],
    pub areas: &'a [ImportedArea],
    pub destination: Option<LonLat>,
    pub anchor: Option<AnchorOverlay>,
    pub labels: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorOverlay {
    pub position: LonLat,
    pub radius_m: f64,
    pub alarmed: bool,
}

/// GPS trail, vessel marker, personal Marks, and imported geometry.
pub fn paint_overlays(ui: &egui::Ui, vp: &Viewport, o: &Overlays<'_>) {
    let painter = ui.painter();
    let off = o.origin.to_vec2();
    let trail = o.trail;
    if trail.len() > 1 {
        let points: Vec<Pos2> = trail
            .iter()
            .map(|p| vp.lonlat_to_screen(*p) + off)
            .collect();
        painter.add(Shape::line(points, Stroke::new(2.0, TRAIL)));
    }
    if let Some(fix) = &o.fix {
        let pos = vp.lonlat_to_screen(fix.position()) + off;
        paint_vessel(painter, pos, fix.cog_deg.unwrap_or(0.0));
    }
    if let Some(destination) = o.destination {
        let pos = vp.lonlat_to_screen(destination) + off;
        if let Some(fix) = &o.fix {
            let current = vp.lonlat_to_screen(fix.position()) + off;
            painter.line_segment(
                [current, pos],
                Stroke::new(2.0, Color32::from_rgb(255, 80, 210)),
            );
        }
        painter.circle_filled(pos, 8.0, Color32::from_rgb(255, 80, 210));
        painter.circle_stroke(pos, 11.0, Stroke::new(2.0, Color32::WHITE));
        painter.text(
            pos + egui::vec2(13.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "DESTINATION",
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
    }
    if let Some(anchor) = o.anchor {
        let color = if anchor.alarmed {
            Color32::from_rgb(255, 45, 45)
        } else {
            Color32::from_rgb(70, 210, 120)
        };
        let points: Vec<Pos2> =
            super::measurement::circle_points(anchor.position, anchor.radius_m, 64)
                .into_iter()
                .map(|p| vp.lonlat_to_screen(p) + off)
                .collect();
        painter.add(Shape::line(points, Stroke::new(2.0, color)));
        let pos = vp.lonlat_to_screen(anchor.position) + off;
        painter.circle_filled(pos, 7.0, color);
        painter.circle_stroke(pos, 10.0, Stroke::new(1.5, Color32::WHITE));
        painter.text(
            pos + egui::vec2(13.0, 16.0),
            egui::Align2::LEFT_TOP,
            if anchor.alarmed {
                "ANCHOR ALARM"
            } else {
                "ANCHOR"
            },
            egui::FontId::proportional(13.0),
            color,
        );
    }
    for path in o.paths {
        if path.points.len() > 1 {
            let points = path
                .points
                .iter()
                .map(|p| vp.lonlat_to_screen(*p) + off)
                .collect();
            painter.add(Shape::line(
                points,
                Stroke::new(2.0, Color32::from_rgb(220, 80, 220)),
            ));
        }
    }
    for track in o.tracks {
        if !track.visible {
            continue;
        }
        for segment in &track.segments {
            let points: Vec<Pos2> = segment
                .iter()
                .map(|point| vp.lonlat_to_screen(LonLat::new(point.lon, point.lat)) + off)
                .collect();
            if points.len() > 1 {
                painter.add(Shape::line(
                    points,
                    Stroke::new(2.5, Color32::from_rgb(40, 190, 220)),
                ));
            } else if let Some(point) = points.first() {
                painter.circle_filled(*point, 3.0, Color32::from_rgb(40, 190, 220));
            }
        }
    }
    for (index, route) in o.routes.iter().enumerate() {
        if Some(index) != o.draft_route_index {
            paint_route(painter, vp, off, route, Color32::from_rgb(250, 150, 40));
        }
    }
    if let Some(route) = o.draft_route {
        paint_route(painter, vp, off, route, Color32::from_rgb(255, 235, 80));
    }
    for area in o.areas {
        if area.points.len() >= 3 {
            let points: Vec<Pos2> = area
                .points
                .iter()
                .map(|p| vp.lonlat_to_screen(*p) + off)
                .collect();
            let fill = Color32::from_rgba_premultiplied(255, 145, 40, 35);
            for index in 1..points.len() - 1 {
                painter.add(Shape::convex_polygon(
                    vec![points[0], points[index], points[index + 1]],
                    fill,
                    Stroke::NONE,
                ));
            }
            let mut closed = points.clone();
            closed.push(points[0]);
            painter.add(Shape::line(
                closed,
                Stroke::new(2.0, Color32::from_rgb(255, 145, 40)),
            ));
        }
    }
    for mark in o.marks {
        let pos = vp.lonlat_to_screen(LonLat::new(mark.lon, mark.lat)) + off;
        let color = match mark.category.as_str() {
            "Fishing" => Color32::from_rgb(70, 205, 190),
            "Hazard" => Color32::from_rgb(245, 80, 70),
            "Anchorage" => Color32::from_rgb(100, 165, 255),
            _ => MARK,
        };
        paint_mark(
            painter,
            pos,
            color,
            &mark.symbol,
            o.labels.then_some(mark.name.as_str()),
        );
    }
    if let Some(poi) = o.focused_poi {
        let position = vp.lonlat_to_screen(poi.position) + off;
        painter.circle_filled(position, 8.0, Color32::from_rgb(45, 190, 220));
        painter.circle_stroke(position, 11.0, Stroke::new(2.0, Color32::WHITE));
        let truncated = poi.name.chars().count() > 28;
        let mut label: String = poi.name.chars().take(28).collect();
        if truncated {
            label.push('…');
        }
        let label_width = ((label.chars().count() as f32 + 6.0) * 7.5 + 12.0).max(54.0);
        let label_origin = position + egui::vec2(12.0, -9.0);
        painter.rect_filled(
            egui::Rect::from_min_size(label_origin, egui::vec2(label_width, 18.0)),
            3.0,
            Color32::from_black_alpha(210),
        );
        painter.text(
            label_origin + egui::vec2(5.0, 9.0),
            egui::Align2::LEFT_CENTER,
            format!("POI · {label}"),
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
    }
}

fn paint_route(
    painter: &egui::Painter,
    vp: &Viewport,
    off: egui::Vec2,
    route: &Route,
    color: Color32,
) {
    let points: Vec<Pos2> = route
        .waypoints
        .iter()
        .map(|point| vp.lonlat_to_screen(LonLat::new(point.lon, point.lat)) + off)
        .collect();
    if points.len() > 1 {
        painter.add(Shape::line(points.clone(), Stroke::new(2.5, color)));
    }
    for (index, point) in points.iter().enumerate() {
        painter.circle_filled(*point, 4.5, color);
        painter.text(
            *point + egui::vec2(6.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            (index + 1).to_string(),
            egui::FontId::proportional(11.0),
            Color32::WHITE,
        );
    }
}

fn paint_vessel(painter: &egui::Painter, pos: Pos2, cog_deg: f32) {
    painter.circle_stroke(pos, 14.0, Stroke::new(1.5, BOAT));
    let (sin, cos) = cog_deg.to_radians().sin_cos();
    let nose = pos + egui::vec2(12.0 * sin, -12.0 * cos);
    let left = pos + egui::vec2(-7.0 * cos - 5.0 * sin, -7.0 * sin + 5.0 * cos);
    let right = pos + egui::vec2(7.0 * cos - 5.0 * sin, 7.0 * sin + 5.0 * cos);
    painter.add(Shape::convex_polygon(
        vec![nose, left, right],
        BOAT,
        Stroke::new(1.0, Color32::BLACK),
    ));
}

fn paint_mark(
    painter: &egui::Painter,
    pos: Pos2,
    color: Color32,
    symbol: &str,
    label: Option<&str>,
) {
    match symbol {
        "star" => {
            let points: Vec<Pos2> = (0..10)
                .map(|index| {
                    let radius = if index % 2 == 0 { 7.0 } else { 3.2 };
                    let angle =
                        -std::f32::consts::FRAC_PI_2 + index as f32 * std::f32::consts::PI / 5.0;
                    pos + egui::vec2(angle.cos() * radius, angle.sin() * radius)
                })
                .collect();
            painter.add(Shape::convex_polygon(
                points,
                color,
                Stroke::new(1.0, Color32::BLACK),
            ));
        }
        "cross" => {
            painter.line_segment(
                [pos + egui::vec2(-6.0, 0.0), pos + egui::vec2(6.0, 0.0)],
                Stroke::new(3.0, color),
            );
            painter.line_segment(
                [pos + egui::vec2(0.0, -6.0), pos + egui::vec2(0.0, 6.0)],
                Stroke::new(3.0, color),
            );
        }
        _ => {
            painter.circle_filled(pos, 6.0, color);
            painter.circle_stroke(pos, 6.0, Stroke::new(1.0, Color32::BLACK));
        }
    }
    if let Some(text) = label {
        painter.text(
            pos + egui::vec2(9.0, 0.0),
            egui::Align2::LEFT_CENTER,
            text,
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
    }
}
