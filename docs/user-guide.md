# sas-planet-rs user guide

This is the Rust/Linux user guide for the SAS.Planet-style workflows. It uses
the same menu names as the Pascal application where those workflows are
available, but documents the behavior of this port rather than promising
features that are still unavailable.

## 1. Start the application

From the repository, run:

```bash
cargo run --release
```

Useful startup overrides are:

```bash
cargo run --release -- --base esri_imagery --zoom 13 --center 176.21,-40.92
cargo run --release -- --gps-sim
```

The configuration is saved at
`~/.config/sas-planet/config.toml`. The default cache is
`~/.cache/sas-planet`; the default export folder is `~/Charts`.

## 2. The main window

The Rust app follows the Pascal layout:

- **Top menu**: Operations, View, Source, Maps, Layers, Marks, Navigation,
  POIs, GPS, Settings, and Help.
- **Main toolbar**: move, rectangular selection, split map/mark
  selectors, Go to, zoom, fit-to-offline-charts, full screen, and GPS status.
- **Zoom rail**: `+`, a vertical zoom slider, `−`, and the current zoom.
- **Map**: the selected base map, transparent overlays, GPS trail, vessel
  position, and marks.
- **Status bar**: zoom, tile activity, source attribution, cursor coordinates,
  scale, GPS status, and selection details.

### Toolbar groups

Use **View ▸ Toolbars** to show or hide the working toolbar groups. The
choices are saved in `config.toml`:

- **Main**: move, selection, Go to, zoom, fit, and full screen.
- **Zoom**: the left-side zoom rail.
- **Map**: the active base map and a secondary map-source manager.
- **Marks**: open the mark manager or use the arrow to add, manage, and open
  recent coordinates.
- **Navigation**: open Routes or Tracks, create a Route, and control Track
  recording.
- **GPS**: visible Connect, Track, and Follow states; the arrow opens GPS
  status, GPS Options, and track actions.
- **Sensors**: optional GPS/depth/heading status; unsupported sensors are
  shown explicitly as unavailable rather than silently empty.

Search, Search Results, elevation profile, and cached-tile time interval
toolbars remain disabled because their underlying workflows are not yet
implemented.

## 3. Choose a map and layers

### Base map

Open **Maps** in the menu or click the **Map** toolbar button. The secondary
Map Source Manager searches and groups all loaded sources. Choose one base map.
Built-in groups include Navionics, Google, Google Earth, Bing, ESRI, Yandex,
and other catalogue sources. **Settings ▸ Options ▸ Maps** configures the
SAS.Planet `.zmp` source folder; newly added definitions load after restart.

The current map can also be changed with a source hotkey when the source
definition provides one. The shortcut is shown beside the source name.

### Transparent layers

Open **Layers** or use the **Layers** combo box. Check one or more overlays,
such as OpenSeaMap seamarks, ESRI labels, Bing labels, or a catalogue layer.
Use the opacity slider in the Layers window to change transparency, or choose
**Hide All** to clear every overlay.

### Source mode

Use **Source** to control where tiles come from:

- **Cache**: use only the local per-source MBTiles cache.
- **Internet**: fetch from the provider and do not write new tiles to cache.
- **Internet & Cache**: use cached tiles first and cache successful downloads.

`Internet & Cache` is the normal mode for building an offline chart.

### Marine-provider request pacing

Navionics and C-MAP/Aqua Maps tile requests are serialized per provider with a
conservative 750 ms minimum interval. This applies across all Navionics tile
subdomains and the C-MAP/Global Terra Maps hosts, rather than treating each
hostname as a separate quota. HTTP 429 and 503 responses are retried up to
three times; numeric `Retry-After` headers are honored when present.

Garmin's public Navionics documentation requires an appropriate developer
access plan but does not publish a numeric tile-request allowance. The C-MAP
material audited here documents WMTS access and plan restrictions but likewise
does not publish a numeric quota. The Pascal source defaults to four
simultaneous connections and zero delay; that is a client default, not proof of
a provider allowance. The Linux port therefore fails closed and slows down
after provider throttling instead of guessing or bypassing a limit.

### Load SAS.Planet map definitions

Set `general.maps_dir` in `config.toml` to a SAS.Planet `Maps` directory:

