use super::App;
use crate::geo::LonLat;
use crate::map::measurement::distance_m;
use crate::navigation_objects::{Route, Track, TrackPoint, Waypoint};

mod geometry;
pub use geometry::{simplify_track, split_track_at_point};

const GPS_STALE_AFTER: std::time::Duration = std::time::Duration::from_secs(5);
const MAX_RECORDED_TRACK_POINTS: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackStats {
    pub point_count: usize,
    pub distance_m: f64,
    pub duration_s: Option<i64>,
    pub average_speed_kn: Option<f64>,
}

impl App {
    pub fn start_track_recording(&mut self) -> bool {
        if self.recording_track.is_some() {
            self.notice("Track recording is already active");
            return false;
        }
        if self.fresh_gps_position().is_none() {
            self.notice("Track recording needs a fresh valid GPS fix");
            return false;
        }
        let name = if self.forms.track_name.trim().is_empty() {
            format!("Track {}", self.cfg.tracks.len() + 1)
        } else {
            self.forms.track_name.trim().to_owned()
        };
        let track = Track {
            name: name.clone(),
            visible: true,
            ..Track::default()
        };
        self.cfg.tracks.push(track);
        self.recording_track = Some(self.cfg.tracks.len() - 1);
        self.last_recorded_position = None;
        self.recording_gap_pending = false;
        self.recording_trimmed = false;
        self.forms.track_name.clear();
        self.persist();
        self.notice(format!("Recording Track \"{name}\""));
        true
    }

    pub fn stop_track_recording(&mut self) {
        let Some(index) = self.recording_track.take() else {
            return;
        };
        self.last_recorded_position = None;
        self.recording_gap_pending = false;
        self.recording_trimmed = false;
        let is_empty = self
            .cfg
            .tracks
            .get(index)
            .is_none_or(|track| track.segments.iter().all(Vec::is_empty));
        if is_empty {
            if index < self.cfg.tracks.len() {
                let track = self.cfg.tracks.remove(index);
                self.notice(format!("Discarded empty Track \"{}\"", track.name));
            }
        } else if let Some(track) = self.cfg.tracks.get(index) {
            self.notice(format!("Saved Track \"{}\"", track.name));
        }
        self.persist();
    }

    pub fn capture_recording_fix(&mut self) {
        let Some(track_index) = self.recording_track else {
            return;
        };
        let Some(snapshot) = self.gps_snapshot() else {
            self.mark_recording_gap();
            return;
        };
        if !snapshot.status.is_live()
            || snapshot.is_stale(GPS_STALE_AFTER)
            || snapshot.fix.as_ref().is_none_or(|fix| !fix.valid)
        {
            self.mark_recording_gap();
            return;
        }
        let Some(position_time) = snapshot.last_position else {
            return;
        };
        if self.last_recorded_position == Some(position_time) {
            return;
        }
        let Some(fix) = snapshot.fix else {
            self.mark_recording_gap();
            return;
        };
        let position = fix.position();
        if !valid_position(position) {
            self.mark_recording_gap();
            return;
        }
        let point = TrackPoint {
            lon: position.lon,
            lat: position.lat,
            elevation_m: fix.altitude_m.map(f64::from),
            time: gpx_timestamp(fix.date.as_deref(), fix.time.as_deref()),
            speed_kn: fix.sog_kn.map(f64::from),
            course_deg: fix.cog_deg.map(f64::from),
            ..TrackPoint::default()
        };
        let Some(track) = self.cfg.tracks.get_mut(track_index) else {
            self.recording_track = None;
            self.mark_recording_gap();
            return;
        };
        self.recording_trimmed |= append_track_point(track, point, self.recording_gap_pending);
        self.last_recorded_position = Some(position_time);
        self.recording_gap_pending = false;
    }

    fn mark_recording_gap(&mut self) {
        if self.last_recorded_position.is_some() {
            self.recording_gap_pending = true;
        }
    }

