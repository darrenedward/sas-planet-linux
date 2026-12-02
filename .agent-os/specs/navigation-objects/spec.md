# Navigation objects: POIs, marks, tracks, and routes

## Problem

The application currently exposes marks and a live GPS trail, but the
user-facing model does not yet clearly distinguish a searchable point of
interest, a personal chart annotation, recorded movement, a planned sequence
of navigation points, and a single direct-to destination. OpenCPN uses these
distinctions consistently through its Route & Mark Manager and GPX workflows.

This specification defines the vocabulary and workflows before the Rust
implementation is expanded.

Implementation checkpoints: Phases 3–5 in commit `bc9b3a6`; Phase 6 in commit
`cb0aea6`; Phase 7 in commit `940c3d7`; Phase 8 in commit `be22bea`; Phase 9 in
commit `61adfbd`.

## Domain model

### POI

A searchable place from chart or place data, such as a fuel dock, marina, shop,
repair facility, anchorage, or other service. POI search answers questions such
as “where is the nearest fuel dock?” and ranks matching results by distance or
map context.

POIs are data-backed search results, not automatically personal annotations.
The user may explicitly save a POI as a Mark when they want to retain it or
add personal notes.

Current implementation:

- Nearby online searches query OpenStreetMap through the FOSSGIS Overpass
  endpoint. Users may also load a local GeoJSON `FeatureCollection` of named
  Point features for offline search. Raster MBTiles remain non-searchable.
- Search is explicit. Results remain source-owned and ephemeral; the user must
  explicitly save one as a Mark. Online request disclosure and limits are
  documented in `docs/overpass-poi-source-policy.md`; local searches send no
  query or location over the network.

### Mark

A user-created chart annotation at explicit coordinates, such as a fishing
spot, rock, reef, anchorage, or other place the user wants to remember. A Mark
can have a name, description, category, and symbol. It does not imply travel
history or an ordered navigation plan.

Current implementation:

- Stored in the canonical `Config.marks` collection; the old `placemarks`
  config key remains readable.
- User-facing labels are **Marks**.
- Supports map right-click creation, coordinate editing, jump-to, direct-to
  navigation, edit/rename, delete, optional descriptions, categories, symbols,
  and independently toggleable labels.
- The symbol picker includes Pin, Star, Cross, Wreck, Anchorage, Fishing,
  Diving, Surfing, Mooring, Marina, Fuel, Reef, Lighthouse, and Boat launch.
  Category and symbol remain independent; unrecognized imported symbol IDs are
  preserved and displayed with a Pin fallback.
- Imported GPX waypoints and KML points become Marks; GPX waypoint names,
  descriptions, symbols, categories, and timestamps are retained.

### Direct-to destination

A temporary navigation target created by choosing **Navigate to Mark** or
**Navigate to here**. It contains one destination and does not create, reorder,
or modify a Route, Track, POI, or Mark.

### Track

An ordered record of where the vessel has travelled. Each Track Point should
preserve position and, when available, timestamp, speed, course, and related
GPS data.

A Track is historical evidence. It is not a route merely because it contains
many points. Converting a Track into a Route must be an explicit operation.

Current implementation:

- The live GPS trail remains a bounded in-memory display.
- Imported GPX Tracks persist independently, including ordered points,
  timestamps, optional elevation/speed/course, and segment boundaries.
- Named live recording is separate from the temporary trail; sessions persist
  positions, available timestamps/speed/course, and gap segments. Live
  recording retains its latest 10,000 points, matching the Pascal recorder's
  saved-history limit.
- The Tracks manager supports visibility, rename, delete, statistics, GPX
  export, split and simplify tools that preserve segment boundaries/endpoints,
  and explicit Track-to-Route conversion.

### Route

An ordered plan made from two or more Waypoints. A Route represents intended
future travel and may be edited, activated, deactivated, reversed, or
navigated one waypoint at a time.

Current implementation:

