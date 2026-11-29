use crate::geo::LonLat;
use std::collections::VecDeque;
use std::time::Instant;

/// Latest navigation data from the receiver.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fix {
    pub lon: f64,
    pub lat: f64,
    pub altitude_m: Option<f32>,
    pub sog_kn: Option<f32>,
    pub cog_deg: Option<f32>,
    pub satellites: Option<u32>,
    pub hdop: Option<f32>,
    /// UTC `HH:MM:SS` from the receiver.
    pub time: Option<String>,
    /// `DDMMYY` from the receiver.
    pub date: Option<String>,
    pub fix_type: String,
    pub valid: bool,
    // G4: extra NMEA data the `nmea` crate exposes (B5).
    pub vdop: Option<f32>,
    pub pdop: Option<f32>,
    pub geoid_separation_m: Option<f32>,
}

impl Fix {
    pub fn position(&self) -> LonLat {
        LonLat::new(self.lon, self.lat)
    }
}

/// Where the data is coming from, as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Disconnected,
    Connecting(String),
    Connected { device: String, baud: u32 },
    Udp(u16),
    Simulating,
    Error(String),
}

impl Status {
    pub fn label(&self) -> String {
        match self {
            Status::Disconnected => "Disconnected".into(),
            Status::Connecting(d) => format!("Connecting to {d}…"),
            Status::Connected { device, baud } => format!("{device} @ {baud}"),
            Status::Udp(p) => format!("UDP :{p}"),
            Status::Simulating => "Simulator".into(),
            Status::Error(e) => format!("Error: {e}"),
        }
    }

    pub fn is_live(&self) -> bool {
        matches!(self, Status::Connected { .. } | Status::Udp(_) | Status::Simulating)
    }
}

/// Shared state the UI reads every frame.
#[derive(Debug)]
pub struct GpsState {
    pub status: Status,
    pub fix: Option<Fix>,
    pub trail: VecDeque<LonLat>,
    pub sentences: u64,
    pub valid_sentences: u64,
    pub last_sentence: Option<Instant>,
    pub last_valid: Option<Instant>,
    pub last_error: Option<String>,
}

pub const TRAIL_LIMIT: usize = 20_000;

impl Default for GpsState {
    fn default() -> Self {
        Self {
            status: Status::Disconnected,
            fix: None,
            trail: VecDeque::new(),
            sentences: 0,
            valid_sentences: 0,
            last_sentence: None,
            last_valid: None,
            last_error: None,
        }
    }
}

impl GpsState {
    pub fn push_trail(&mut self, p: LonLat) {
        if self.trail.back().is_some_and(|last| (last.lon - p.lon).abs() < 1e-7 && (last.lat - p.lat).abs() < 1e-7) {
            return;
        }
        self.trail.push_back(p);
        while self.trail.len() > TRAIL_LIMIT {
            self.trail.pop_front();
        }
    }

    pub fn clear_trail(&mut self) {
        self.trail.clear();
    }
}

/// Human range such as `12.40 km` or `850 m`.
pub fn format_distance(metres: f64) -> String {
    if metres >= 1000.0 {
        format!("{:.2} km", metres / 1000.0)
    } else {
        format!("{metres:.0} m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trail_skips_duplicates_and_is_bounded() {
        let mut s = GpsState::default();
        s.push_trail(LonLat::new(1.0, 2.0));
        s.push_trail(LonLat::new(1.0, 2.0));
        s.push_trail(LonLat::new(1.0001, 2.0));
        assert_eq!(s.trail.len(), 2);
    }

    #[test]
    fn distances_format() {
        assert_eq!(format_distance(12_400.0), "12.40 km");
        assert_eq!(format_distance(850.0), "850 m");
    }
}
