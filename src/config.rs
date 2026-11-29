use crate::sources::navionics::{DepthUnits, NavionicsOptions};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub navionics: NavionicsConfig,
    pub gps: GpsConfig,
    pub ui: UiConfig,
    pub packs: Vec<PackConfig>,
    pub favorites: Vec<Favorite>,
    pub placemarks: Vec<Placemark>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// Per-source MBTiles caches are written here.
    pub cache_dir: String,
    /// lon, lat of the first view.
    pub center: (f64, f64),
    pub zoom: f32,
    pub base_source: String,
    pub workers: usize,
    /// Optional folder of SAS.Planet `.zmp` map sources to load as templates.
    pub maps_dir: Option<String>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            cache_dir: "~/.cache/sas-planet".into(),
            center: (176.22, -40.913),
            zoom: 11.0,
            base_source: "navionics".into(),
            workers: 3,
            maps_dir: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NavionicsConfig {
    /// metres | feet | fathoms
    pub units: String,
    /// Depth at which shading turns blue, in `units`.
    pub safety_depth: f32,
    pub ugc: bool,
}

impl Default for NavionicsConfig {
    fn default() -> Self {
        Self { units: "metres".into(), safety_depth: 10.0, ugc: false }
    }
}

impl NavionicsConfig {
    pub fn options(&self) -> NavionicsOptions {
        let units = match self.units.trim().to_ascii_lowercase().as_str() {
            "feet" | "ft" => DepthUnits::Feet,
            "fathoms" | "ftm" => DepthUnits::Fathoms,
            _ => DepthUnits::Meters,
        };
        NavionicsOptions {
            units,
            safety_depth: self.safety_depth,
            ugc: self.ugc,
            ..NavionicsOptions::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GpsConfig {
    /// Serial port path; absent means the first USB serial device found.
    pub device: Option<String>,
    /// Absent means probe the common NMEA baud rates.
    pub baud: Option<u32>,
    /// Listen for NMEA over UDP on this port instead of serial.
    pub udp_port: Option<u16>,
    pub auto_connect: bool,
    pub log: bool,
}

impl Default for GpsConfig {
    fn default() -> Self {
        Self { device: None, baud: None, udp_port: None, auto_connect: true, log: true }
    }
}

/// Everything the View menu toggles, remembered between runs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub status_bar: bool,
    pub minimap: bool,
    pub scale_legend: bool,
    pub layers_panel: bool,
    pub zoom_to_cursor: bool,
    pub lower_zoom_fallback: bool,
    pub night_mode: bool,
    pub download_mode: String,
    pub show_gps_track: bool,
    pub follow_gps: bool,
    pub centered_gps: bool,
    pub debug_info: bool,
    pub show_placemark_names: bool,
    pub overlays: Vec<String>,
    pub opacity: f32,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            status_bar: true,
            minimap: true,
            scale_legend: true,
            layers_panel: false,
            zoom_to_cursor: true,
            lower_zoom_fallback: true,
            night_mode: false,
            download_mode: "cache_internet".into(),
            show_gps_track: true,
            follow_gps: false,
            centered_gps: false,
            debug_info: false,
            show_placemark_names: true,
            overlays: vec!["openseamap".into()],
            opacity: 0.8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackConfig {
    pub path: PathBuf,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Favorite {
    pub name: String,
    pub center: (f64, f64),
    pub zoom: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Placemark {
    pub name: String,
    pub lon: f64,
    pub lat: f64,
}

/// Command-line overrides applied on top of the config file.
#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub base: Option<String>,
    pub zoom: Option<f32>,
    pub center: Option<(f64, f64)>,
    pub simulate_gps: bool,
}

impl Overrides {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut out = Self::default();
        let mut args = args.into_iter().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--base" => out.base = Some(args.next().context("--base needs a source id")?),
                "--zoom" => out.zoom = Some(args.next().context("--zoom needs a number")?.parse()?),
                "--center" => {
                    let v = args.next().context("--center needs lon,lat")?;
                    let mut it = v.split(',').map(|p| p.trim().parse::<f64>());
                    let (Some(Ok(lon)), Some(Ok(lat)), None) = (it.next(), it.next(), it.next()) else {
                        anyhow::bail!("--center expects lon,lat");
                    };
                    out.center = Some((lon, lat));
                }
                "--gps-sim" => out.simulate_gps = true,
                other => anyhow::bail!("unknown argument {other:?}"),
            }
        }
        Ok(out)
    }

    /// Which base map to show: the override if given, else the saved choice.
    pub fn base<'a>(&'a self, cfg: &'a Config) -> &'a str {
        self.base.as_deref().unwrap_or(&cfg.general.base_source)
    }

    pub fn center(&self, cfg: &Config) -> (f64, f64) {
        self.center.unwrap_or(cfg.general.center)
    }

    pub fn zoom(&self, cfg: &Config) -> f32 {
        self.zoom.unwrap_or(cfg.general.zoom)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: General::default(),
            navionics: NavionicsConfig::default(),
            gps: GpsConfig::default(),
            ui: UiConfig::default(),
            packs: discover_packs(),
            favorites: Vec::new(),
            placemarks: Vec::new(),
        }
    }
}