- Imported GPX Routes persist as Route objects with ordered Waypoints and are
  drawn independently from Tracks.
- Route building, editing/reordering/reversal, Mark-to-Waypoint copying,
  activation, current-leg metrics, and completion status are available.
- The Marks manager can start a new Route from a Mark or append the Mark to an
  existing Route without changing the original Mark.
- The Routes manager supports Route-only GPX import/export alongside the
  existing bulk navigation-object interchange.
- Starting a Route seeds its first Waypoint from the latest fresh GPS fix when
  one is available; without one, map clicks define the Route manually.
- While building or editing, dragging a Waypoint repositions it and dragging a
  Route leg inserts a detour Waypoint between that leg's endpoints. This is
  manual geometry editing, not automatic hazard/depth avoidance.

### Waypoint

A point belonging to a Route and having an order within that Route. A Mark may
be copied into a Route as a Waypoint, but the independent Mark remains a
separate object unless the user explicitly removes it.

## User-facing organization

### Toolbar

Keep the existing Places group for **Marks**. Add a direct-to action to the
Mark manager and mark context menu.

Add a Navigation group when Route and Track management is implemented:

- **Routes**
- **Tracks**
- **Start/Stop Track**
- **Active Route** or **Navigate Route**

The Compass remains in the GPS group and reports GPS course over ground unless
a true heading source is available.

### Menus

Use these labels consistently:

- **POIs**: Search nearby; Search chart places; Save as Mark.
- **Marks**: Add Mark; Manage Marks; Show Mark Names.
- **Navigation**: Navigate to Mark; Create Route; Manage Routes; Activate
  Route; Cancel Route.
- **GPS**: Show Track; Start/Stop Track; Clear Track.

Do not use **Favorites**, **Bookmarks**, or **Placemarks** as user-facing
names. Use **POI** for searchable place data and **Mark** for a personal
annotation. Internal compatibility names may remain until storage migration is
complete.

### Map interactions

- Right-click **Add Mark Here** creates an independent Mark.
- Selecting a searchable POI shows its details and offers **Save as Mark**;
  viewing a POI does not silently create a Mark.
- **Navigate to Mark** creates a direct-to destination without changing the
  Mark.
- **Create Route** enters route-building mode and starts at the latest fresh GPS
  position when available; otherwise the first map click supplies the start.
- Clicking the map in route-building mode adds an ordered Waypoint.
- Dragging a Route Waypoint repositions it; dragging a Route leg inserts a
  detour Waypoint in sequence.
- Route legs remain straight between Waypoints; the user must verify chart,
  depth, and hazard information independently.
- An existing Mark may be selected as a Route Waypoint.
- Finish, cancel, undo, and remove-waypoint actions must be explicit.
- Activating a Route selects the next Waypoint and exposes route progress.

## Persistence and interchange

The target storage model should contain separate collections for:

- Marks
- Tracks
- Routes and their ordered Waypoints

Existing `favorites` and `placemarks` configuration entries must remain
readable during migration. The legacy `favorites` collection is not part of
the target navigation model and should be removed from the user-facing UI;
existing data must not be silently reinterpreted as Marks or Routes.

Searchable POI records remain owned by their source; only explicitly saved
POIs become persistent Marks.

GPX interchange must preserve source semantics:

- Marks and standalone waypoints use `<wpt>`.
- Route Waypoints use `<rtept>` inside `<rte>`.
- Track Points use `<trkpt>` inside `<trk>`.
- GPX export is available from **Operations ▸ Export Navigation Objects**.
- Export preserves object names, descriptions, point order, coordinates,
  timestamps, and Track segment boundaries. Elevation and the app's speed/course
  extension values are preserved where available.
- OpenCPN `navobj.xml` and numbered `navobj.xml.N` backups are GPX-based
  navigation backups. Import them as editable navigation objects and allow a
  route-only import to extract only their Routes.
