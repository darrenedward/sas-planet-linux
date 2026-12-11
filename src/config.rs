use crate::sources::navionics::{DepthUnits, NavionicsOptions};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub navionics: NavionicsConfig,
    pub navigation: NavigationConfig,
    pub gps: GpsConfig,
    pub ui: UiConfig,
    pub packs: Vec<PackConfig>,
    /// Official-chart catalogues (per country/provider) the built-in
    /// downloader can fetch KAP charts from.
    pub chart_catalogs: Vec<CatalogConfig>,
    /// Legacy named viewport presets, retained only to read existing configs.
    pub favorites: Vec<Favorite>,
    #[serde(alias = "placemarks")]
    pub marks: Vec<Mark>,
    pub routes: Vec<crate::navigation_objects::Route>,
    pub tracks: Vec<crate::navigation_objects::Track>,
    pub gpx_layers: Vec<crate::navigation_objects::GpxLayer>,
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
    /// False until the first-run wizard has been completed (map choice
    /// + disclaimer acknowledged). No provider tiles are shown before.
    pub first_run_done: bool,
    pub workers: usize,
    /// Optional folder of SAS.Planet `.zmp` map sources to load as templates.
    pub maps_dir: Option<String>,
    /// Where Selection Manager exports MBTiles charts for OpenCPN.
    pub export_dir: String,
    /// User-chosen charts library folder (parent of `BSB_ROOT/` downloads).
    /// `None` until the user picks one in the chart downloader, which
    /// keeps the downloader locked until a folder is explicitly selected.
    pub library_dir: Option<String>,
    /// Optional user-provided GeoJSON file with offline searchable places.
    pub poi_geojson_path: Option<String>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            cache_dir: "~/.cache/sas-planet".into(),
            center: (176.22, -40.913),
            zoom: 11.0,
            base_source: "esri_imagery".into(),
            first_run_done: false,
            workers: 3,
            maps_dir: None,
            export_dir: "~/Charts".into(),
            library_dir: None,
            poi_geojson_path: None,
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
        Self { units: "metres".into(), safety_depth: 2.0, ugc: true }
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
pub struct NavigationConfig {
    /// Default radius for a new anchor watch, in metres.
    pub anchor_radius_m: f64,
}

impl Default for NavigationConfig {
    fn default() -> Self {
        Self { anchor_radius_m: 50.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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
    pub window_borders: bool,
    pub download_mode: String,
    pub show_gps_track: bool,
    pub follow_gps: bool,
    pub centered_gps: bool,
    pub show_compass: bool,
    pub debug_info: bool,
    #[serde(alias = "show_placemark_names")]
    pub show_mark_names: bool,
    pub overlays: Vec<String>,
    pub opacity: f32,
    pub lat_lon_grid: String,
    pub tile_boundaries: bool,
    /// Visibility of the Pascal-style dockable toolbar groups.
    pub toolbar_main: bool,
    pub toolbar_zoom: bool,
    pub toolbar_sources: bool,
    /// Legacy setting retained so older config files continue to load.
    pub toolbar_favorites: bool,
    #[serde(alias = "toolbar_placemarks")]
    pub toolbar_marks: bool,
    pub toolbar_navigation: bool,
    pub toolbar_gps: bool,
    pub toolbar_sensors: bool,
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
            window_borders: true,
            download_mode: "cache_internet".into(),
            show_gps_track: true,
            follow_gps: false,
            centered_gps: false,
            show_compass: false,
            debug_info: false,
            show_mark_names: true,
            overlays: vec!["openseamap".into()],
            opacity: 0.8,
            lat_lon_grid: "none".into(),
            tile_boundaries: false,
            toolbar_main: true,
            toolbar_zoom: true,
            toolbar_sources: true,
            toolbar_favorites: true,
            toolbar_marks: true,
            toolbar_navigation: true,
            toolbar_gps: true,
            toolbar_sensors: false,
        }
    }
}

