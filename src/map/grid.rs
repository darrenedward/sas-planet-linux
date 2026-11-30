use super::viewport::Viewport;
use eframe::egui::{self, Color32, Pos2, Stroke, StrokeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    None,
    Auto,
    OneDegree,
}

impl Mode {
    pub fn from_id(id: &str) -> Self {
        match id {
            "auto" => Self::Auto,
            "one_degree" => Self::OneDegree,
            _ => Self::None,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Auto => "auto",
            Self::OneDegree => "one_degree",
        }
    }
}

/// Choose an automatic grid spacing that stays readable at the current view.
pub fn step(mode: Mode, longitude_span: f64) -> f64 {
    if mode == Mode::OneDegree {
        return 1.0;
    }
    let target = (longitude_span.abs() / 12.0).max(0.000_001);
    let magnitude = 10.0_f64.powf(target.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|factor| magnitude * factor)
        .find(|candidate| longitude_span.abs() / candidate <= 16.0)
        .unwrap_or(magnitude * 10.0)
}

/// Paint the optional geographic grid and current XYZ tile boundaries.
pub fn paint(
    ui: &egui::Ui,
    vp: &Viewport,
    origin: Pos2,
    mode: Mode,
    tile_boundaries: bool,
    night: bool,
) {
    if mode == Mode::None && !tile_boundaries {
        return;
    }
    let painter = ui.painter();
    if mode != Mode::None {
        paint_lat_lon_grid(painter, vp, origin, mode, night);
    }
    if tile_boundaries {
        let stroke = Stroke::new(
            1.0,
            if night {
                Color32::from_white_alpha(110)
            } else {
                Color32::from_black_alpha(100)
            },
        );
        let offset = origin.to_vec2();
        for tile in vp.visible_tiles(vp.level(), 64) {
            painter.rect_stroke(
                vp.tile_rect(tile).translate(offset),
                0.0,
                stroke,
                StrokeKind::Inside,
            );
        }
    }
}

fn paint_lat_lon_grid(
    painter: &egui::Painter,
    vp: &Viewport,
    origin: Pos2,
    mode: Mode,
    night: bool,
) {
    let width = vp.screen.x.max(1.0);
    let height = vp.screen.y.max(1.0);
    let left = vp.screen_to_lonlat(egui::pos2(0.0, height / 2.0)).lon;
    let right = vp.screen_to_lonlat(egui::pos2(width, height / 2.0)).lon;
    let top = vp.screen_to_lonlat(egui::pos2(width / 2.0, 0.0)).lat;
    let bottom = vp.screen_to_lonlat(egui::pos2(width / 2.0, height)).lat;
    let (west, east) = (left.min(right), left.max(right));
    let (south, north) = (bottom.min(top), bottom.max(top));
    let longitude_span = east - west;
    let step = step(mode, longitude_span);
    let color = if night {
        Color32::from_white_alpha(100)
    } else {
        Color32::from_rgb(30, 75, 120)
    };
    let stroke = Stroke::new(1.0, color);
    let offset = origin.to_vec2();

    let first_lon = (west / step).ceil() * step;
    let mut lon = first_lon;
    while lon <= east + step * 0.001 {
        let points = (0..=24)
            .map(|i| {
                let lat = south + (north - south) * i as f64 / 24.0;
                vp.lonlat_to_screen(crate::geo::LonLat::new(lon, lat)) + offset
            })
            .collect();
        painter.line(points, stroke);
        lon += step;
    }

    let first_lat = (south / step).ceil() * step;
    let mut lat = first_lat;
    while lat <= north + step * 0.001 {
        let points = (0..=24)
            .map(|i| {
                let lon = west + (east - west) * i as f64 / 24.0;
                vp.lonlat_to_screen(crate::geo::LonLat::new(lon, lat)) + offset
            })
            .collect();
        painter.line(points, stroke);
        lat += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_mode_round_trips_config_ids() {
        for mode in [Mode::None, Mode::Auto, Mode::OneDegree] {
            assert_eq!(Mode::from_id(mode.id()), mode);
        }
    }

    #[test]
    fn one_degree_mode_is_exact() {
        assert_eq!(step(Mode::OneDegree, 0.01), 1.0);
    }

    #[test]
    fn automatic_spacing_avoids_dense_lines() {
        let spacing = step(Mode::Auto, 2.0);
        assert_eq!(spacing, 0.2);
        assert!(2.0 / spacing <= 16.0);
    }
}
