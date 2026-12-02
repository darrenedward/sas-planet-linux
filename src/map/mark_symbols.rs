use eframe::egui::{self, Color32, Pos2, Shape, Stroke};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconGlyph {
    Pin,
    Star,
    Cross,
    Wreck,
    Anchorage,
    Fishing,
    Diving,
    Surfing,
    Mooring,
    Marina,
    Fuel,
    Reef,
    Lighthouse,
    Launch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkSymbol {
    pub id: &'static str,
    pub label: &'static str,
    pub glyph: IconGlyph,
}

pub const MARK_SYMBOLS: &[MarkSymbol] = &[
    MarkSymbol {
        id: "pin",
        label: "Pin",
        glyph: IconGlyph::Pin,
    },
    MarkSymbol {
        id: "star",
        label: "Star",
        glyph: IconGlyph::Star,
    },
    MarkSymbol {
        id: "cross",
        label: "Cross",
        glyph: IconGlyph::Cross,
    },
    MarkSymbol {
        id: "wreck",
        label: "Wreck",
        glyph: IconGlyph::Wreck,
    },
    MarkSymbol {
        id: "anchorage",
        label: "Anchorage",
        glyph: IconGlyph::Anchorage,
    },
    MarkSymbol {
        id: "fishing",
        label: "Fishing",
        glyph: IconGlyph::Fishing,
    },
    MarkSymbol {
        id: "diving",
        label: "Diving",
        glyph: IconGlyph::Diving,
    },
    MarkSymbol {
        id: "surfing",
        label: "Surfing",
        glyph: IconGlyph::Surfing,
    },
    MarkSymbol {
        id: "mooring",
        label: "Mooring",
        glyph: IconGlyph::Mooring,
    },
    MarkSymbol {
        id: "marina",
        label: "Marina",
        glyph: IconGlyph::Marina,
    },
    MarkSymbol {
        id: "fuel",
        label: "Fuel",
        glyph: IconGlyph::Fuel,
    },
    MarkSymbol {
        id: "reef",
        label: "Reef",
        glyph: IconGlyph::Reef,
    },
    MarkSymbol {
        id: "lighthouse",
        label: "Lighthouse",
        glyph: IconGlyph::Lighthouse,
    },
    MarkSymbol {
        id: "launch",
        label: "Boat launch",
        glyph: IconGlyph::Launch,
    },
];

const SYMBOL_INK: Color32 = Color32::from_rgb(17, 34, 46);
const OUTLINE: Color32 = Color32::from_rgb(10, 20, 28);

pub fn find_symbol(id: &str) -> Option<&'static MarkSymbol> {
    MARK_SYMBOLS.iter().find(|symbol| symbol.id == id)
}

pub fn symbol_for_display(id: &str) -> &'static MarkSymbol {
    find_symbol(id).unwrap_or(&MARK_SYMBOLS[0])
}

pub fn display_label(id: &str) -> String {
    find_symbol(id)
        .map(|symbol| symbol.label.to_string())
        .unwrap_or_else(|| "Imported symbol (Pin fallback)".into())
}

pub fn category_color(category: &str) -> Color32 {
    match category {
        "Fishing" => Color32::from_rgb(70, 205, 190),
        "Hazard" => Color32::from_rgb(245, 80, 70),
        "Anchorage" => Color32::from_rgb(100, 165, 255),
        _ => Color32::from_rgb(255, 200, 0),
    }
}

pub fn paint_mark_symbol(painter: &egui::Painter, center: Pos2, color: Color32, symbol_id: &str) {
    paint_glyph(painter, center, color, symbol_for_display(symbol_id).glyph);
}

