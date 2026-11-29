pub mod mercator;

/// Size of a map tile in pixels at its native zoom level.
pub const TILE_SIZE: f64 = 256.0;

/// A WGS84 coordinate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LonLat {
    pub lon: f64,
    pub lat: f64,
}

impl LonLat {
    pub const fn new(lon: f64, lat: f64) -> Self {
        Self { lon, lat }
    }

    /// `176.22071 E  40.91348 S` style label, as chartplotters show it.
    pub fn format(&self) -> String {
        let ew = if self.lon >= 0.0 { "E" } else { "W" };
        let ns = if self.lat >= 0.0 { "N" } else { "S" };
        format!("{:.5} {}  {:.5} {}", self.lon.abs(), ew, self.lat.abs(), ns)
    }
}

/// An XYZ tile address (zoom `z`, column `x`, row `y` counted from the north).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl TileId {
    pub const fn new(z: u8, x: u32, y: u32) -> Self {
        Self { z, x, y }
    }

    /// Row index in the TMS (south-up) convention that MBTiles stores.
    pub fn tms_row(&self) -> u32 {
        (1u32 << self.z) - 1 - self.y
    }

    pub fn parent(&self) -> Option<TileId> {
        (self.z > 0).then(|| TileId::new(self.z - 1, self.x / 2, self.y / 2))
    }

    /// Ancestor `levels` up; `None` when that is above zoom 0.
    pub fn ancestor(&self, levels: u8) -> Option<TileId> {
        if self.z < levels {
            return None;
        }
        let div = 1u32 << levels;
        Some(TileId::new(self.z - levels, self.x / div, self.y / div))
    }

    /// Bing-style quadkey.
    pub fn quadkey(&self) -> String {
        let mut key = String::new();
        for i in (0..self.z).rev() {
            let digit = ((self.x >> i) & 1) | (((self.y >> i) & 1) << 1);
            key.push(char::from(b'0' + digit as u8));
        }
        key
    }

    pub fn max_index(z: u8) -> u32 {
        (1u32 << z) - 1
    }
}
