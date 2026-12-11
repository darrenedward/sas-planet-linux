//! Minimal rasterisation of Mapbox Vector Tiles used by the experimental
//! Aqua Maps and Global Terra sources.
//!
//! The providers publish geometry plus attributes, not ready-made images.
//! This renderer intentionally starts with a small deterministic style so the
//! existing raster tile pipeline can consume those sources while full style
//! and symbol support remains a separate piece of work.

use anyhow::{Context, Result};
use eframe::egui::ColorImage;
use font8x8::{UnicodeFonts, BASIC_FONTS};
use geo_types::{Coord, Geometry, LineString, MultiLineString, MultiPolygon, Point, Polygon};
use image::{Rgba, RgbaImage};
use mvt_reader::{feature::Value, Reader};
use std::collections::HashMap;

const SIZE: u32 = 256;
const WATER: Rgba<u8> = Rgba([188, 225, 236, 255]);
const LAND: Rgba<u8> = Rgba([232, 226, 196, 255]);
const INTERTIDAL: Rgba<u8> = Rgba([172, 207, 115, 255]);
const CHART_LINE: Rgba<u8> = Rgba([25, 80, 120, 255]);

struct DrawFeature {
    layer: String,
    extent: f32,
    geometry: Geometry<f32>,
    properties: HashMap<String, Value>,
}

struct DrawLabel {
    anchor: Coord<f32>,
    extent: f32,
    text: String,
    colour: Rgba<u8>,
    priority: u8,
}

fn px(coord: Coord<f32>, extent: f32) -> (i32, i32) {
    (
        (coord.x / extent * SIZE as f32).round() as i32,
        (coord.y / extent * SIZE as f32).round() as i32,
    )
}

fn inside(image: &RgbaImage, x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && (x as u32) < image.width() && (y as u32) < image.height()
}

fn put(image: &mut RgbaImage, x: i32, y: i32, colour: Rgba<u8>) {
    if inside(image, x, y) {
        image.put_pixel(x as u32, y as u32, colour);
    }
}

fn line(
    image: &mut RgbaImage,
    a: Coord<f32>,
    b: Coord<f32>,
    extent: f32,
    colour: Rgba<u8>,
    width: i32,
) {
    let (mut x0, mut y0) = px(a, extent);
    let (x1, y1) = px(b, extent);
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut error = dx + dy;
    loop {
        for oy in -(width / 2)..=(width / 2) {
            for ox in -(width / 2)..=(width / 2) {
                put(image, x0 + ox, y0 + oy, colour);
            }
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x0 += sx;
        }
        if twice <= dx {
            error += dx;
            y0 += sy;
        }
    }
}

fn linestring(
    image: &mut RgbaImage,
    geometry: &LineString<f32>,
    extent: f32,
    colour: Rgba<u8>,
    width: i32,
) {
    for pair in geometry.0.windows(2) {
        line(image, pair[0], pair[1], extent, colour, width);
    }
}

fn multiline(
    image: &mut RgbaImage,
    geometry: &MultiLineString<f32>,
    extent: f32,
    colour: Rgba<u8>,
    width: i32,
) {
    for part in &geometry.0 {
        linestring(image, part, extent, colour, width);
    }
}

fn fill_ring(image: &mut RgbaImage, ring: &LineString<f32>, extent: f32, colour: Rgba<u8>) {
    let points: Vec<(i32, i32)> = ring
        .0
        .iter()
        .copied()
        .map(|coord| px(coord, extent))
        .collect();
    if points.len() < 3 {
        return;
    }
    let min_y = points.iter().map(|(_, y)| *y).min().unwrap_or(0).max(0);
    let max_y = points
        .iter()
        .map(|(_, y)| *y)
        .max()
        .unwrap_or(0)
        .min(image.height() as i32 - 1);
    for y in min_y..=max_y {
        let scan_y = y as f32 + 0.5;
        let mut intersections = Vec::new();
        for ((x0, y0), (x1, y1)) in points
            .iter()
            .zip(points.iter().cycle().skip(1))
            .take(points.len())
        {
            if (*y0 as f32 <= scan_y && scan_y < *y1 as f32)
                || (*y1 as f32 <= scan_y && scan_y < *y0 as f32)
            {
                let x = *x0 as f32
                    + (scan_y - *y0 as f32) * (*x1 as f32 - *x0 as f32) / (*y1 as f32 - *y0 as f32);
                intersections.push(x.round() as i32);
            }
        }
        intersections.sort_unstable();
        for pair in intersections.chunks(2) {
            if let [start, end] = pair {
                for x in (*start).max(0)..=(*end).min(image.width() as i32 - 1) {
                    put(image, x, y, colour);
                }
            }
        }
    }
}

