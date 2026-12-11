<p align="center">
  <img src="assets/icon.png" alt="SAS Planet Linux icon" width="128">
</p>

<h1 align="center">SAS Planet Linux</h1>

<p align="center">
  A Linux chart viewer and tile downloader inspired by SAS.Planet,<br>
  rewritten from scratch in pure Rust with <a href="https://github.com/emsekhon/egui">egui</a>.
</p>

<p align="center">
  <img src="https://img.shields.io/github/license/darrenedward/sas-planet-linux" alt="License: GPL-3.0-or-later">
  <img src="https://img.shields.io/badge/platform-Linux-blue" alt="Platform: Linux">
  <img src="https://img.shields.io/badge/built%20with-Rust-dea584?logo=rust" alt="Built with Rust">
  <img src="https://img.shields.io/badge/GUI-egui%20%2F%20eframe-lightgrey" alt="GUI: egui / eframe">
</p>

SAS Planet Linux is an unofficial, community port of the SAS.Planet workflow to
Linux. It is a chartplotter-style application for viewing maps and charts,
working with offline chart packs, downloading map tiles for selected areas,
and connecting a GPS receiver for live navigation.

It is **not affiliated with SASGIS** or the original SAS.Planet project
([upstream](https://github.com/sasgis/sas.planet.src)).

## Features

- Multiple online map sources and overlays, plus offline chart packs
  (MBTiles read/write, OpenCPN-style export naming/metadata)
- Selection Manager: rectangular and polygon selections, visible-area and
  by-coordinates selections, tile download with progress/cancel, and export
  of the selection as an offline chart pack
- GPS/NMEA input for chartplotter use: USB serial receivers, UDP NMEA, and a
  built-in GPS simulator
- Marks, routes, tracks and POIs, with GPX/GeoJSON import/export
- SAS.Planet-style menu bar and toolbars, overview map, scale legend, Go-to,
  night mode, and full-screen mode
- Experimental vector chart sources (simplified rendering — see
  [Known parity gaps](#known-parity-gaps))

For step-by-step usage, see the [Rust user guide](docs/user-guide.md).

## Build and run

```bash
cargo run --release                       # uses ~/.config/sas-planet/config.toml
cargo run --release -- --gps-sim          # simulated NMEA receiver off Castle Point
cargo test
```

You will need a Rust toolchain; on some distributions you may also need the
usual X11/Wayland development libraries required by egui/eframe.

## How it fits together

```
src/geo        Web Mercator tile math (lon/lat ↔ pixels ↔ tiles, TMS rows, quadkeys)
src/storage    MBTiles reader/writer (offline chart packs, per-source caches)
src/sources    Map sources and tile-download worker threads
src/map        Viewport (pan/zoom), GPU texture cache, tile painting with
               lower-zoom fallback, GPS trail / vessel / placemark overlays
src/gps        USB serial auto-detect + baud probe, NMEA 0183 parsing, UDP NMEA,
               simulator, NMEA logging
src/ui         SAS.Planet-style menu bar, toolbar, zoom bar, overview map,
               scale legend, status bar, GPS panel, dialogs
src/app        Application state, input, config persistence
```

## The SAS.Planet workflow: Selection Manager

1. **Operations ▸ Selection Manager ▸ Rectangular Selection** (`Alt+R`), then
   drag a box on the chart. **Visible Area** (`Ctrl+Shift+Z`) selects what is
   on screen; **By Coordinates** takes W/S/E/N. Use **Navigate Map** in the
   same menu to return to ordinary map panning.
2. In the **Selection Manager** window pick the zoom range (defaults to the
   current zoom) and press **Download selection**. Tiles are fetched into the
   per-source cache in `~/.cache/sas-planet/<source>.mbtiles`, with progress,
   failure count and Cancel.
3. Type a title (e.g. `Cook Strait`), check the folder (`~/Charts`), press
   **Export selection** to create an offline chart pack in that folder.

`~/Charts` is an *output* folder. To look at an existing chart, use
**Operations ▸ Open Offline Map...**; nothing there is read automatically.

## Keys and mice

Drag to pan · wheel to zoom (around the pointer) · `+`/`-`/PgUp/PgDn zoom ·
arrows pan · `Home` fits the offline charts · `F11` full screen ·
`Ctrl+I` night mode · `Ctrl+G` Go to · `Ctrl+Alt+G` connect/disconnect GPS ·
`Ctrl+Alt+T` GPS track · `Ctrl+F5/F6/F7` Source mode
(Cache / Internet / Internet && Cache).

## Configuration

`~/.config/sas-planet/config.toml`: cache dir, export folder, start view, GPS
device/baud/UDP, and every View-menu toggle. Tiles downloaded from the internet
are cached as one MBTiles file per source in the cache dir. If you already
have a SAS.Planet `Maps` folder, set `general.maps_dir` to it to pick up
additional map definitions.

## Known parity gaps

Polygon selection and MBTiles export are implemented. Still to port from the
original: the remaining Selection Manager providers (Stitch, Generate, Delete,
Copy, and Marks), the original's other export formats, polyline selection,
selection-file import, cache-management mutations, cached-tile map controls,
projection selection, map/version cycling, animated/inertial movement,
navigation extras, sun/moon calculators, and search controls.

Some map sources from the original catalogue are temporarily disabled:
a live audit found their tile services no longer respond, and they are
being repaired one by one (see [WISHLIST.md](WISHLIST.md)). Other map
sources are experimental. In particular, the included vector chart
sources use a simplified renderer: they do not yet reproduce the full styling
of the original viewers, so chart appearance and labelling are approximate.
Existing toolbar groups can be shown or hidden from **View ▸ Toolbars**.

## Contributing

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) for how to
build, test, and submit changes, and for what to include in bug reports and
pull requests.

Ways to help, without writing code: report bugs, request features, improve the
documentation, and test builds and offline chart packs on different
distributions/hardware.

## Map data disclaimer

SAS Planet Linux is software only. Map and chart data displayed or
downloaded through it belongs to its respective publishers and is subject
to each provider's terms of use. The authors and distributors make no
warranty of any kind regarding the accuracy, completeness, or fitness of
any map or chart data, and accept no responsibility or liability for its
use. Nothing shown here is a substitute for official hydrographic charts
and publications, and **no map or chart in this app should be relied on
for navigation**. Choosing and using any particular source — including
commercial chart data and official hydrographic downloads — is entirely
the user's choice and responsibility. On first startup a wizard asks you
to choose a starting map and acknowledge this before anything is shown.

## License

GPL-3.0-or-later, like the original SAS.Planet. See [LICENSE](LICENSE).
