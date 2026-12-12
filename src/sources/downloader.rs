use super::google::VersionManager;
use super::marine::{
    marine_provider, parse_retry_after, retry_delay, HttpAttempt, MarineProvider, MarineRateLimits,
};
use super::navionics::TokenManager;
use super::url::{headers_for, tile_url, Keys};
use super::{DownloadMode, ModeSwitch, SourceDef, SourceKind};
use crate::geo::TileId;
use crate::map::decode::decode_tile;
use crate::map::vector::decode_vector_tile;
use crate::storage::mbtiles::Mbtiles;
use anyhow::{anyhow, Context, Result};
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::ColorImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub struct TileRequest {
    pub source: usize,
    pub tile: TileId,
    pub generation: u64,
}

pub struct TileResponse {
    pub source: usize,
    pub tile: TileId,
    pub generation: u64,
    pub result: Result<ColorImage, String>,
    /// `false` when the bytes came from the local cache file.
    pub from_network: bool,
    /// Encoded size of the tile as fetched or read.
    pub bytes: usize,
}

/// Spawns worker threads that resolve tiles: local cache first, then network,
/// writing every download back into the source's cache.
pub struct Downloader {
    pub requests: Sender<TileRequest>,
    pub responses: Receiver<TileResponse>,
    pub source_generations: Arc<Vec<AtomicU64>>,
}

/// Secrets and switches shared by every worker.
pub struct Shared {
    pub sources: Arc<Vec<SourceDef>>,
    pub source_generations: Arc<Vec<AtomicU64>>,
    pub navionics: Arc<Mutex<TokenManager>>,
    pub google: Arc<Mutex<VersionManager>>,
    pub marine_limits: Arc<MarineRateLimits>,
    pub mode: ModeSwitch,
}

const MAX_RATE_LIMIT_RETRIES: usize = 3;

impl Downloader {
    pub fn spawn(
        sources: Arc<Vec<SourceDef>>,
        cache_dir: &Path,
        workers: usize,
        mode: ModeSwitch,
    ) -> Result<Self> {
        std::fs::create_dir_all(cache_dir)?;
        let (requests, rx) = crossbeam_channel::unbounded::<TileRequest>();
        let (tx, responses) = crossbeam_channel::unbounded::<TileResponse>();
        let source_generations = Arc::new(
            (0..sources.len())
                .map(|_| AtomicU64::new(0))
                .collect::<Vec<_>>(),
        );
        let shared = Arc::new(Shared {
            sources,
            source_generations: source_generations.clone(),
            navionics: Arc::new(Mutex::new(TokenManager::new(cache_dir)?)),
            google: Arc::new(Mutex::new(VersionManager::default())),
            marine_limits: Arc::new(MarineRateLimits::default()),
            mode,
        });
        for n in 0..workers.max(1) {
            let rx = rx.clone();
            let tx = tx.clone();
            let shared = shared.clone();
            let cache_dir = cache_dir.to_path_buf();
            std::thread::Builder::new()
                .name(format!("tiles-{n}"))
                .spawn(move || {
                    let worker = Worker::new(shared, cache_dir);
                    let mut worker = match worker {
                        Ok(w) => w,
                        Err(e) => {
                            log::error!("tile worker {n} could not start: {e:#}");
                            return;
                        }
                    };
                    for req in rx {
                        worker.handle(req, &tx);
                    }
                })?;
        }
        Ok(Self {
            requests,
            responses,
            source_generations,
        })
    }
}

struct Worker {
    shared: Arc<Shared>,
    cache_dir: PathBuf,
    client: reqwest::blocking::Client,
    caches: HashMap<usize, Mbtiles>,
}

