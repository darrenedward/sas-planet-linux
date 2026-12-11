# sas-planet-rs

A Linux chart viewer and tile downloader built from the SAS.Planet map-source
definitions: Navionics marine charts, Aqua Maps, an experimental Global Terra
DEM RGB overlay, satellite imagery (ESRI, Bing, Google, Google Earth, Yandex),
seamarks, and GPS/NMEA input for use as a chartplotter.

Pure Rust (egui/eframe). GPL-3.0-or-later, like the original SAS.Planet.

For step-by-step usage, see the [Rust user guide](docs/user-guide.md).

## Build and run

```bash
cargo run --release                       # uses ~/.config/sas-planet/config.toml
cargo run --release -- --base bing_hybrid --zoom 13 --center 176.21,-40.92
cargo run --release -- --gps-sim          # simulated NMEA receiver off Castle Point
cargo test
```

## How it fits together

```
src/geo        Web Mercator tile math (lon/lat ↔ pixels ↔ tiles, TMS rows, quadkeys)
src/storage    MBTiles reader/writer (your offline Navionics packs, per-source caches)
src/sources    Tile sources: Navionics (Garmin marine API tokens + bearer), Google/Google Earth version scrape,
               Bing quadkeys, ESRI/Yandex/OpenSeaMap templates, safe deterministic SAS.Planet .zmp template loading
src/sources/downloader   worker threads: cache → paced network → cache, download modes
src/map        viewport (pan/zoom), GPU texture LRU, tile painting with lower-zoom fallback,
               GPS trail / vessel / placemark overlays
src/gps        USB serial auto-detect + baud probe, NMEA 0183 parsing, UDP NMEA, simulator,
               NMEA logging
src/ui         SAS.Planet-style menu bar (from the Delphi TBXMainMenu tree), toolbar,
               left zoom bar, overview map, scale legend, status bar, GPS panel, dialogs
src/app        application state, input, config persistence
```

## The SAS.Planet workflow: Selection Manager

1. **Operations ▸ Selection Manager ▸ Rectangular Selection** (`Alt+R`), then drag a box on the chart. **Visible Area** (`Ctrl+Shift+Z`) selects what is on screen; **By Coordinates** takes W/S/E/N. Use **Navigate Map** in the same menu to return to ordinary map panning.
2. In the **Selection Manager** window pick the zoom range (defaults to the current zoom) and press **Download selection**. Tiles are fetched from the current map source into the per-source cache in `~/.cache/sas-planet/<source>.mbtiles`, with progress, failure count and Cancel.
3. Type a title (e.g. `Cook Strait`), check the folder (`~/Charts`), press **Export selection**. The result is `~/Charts/<Title>.<Source>.Z<min>-Z<max>.mbtiles` with OpenCPN-style metadata (`bounds`, `minzoom`/`maxzoom`, `format`, `scheme=tms`, `center`, attribution) — the same naming your existing charts use.

`~/Charts` is therefore an *output* folder. To look at an existing chart, use **Operations ▸ Open Offline Map...**; nothing there is read automatically.
Set `general.maps_dir` to a SAS.Planet `Maps` folder to add safe deterministic `.zmp`
sources, including nested Google Earth definitions, to the Maps/Layers submenus. Scripted sources that require callbacks,
conditionals, or dynamic geographic calculations are skipped rather than exposed as
broken URLs.

## Keys and mice

Drag to pan · wheel to zoom (around the pointer) · `+`/`-`/PgUp/PgDn zoom · arrows pan ·
`Home` fits the offline charts · `F11` full screen · `Ctrl+I` night mode · `Ctrl+G` Go to ·
`Ctrl+Alt+G` connect/disconnect GPS · `Ctrl+Alt+T` GPS track · `Ctrl+F5/F6/F7` Source
mode (Cache / Internet / Internet && Cache).

## Configuration

`~/.config/sas-planet/config.toml`: cache dir, export folder, start view, Navionics depth
units / safety depth / ActiveCaptain overlay, GPS device/baud/UDP, and every View-menu toggle. Tiles downloaded from the internet are cached as one MBTiles
file per source in the cache dir.

## Known parity gaps

Polygon selection and MBTiles export are implemented. The remaining Selection Manager
providers (Stitch, Generate, Delete, Copy, and Marks), Pascal's other export formats,
polyline selection, selection-file import, cache-management mutations,
cached-tile map controls, projection selection, map/version cycling,
animated/inertial movement, navigation,
sun/moon calculators, and search controls are not yet ported. Existing toolbar
groups can be shown or hidden from **View ▸ Toolbars**.

The `.zmp` loader exposes deterministic URL templates plus a dedicated Aqua Maps
adapter for its two known URL branches; callback, random, and other dynamic
scripts remain intentionally skipped. The local catalogue currently loads 87
safe/translated templates and skips the rest. Google Earth imagery/terrain
entries are available as Google tile endpoints, but the original Google Earth
GeoCacher/Mars/Moon/Sky/KML workflows are not ported.
The experimental Global Terra DEM layer is raw elevation imagery, not a styled
basemap. Terra Map's live viewer exposes Mapbox vector styles: `styleTerra.json`
uses `https://open-maps.gec-it.com/pbf/terra?z={z}&x={x}&y={y}`, while the Aqua
style uses `/pbf/aqua`. Both define XYZ Planis tiles at zooms 0–5 and TMS
composite tiles at zooms 8–14; the stable endpoints redirect to temporary
DigitalOcean PBF objects. Choose **Maps → Marine maps → Aqua Maps (Vector data
test)** or **Global Terra (Vector data test)** to try the experimental renderer.
It uses vector attributes for chart colors and labels, including named features,
buoy/light colors, restrictions, and sounding values when supplied. It does not
yet reproduce all 481 browser style, symbol, and label rules. The original Aqua
Maps raster source remains unchanged. A sampled high-zoom `/png` request
returned 404 and is not a raster replacement.

Navionics follows the 2026 nightly's flow
(`maps.garmin.com/marine/api/getNavionicsTokens` → `tile{s}.navionics.com/viewer/api/v1/tile`
with `Authorization: Bearer`), ported one-to-one in `src/sources/navionics.rs`.
The original Aqua Maps source remains unchanged. An additional experimental
`C-MAP High Zoom (test)` source uses C-MAP's PNG endpoint with the parent tile
in XYZ order, so it can be compared against the original Global Terra branch
without replacing it.
Navionics, C-MAP/Aqua Maps, and Global Terra requests are separately
provider-paced and single-flight;
HTTP 429/503 responses honor `Retry-After` and use bounded retries. Neither
Garmin's public Navionics documentation nor the public C-MAP material audited
for this port publishes a numeric tile quota, so the client does not claim one.