fn paint_glyph(painter: &egui::Painter, center: Pos2, color: Color32, glyph: IconGlyph) {
    match glyph {
        IconGlyph::Pin => paint_pin(painter, center, color),
        IconGlyph::Star => paint_star(painter, center, color),
        IconGlyph::Cross => {
            let stroke = Stroke::new(3.0, color);
            line(painter, center, (-6.0, 0.0), (6.0, 0.0), stroke);
            line(painter, center, (0.0, -6.0), (0.0, 6.0), stroke);
        }
        other => {
            painter.circle_filled(center, 9.0, color);
            painter.circle_stroke(center, 9.0, Stroke::new(1.2, OUTLINE));
            paint_nautical_glyph(painter, center, other);
        }
    }
}

fn paint_pin(painter: &egui::Painter, center: Pos2, color: Color32) {
    let points = polygon(
        center,
        &[
            (-7.0, -4.0),
            (-5.0, -8.0),
            (0.0, -10.0),
            (5.0, -8.0),
            (7.0, -4.0),
            (6.0, 1.0),
            (0.0, 10.0),
            (-6.0, 1.0),
        ],
    );
    painter.add(Shape::convex_polygon(
        points,
        color,
        Stroke::new(1.2, OUTLINE),
    ));
    painter.circle_filled(center + egui::vec2(0.0, -4.0), 2.4, SYMBOL_INK);
}

fn paint_star(painter: &egui::Painter, center: Pos2, color: Color32) {
    let points: Vec<Pos2> = (0..10)
        .map(|index| {
            let radius = if index % 2 == 0 { 8.0 } else { 3.8 };
            let angle = -std::f32::consts::FRAC_PI_2 + index as f32 * std::f32::consts::PI / 5.0;
            center + egui::vec2(angle.cos() * radius, angle.sin() * radius)
        })
        .collect();
    painter.add(Shape::convex_polygon(
        points,
        color,
        Stroke::new(1.0, OUTLINE),
    ));
}