impl Worker {
    fn new(shared: Arc<Shared>, cache_dir: PathBuf) -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(super::user_agent())
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            shared,
            cache_dir,
            client,
            caches: HashMap::new(),
        })
    }

    fn handle(&mut self, req: TileRequest, tx: &Sender<TileResponse>) {
        if !self.is_current(&req) {
            return;
        }
        let result = self.fetch(req.source, req.tile);
        if !self.is_current(&req) {
            return;
        }
        let (from_network, bytes) = match &result {
            Ok((_, net, n)) => (*net, *n),
            Err(_) => (false, 0),
        };
        let result = match result {
            Ok((image, _, _)) => Ok(image),
            Err(e) => {
                let source = &self.shared.sources[req.source];
                let role = if source.overlay { "layer" } else { "base map" };
                log::warn!("{} [{}]: {e:#}", source.name, role);
                Err(format!("{e:#}"))
            }
        };
        let _ = tx.send(TileResponse {
            source: req.source,
            tile: req.tile,
            generation: req.generation,
            result,
            from_network,
            bytes,
        });
    }

    fn is_current(&self, request: &TileRequest) -> bool {
        self.shared.source_generations[request.source].load(std::sync::atomic::Ordering::Acquire)
            == request.generation
    }

    fn fetch(&mut self, idx: usize, tile: TileId) -> Result<(ColorImage, bool, usize)> {
        let def = self.shared.sources[idx].clone();
        let mode = self.shared.mode.get();
        if mode == DownloadMode::LocalOnly {
            // Local packs are consulted by the painter before any
            // request is made; reaching the downloader means no pack
            // tile exists, and neither cache nor internet may be used.
            return Err(anyhow!("not in local packs (Source menu is set to Local only)"));
        }
        if mode != DownloadMode::InternetOnly {
            if let Some(bytes) = self.cache(&def, idx)?.get_tile(tile)? {
                let n = bytes.len();
                return Ok((decode_for_source(&def, &bytes, tile)?, false, n));
            }
        }
        if mode == DownloadMode::CacheOnly {
            return Err(anyhow!("not in cache (Source menu is set to Cache only)"));
        }
        let keys = self.keys(&def);
        let url = tile_url(&def, tile, &keys)?;
        let safe_url = super::navionics_mcv::redact_token(&url);
        let provider = marine_provider(&url);
        for attempt_number in 0..MAX_RATE_LIMIT_RETRIES {
            let mut request = self.client.get(&url);
            for (name, value) in headers_for(&def, &keys) {
                request = request.header(name, value);
            }
            let attempt = self
                .send_attempt(provider, request, &safe_url)
                .with_context(|| format!("GET {safe_url}"))?;
            if (attempt.status == 429 || attempt.status == 503)
                && attempt_number + 1 < MAX_RATE_LIMIT_RETRIES
            {
                log::warn!(
                    "{} returned HTTP {}; retry {}/{} is paced by the provider limiter",
                    def.id,
                    attempt.status,
                    attempt_number + 1,
                    MAX_RATE_LIMIT_RETRIES - 1
                );
                if provider.is_none() {
                    thread::sleep(
                        attempt
                            .retry_after
                            .unwrap_or_else(|| retry_delay(attempt_number)),
                    );
                }
                continue;
            }
            if !(200..300).contains(&attempt.status) {
                return Err(anyhow!("HTTP {} from {safe_url}", attempt.status));
            }
            if attempt.bytes.is_empty() {
                return Err(anyhow!("empty tile body from {safe_url}"));
            }
            let image = decode_for_source(&def, &attempt.bytes, tile)?;
            if mode != DownloadMode::InternetOnly {
                self.cache(&def, idx)?.put_tile(tile, &attempt.bytes)?;
            }
            return Ok((image, true, attempt.bytes.len()));
        }
        unreachable!("rate-limit retry loop always returns")
    }

    fn send_attempt(
        &self,
        provider: Option<MarineProvider>,
        request: reqwest::blocking::RequestBuilder,
        url: &str,
    ) -> Result<HttpAttempt> {
        let send = || {
            let response = request
                .send()
                .map_err(|error| anyhow!("request failed: {}", error.without_url()))
                .with_context(|| format!("GET {url}"))?;
            let status = response.status().as_u16();
            let retry_after = parse_retry_after(response.headers());
            let bytes = response
                .bytes()
                .map_err(|error| anyhow!("reading response body failed: {}", error.without_url()))
                .with_context(|| format!("reading {url}"))?
                .to_vec();
            Ok(HttpAttempt {
                status,
                retry_after,
                bytes,
            })
        };
        match provider {
            Some(provider) => Ok(self.shared.marine_limits.run(provider, send)?),
            None => send(),
        }
    }

    /// Resolves whatever the source needs before a request can be built.
    fn keys(&self, def: &SourceDef) -> Keys {
        let mut keys = Keys::default();
        match def.kind {
            SourceKind::Navionics { .. } => {
                let result = self
                    .shared
                    .navionics
                    .lock()
                    .map_err(|_| anyhow!("Navionics token lock poisoned"))
                    .and_then(|mut mgr| mgr.get());
                match result {
                    Ok(creds) => keys.navionics = Some(creds),
                    Err(e) => log::warn!("navionics tokens: {e:#}"),
                }
            }
            SourceKind::NavionicsMcv => {
                keys.navionics_mcv_token = super::navionics_mcv::token_from_env();
            }
            SourceKind::Google { .. } => {
                if let Ok(mut mgr) = self.shared.google.lock() {
                    keys.google_version = mgr.get();
                }
            }
            SourceKind::Template { .. }
            | SourceKind::LocalOnly
            | SourceKind::LocalKap { .. }
            | SourceKind::AquaMaps { .. }
            | SourceKind::CMapHighZoom { .. }
            | SourceKind::VectorMap { .. } => {}
        }
        keys
    }

    fn cache(&mut self, def: &SourceDef, idx: usize) -> Result<&Mbtiles> {
        if !self.caches.contains_key(&idx) {
            let path = self.cache_dir.join(format!("{}.mbtiles", def.id));
            let db = Mbtiles::open(&path, true)?;
            db.set_metadata("name", &def.name)?;
            db.set_metadata("id", &def.id)?;
            db.set_metadata("attribution", &def.credit)?;
            db.set_metadata("type", if def.overlay { "overlay" } else { "baselayer" })?;
            self.caches.insert(idx, db);
        }
        Ok(&self.caches[&idx])
    }
}

fn decode_for_source(def: &SourceDef, bytes: &[u8], tile: crate::geo::TileId) -> Result<ColorImage> {
    let image = if matches!(def.kind, SourceKind::VectorMap { .. }) {
        decode_vector_tile(bytes, tile.z)?
    } else {
        decode_tile(bytes)?
    };
    // C-MAP High Zoom serves the parent (z-1) tile image for each child
    // tile; show only the child's quadrant of it.
    if matches!(def.kind, SourceKind::CMapHighZoom { .. }) {
        Ok(crate::map::decode::crop_quadrant(
            image,
            (tile.x % 2) as usize,
            (tile.y % 2) as usize,
        ))
    } else {
        Ok(image)
    }
}
