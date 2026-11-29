use super::navionics::TokenManager;
use super::url::{headers_for, tile_url};
use super::{SourceDef, SourceKind};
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
}

/// Spawns worker threads that resolve tiles: local cache first, then network,
/// writing every download back into the source's cache.
pub struct Downloader {
    pub requests: Sender<TileRequest>,
    pub responses: Receiver<TileResponse>,
}

impl Downloader {
    pub fn spawn(sources: Arc<Vec<SourceDef>>, cache_dir: &Path, workers: usize) -> Result<Self> {
        std::fs::create_dir_all(cache_dir)?;
        let (requests, rx) = crossbeam_channel::unbounded::<TileRequest>();
        let (tx, responses) = crossbeam_channel::unbounded::<TileResponse>();
        let token = Arc::new(Mutex::new(TokenManager::new(cache_dir)?));
        for n in 0..workers.max(1) {
            let rx = rx.clone();
            let tx = tx.clone();
            let sources = sources.clone();
            let token = token.clone();
            let cache_dir = cache_dir.to_path_buf();
            std::thread::Builder::new()
                .name(format!("tiles-{n}"))
                .spawn(move || {
                    let worker = Worker::new(sources, cache_dir, token);
                    let worker = match worker {
                        Ok(w) => w,
                        Err(e) => {
                            log::error!("tile worker {n} could not start: {e:#}");
                            return;
                        }
                    };
                    let mut worker = worker;
                    for req in rx {
                        worker.handle(req, &tx);
                    }
                })?;
        }
        Ok(Self { requests, responses })
    }
}

struct Worker {
    sources: Arc<Vec<SourceDef>>,
    cache_dir: PathBuf,
    client: reqwest::blocking::Client,
    caches: HashMap<usize, Mbtiles>,
    token: Arc<Mutex<TokenManager>>,
}

impl Worker {
    fn new(sources: Arc<Vec<SourceDef>>, cache_dir: PathBuf, token: Arc<Mutex<TokenManager>>) -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(super::user_agent())
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self { sources, cache_dir, client, caches: HashMap::new(), token })
    }

    fn handle(&mut self, req: TileRequest, tx: &Sender<TileResponse>) {
        let result = self.fetch(req.source, req.tile);
        let from_network = matches!(result, Ok((_, true)));
        let result = match result {
            Ok((image, _)) => Ok(image),
            Err(e) => {
                log::warn!("{}: {e:#}", self.sources[req.source].id);
                Err(format!("{e:#}"))
            }
        };
        let _ = tx.send(TileResponse { source: req.source, tile: req.tile, result, from_network });
    }

    fn fetch(&mut self, idx: usize, tile: TileId) -> Result<(ColorImage, bool)> {
        let def = self.sources[idx].clone();
        if let Some(bytes) = self.cache(&def, idx)?.get_tile(tile)? {
            return Ok((decode_tile(&bytes)?, false));
        }
        let token = match def.kind {
            SourceKind::Navionics { .. } => {
                let mut mgr = self.token.lock().map_err(|_| anyhow!("Navionics token lock poisoned"))?;
                Some(mgr.get()?)
            }
            SourceKind::Template { .. } => None,
        };
        let url = tile_url(&def, tile, token.as_deref())?;
        let mut request = self.client.get(&url);
        for (name, value) in headers_for(&def) {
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
        self.cache(&def, idx)?.put_tile(tile, &bytes)?;
        Ok((image, true))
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