```toml
[general]
maps_dir = "~/Chart Software/SasPlanet_GDAYII/SasPlanet/Maps"
```

The Rust loader adds safe deterministic `.zmp` definitions to Maps and
Layers, including nested groups such as GoogleEarth and Marine maps. Aqua Maps
is included through a dedicated translation of its two known URL branches.
Other definitions that need callbacks, random host selection, or unrelated
Pascal-script behavior are skipped rather than exposed as broken URLs.

## 4. Move around the map

- Drag with the mouse to pan.
- Choose **Operations ▸ Selection Manager ▸ Navigate Map** to return to normal
  map navigation after using a selection or measurement tool.
- Use the wheel or pinch gesture to zoom around the pointer.
- Use `+`, `−`, `PgUp`, and `PgDn` to zoom.
- Use the arrow keys to pan.
- Press `Home` or click **Fit** to fit registered offline charts.
- Open **Operations ▸ Go to...** or press `Ctrl+G` to enter WGS 84
  longitude, latitude, and zoom.
- Right-click anywhere on the map for:
  - **Go to here**, which recentres the chart;
  - **Navigate to here**, which sets a direct-to destination and draws a
    guidance line to it when a GPS fix is available;
  - **Drop anchor here...**, which starts an editable-radius anchor watch.
  The direct-to line is not an automatically routed or depth-safe course.
- Use **Navigate** in the Go to dialog to set a direct-to destination from
  manually entered coordinates. Use **GPS ▸ Drop Anchor at GPS Position** to
  start an anchor watch at the current valid GPS fix.
- Anchor alarms use fresh valid GPS fixes. The watch draws its radius on the
  map, shows the current distance in the status bar/window, and displays a
  persistent alarm when the vessel moves outside the configured radius.
- Use **Operations ▸ Distance Calculation** (`Ctrl+L`) or **Circle
  Calculation**, then click two points on the map. Distance shows metres or
  kilometres and bearing; Circle shows the radius. Press `Escape` or close
  the measurement window to return to map movement.
- Use the **Compass** button in the GPS toolbar, or **View ▸ Interface ▸
  Compass**, to show the on-screen compass. Its moving pointer is labelled
  **COG** because it uses GPS course over ground; it shows `NO GPS COG` when
  no fresh valid course is available.
- Use **View ▸ Zoom to Cursor** to switch pointer-anchored zooming.
- Use **View ▸ Lat/Lon Grid** to turn the geographic grid off, use automatic
  spacing, or force one-degree spacing. **View ▸ Tile Boundaries** outlines
  the visible XYZ tiles.
- Use **View ▸ Full screen** (`F11`) or **Hide Window Borders** (`Alt+F11`).
- Use **View ▸ Night Mode** (`Alt+N`, or `Ctrl+I`) for a dark/inverted view.

## 5. Make a selection

Selections are the starting point for downloading and exporting.

### Rectangle

1. Choose **Operations ▸ Selection Manager ▸ Rectangular Selection** or press
   `Alt+R`.
2. Drag across the map.
3. The Selection Manager opens when the drag finishes.

### Polygon

1. Choose **Operations ▸ Selection Manager ▸ Polygonal Selection** or press
   `Alt+P`.
2. Click each vertex.
3. Double-click or press `Enter` to close the polygon.
4. Press `Escape` to cancel the unfinished polygon.

Tiles touched by the polygon are included in a download or export.

### Other selection methods

- **Visible Area** / `Ctrl+Shift+Z`: select the current map viewport.
- **By Coordinates**: enter west, south, east, and north in WGS 84 degrees.
- **Last Selection** / `Ctrl+B`: restore the previous selection.
- **Edit Last Selection**: restore the last selection as a rectangle.
- **Clear**: remove the current selection in Selection Manager.

## 6. Download selected tiles

1. Create a selection.
2. Open **Selection Manager** and choose the **Download** tab.
3. Select the **Map/Overlay layer** to download.
4. Check the required zoom levels. **All**, **None**, and **Invert** control
   the checklist; each level shows its tile count.
5. Set **Source** to **Internet & Cache**.
6. Press **Download selection**.

The worker downloads tiles into:

```text
~/.cache/sas-planet/<source-id>.mbtiles
```

