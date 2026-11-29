# sas-planet-rs

A Linux chart viewer and tile downloader built from the SAS.Planet map-source
definitions: Navionics marine charts, satellite imagery (ESRI, Bing, Google,
Yandex), seamarks, and GPS/NMEA input for use as a chartplotter.

Pure Rust (egui/eframe). GPL-3.0-or-later, like the original SAS.Planet.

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
src/sources    Tile sources: Navionics token flow, Google version scrape, Bing quadkeys,
               ESRI/Yandex/OpenSeaMap templates, SAS.Planet .zmp template loading
src/sources/downloader   worker threads: cache → network → cache, download modes
src/map        viewport (pan/zoom), GPU texture LRU, tile painting with lower-zoom fallback,
               GPS trail / vessel / placemark overlays
src/gps        USB serial auto-detect + baud probe, NMEA 0183 parsing, UDP NMEA, simulator,
               NMEA logging
src/ui         SAS.Planet-style menu bar (from the Delphi TBXMainMenu tree), toolbar,
               left zoom bar, overview map, scale legend, status bar, GPS panel, dialogs
src/app        application state, input, config persistence
```

## The SAS.Planet workflow: Selection Manager

1. **Operations ▸ Selection Manager ▸ Rectangular Selection** (or the **Rect** toolbar button, `Ctrl+Shift+R`), then drag a box on the chart. **Visible Area** (`Ctrl+Shift+Z`) selects what is on screen; **By Coordinates** takes W/S/E/N.
2. In the **Selection Manager** window pick the zoom range (defaults to the current zoom) and press **Download selection**. Tiles are fetched from the current map source into the per-source cache in `~/.cache/sas-planet/<source>.mbtiles`, with progress, failure count and Cancel.
3. Type a title (e.g. `Cook Strait`), check the folder (`~/Charts`), press **Export selection**. The result is `~/Charts/<Title>.<Source>.Z<min>-Z<max>.mbtiles` with OpenCPN-style metadata (`bounds`, `minzoom`/`maxzoom`, `format`, `scheme=tms`, `center`, attribution) — the same naming your existing charts use.

`~/Charts` is therefore an *output* folder. To look at an existing chart, use **Operations ▸ Open Offline Map...**; nothing there is read automatically.

## Keys and mice

Drag to pan · wheel to zoom (around the pointer) · `+`/`-`/PgUp/PgDn zoom · arrows pan ·
`Home` fits the offline charts · `F11` full screen · `Ctrl+I` night mode · `Ctrl+G` Go to ·
`Ctrl+Alt+G` connect/disconnect GPS · `Ctrl+Alt+T` GPS track · `Ctrl+F5/F6/F7` Source
mode (Cache / Internet / Internet && Cache).

## Configuration

`~/.config/sas-planet/config.toml`: cache dir, start view, `[[packs]]` of MBTiles files
with the source they belong to, Navionics depth units / safety depth, GPS device/baud/UDP,
and every View-menu toggle. Tiles downloaded from the internet are cached as one MBTiles
file per source in the cache dir.

## Not yet ported

Polygon/polyline selections, PMTiles export, KML/GPX import, grids, distance tools,
the remaining scripted `.zmp` sources, and the current Navionics key flow (the
2021 release's `get_key` endpoint answers 401; the token code lives in
`src/sources/navionics.rs` and mirrors the SAS.Planet script one-to-one, so porting the
current script is a one-file change).