    pub fn delete_track(&mut self, index: usize) {
        if index >= self.cfg.tracks.len() {
            return;
        }
        match self.forms.track_tools_index {
            Some(tools_index) if tools_index == index => self.forms.track_tools_index = None,
            Some(tools_index) if tools_index > index => {
                self.forms.track_tools_index = Some(tools_index - 1);
            }
            _ => {}
        }
        if self.recording_track == Some(index) {
            self.recording_track = None;
            self.last_recorded_position = None;
            self.recording_gap_pending = false;
            self.recording_trimmed = false;
        } else if let Some(recording) = &mut self.recording_track {
            if *recording > index {
                *recording -= 1;
            }
        }
        let track = self.cfg.tracks.remove(index);
        self.notice(format!("Track \"{}\" deleted", track.name));
        self.persist();
    }

    pub fn split_track_after(&mut self, index: usize, after_point_count: usize) -> bool {
        if !track_geometry_edit_allowed(index, self.recording_track) {
            self.notice("Stop recording before editing this Track");
            return false;
        }
        let Some(track) = self.cfg.tracks.get(index) else {
            return false;
        };
        let Some((first, second)) = split_track_at_point(track, after_point_count) else {
            self.notice("Choose a split point that leaves points in both Tracks");
            return false;
        };

        self.cfg.tracks[index] = first;
        self.cfg.tracks.insert(index + 1, second);
        if let Some(tools_index) = &mut self.forms.track_tools_index {
            if *tools_index > index {
                *tools_index += 1;
            }
        }
        if let Some(recording_index) = &mut self.recording_track {
            if *recording_index > index {
                *recording_index += 1;
            }
        }
        self.notice(format!(
            "Split Track \"{}\" after point {}",
            self.cfg.tracks[index].name, after_point_count
        ));
        self.persist();
        true
    }

    pub fn simplify_track_geometry(&mut self, index: usize, tolerance_m: f64) -> Option<usize> {
        if !track_geometry_edit_allowed(index, self.recording_track) {
            self.notice("Stop recording before editing this Track");
            return None;
        }
        let track = self.cfg.tracks.get_mut(index)?;
        let removed = simplify_track(track, tolerance_m)?;
        let name = track.name.clone();
        if removed == 0 {
            self.notice(format!("Track \"{name}\" needs no simplification"));
        } else {
            self.notice(format!(
                "Simplified Track \"{name}\"; removed {removed} points"
            ));
            self.persist();
        }
        Some(removed)
    }

    pub fn convert_track_to_route(&mut self, index: usize) -> bool {
        let Some(track) = self.cfg.tracks.get(index) else {
            return false;
        };
        let track = track.clone();
        let Some(route) = route_from_track(&track) else {
            self.notice("A Track needs at least two points to convert to a Route");
            return false;
        };
        self.cfg.routes.push(route);
        self.win.routes = true;
        self.notice(format!("Converted Track \"{}\" to a new Route", track.name));
        true
    }
}

fn track_geometry_edit_allowed(index: usize, recording_track: Option<usize>) -> bool {
    recording_track != Some(index)
}

pub fn track_stats(track: &Track) -> TrackStats {
    let mut point_count = 0;
    let mut total_distance_m = 0.0;
    let mut first_time = None;
    let mut last_time = None;

    for segment in &track.segments {
        point_count += segment.len();
        total_distance_m += segment
            .windows(2)
            .map(|pair| {
                distance_m(
                    LonLat::new(pair[0].lon, pair[0].lat),
                    LonLat::new(pair[1].lon, pair[1].lat),
                )
            })
            .sum::<f64>();
        for point in segment {
            if let Some(time) = point.time.as_deref().and_then(parse_iso8601_seconds) {
                first_time.get_or_insert(time);
                last_time = Some(time);
            }
        }
    }

    let duration_s = first_time
        .zip(last_time)
        .map(|(first, last)| last - first)
        .filter(|duration| *duration > 0);
    let average_speed_kn =
        duration_s.map(|duration| total_distance_m / duration as f64 / 0.514_444);
    TrackStats {
        point_count,
        distance_m: total_distance_m,
        duration_s,
        average_speed_kn,
    }
}

fn append_track_point(track: &mut Track, point: TrackPoint, gap_pending: bool) -> bool {
    if track.segments.is_empty()
        || (gap_pending
            && track
                .segments
                .last()
                .is_some_and(|segment| !segment.is_empty()))
    {
        track.segments.push(Vec::new());
    }
    track.segments.last_mut().unwrap().push(point);
    trim_track_to_limit(track)
}

