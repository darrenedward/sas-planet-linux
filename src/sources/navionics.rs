use anyhow::{anyhow, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Depth units of the Navionics `LAYERS` config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepthUnits {
    Meters,
    Feet,
    Fathoms,
}

impl DepthUnits {
    fn code(self) -> u8 {
        match self {
            DepthUnits::Meters => 1,
            DepthUnits::Feet => 2,
            DepthUnits::Fathoms => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DepthUnits::Meters => "metres",
            DepthUnits::Feet => "feet",
            DepthUnits::Fathoms => "fathoms",
        }
    }
}

/// Everything that goes into the Navionics tile query string.
#[derive(Debug, Clone, Copy)]
pub struct NavionicsOptions {
    pub units: DepthUnits,
    /// Shallowest depth drawn in blue, in `units`.
    pub safety_depth: f32,
    /// SonarChart (user-generated bathymetry) instead of the official chart.
    pub sonar: bool,
    /// Transparent background, for painting over a satellite layer.
    pub transparent: bool,
    /// Community icons (lights, reports) drawn on the chart.
    pub ugc: bool,
}

impl Default for NavionicsOptions {
    fn default() -> Self {
        Self {
            units: DepthUnits::Meters,
            safety_depth: 10.0,
            sonar: false,
            transparent: false,
            ugc: false,
        }
    }
}

impl NavionicsOptions {
    /// `LAYERS=config_<units>_<safety>_<sonar>` as the webapp expects it.
    pub fn layers_param(&self) -> String {
        let sonar = u8::from(self.sonar);
        format!("config_{}_{:.2}_{}", self.units.code(), self.safety_depth, sonar)
    }

    pub fn query(&self) -> String {
        format!(
            "LAYERS={}&TRANSPARENT={}&UGC={}",
            self.layers_param(),
            flag(self.transparent),
            flag(self.ugc)
        )
    }
}

fn flag(on: bool) -> &'static str {
    if on { "TRUE" } else { "FALSE" }
}
}

pub const TILE_BASE: &str = "https://backend.navionics.com/tile/";
const KEY_URL: &str =
    "https://backend.navionics.com/tile/get_key/NAVIONICS_WEBAPP_P01/webapp.navionics.com";
/// Refresh the key once it is older than half of its 24 h validity.
const MAX_AGE: Duration = Duration::from_secs(12 * 60 * 60);

/// Fetches and caches the `navtoken` the tile endpoint demands.
pub struct TokenManager {
    path: PathBuf,
    client: reqwest::blocking::Client,
    token: Option<(String, Instant)>,
}

impl TokenManager {
    pub fn new(cache_dir: &Path) -> Result<Self> {
        fs::create_dir_all(cache_dir)?;
        Ok(Self {
            path: cache_dir.join("navionics.token"),
            client: reqwest::blocking::Client::builder()
                .user_agent(crate::sources::user_agent())
                .timeout(Duration::from_secs(20))
                .build()?,
            token: None,
        })
    }

    pub fn get(&mut self) -> Result<String> {
        if let Some((value, at)) = &self.token {
            if at.elapsed() < MAX_AGE {
                return Ok(value.clone());
            }
        }
        if let Ok(saved) = fs::read_to_string(&self.path) {
            let mut parts = saved.splitn(2, '\n');
            if let (Some(value), Some(stamp)) = (parts.next(), parts.next()) {
                if let Ok(secs) = stamp.trim().parse::<u64>() {
                    let age = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .saturating_sub(Duration::from_secs(secs));
                    if !value.is_empty() && age < MAX_AGE {
                        let value = value.trim().to_owned();
                        self.token = Some((value.clone(), Instant::now() - age));
                        return Ok(value);
                    }
                }
            }
        }
        let value = self.fetch()?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let _ = fs::write(&self.path, format!("{value}\n{now}\n"));
        self.token = Some((value.clone(), Instant::now()));
        Ok(value)
    }

    fn fetch(&self) -> Result<String> {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let url = format!("{KEY_URL}?_={stamp}123");
        let resp = self
            .client
            .get(&url)
            .header("Origin", "https://webapp.navionics.com")
            .header("Referer", "https://webapp.navionics.com/")
            .send()
            .context("requesting Navionics key")?;
        let status = resp.status();
        let body = resp.text().unwrap_or_default().trim().to_owned();
        if !status.is_success() {
            return Err(anyhow!("Navionics key endpoint returned {status}: {body}"));
        }
        if body.is_empty() {
            return Err(anyhow!("Navionics key endpoint returned an empty key"));
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_string_matches_webapp_format() {
        let o = NavionicsOptions::default();
        assert_eq!(o.query(), "LAYERS=config_1_10.00_0&TRANSPARENT=FALSE&UGC=FALSE");
        let s = NavionicsOptions { sonar: true, transparent: true, units: DepthUnits::Feet, safety_depth: 3.0, ..o };
        assert_eq!(s.query(), "LAYERS=config_2_3.00_1&TRANSPARENT=TRUE&UGC=FALSE");
    }
}
