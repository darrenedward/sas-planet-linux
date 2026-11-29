use crate::geo::TileId;
use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// One MBTiles file. Handles both the `tiles` table schema and the
/// normalised `map` + `images` schema some exporters write.
pub struct Mbtiles {
    conn: Connection,
    path: PathBuf,
    writable: bool,
    normalised: bool,
}

impl Mbtiles {
    pub fn open(path: &Path, writable: bool) -> Result<Self> {
        let flags = if writable {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE
        } else {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        };
        let conn = Connection::open_with_flags(path, flags)
            .with_context(|| format!("opening {}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(10))?;
        let normalised = Self::detect_schema(&conn)?;
        if writable {
            Self::ensure_schema(&conn)?;
        }
        Ok(Self { conn, path: path.to_path_buf(), writable, normalised })
    }

    fn table_exists(conn: &Connection, name: &str) -> Result<bool> {
        let found: Option<String> = conn
            .query_row(
                "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [name],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    fn detect_schema(conn: &Connection) -> Result<bool> {
        if Self::table_exists(conn, "tiles")? {
            return Ok(false);
        }
        Ok(Self::table_exists(conn, "map")? && Self::table_exists(conn, "images")?)
    }

    fn ensure_schema(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS metadata (name TEXT PRIMARY KEY, value TEXT);
             CREATE TABLE IF NOT EXISTS tiles (zoom_level INTEGER, tile_column INTEGER, tile_row INTEGER, tile_data BLOB);
             CREATE UNIQUE INDEX IF NOT EXISTS tile_index ON tiles (zoom_level, tile_column, tile_row);",
        )?;
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_writable(&self) -> bool {
        self.writable
    }

    pub fn metadata(&self) -> Result<HashMap<String, String>> {
        let mut stmt = self.conn.prepare("SELECT name, value FROM metadata")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut out = HashMap::new();
        for row in rows {
            let (k, v) = row?;
            out.insert(k, v);
        }
        Ok(out)
    }

    pub fn set_metadata(&self, name: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO metadata (name, value) VALUES (?1, ?2)",
            params![name, value],
        )?;
        Ok(())
    }

    pub fn get_tile(&self, tile: TileId) -> Result<Option<Vec<u8>>> {
        let tms_row = tile.tms_row() as i64;
        let sql = if self.normalised {
            "SELECT images.tile_data FROM map JOIN images ON map.tile_id = images.tile_id
             WHERE map.zoom_level = ?1 AND map.tile_column = ?2 AND map.tile_row = ?3"
        } else {
            "SELECT tile_data FROM tiles WHERE zoom_level = ?1 AND tile_column = ?2 AND tile_row = ?3"
        };
        let data: Option<Vec<u8>> = self
            .conn
            .query_row(sql, params![tile.z as i64, tile.x as i64, tms_row], |r| r.get(0))
            .optional()?;
        Ok(data)
    }

    pub fn put_tile(&self, tile: TileId, data: &[u8]) -> Result<()> {
        ensure!(self.writable, "{} is open read-only", self.path.display());
        self.conn.execute(
            "INSERT OR REPLACE INTO tiles (zoom_level, tile_column, tile_row, tile_data) VALUES (?1, ?2, ?3, ?4)",
            params![tile.z as i64, tile.x as i64, tile.tms_row() as i64, data],
        )?;
        Ok(())
    }

    pub fn has_tile(&self, tile: TileId) -> Result<bool> {
        Ok(self.get_tile(tile)?.is_some())
    }

    /// Smallest and largest zoom levels present in the file.
    pub fn zoom_range(&self) -> Result<Option<(u8, u8)>> {
        let range: Option<(Option<i64>, Option<i64>)> = self.conn.query_row(
            "SELECT MIN(zoom_level), MAX(zoom_level) FROM tiles",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(match range {
            Some((Some(lo), Some(hi))) => Some((lo as u8, hi as u8)),
            _ => None,
        })
    }
}