- Export supported navigation objects as a GPX 1.1 XML `navobj.xml` file with
  OpenCPN's and Garmin's extension namespaces. OpenCPN-only fields not modeled
  by SAS.Planet RS are not synthesized.
- GPX may also be imported as a named read-only layer. Layer visibility and
  membership persist independently of editable Marks, Routes, and Tracks.
  Exporting a layer writes its supported contents to one GPX file.

Import must not silently turn Tracks into Routes or Routes into Tracks.
Export must preserve names, order, timestamps, and coordinates where available.

## Planned manager capabilities

### Legacy Saved Views

The Saved Views menu, toolbar, manager, creation flow, and map overlay have been
removed. Legacy favorite data remains readable and is not converted into Marks
or Routes.

### Marks manager

- List, add, edit, rename, open, and delete Marks.
- Show coordinates, descriptions, categories, and symbols.
- Add a selected Mark to a new or existing Route.

### POI search

- Search chart/place data by name and category.
- Search a user-loaded local GeoJSON dataset offline, with source attribution.
- Find nearby POIs such as fuel docks.
- Show distance and bearing from the current position or map center.
- Open the POI on the map.
- Explicitly save a POI as a Mark with optional personal description.
- Search requests identify the center, radius, category tags, and optional
  name filter; no location is sent until the user starts a search.
- Visible OpenStreetMap attribution and source/licence link accompany results.

### Tracks manager

- Start and stop named recording sessions.
- Show/hide, rename, delete, and export.
- Display distance, duration, average speed, and point count.
- Split or simplify a Track.
- Convert a Track to a Route explicitly.

### Routes manager

- Create, edit, reorder, reverse, rename, and delete Routes.
- Add existing Marks or new Waypoints.
- Activate/deactivate a Route.
- Show current leg, bearing, distance, ETA, and completion state.
- Export and import GPX without changing Track semantics.

## Acceptance criteria

1. The UI never describes a searchable POI as a personal Mark unless the user
   explicitly saves it.
2. The UI never describes a recorded Track as a Route.
3. A Mark created by right-click stores the clicked coordinates, name,
   description, category, and symbol.
4. **Navigate to Mark** creates a single direct-to destination without
   mutating the Mark.
5. Route-building mode creates ordered Waypoints and does not mutate the
   original Marks unless the user explicitly requests it.
6. Track recording preserves historical GPS points separately from Routes.
7. GPX import/export preserves `<wpt>`, `<rte>/<rtept>`, and `<trk>/<trkpt>`
   semantics.
8. Existing Marks remain readable after the new model is added.
9. Viewing or selecting a POI never creates or modifies a Mark.
10. POI requests are explicit, bounded, source-owned, attributed, and report
    the location data sent to the selected provider.
11. OpenCPN navigation backups import and export without conflating Tracks,
    Routes, or Marks.
12. GPX layer import, visibility, removal, and export remain separate from
    editable navigation objects.
13. A new Route starts at a fresh valid GPS fix when available, otherwise keeps
    the manual map-click start workflow; **Navigate to here** remains a separate
    direct-to destination.
14. In a Route draft, dragging a Waypoint moves it and dragging a leg inserts a
    detour Waypoint in the correct order without changing Marks or Tracks.
15. Route editing is described as manual; the app does not imply that it
    calculates safe-water, depth-aware, or hazard-avoiding geometry.
16. Mark categories remain independent from visual symbols; existing and new
    symbol IDs are retained, and unknown imported IDs display with a safe
    fallback rather than being rewritten.
17. Track tools preserve Track metadata, per-segment boundaries, and endpoints;
    Route-only GPX operations leave Marks and Tracks unaffected; local POI
    searches use only the loaded GeoJSON file.

## Non-goals

- Autopilot control or sending routes to external hardware.
- Automatic land/depth-safe routing.
- A POI search provider is not assumed; provider coverage and freshness must be
  shown rather than implied.
- AIS, weather routing, tides, or current prediction.
- Replacing a personal Mark with an automatically imported POI.
