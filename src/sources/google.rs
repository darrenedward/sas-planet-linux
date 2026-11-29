use anyhow::{anyhow, Context, Result};
use std::time::{Duration, Instant};

/// Google's tile version, scraped from the Maps JS bootstrap like the
/// SAS.Planet script does (`https://khms\d+.googleapis\.com/kh\?v=(\d+)`).
pub struct VersionManager {
    client: reqwest::blocking::Client,
    version: Option<(String, Instant)>,
}

const JS_URL: &str = "https://maps.googleapis.com/maps/api/js";
const MAX_AGE: Duration = Duration::from_secs(6 * 60 * 60);

impl Default for VersionManager {
    fn default() -> Self {
        Self {
            client: reqwest::blocking::Client::builder()
                .user_agent(super::user_agent())
                .timeout(Duration::from_secs(20))
                .build()
                .expect("reqwest client"),
            version: None,
        }
    }
}

impl VersionManager {
    /// `None` when the version could not be fetched; callers use the fallback URL.
    pub fn get(&mut self) -> Option<String> {
        if let Some((v, at)) = &self.version {
            if at.elapsed() < MAX_AGE {
                return Some(v.clone());
            }
        }
        match self.fetch() {
            Ok(v) => {
                self.version = Some((v.clone(), Instant::now()));
                Some(v)
            }
            Err(e) => {
                log::warn!("google version: {e:#}");
                None
            }
        }
    }

    fn fetch(&self) -> Result<String> {
        let body = self
            .client
            .get(JS_URL)
            .send()
            .context("requesting maps api js")?
            .error_for_status()?
            .text()
            .context("reading maps api js")?;
        extract_version(&body).ok_or_else(|| anyhow!("no kh?v= version in maps api js"))
    }
}

fn extract_version(body: &str) -> Option<String> {
    let mut rest = body;
    while let Some(pos) = rest.find("googleapis.com/kh?v=") {
        rest = &rest[pos + "googleapis.com/kh?v=".len()..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            return Some(digits);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_version_in_bootstrap() {
        let body = "x\"https://khms0.googleapis.com/kh?v=1017\\u0026src=app\" y https://khms1.googleapis.com/kh?v=999";
        assert_eq!(extract_version(body).as_deref(), Some("1017"));
        assert_eq!(extract_version("nothing here"), None);
    }
}
