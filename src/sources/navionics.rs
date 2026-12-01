use anyhow::{anyhow, Context, Result};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// Depth units of the Navionics `du` parameter.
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
}

/// Everything that goes into the Navionics tile query string, as the 2026
/// SAS.Planet script builds it: `transparent=..&ugc=..&layer=..&du=..&sd=..&sa=..`.
#[derive(Debug, Clone, Copy)]
pub struct NavionicsOptions {
    pub units: DepthUnits,
    /// Shallowest depth drawn in blue (`sd`), in `units`.
    pub safety_depth: f32,
    /// SonarChart (user-generated bathymetry, `layer=1`) instead of the official chart.
    pub sonar: bool,
    /// Transparent background, for painting over a satellite layer.
    pub transparent: bool,
    /// Garmin ActiveCaptain community content (`ugc`).
    pub ugc: bool,
    pub sa: bool,
}

impl Default for NavionicsOptions {
    fn default() -> Self {
        Self {
            units: DepthUnits::Meters,
            safety_depth: 2.0,
            sonar: false,
            transparent: false,
            ugc: true,
            sa: false,
        }
    }
}

fn flag(on: bool) -> &'static str {
    if on {
        "true"
    } else {
        "false"
    }
}

fn format_depth(v: f32) -> String {
    if (v - v.round()).abs() < 1e-3 {
        format!("{}", v.round() as i32)
    } else {
        format!("{v:.1}")
    }
}

impl NavionicsOptions {
    pub fn query(&self) -> String {
        format!(
            "transparent={}&ugc={}&layer={}&du={}&sd={}&sa={}",
            flag(self.transparent),
            flag(self.ugc),
            u8::from(self.sonar),
            self.units.code(),
            format_depth(self.safety_depth),
            flag(self.sa)
        )
    }
}

pub const TILE_BASE: &str = "https://tile{s}.navionics.com/viewer/api/v1/tile/{z}/{x}/{y}";
const TOKEN_URL: &str = "https://maps.garmin.com/marine/api/getNavionicsTokens";
pub const REFERER: &str = "https://maps.garmin.com/";
pub const ORIGIN: &str = "https://maps.garmin.com";
/// Tokens live 10 minutes; refresh once they are older than half of that.
const MAX_AGE: Duration = Duration::from_secs(5 * 60);
const MAX_TOKEN_RETRIES: usize = 3;

/// Credentials the tile endpoint expects for every request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavCreds {
    pub config: String,
    pub bearer: String,
}

/// `ServerNames=1,2,3,4,5`: requests spread over the five tile hosts.
pub fn subdomain(x: u32, y: u32) -> u8 {
    1 + ((x + y) % 5) as u8
}

pub fn tile_url(tile: crate::geo::TileId, options: &NavionicsOptions, creds: &NavCreds) -> String {
    TILE_BASE
        .replace("{s}", &subdomain(tile.x, tile.y).to_string())
        .replace("{z}", &tile.z.to_string())
        .replace("{x}", &tile.x.to_string())
        .replace("{y}", &tile.y.to_string())
        + &format!("?config={}&{}", creds.config, options.query())
}

/// Fetches and caches the token pair from Garmin's marine API, mirroring the
/// nightly's `GetNavToken`.
pub struct TokenManager {
    client: reqwest::blocking::Client,
    creds: Option<(NavCreds, Instant)>,
}

impl Default for TokenManager {
    fn default() -> Self {
        Self {
            client: reqwest::blocking::Client::builder()
                .user_agent(super::user_agent())
                .timeout(Duration::from_secs(20))
                .build()
                .expect("reqwest client"),
            creds: None,
        }
    }
}

impl TokenManager {
    pub fn new(_cache_dir: &Path) -> Result<Self> {
        Ok(Self::default())
    }

    pub fn get(&mut self) -> Result<NavCreds> {
        if let Some((creds, at)) = &self.creds {
            if at.elapsed() < MAX_AGE {
                return Ok(creds.clone());
            }
        }
        let creds = self.fetch()?;
        self.creds = Some((creds.clone(), Instant::now()));
        Ok(creds)
    }

    fn fetch(&self) -> Result<NavCreds> {
        for attempt in 0..MAX_TOKEN_RETRIES {
            let response = self
                .client
                .get(TOKEN_URL)
                .header("Origin", ORIGIN)
                .header("Referer", REFERER)
                .send()
                .context("requesting Navionics tokens")?;
            let status = response.status();
            if (status.as_u16() == 429 || status.as_u16() == 503) && attempt + 1 < MAX_TOKEN_RETRIES
            {
                let delay =
                    parse_retry_after(response.headers()).unwrap_or_else(|| retry_delay(attempt));
                log::warn!(
                    "Navionics token endpoint returned HTTP {status}; retrying after {}s",
                    delay.as_secs()
                );
                thread::sleep(delay);
                continue;
            }
            let body = response
                .error_for_status()
                .context("Navionics token endpoint")?
                .text()
                .context("reading Navionics tokens")?;
            return parse_tokens(&body).ok_or_else(|| {
                anyhow!("no configuration_token/access_token in Navionics response")
            });
        }
        unreachable!("token retry loop always returns")
    }
}

fn retry_delay(attempt_number: usize) -> Duration {
    Duration::from_secs(2_u64.saturating_pow((attempt_number as u32) + 1).min(30))
}

fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

/// Pulls `"configuration_token":"…"` and `"access_token":"…"` out of the JSON
/// without a JSON dependency; the response is a flat object.
fn parse_tokens(body: &str) -> Option<NavCreds> {
    let config = json_field(body, "configuration_token")?;
    let bearer = json_field(body, "access_token")?;
    (!config.is_empty() && !bearer.is_empty()).then_some(NavCreds { config, bearer })
}

fn json_field(body: &str, name: &str) -> Option<String> {
    let needle = format!("\"{name}\"");
    let start = body.find(&needle)? + needle.len();
    let rest = &body[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let end = rest[1..].find('"')? + 1;
    Some(rest[1..end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_string_matches_the_nightly_script() {
        let o = NavionicsOptions::default();
        assert_eq!(
            o.query(),
            "transparent=false&ugc=true&layer=0&du=1&sd=2&sa=false"
        );
        let s = NavionicsOptions {
            sonar: true,
            transparent: true,
            units: DepthUnits::Feet,
            safety_depth: 3.5,
            ugc: false,
            sa: true,
        };
        assert_eq!(
            s.query(),
            "transparent=true&ugc=false&layer=1&du=2&sd=3.5&sa=true"
        );
    }

    #[test]
    fn parses_tokens_like_the_api_returns() {
        let body =
            "{\"access_token\":\"eyJabc\",\"configuration_token\":\"cfg123\",\"expires_in\":600}";
        let c = parse_tokens(body).unwrap();
        assert_eq!(
            c,
            NavCreds {
                config: "cfg123".into(),
                bearer: "eyJabc".into()
            }
        );
        assert!(parse_tokens("{\"error\":\"nope\"}").is_none());
    }

    #[test]
    fn url_uses_server_names_and_config() {
        let t = crate::geo::TileId::new(13, 8105, 5117);
        let creds = NavCreds {
            config: "CFG".into(),
            bearer: "B".into(),
        };
        let url = tile_url(t, &NavionicsOptions::default(), &creds);
        assert!(url.starts_with("https://tile3.navionics.com/viewer/api/v1/tile/13/8105/5117?config=CFG&transparent=false"), "{url}");
        assert_eq!(subdomain(0, 0), 1);
        assert_eq!(subdomain(4, 0), 5);
        assert_eq!(subdomain(5, 0), 1);
    }
}