The window shows progress, failed tiles, bytes, and tiles per second. Use
**Cancel** to stop a running job. **Cache Manager ▸ Retry failed tiles**
clears the current failure suppression so the map can try them again.

## 7. Export an offline chart

The Rust port currently exports **MBTiles**, suitable for OpenCPN and other
MBTiles readers.

1. Download the selection first. Export reads the local cache; it does not
   fetch missing tiles.
2. Open Selection Manager and choose **Export**.
3. Enter a title and output folder.
4. Select the zoom levels.
5. Press **Export selection**.

The output name follows the SAS.Planet convention:

```text
Title.Source Name.Z12-Z14.mbtiles
```

The file includes bounds, center, zoom range, tile format, TMS scheme,
attribution, and base-layer/overlay metadata. The export window reports
progress and allows cancellation.

## 8. Open an existing offline map

Choose **Operations ▸ Open Offline Map...**, select an MBTiles file, and
choose the source it belongs to. The file is opened read-only and used as
offline coverage for that source.

The app does not automatically import every file in `~/Charts`. Register
files through this dialog when you want to inspect them. Registered files are
also listed in the optional Layers panel and Cache Manager.

### Import KML, GPX, and OpenCPN navigation backups

Use **Operations ▸ Open...** and select a KML, GPX, or OpenCPN `navobj.xml`
backup. Numbered OpenCPN backups such as `navobj.xml.1` are accepted too. KML
polygons become the current Selection Manager area and KML points become Marks.
GPX/OpenCPN waypoints become Marks, while `<rte>` and `<trk>` remain separate
persisted Route and Track objects. Object names, ordered points, Track
segments, and available timestamps are retained. Importing geometry does not
create, copy, or modify MBTiles cache files.

Use **Operations ▸ Export Navigation Objects... (GPX)** to export all current
Marks, Routes, and Tracks. Imported KML lines and areas are not included.
Choose **Operations ▸ Export OpenCPN NavObj backup... (XML)** to write the
supported Marks, Routes, and Tracks as a GPX-based `navobj.xml` file. Data
fields not represented by this app's navigation model or OpenCPN-only extensions
are not synthesized.

To keep a GPX file separate from editable navigation objects, select it in
**Operations ▸ Open...** and enable **Import GPX as a read-only layer**. Layers
remain grouped by source filename and can be shown/hidden, exported as GPX, or
removed from **Layers ▸ Manage layers...**. Removing a layer does not change its
source file. Exporting a layer writes its supported Marks, Routes, and Tracks
to one GPX file.

## 9. POIs, marks, routes, and tracks

### Marks

Use **Marks ▸ Add Mark**, the **Marks** toolbar arrow, or the map right-click
menu's **Add mark here…** action. A Mark stores explicit coordinates, a name,
description, category, and symbol; edit the fields before saving.
Marks are personal annotations such as fishing spots, rocks, or reefs. They are
not the same as searchable POIs such as fuel docks.
Choose a visual symbol independently from the category: Pin, Star, Cross,
Wreck, Anchorage, Fishing, Diving, Surfing, Mooring, Marina, Fuel, Reef,
Lighthouse, or Boat launch. Older or unrecognized imported symbols are retained
and shown with a Pin fallback.
The **Marks Manager** lists saved points and lets you jump to, navigate to, or
delete them. **Navigate to Mark** sets a temporary direct-to destination; it
does not change the Mark.

**Show Mark Names** hides or shows Mark labels without hiding the symbols.
Existing Marks remain visible after upgrading from the legacy `placemarks`
configuration key.
The live GPS trail remains a separate temporary display. Imported GPX waypoints
and recorded points are not silently merged into it.

### POIs

Use **POIs ▸ Search nearby…**, the **Navigation** toolbar's **POIs** button, or
right-click the chart and choose **Search POIs near here…**. Choose the chart
center, a fresh GPS position, or the clicked point; select a category, radius,
and optional name filter. Searches are explicit: nothing is sent until you
press **Search Overpass**.

