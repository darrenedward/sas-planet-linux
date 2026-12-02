use serde::{Deserialize, Serialize};

pub mod gpx;
mod layer;
pub use layer::GpxLayer;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waypoint {
    pub name: String,
    pub description: String,
    pub lon: f64,
    pub lat: f64,
    pub time: Option<String>,
    pub symbol: String,
    pub category: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Route {
    pub name: String,
    pub description: String,
    pub waypoints: Vec<Waypoint>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrackPoint {
    pub name: String,
    pub description: String,
    pub lon: f64,
    pub lat: f64,
    pub elevation_m: Option<f64>,
    pub time: Option<String>,
    pub speed_kn: Option<f64>,
    pub course_deg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub name: String,
    pub description: String,
    /// GPX track segments remain separate to preserve gaps in recorded data.
    pub segments: Vec<Vec<TrackPoint>>,
    pub visible: bool,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            segments: Vec::new(),
            visible: true,
        }
    }
}