impl Config {
    pub fn path() -> Result<PathBuf> {
        let dir = dirs::config_dir().context("no config directory on this system")?;
        Ok(dir.join("sas-planet").join("config.toml"))
    }

    pub fn load_or_create() -> Result<Self> {
        let path = Self::path()?;
        if path.exists() {
            let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
            let cfg: Config = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
            return Ok(cfg);
        }
        let cfg = Config::default();
        cfg.save()?;
        log::info!("wrote default config to {}", path.display());
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self)?;
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        Ok(())
    }

    pub fn cache_dir(&self) -> PathBuf {
        expand_tilde(&self.general.cache_dir)
    }

    pub fn maps_dir(&self) -> Option<PathBuf> {
        self.general.maps_dir.as_deref().map(expand_tilde)
    }

    /// Where GPS logs go.
    pub fn gps_log_dir(&self) -> PathBuf {
        expand_tilde(&self.general.cache_dir).parent().map(|p| p.join("sas-planet-logs")).unwrap_or_else(|| self.cache_dir())
    }
}

pub fn expand_tilde(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(rest),
        None => PathBuf::from(path),
    }
}

/// MBTiles already on disk under `~/Charts`, matched to a source by name.
fn discover_packs() -> Vec<PackConfig> {
    let Some(home) = dirs::home_dir() else { return Vec::new() };
    let dirs_to_scan = [home.join("Charts")];
    let mut out = Vec::new();
    for dir in dirs_to_scan {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if !is_mbtiles(&path) {
                continue;
            }
            let Some(source) = source_for_name(&path.to_string_lossy()) else { continue };
            out.push(PackConfig { path, source: source.to_owned() });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn is_mbtiles(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("mbtiles")).unwrap_or(false)
}

fn source_for_name(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.contains("sonarchart") {
        Some("navionics_sonar")
    } else if lower.contains("navionics") {
        Some("navionics")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_map_by_name() {
        assert_eq!(source_for_name("/x/Napier.Navionics Marine Charts.Z10-Z24.mbtiles"), Some("navionics"));
        assert_eq!(source_for_name("/x/Cook Strait.Navionics SonarChart.Z12-Z22.mbtiles"), Some("navionics_sonar"));
        assert_eq!(source_for_name("/x/other.mbtiles"), None);
    }

    #[test]
    fn navionics_units_parse() {
        let c = NavionicsConfig { units: "Feet".into(), safety_depth: 3.0, ugc: true };
        let o = c.options();
        assert_eq!(o.units, DepthUnits::Feet);
        assert_eq!(o.safety_depth, 3.0);
        assert!(o.ugc);
    }

    #[test]
    fn cli_overrides_parse() {
        let o = Overrides::parse(["sas-planet", "--base", "esri_imagery", "--zoom", "13", "--center", "176.2,-40.9", "--gps-sim"].map(String::from)).unwrap();
        assert_eq!(o.base.as_deref(), Some("esri_imagery"));
        assert_eq!(o.zoom, Some(13.0));
        assert_eq!(o.center, Some((176.2, -40.9)));
        assert!(o.simulate_gps);
        assert!(Overrides::parse(["x", "--zoom"].map(String::from)).is_err());
    }

    #[test]
    fn config_round_trips_through_toml() {
        let cfg = Config::default();
        let text = toml::to_string_pretty(&cfg).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.ui.download_mode, "cache_internet");
        assert_eq!(back.ui.overlays, vec!["openseamap".to_string()]);
        assert!(back.gps.auto_connect);
    }
}