/// A remote official-chart catalogue the user added to the downloader.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogConfig {
    pub name: String,
    pub url: String,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub name: String,
    pub lon: f64,
    pub lat: f64,
    pub description: String,
    pub category: String,
    pub symbol: String,
    pub time: Option<String>,
}

impl Default for Mark {
    fn default() -> Self {
        Self {
            name: String::new(),
            lon: 0.0,
            lat: 0.0,
            description: String::new(),
            category: "Other".into(),
            symbol: "pin".into(),
            time: None,
        }
    }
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

    /// The user-selected charts library folder, if one has been chosen.
    pub fn library_dir(&self) -> Option<PathBuf> {
        self.general.library_dir.as_deref().map(expand_tilde)
    }

    /// `BSB_ROOT/` inside the library folder: official KAP downloads land
    /// here in the same layout OpenCPN's chart downloader uses.
    pub fn bsb_root(&self) -> Option<PathBuf> {
        self.library_dir().map(|d| d.join("BSB_ROOT"))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_dir_expands() {
        let cfg = Config::default();
        assert_eq!(expand_tilde(&cfg.general.export_dir), dirs::home_dir().unwrap().join("Charts"));
        assert!(cfg.packs.is_empty());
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
        let mut cfg = Config::default();
        cfg.general.poi_geojson_path = Some("~/Places/harbour.geojson".into());
        cfg.gpx_layers.push(crate::navigation_objects::GpxLayer {
            name: "Harbour approaches".into(),
            marks: vec![Mark {
                name: "Safe water".into(),
                lon: 176.2,
                lat: -40.9,
                ..Mark::default()
            }],
            visible: false,
            ..crate::navigation_objects::GpxLayer::default()
        });
        let text = toml::to_string_pretty(&cfg).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.ui.download_mode, "cache_internet");
        assert_eq!(back.ui.overlays, vec!["openseamap".to_string()]);
        assert!(back.ui.toolbar_gps);
        assert_eq!(back.ui.lat_lon_grid, "none");
        assert!(!back.ui.tile_boundaries);
        assert!(back.gps.auto_connect);
        assert_eq!(back.navigation.anchor_radius_m, 50.0);
        assert!(back.routes.is_empty());
        assert!(back.tracks.is_empty());
        assert_eq!(back.gpx_layers, cfg.gpx_layers);
        assert_eq!(
            back.general.poi_geojson_path.as_deref(),
            Some("~/Places/harbour.geojson")
        );
    }

    #[test]
    fn legacy_placemarks_load_as_marks_with_new_fields_defaulted() {
        let cfg: Config = toml::from_str(
            r#"
                [[placemarks]]
                name = "Reef"
                lon = 176.0
                lat = -40.0

                [ui]
                show_placemark_names = false
                toolbar_placemarks = false
            "#,
        )
        .unwrap();

        assert_eq!(cfg.marks.len(), 1);
        assert_eq!(cfg.marks[0].name, "Reef");
        assert_eq!(cfg.marks[0].description, "");
        assert_eq!(cfg.marks[0].category, "Other");
        assert_eq!(cfg.marks[0].symbol, "pin");
        assert_eq!(cfg.marks[0].time, None);
        assert!(!cfg.ui.show_mark_names);
        assert!(!cfg.ui.toolbar_marks);

        let saved = toml::to_string(&cfg).unwrap();
        assert!(saved.contains("[[marks]]"));
        assert!(!saved.contains("[[placemarks]]"));
        assert!(saved.contains("show_mark_names = false"));
    }

    #[test]
    fn older_track_config_defaults_visibility_and_new_collections() {
        let cfg: Config = toml::from_str(
            r#"
                [[tracks]]
                name = "Old passage"
                description = "Imported before visibility was added"
                "#,
        )
        .unwrap();

        assert_eq!(cfg.tracks.len(), 1);
        assert!(cfg.tracks[0].visible);
        assert!(cfg.tracks[0].segments.is_empty());
        assert!(cfg.routes.is_empty());
        assert!(cfg.gpx_layers.is_empty());
        assert_eq!(cfg.general.poi_geojson_path, None);
    }
}
