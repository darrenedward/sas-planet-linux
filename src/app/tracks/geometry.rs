use crate::geo::LonLat;
use crate::map::measurement::{bearing_deg, distance_m};
use crate::navigation_objects::{Track, TrackPoint};

/// Splits after the 1-based point count while retaining original segment gaps.
pub fn split_track_at_point(track: &Track, after_point_count: usize) -> Option<(Track, Track)> {
    let point_count: usize = track.segments.iter().map(Vec::len).sum();
    if after_point_count == 0 || after_point_count >= point_count {
        return None;
    }

    let mut first_segments = Vec::new();
    let mut second_segments = Vec::new();
    let mut points_before_split = after_point_count;

    for segment in &track.segments {
        if segment.is_empty() {
            continue;
        }
        if points_before_split >= segment.len() {
            first_segments.push(segment.clone());
            points_before_split -= segment.len();
        } else if points_before_split == 0 {
            second_segments.push(segment.clone());
        } else {
            first_segments.push(segment[..points_before_split].to_vec());
            second_segments.push(segment[points_before_split..].to_vec());
            points_before_split = 0;
        }
    }

    let mut first = track.clone();
    first.segments = first_segments;
    let mut second = track.clone();
    second.name = format!("{} (part 2)", track.name);
    second.segments = second_segments;
    Some((first, second))
}

/// Simplifies each Track segment independently and returns the number removed.
pub fn simplify_track(track: &mut Track, tolerance_m: f64) -> Option<usize> {
    if !tolerance_m.is_finite() || tolerance_m <= 0.0 {
        return None;
    }

    let mut removed = 0;
    for segment in &mut track.segments {
        let simplified = simplify_segment(segment, tolerance_m);
        removed += segment.len() - simplified.len();
        *segment = simplified;
    }
    Some(removed)
}

fn simplify_segment(points: &[TrackPoint], tolerance_m: f64) -> Vec<TrackPoint> {
    if points.len() <= 2 {
        return points.to_vec();
    }

    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut pending = vec![(0, points.len() - 1)];

    while let Some((start, end)) = pending.pop() {
        let start_position = LonLat::new(points[start].lon, points[start].lat);
        let end_position = LonLat::new(points[end].lon, points[end].lat);
        let farthest = (start + 1..end)
            .map(|index| {
                let point = LonLat::new(points[index].lon, points[index].lat);
                (
                    index,
                    distance_to_segment_m(point, start_position, end_position),
                )
            })
            .max_by(|(_, left), (_, right)| left.total_cmp(right));

        if let Some((index, _)) = farthest.filter(|(_, distance)| *distance > tolerance_m) {
            keep[index] = true;
            pending.push((start, index));
            pending.push((index, end));
        }
    }

    points
        .iter()
        .zip(keep)
        .filter(|(_, keep)| *keep)
        .map(|(point, _)| point.clone())
        .collect()
}

fn distance_to_segment_m(point: LonLat, start: LonLat, end: LonLat) -> f64 {
    let segment_length = distance_m(start, end);
    let distance_from_start = distance_m(start, point);
    if segment_length <= f64::EPSILON || distance_from_start <= f64::EPSILON {
        return distance_from_start;
    }

    let segment_bearing = bearing_deg(start, end).to_radians();
    let point_bearing = bearing_deg(start, point).to_radians();
    let bearing_delta = point_bearing - segment_bearing;
    let along_track = distance_from_start * bearing_delta.cos();
    if along_track <= 0.0 {
        return distance_from_start;
    }
    if along_track >= segment_length {
        return distance_m(point, end);
    }
    (distance_from_start * bearing_delta.sin()).abs()
}
