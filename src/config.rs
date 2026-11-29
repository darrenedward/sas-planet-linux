use crate::sources::navionics::{DepthUnits, NavionicsOptions};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub navionics: NavionicsConfig,
    pub packs: Vec<PackConfig>,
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
}

impl Default for General {
    fn default() -> Self {
        Self {
            cache_dir: "~/.cache/sas-planet".into(),
            center: (176.22, -40.913),
            zoom: 11.0,
            base_source: "navionics".into(),
            workers: 3,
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
pub struct PackConfig {
    pub path: PathBuf,
    pub source: String,
}

impl Default for Config {
    fn default() -> Self {
        Self { general: General::default(), navionics: NavionicsConfig::default(), packs: discover_packs() }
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
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(&cfg)?;
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        log::info!("wrote default config to {}", path.display());
        Ok(cfg)
    }

    pub fn cache_dir(&self) -> PathBuf {
        expand_tilde(&self.general.cache_dir)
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
}