fn polygon(image: &mut RgbaImage, geometry: &Polygon<f32>, extent: f32, colour: Rgba<u8>) {
    fill_ring(image, geometry.exterior(), extent, colour);
    for hole in geometry.interiors() {
        fill_ring(image, hole, extent, WATER);
    }
}

fn multipolygon(
    image: &mut RgbaImage,
    geometry: &MultiPolygon<f32>,
    extent: f32,
    colour: Rgba<u8>,
) {
    for part in &geometry.0 {
        polygon(image, part, extent, colour);
    }
}

fn is_polygon(geometry: &Geometry<f32>) -> bool {
    matches!(geometry, Geometry::Polygon(_) | Geometry::MultiPolygon(_))
}

fn polygon_rank(layer: &str) -> Option<u8> {
    if !layer.starts_with("m_covr")
        && (layer == "osmocean"
            || layer == "worldlakes"
            || layer.starts_with("seaare")
            || layer.starts_with("depare")
            || layer.starts_with("sbdare")
            || layer.starts_with("lakare")
            || layer.starts_with("osmnatural")
            || layer == "achare_a")
    {
        Some(0)
    } else if layer == "osmland"
        || layer.starts_with("lndare")
        || layer.starts_with("buaare")
        || layer.starts_with("vegatn")
        || layer.starts_with("osmlanduse")
    {
        Some(1)
    } else if layer.starts_with("m_covr") {
        None
    } else {
        Some(2)
    }
}

fn property<'a>(properties: &'a HashMap<String, Value>, name: &str) -> Option<&'a Value> {
    properties
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

fn value_text(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(value) => value.trim().to_owned(),
        Value::Float(value) => format_number(f64::from(*value)),
        Value::Double(value) => format_number(*value),
        Value::Int(value) | Value::SInt(value) => value.to_string(),
        Value::UInt(value) => value.to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Null => return None,
    };
    (!text.is_empty()).then_some(text)
}

fn value_number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(value) => Some(f64::from(*value)),
        Value::Double(value) => Some(*value),
        Value::Int(value) | Value::SInt(value) => Some(*value as f64),
        Value::UInt(value) => Some(*value as f64),
        Value::String(value) => value.parse().ok(),
        Value::Bool(_) | Value::Null => None,
    }
}

