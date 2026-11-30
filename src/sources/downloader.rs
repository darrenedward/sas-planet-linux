use super::google::VersionManager;
use super::navionics::TokenManager;
use super::url::{headers_for, tile_url, Keys};
use super::{DownloadMode, ModeSwitch, SourceDef, SourceKind};
use crate::geo::TileId;
use crate::map::decode::decode_tile;
use crate::storage::mbtiles::Mbtiles;
use anyhow::{anyhow, Context, Result};
use crossbeam_channel::{Receiver, Sender};
use eframe::egui::ColorImage;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct TileRequest {
    pub source: usize,
    pub tile: TileId,
}

pub struct TileResponse {
    pub source: usize,
    pub tile: TileId,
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
}

/// Secrets and switches shared by every worker.
pub struct Shared {
    pub sources: Arc<Vec<SourceDef>>,
    pub navionics: Arc<Mutex<TokenManager>>,
    pub google: Arc<Mutex<VersionManager>>,
    pub mode: ModeSwitch,
}

impl Downloader {
    pub fn spawn(sources: Arc<Vec<SourceDef>>, cache_dir: &Path, workers: usize, mode: ModeSwitch) -> Result<Self> {
        std::fs::create_dir_all(cache_dir)?;
        let (requests, rx) = crossbeam_channel::unbounded::<TileRequest>();
        let (tx, responses) = crossbeam_channel::unbounded::<TileResponse>();
        let shared = Arc::new(Shared {
            sources,
            navionics: Arc::new(Mutex::new(TokenManager::new(cache_dir)?)),
            google: Arc::new(Mutex::new(VersionManager::default())),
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
        Ok(Self { requests, responses })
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
        Ok(Self { shared, cache_dir, client, caches: HashMap::new() })
    }

    fn handle(&mut self, req: TileRequest, tx: &Sender<TileResponse>) {
        let result = self.fetch(req.source, req.tile);
        let (from_network, bytes) = match &result {
            Ok((_, net, n)) => (*net, *n),
            Err(_) => (false, 0),
        };
        let result = match result {
            Ok((image, _, _)) => Ok(image),
            Err(e) => {
                log::warn!("{}: {e:#}", self.shared.sources[req.source].id);
                Err(format!("{e:#}"))
            }
        };
        let _ = tx.send(TileResponse { source: req.source, tile: req.tile, result, from_network, bytes });
    }

    fn fetch(&mut self, idx: usize, tile: TileId) -> Result<(ColorImage, bool, usize)> {
        let def = self.shared.sources[idx].clone();
        let mode = self.shared.mode.get();
        if mode != DownloadMode::InternetOnly {
            if let Some(bytes) = self.cache(&def, idx)?.get_tile(tile)? {
                let n = bytes.len();
                return Ok((decode_tile(&bytes)?, false, n));
            }
        }
        if mode == DownloadMode::CacheOnly {
            return Err(anyhow!("not in cache (Source menu is set to Cache only)"));
        }
        let keys = self.keys(&def);
        let url = tile_url(&def, tile, &keys)?;
        let mut request = self.client.get(&url);
        for (name, value) in headers_for(&def, &keys) {
            request = request.header(name, value);
        }
        let response = request.send().with_context(|| format!("GET {url}"))?;
        let status = response.status();
        let bytes = response.bytes().with_context(|| format!("reading {url}"))?;
        if !status.is_success() {
            return Err(anyhow!("HTTP {status} from {url}"));
        }
        if bytes.is_empty() {
            return Err(anyhow!("empty tile body from {url}"));
        }
        let image = decode_tile(&bytes)?;
        if mode != DownloadMode::InternetOnly {
            self.cache(&def, idx)?.put_tile(tile, &bytes)?;
        }
        Ok((image, true, bytes.len()))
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
            SourceKind::Google { .. } => {
                if let Ok(mut mgr) = self.shared.google.lock() {
                    keys.google_version = mgr.get();
                }
            }
            SourceKind::Template { .. } | SourceKind::AquaMaps { .. } => {}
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