fn trim_track_to_limit(track: &mut Track) -> bool {
    let point_count: usize = track.segments.iter().map(Vec::len).sum();
    let mut excess = point_count.saturating_sub(MAX_RECORDED_TRACK_POINTS);
    if excess == 0 {
        return false;
    }
    while excess > 0 {
        if track.segments.first().is_some_and(Vec::is_empty) {
            track.segments.remove(0);
            continue;
        }
        let Some(first_segment) = track.segments.first_mut() else {
            break;
        };
        first_segment.remove(0);
        excess -= 1;
        if first_segment.is_empty() {
            track.segments.remove(0);
        }
    }
    true
}

fn route_from_track(track: &Track) -> Option<Route> {
    let points: Vec<&TrackPoint> = track.segments.iter().flatten().collect();
    if points.len() < 2 {
        return None;
    }
    let waypoints = points
        .iter()
        .enumerate()
        .map(|(point_index, point)| Waypoint {
            name: if point.name.is_empty() {
                format!("Waypoint {}", point_index + 1)
            } else {
                point.name.clone()
            },
            description: point.description.clone(),
            lon: point.lon,
            lat: point.lat,
            time: point.time.clone(),
            ..Waypoint::default()
        })
        .collect();
    Some(Route {
        name: format!("{} (Route)", track.name),
        description: format!("Converted from Track \"{}\"", track.name),
        waypoints,
    })
}

fn valid_position(position: LonLat) -> bool {
    position.lon.is_finite()
        && position.lat.is_finite()
        && (-180.0..=180.0).contains(&position.lon)
        && (-90.0..=90.0).contains(&position.lat)
}

fn gpx_timestamp(date: Option<&str>, time: Option<&str>) -> Option<String> {
    let date = date?;
    let time = time?;
    let bytes = date.as_bytes();
    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let day = date[0..2].parse::<u32>().ok()?;
    let month = date[2..4].parse::<u32>().ok()?;
    let short_year = date[4..6].parse::<i32>().ok()?;
    let year = if short_year < 80 {
        2000 + short_year
    } else {
        1900 + short_year
    };
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    let mut clock = time.split(':');
    let hour = clock.next()?.parse::<u32>().ok()?;
    let minute = clock.next()?.parse::<u32>().ok()?;
    let second = clock.next()?.parse::<u32>().ok()?;
    if clock.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn parse_iso8601_seconds(value: &str) -> Option<i64> {
    let (date, clock) = value.split_once('T')?;
    let year = date.get(0..4)?.parse::<i32>().ok()?;
    let month = date.get(5..7)?.parse::<u32>().ok()?;
    let day = date.get(8..10)?.parse::<u32>().ok()?;
    if date.as_bytes().get(4) != Some(&b'-')
        || date.as_bytes().get(7) != Some(&b'-')
        || !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
    {
        return None;
    }
    let time_end = clock.find(['Z', '+', '-']).unwrap_or(clock.len());
    let time = &clock[..time_end];
    let offset = &clock[time_end..];
    let mut parts = time.split(':');
    let hour = parts.next()?.parse::<i64>().ok()?;
    let minute = parts.next()?.parse::<i64>().ok()?;
    let second = parts.next()?.split('.').next()?.parse::<i64>().ok()?;
    if parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let offset_seconds = match offset {
        "" | "Z" => 0,
        sign_and_offset if sign_and_offset.len() == 6 => {
            let sign = if sign_and_offset.starts_with('+') {
                1
            } else if sign_and_offset.starts_with('-') {
                -1
            } else {
                return None;
            };
            let offset_hours = sign_and_offset.get(1..3)?.parse::<i64>().ok()?;
            let offset_minutes = sign_and_offset.get(4..6)?.parse::<i64>().ok()?;
            if sign_and_offset.as_bytes().get(3) != Some(&b':')
                || offset_hours > 23
                || offset_minutes > 59
            {
                return None;
            }
            sign * (offset_hours * 3600 + offset_minutes * 60)
        }
        _ => return None,
    };
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - offset_seconds)
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let year = year - i32::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let adjusted_month = month as i32 + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * adjusted_month + 2) / 5 + day as i32 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    (era * 146_097 + day_of_era - 719_468) as i64
}

#[cfg(test)]
mod tests;