fn format_number(value: f64) -> String {
    if value.fract().abs() < 0.05 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

fn chart_colour(properties: &HashMap<String, Value>, fallback: Rgba<u8>) -> Rgba<u8> {
    let Some(code) = property(properties, "colour").and_then(value_text) else {
        return fallback;
    };
    match code.split(',').next().unwrap_or_default().trim() {
        "1" => Rgba([245, 245, 235, 255]),
        "2" => Rgba([35, 39, 42, 255]),
        "3" => Rgba([210, 48, 45, 255]),
        "4" => Rgba([36, 135, 83, 255]),
        "5" => Rgba([45, 104, 190, 255]),
        "6" => Rgba([228, 188, 34, 255]),
        "7" => Rgba([120, 126, 130, 255]),
        "8" => Rgba([133, 91, 52, 255]),
        "9" => Rgba([224, 145, 37, 255]),
        "10" => Rgba([138, 85, 172, 255]),
        "11" => Rgba([238, 116, 26, 255]),
        "12" => Rgba([194, 72, 139, 255]),
        _ => fallback,
    }
}

fn style(
    layer: &str,
    geometry: &Geometry<f32>,
    properties: &HashMap<String, Value>,
) -> (Rgba<u8>, i32) {
    if layer.starts_with("depare") {
        let colour = if property(properties, "drval1")
            .and_then(value_number)
            .is_some_and(|depth| depth < 0.0)
        {
            INTERTIDAL
        } else {
            WATER
        };
        return (colour, 1);
    }
    if layer.starts_with("sbdare") {
        let colour = if property(properties, "watlev")
            .and_then(value_number)
            .is_some_and(|water_level| water_level == 4.0)
        {
            INTERTIDAL
        } else {
            WATER
        };
        return (colour, 1);
    }
    if layer == "osmocean"
        || layer.starts_with("seaare")
        || layer.starts_with("lakare")
        || layer == "worldlakes"
    {
        return (WATER, 1);
    }
    if layer.starts_with("resare") {
        return (Rgba([220, 157, 117, 255]), 1);
    }
    if layer.starts_with("achare") {
        return (Rgba([161, 209, 225, 255]), 1);
    }
    if layer.starts_with("soundg") {
        return (Rgba([30, 80, 120, 255]), 1);
    }
    if layer.starts_with("boy") || layer.starts_with("bcn") || layer.starts_with("lights") {
        return (chart_colour(properties, Rgba([190, 30, 30, 255])), 1);
    }
    if layer.starts_with("contour") {
        return (Rgba([176, 122, 64, 255]), 1);
    }
    if layer.starts_with("osmnatural")
        && property(properties, "type").and_then(value_text).as_deref() == Some("natural_water")
    {
        return (WATER, 1);
    }
    // OSM land, land-use and natural layers are polygons. Keep them out of
    // the generic OSM road styling below, which would fill them charcoal.
    if is_polygon(geometry) {
        return (LAND, 1);
    }
    if layer.starts_with("osm") || layer.starts_with("rivers") {
        if layer.contains("waterway") || layer.starts_with("rivers") {
            return (Rgba([71, 137, 171, 255]), 1);
        }
        let width = match property(properties, "roadtype")
            .and_then(value_text)
            .as_deref()
        {
            Some("motorway" | "trunk" | "primary") => 2,
            _ => 1,
        };
        return (Rgba([90, 90, 90, 255]), width);
    }
    (CHART_LINE, 1)
}

fn point(image: &mut RgbaImage, geometry: &Point<f32>, extent: f32, colour: Rgba<u8>) {
    let (x, y) = px(geometry.0, extent);
    for oy in -2..=2 {
        for ox in -2..=2 {
            if ox * ox + oy * oy <= 4 {
                put(image, x + ox, y + oy, colour);
            }
        }
    }
}

fn draw_geometry(image: &mut RgbaImage, feature: &DrawFeature) {
    let (colour, width) = style(&feature.layer, &feature.geometry, &feature.properties);
    match &feature.geometry {
        Geometry::Point(value) => point(image, value, feature.extent, colour),
        Geometry::MultiPoint(value) => {
            for part in &value.0 {
                point(image, part, feature.extent, colour);
            }
        }
        Geometry::LineString(value) => linestring(image, value, feature.extent, colour, width),
        Geometry::MultiLineString(value) => {
            multiline(image, value, feature.extent, colour, width);
        }
        Geometry::Polygon(value) => polygon(image, value, feature.extent, colour),
        Geometry::MultiPolygon(value) => multipolygon(image, value, feature.extent, colour),
        Geometry::GeometryCollection(_)
        | Geometry::Line(_)
        | Geometry::Rect(_)
        | Geometry::Triangle(_) => {}
    }
}

fn geometry_anchor(geometry: &Geometry<f32>) -> Option<Coord<f32>> {
    match geometry {
        Geometry::Point(point) => Some(point.0),
        Geometry::MultiPoint(points) => points.0.first().map(|point| point.0),
        Geometry::LineString(line) => line.0.get(line.0.len() / 2).copied(),
        Geometry::MultiLineString(lines) => lines
            .0
            .iter()
            .max_by_key(|line| line.0.len())
            .and_then(|line| line.0.get(line.0.len() / 2).copied()),
        Geometry::Polygon(polygon) => ring_anchor(polygon.exterior()),
        Geometry::MultiPolygon(polygons) => polygons
            .0
            .iter()
            .max_by_key(|polygon| polygon.exterior().0.len())
            .and_then(|polygon| ring_anchor(polygon.exterior())),
        Geometry::GeometryCollection(_)
        | Geometry::Line(_)
        | Geometry::Rect(_)
        | Geometry::Triangle(_) => None,
    }
}

fn ring_anchor(ring: &LineString<f32>) -> Option<Coord<f32>> {
    if ring.0.is_empty() {
        return None;
    }
    let (sum_x, sum_y) = ring
        .0
        .iter()
        .fold((0.0, 0.0), |(x, y), point| (x + point.x, y + point.y));
    let count = ring.0.len() as f32;
    Some(Coord {
        x: sum_x / count,
        y: sum_y / count,
    })
}

fn feature_label(feature: &DrawFeature, zoom: u8) -> Option<DrawLabel> {
    let sounding = feature.layer.starts_with("soundg");
    let text = if sounding {
        if zoom < 11 {
            return None;
        }
        ["valsou", "depth", "soundings"]
            .iter()
            .find_map(|key| property(&feature.properties, key).and_then(value_text))?
    } else if feature.layer.starts_with("resare") {
        if zoom < 11 {
            return None;
        }
        "RESTRICTED".to_owned()
    } else if feature.layer.starts_with("lights") {
        if zoom < 12 {
            return None;
        }
        property(&feature.properties, "sigper")
            .and_then(value_text)
            .map(|period| format!("Light {period}s"))?
    } else {
        // Generic OSM road, trail and land-use names overwhelm a nautical
        // chart at harbour scale. Keep object labels tied to chart attributes.
        if feature.layer.starts_with("osm") {
            return None;
        }
        let key = if zoom <= 5
            && matches!(
                feature.layer.as_str(),
                "countriesname" | "worldcities" | "placenamescity"
            ) {
            &["NAME", "name"] as &[&str]
        } else {
            &["objnam"] as &[&str]
        };
        key.iter()
            .find_map(|key| property(&feature.properties, key).and_then(value_text))?
    };
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > 14 {
        text = text.chars().take(13).collect::<String>();
        text.push('…');
    }
    let anchor = geometry_anchor(&feature.geometry)?;
    Some(DrawLabel {
        anchor,
        extent: feature.extent,
        text,
        colour: if sounding {
            Rgba([30, 80, 120, 255])
        } else {
            Rgba([30, 44, 52, 255])
        },
        priority: if sounding {
            1
        } else if feature.layer.starts_with("resare") {
            2
        } else if feature.layer.starts_with("lights") {
            3
        } else {
            0
        },
    })
}

fn draw_glyph(image: &mut RgbaImage, x: i32, y: i32, glyph: [u8; 8], colour: Rgba<u8>) {
    for (row, bits) in glyph.iter().enumerate() {
        for col in 0..8 {
            if bits & (1 << col) != 0 {
                put(image, x + col, y + row as i32, colour);
            }
        }
    }
}

fn label_bounds(label: &DrawLabel) -> Option<(i32, i32, i32, i32)> {
    let (anchor_x, anchor_y) = px(label.anchor, label.extent);
    let width = label.text.chars().count() as i32 * 8;
    let left = anchor_x - width / 2;
    let top = anchor_y - 4;
    let right = left + width;
    let bottom = top + 8;
    (right > 1 && bottom > 1 && left < SIZE as i32 - 1 && top < SIZE as i32 - 1)
        .then_some((left, top, right, bottom))
}

fn draw_label(image: &mut RgbaImage, label: &DrawLabel, bounds: (i32, i32, i32, i32)) {
    let (left, top, _, _) = bounds;
    let font = &BASIC_FONTS;
    let fallback = font.get('?').unwrap_or([0; 8]);
    for (index, character) in label.text.chars().enumerate() {
        let glyph = font.get(character).unwrap_or(fallback);
        let x = left + index as i32 * 8;
        for oy in -1..=1 {
            for ox in -1..=1 {
                if ox != 0 || oy != 0 {
                    draw_glyph(image, x + ox, top + oy, glyph, Rgba([245, 245, 235, 255]));
                }
            }
        }
        draw_glyph(image, x, top, glyph, label.colour);
    }
}

fn draw_labels(image: &mut RgbaImage, features: &[DrawFeature], zoom: u8) {
    let mut labels: Vec<DrawLabel> = features
        .iter()
        .filter_map(|feature| feature_label(feature, zoom))
        .collect();
    labels.sort_by_key(|label| label.priority);
    let mut occupied = Vec::<(i32, i32, i32, i32)>::new();
    for label in labels {
        let Some(bounds) = label_bounds(&label) else {
            continue;
        };
        let overlaps = occupied.iter().any(|(left, top, right, bottom)| {
            bounds.0 < *right + 2
                && bounds.2 + 2 > *left
                && bounds.1 < *bottom + 2
                && bounds.3 + 2 > *top
        });
        if !overlaps {
            draw_label(image, &label, bounds);
            occupied.push(bounds);
        }
    }
}

/// Converts one Mapbox Vector Tile into the raster image consumed by egui.
pub fn decode_vector_tile(bytes: &[u8], zoom: u8) -> Result<ColorImage> {
    let reader = Reader::new(bytes.to_vec()).context("decoding Mapbox Vector Tile")?;
    let mut features = Vec::new();
    for layer in reader
        .get_layer_metadata()
        .context("reading vector tile layers")?
    {
        let extent = layer.extent as f32;
        for feature in reader
            .get_features(layer.layer_index)
            .with_context(|| format!("reading vector layer {}", layer.name))?
        {
            features.push(DrawFeature {
                layer: layer.name.clone(),
                extent,
                geometry: feature.geometry,
                properties: feature.properties.unwrap_or_default(),
            });
        }
    }

    let mut image = RgbaImage::from_pixel(SIZE, SIZE, WATER);
    for rank in 0..=2 {
        for feature in &features {
            if is_polygon(&feature.geometry) && polygon_rank(&feature.layer) == Some(rank) {
                draw_geometry(&mut image, feature);
            }
        }
    }
    for feature in &features {
        if !is_polygon(&feature.geometry) {
            draw_geometry(&mut image, feature);
        }
    }
    draw_labels(&mut image, &features, zoom);

    Ok(ColorImage::from_rgba_unmultiplied(
        [SIZE as usize, SIZE as usize],
        image.as_raw(),
    ))
}