fn paint_nautical_glyph(painter: &egui::Painter, center: Pos2, glyph: IconGlyph) {
    let detail = Stroke::new(1.8, SYMBOL_INK);
    match glyph {
        IconGlyph::Wreck => {
            polyline(
                painter,
                center,
                &[
                    (-6.0, -1.0),
                    (6.0, -1.0),
                    (3.0, 4.0),
                    (-3.0, 4.0),
                    (-6.0, -1.0),
                ],
                detail,
            );
            line(painter, center, (-2.0, -1.0), (-2.0, -6.0), detail);
            line(painter, center, (-2.0, -6.0), (2.0, -2.0), detail);
            wave(painter, center, 6.0, detail);
        }
        IconGlyph::Anchorage => {
            painter.circle_stroke(center + egui::vec2(0.0, -6.0), 2.0, detail);
            line(painter, center, (0.0, -4.0), (0.0, 4.0), detail);
            line(painter, center, (-4.0, -1.0), (4.0, -1.0), detail);
            polyline(
                painter,
                center,
                &[(0.0, 3.0), (-5.0, 0.0), (-5.0, -2.0)],
                detail,
            );
            polyline(
                painter,
                center,
                &[(0.0, 3.0), (5.0, 0.0), (5.0, -2.0)],
                detail,
            );
        }
        IconGlyph::Fishing => {
            painter.add(Shape::convex_polygon(
                polygon(
                    center,
                    &[
                        (-4.0, 0.0),
                        (-1.0, -3.0),
                        (3.5, -2.0),
                        (5.5, 0.0),
                        (3.5, 2.0),
                        (-1.0, 3.0),
                    ],
                ),
                Color32::WHITE,
                Stroke::new(1.4, SYMBOL_INK),
            ));
            polyline(
                painter,
                center,
                &[(-4.0, 0.0), (-7.0, -3.0), (-7.0, 3.0), (-4.0, 0.0)],
                detail,
            );
            painter.circle_filled(center + egui::vec2(3.0, -0.5), 0.8, SYMBOL_INK);
        }
        IconGlyph::Diving => {
            painter.circle_filled(center + egui::vec2(-2.0, -5.0), 2.0, SYMBOL_INK);
            line(painter, center, (-1.0, -3.0), (2.0, 1.0), detail);
            line(painter, center, (-1.0, -2.0), (-5.0, 0.0), detail);
            line(painter, center, (0.0, -2.0), (4.0, -3.0), detail);
            line(painter, center, (2.0, 1.0), (5.0, 4.0), detail);
            line(painter, center, (2.0, 1.0), (-2.0, 4.0), detail);
            painter.rect_filled(
                egui::Rect::from_min_size(center + egui::vec2(2.0, -3.0), egui::vec2(2.5, 5.0)),
                0.6,
                SYMBOL_INK,
            );
            painter.circle_filled(center + egui::vec2(5.5, -6.0), 0.8, SYMBOL_INK);
        }
        IconGlyph::Surfing => {
            painter.circle_filled(center + egui::vec2(-1.0, -5.0), 1.7, SYMBOL_INK);
            line(painter, center, (-1.0, -3.0), (1.0, 1.0), detail);
            line(painter, center, (0.0, -2.0), (-4.0, 0.0), detail);
            line(painter, center, (0.0, -2.0), (4.0, -4.0), detail);
            line(painter, center, (1.0, 1.0), (-3.0, 3.0), detail);
            line(painter, center, (1.0, 1.0), (5.0, 2.0), detail);
            line(
                painter,
                center,
                (-6.0, 4.0),
                (6.0, 2.0),
                Stroke::new(2.0, Color32::WHITE),
            );
            wave(painter, center, 6.0, detail);
        }
        IconGlyph::Mooring => {
            line(painter, center, (0.0, -6.0), (0.0, 4.0), detail);
            painter.circle_filled(center + egui::vec2(0.0, -4.0), 2.7, Color32::WHITE);
            painter.circle_stroke(center + egui::vec2(0.0, -4.0), 2.7, detail);
            line(painter, center, (-5.0, 5.0), (5.0, 5.0), detail);
            wave(painter, center, 6.0, detail);
        }
        IconGlyph::Marina => {
            line(painter, center, (-5.0, -5.0), (-5.0, 1.0), detail);
            line(painter, center, (-7.0, -1.0), (5.0, -1.0), detail);
            polyline(
                painter,
                center,
                &[
                    (-3.0, 3.0),
                    (5.0, 3.0),
                    (3.0, 6.0),
                    (-1.0, 6.0),
                    (-3.0, 3.0),
                ],
                detail,
            );
            wave(painter, center, 7.0, detail);
        }
        IconGlyph::Fuel => {
            painter.rect_filled(
                egui::Rect::from_min_size(center + egui::vec2(-5.0, -6.0), egui::vec2(7.0, 12.0)),
                1.0,
                Color32::WHITE,
            );
            painter.rect_stroke(
                egui::Rect::from_min_size(center + egui::vec2(-5.0, -6.0), egui::vec2(7.0, 12.0)),
                1.0,
                detail,
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(center + egui::vec2(-3.5, -4.5), egui::vec2(4.0, 3.0)),
                0.4,
                SYMBOL_INK,
            );
            polyline(
                painter,
                center,
                &[(2.0, -4.0), (5.0, -2.0), (5.0, 3.0), (3.0, 4.0)],
                detail,
            );
            line(painter, center, (-6.0, 6.0), (4.0, 6.0), detail);
        }
        IconGlyph::Reef => {
            polyline(
                painter,
                center,
                &[
                    (-7.0, 4.0),
                    (-5.0, -1.0),
                    (-3.0, 2.0),
                    (-1.0, -5.0),
                    (1.0, 1.0),
                    (4.0, -3.0),
                    (7.0, 4.0),
                ],
                detail,
            );
            wave(painter, center, 6.0, detail);
        }
        IconGlyph::Lighthouse => {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    center + egui::vec2(-2.5, -4.0),
                    center + egui::vec2(2.5, 6.0),
                ),
                0.5,
                Color32::WHITE,
            );
            painter.add(Shape::line(
                polygon(
                    center,
                    &[(-2.5, -4.0), (-1.5, -7.0), (1.5, -7.0), (2.5, -4.0)],
                ),
                detail,
            ));
            painter.rect_stroke(
                egui::Rect::from_min_max(
                    center + egui::vec2(-2.5, -4.0),
                    center + egui::vec2(2.5, 6.0),
                ),
                0.5,
                detail,
                egui::StrokeKind::Inside,
            );
            line(painter, center, (-5.0, -5.0), (-2.5, -4.0), detail);
            line(painter, center, (5.0, -5.0), (2.5, -4.0), detail);
            line(painter, center, (-4.0, 1.0), (4.0, 1.0), detail);
        }
        IconGlyph::Launch => {
            polyline(
                painter,
                center,
                &[
                    (-4.0, -1.0),
                    (5.0, -1.0),
                    (3.0, 3.0),
                    (-2.0, 3.0),
                    (-4.0, -1.0),
                ],
                detail,
            );
            line(painter, center, (-7.0, 5.0), (-1.0, -1.0), detail);
            wave(painter, center, 6.0, detail);
        }
        IconGlyph::Pin | IconGlyph::Star | IconGlyph::Cross => unreachable!("handled before badge"),
    }
}