The **Data source** selector also offers **Local GeoJSON**. Expand **Local
GeoJSON places**, enter a file path, and choose **Load**. The app accepts a
GeoJSON `FeatureCollection` with named `Point` features; it reads names from
`name` or `title`, and categories from `category`, `type`, `kind`, `amenity`,
`leisure`, or `shop`. Files are limited to 10 MB and 50,000 features. An
optional top-level `name` and `attribution` are shown with results. Searching
uses the loaded dataset on this device only; it sends no query or location over
the network. The file path is saved in the app config, but the data file is not
copied or modified. Use **Clear dataset** to forget the loaded file, or
**Forget saved path** if the configured file can no longer be loaded.

Raster MBTiles contain chart images, not searchable place records, so they
cannot be used as a local POI index. A user-provided GeoJSON file is the current
offline source.
When a large local search has more than 500 matches, the window shows the
nearest 500; narrow the radius, category, or name filter to find other places.

The search sends the displayed center rounded to five decimal places, the
radius, requested OpenStreetMap tags, and optional name filter to the FOSSGIS
Overpass service at `overpass-api.de`. Its operator also receives your IP
address and normal request metadata. This is a one-time disclosure per search,
not a continuous GPS feed. The app serializes searches, enforces a 15-second
minimum interval, pauses 30 seconds after HTTP 429/406, caches identical
successful queries for 15 minutes, and applies an 80-request/8.96 MB rolling
24-hour budget per running process. Restarting resets this local safeguard; it
is not a shared server quota.

Results show distance and bearing and can be shown on the chart. OpenStreetMap
results may be incomplete or out of date and are not marine navigation advice;
the search window credits **© OpenStreetMap contributors · ODbL** and links to
the source and licence details. For local results, check the dataset's
attribution and licence. Selecting or viewing a POI does not create a Mark;
choose **Save as Mark…** and then confirm the Mark form to save it. The app
keeps no POI result database.

See [Overpass POI source policy](overpass-poi-source-policy.md) for coverage,
attribution, request limits, licensing, and location disclosure details.

### Routes and tracks

A **Route** is a planned sequence of waypoints. A **Track** is recorded GPS
history. A Mark can be copied into a Route as a waypoint, while **Navigate to
Mark** is a single direct-to destination rather than a Route.

Use **Navigation ▸ Create Route** to start a planned Route. When a fresh valid
GPS fix is available, it becomes the first Waypoint (`Start (GPS)`); click the
chart to add the destination and any intermediate Waypoints. Without a fresh
fix, the first chart click supplies the start. The map context menu offers
**Create Route from GPS to here** when a fresh fix is available, or
**Create Route starting here** otherwise.

While creating or editing a Route, drag a Waypoint to reposition it, or drag a
leg to insert a detour Waypoint between its endpoints. Use **Undo last**, edit
names or coordinates in the builder, copy Marks as Waypoints, and finish with
**Finish Route** or Enter. Escape cancels the draft. Route legs are straight
lines between Waypoints: this is manual planning, not automatic hazard,
land, or depth avoidance. Check the chart and other navigation data before
using a Route.

The Routes Manager can edit, reorder, reverse, rename, and delete Routes.
**Navigate** activates one and follows its current leg using fresh GPS fixes;
it reports bearing, distance, and a speed-based ETA where available. **Navigate
to here** and **Navigate to Mark** remain separate temporary direct-to
destinations and do not create or modify a saved Route. A Track remains
recorded GPS history, not a planned Route.

In the Marks Manager, use **Add to Route…** to copy a Mark into a new Route or
append it as a Waypoint to an existing Route. This copies the Mark's annotation
and coordinates; it does not remove or change the original Mark. The Routes
Manager also offers **Import Routes from GPX…** and a per-Route **Export GPX…**
action. These are Route-only operations; the general KML/GPX import and bulk
navigation-object export remain available from **Operations**.

To record history, open **GPS Status** or **Navigation ▸ Start Track recording**
and provide a name. Recording requires a fresh GPS fix. Stop to save the Track;
GPS outages create segment breaks instead of drawing a false connecting line.
Live recording retains the most recent 10,000 points, matching the Pascal
recorder's saved-history limit.
The Tracks Manager can show or hide, rename, delete, inspect statistics, and
explicitly convert a Track to a Route. The saved Track sessions remain separate
from the live GPS trail. Open **Track tools…** on a saved Track to split it
after a chosen point or simplify its geometry with a metre tolerance. Splitting
preserves each side's metadata and segment gaps; simplification runs per
segment and keeps its endpoints and retained point metadata. Stop recording
before editing the Track currently being recorded.

