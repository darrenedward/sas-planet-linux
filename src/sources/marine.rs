use reqwest::header::HeaderMap;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// Marine providers do not publish a numeric tile quota in the public
/// documentation used by this project. Start conservatively instead of
/// assuming that the Pascal client's four connections are a provider limit.
const MARINE_REQUEST_INTERVAL: Duration = Duration::from_millis(750);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarineProvider {
    Navionics,
    CMap,
    GlobalTerra,
}

#[derive(Debug)]
pub(crate) struct HttpAttempt {
    pub status: u16,
    pub retry_after: Option<Duration>,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
struct GateState {
    next_request: Instant,
    blocked_until: Instant,
    active: bool,
}

/// Provider-wide single-flight pacing and retry delays for marine tile APIs.
#[derive(Debug)]
struct ProviderGate {
    interval: Duration,
    state: Mutex<GateState>,
    wake: Condvar,
}

impl ProviderGate {
    fn new(interval: Duration) -> Self {
        let now = Instant::now();
        Self {
            interval,
            state: Mutex::new(GateState {
                next_request: now,
                blocked_until: now,
                active: false,
            }),
            wake: Condvar::new(),
        }
    }

    fn run<F>(&self, request: F) -> anyhow::Result<HttpAttempt>
    where
        F: FnOnce() -> anyhow::Result<HttpAttempt>,
    {
        let mut state = self.state.lock().expect("marine provider gate poisoned");
        loop {
            let now = Instant::now();
            let wait_until = state.next_request.max(state.blocked_until);
            if !state.active && wait_until <= now {
                state.active = true;
                break;
            }
            let wait_for = wait_until.saturating_duration_since(now);
            state = self
                .wake
                .wait_timeout(state, wait_for.max(Duration::from_millis(1)))
                .expect("marine provider gate poisoned")
                .0;
        }
        drop(state);

        let result = request();

        let mut state = self.state.lock().expect("marine provider gate poisoned");
        state.active = false;
        let now = Instant::now();
        state.next_request = now + self.interval;
        if let Ok(attempt) = &result {
            if attempt.status == 429 || attempt.status == 503 {
                let delay = attempt
                    .retry_after
                    .unwrap_or_else(|| retry_delay(0))
                    .max(self.interval);
                state.blocked_until = state.blocked_until.max(now + delay);
            }
        }
        self.wake.notify_all();
        result
    }
}

#[derive(Debug)]
pub struct MarineRateLimits {
    navionics: ProviderGate,
    cmap: ProviderGate,
    global_terra: ProviderGate,
}

impl Default for MarineRateLimits {
    fn default() -> Self {
        Self {
            navionics: ProviderGate::new(MARINE_REQUEST_INTERVAL),
            cmap: ProviderGate::new(MARINE_REQUEST_INTERVAL),
            global_terra: ProviderGate::new(MARINE_REQUEST_INTERVAL),
        }
    }
}

impl MarineRateLimits {
    pub(crate) fn run<F>(&self, provider: MarineProvider, request: F) -> anyhow::Result<HttpAttempt>
    where
        F: FnOnce() -> anyhow::Result<HttpAttempt>,
    {
        match provider {
            MarineProvider::Navionics => self.navionics.run(request),
            MarineProvider::CMap => self.cmap.run(request),
            MarineProvider::GlobalTerra => self.global_terra.run(request),
        }
    }
}

pub(crate) fn retry_delay(attempt_number: usize) -> Duration {
    Duration::from_secs(2_u64.saturating_pow((attempt_number as u32) + 1).min(30))
}

pub(crate) fn parse_retry_after(headers: &HeaderMap) -> Option<Duration> {
    headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

pub(crate) fn marine_provider(url: &str) -> Option<MarineProvider> {
    let host = url
        .split_once("://")?
        .1
        .split('/')
        .next()?
        .split(':')
        .next()?
        .to_ascii_lowercase();
    if host == "navionics.com"
        || host.ends_with(".navionics.com")
        || host == "mcv.marine.garmin.com"
        || host == "mcv3.marine.garmin.com"
    {
        Some(MarineProvider::Navionics)
    } else if host == "c-map.com" || host.ends_with(".c-map.com") {
        Some(MarineProvider::CMap)
    } else if host == "globalterramaps.com"
        || host.ends_with(".globalterramaps.com")
        || host == "open-maps.gec-it.com"
    {
        Some(MarineProvider::GlobalTerra)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_marine_hosts() {
        assert_eq!(
            marine_provider("https://tile3.navionics.com/viewer/api/v1/tile/12/1/2"),
            Some(MarineProvider::Navionics)
        );
        assert_eq!(
            marine_provider("https://mcv.marine.garmin.com/api/tile/11/584/816.png"),
            Some(MarineProvider::Navionics)
        );
        assert_eq!(
            marine_provider("https://mcv3.marine.garmin.com/api/tile/10/231/387.png"),
            Some(MarineProvider::Navionics)
        );
        assert_eq!(
            marine_provider("https://4d-tiles.c-map.com/tiles.cmw?c-map_service=tile"),
            Some(MarineProvider::CMap)
        );
        assert_eq!(
            marine_provider("https://www.globalterramaps.com/GetMyPNG.php?z=12"),
            Some(MarineProvider::GlobalTerra)
        );
        assert_eq!(
            marine_provider("https://open-maps.gec-it.com/dem?z=10&x=1010&y=399"),
            Some(MarineProvider::GlobalTerra)
        );
        assert_eq!(marine_provider("https://mt0.google.com/vt/lyrs=s"), None);
    }

    #[test]
    fn parses_numeric_retry_after() {
        let mut headers = HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "17".parse().unwrap());
        assert_eq!(parse_retry_after(&headers), Some(Duration::from_secs(17)));
    }

    #[test]
    fn backoff_is_bounded_and_exponential() {
        assert_eq!(retry_delay(0), Duration::from_secs(2));
        assert_eq!(retry_delay(1), Duration::from_secs(4));
        assert_eq!(retry_delay(20), Duration::from_secs(30));
    }
}