fn wave(painter: &egui::Painter, center: Pos2, y: f32, stroke: Stroke) {
    polyline(
        painter,
        center,
        &[
            (-6.0, y),
            (-3.0, y - 1.0),
            (0.0, y),
            (3.0, y - 1.0),
            (6.0, y),
        ],
        stroke,
    );
}

fn line(painter: &egui::Painter, center: Pos2, start: (f32, f32), end: (f32, f32), stroke: Stroke) {
    painter.line_segment([point(center, start), point(center, end)], stroke);
}

fn polyline(painter: &egui::Painter, center: Pos2, coordinates: &[(f32, f32)], stroke: Stroke) {
    painter.add(Shape::line(
        coordinates
            .iter()
            .map(|coordinate| point(center, *coordinate))
            .collect(),
        stroke,
    ));
}

fn polygon(center: Pos2, coordinates: &[(f32, f32)]) -> Vec<Pos2> {
    coordinates
        .iter()
        .map(|coordinate| point(center, *coordinate))
        .collect()
}

fn point(center: Pos2, coordinate: (f32, f32)) -> Pos2 {
    center + egui::vec2(coordinate.0, coordinate.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_symbol_catalog_keeps_legacy_ids_and_exposes_nautical_symbols() {
        let actual: Vec<(&str, &str, IconGlyph)> = MARK_SYMBOLS
            .iter()
            .map(|symbol| (symbol.id, symbol.label, symbol.glyph))
            .collect();
        let expected = vec![
            ("pin", "Pin", IconGlyph::Pin),
            ("star", "Star", IconGlyph::Star),
            ("cross", "Cross", IconGlyph::Cross),
            ("wreck", "Wreck", IconGlyph::Wreck),
            ("anchorage", "Anchorage", IconGlyph::Anchorage),
            ("fishing", "Fishing", IconGlyph::Fishing),
            ("diving", "Diving", IconGlyph::Diving),
            ("surfing", "Surfing", IconGlyph::Surfing),
            ("mooring", "Mooring", IconGlyph::Mooring),
            ("marina", "Marina", IconGlyph::Marina),
            ("fuel", "Fuel", IconGlyph::Fuel),
            ("reef", "Reef", IconGlyph::Reef),
            ("lighthouse", "Lighthouse", IconGlyph::Lighthouse),
            ("launch", "Boat launch", IconGlyph::Launch),
        ];

        assert_eq!(actual, expected);
    }

    #[test]
    fn unknown_imported_symbols_keep_their_id_but_display_with_the_pin_fallback() {
        let unknown = "legacy/custom-beacon";

        assert_eq!(symbol_for_display(unknown).id, "pin");
        assert_eq!(display_label(unknown), "Imported symbol (Pin fallback)");
        assert_eq!(find_symbol(unknown), None);
    }
}