## 10. GPS and NMEA

Open **GPS ▸ Options** to select:

- a serial device, or `Auto` for the first detected USB serial device;
- a baud rate, or `Auto` to probe common NMEA rates;
- an NMEA-over-UDP port;
- automatic connection and NMEA logging.

Then use:

- **GPS ▸ Connect to GPS Receiver** / `Ctrl+Alt+G`;
- **GPS ▸ Listen on UDP...** for network NMEA;
- **GPS ▸ Show GPS Trail** / `Ctrl+Alt+T`;
- **Navigation ▸ Start/Stop Track recording** for named persistent sessions;
- **Navigation ▸ Tracks Manager** to inspect saved sessions;
- **GPS ▸ Follow GPS Position** or **Centered GPS Position**;
- **GPS ▸ Add Mark** / `Ctrl+Alt+S`;
- **GPS ▸ Clear GPS trail** to clear the in-memory display trail;
- **GPS ▸ GPS Status** to inspect fix, speed, course, altitude, satellites,
  HDOP, sentence counts, and errors.

The simulator is available with `--gps-sim` or from the GPS status window.
When enabled, valid NMEA sentences can also be sent to a connected receiver
from the **Send NMEA** field. Logs are written under the configured cache
parent in `sas-planet-logs`.

### Options

Open **Settings ▸ Options** for the themed General, Maps, GPS, and Interface
pages. The GPS page links to the detailed **GPS Options** window and also
contains the anchor-watch radius. Day and night modes use the same settings
layout and controls.

## 11. Configuration

The main settings are stored in TOML:

```toml
[general]
cache_dir = "~/.cache/sas-planet"
export_dir = "~/Charts"
base_source = "navionics"
center = [176.22, -40.913]
zoom = 11.0
workers = 3

[navionics]
units = "metres"
safety_depth = 2.0
ugc = true
```

The application persists UI toggles, overlays, Marks, GPS settings, and
explicitly registered offline packs. Legacy Saved View data remains readable
in configuration but is no longer shown or drawn on the map. Use
**Settings ▸ Save settings** after changing settings that should be saved
immediately.

## 12. Shortcut reference

| Shortcut | Action |
| --- | --- |
| `PgUp`, `+` | Zoom in |
| `PgDn`, `−` | Zoom out |
| Arrow keys | Pan |
| `Home` | Fit offline charts |
| `F11` | Full screen |
| `Alt+F11` | Toggle window borders |
| `Ctrl+G` | Go to coordinates |
| `Ctrl+L` | Distance measurement |
| `Ctrl+I` / `Alt+N` | Night mode |
| `Ctrl+Alt+G` | Connect or disconnect GPS |
| `Ctrl+Alt+T` | Show or hide GPS track |
| `Ctrl+Alt+S` | Add a mark at a valid GPS fix |
| `Ctrl+Shift+Z` | Select visible area |
| `Alt+R` | Rectangular selection |
| `Alt+P` | Polygonal selection |
| `Ctrl+A` | Select visible area |
| `Ctrl+B` | Restore last selection |
| `Ctrl+F5` / `Alt+C` | Cache mode |
| `Ctrl+F6` / `Alt+I` | Internet mode |
| `Ctrl+F7` / `Alt+B` | Internet & Cache mode |

## 13. Pascal features not yet available in the Rust app

The Pascal menu still contains options that are intentionally disabled in the
Linux port. They include polyline selection, Stitch/Generate/Delete/Copy
Selection Manager tabs, non-MBTiles export formats,
cache deletion/maintenance, projection
selection, map/version cycling, zoom animation, inertial movement, navigation
and sun/moon tools, search, path/polygon marks, marks databases, and the
Pascal Script IDE.

Disabled menu entries are shown so the Pascal workflow remains recognizable;
they are not claims that those operations work in Rust.

The enabled menu actions were audited against their handlers. **Operations ▸
Open...** imports KML/GPX geometry without modifying tile caches; KML areas
become a selection, while points and GPX tracks are displayed on the map.
**Open Offline Map...** is the working MBTiles path. Help links open externally, while
**Help ▸ Update instructions** reports the current source-build update path
instead of claiming that an automatic updater exists.
