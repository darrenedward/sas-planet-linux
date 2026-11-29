pub mod export;
pub mod mbtiles;

use crate::geo::TileId;
use anyhow::Result;

use mbtiles::Mbtiles;
use std::path::{Path, PathBuf};

/// A read-only MBTiles file registered as pre-downloaded coverage for one source.
pub struct Pack {
    pub source_id: String,
    pub label: String,
    pub db: Mbtiles,
}

impl Pack {
    pub fn open(source_id: &str, path: &Path) -> Result<Self> {
        let db = Mbtiles::open(path, false)?;
        Ok(Self {
            source_id: source_id.to_owned(),
            label: path.file_stem().and_then(|s| s.to_str()).unwrap_or("pack").to_owned(),
            db,
        })
    }
}

/// Every pack, consulted in order before anything is fetched from the network.
#[derive(Default)]
pub struct PackSet {
    packs: Vec<Pack>,
}

impl PackSet {
    pub fn open(entries: &[(String, PathBuf)]) -> (Self, Vec<String>) {
        let mut packs = Vec::new();
        let mut problems = Vec::new();
        for (source_id, path) in entries {
            match Pack::open(source_id, path) {
                Ok(p) => packs.push(p),
                Err(e) => problems.push(format!("{}: {e:#}", path.display())),
            }
        }
        (Self { packs }, problems)
    }

    pub fn lookup(&self, source_id: &str, tile: TileId) -> Result<Option<Vec<u8>>> {
        for pack in self.packs.iter().filter(|p| p.source_id == source_id) {
            if let Some(data) = pack.db.get_tile(tile)? {
                return Ok(Some(data));
            }
        }
        Ok(None)
    }

    /// Registers an MBTiles file the user opened explicitly.
    pub fn add(&mut self, source_id: &str, path: &Path) -> Result<()> {
        let pack = Pack::open(source_id, path)?;
        self.packs.push(pack);
        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = &Pack> {
        self.packs.iter()
    }

    pub fn len(&self) -> usize {
        self.packs.len()
    }

}
