# Changelog

## Unreleased

- Added a Global Terra DEM RGB test overlay and corrected Aqua Maps parent-tile
  coordinate conversion. Identified the viewer's Aqua/Terra PBF endpoints and
  style metadata, and added selectable experimental vector chart sources with
  attribute-based chart colors and labels; the original Aqua source remains
  unchanged.
- Added editable Marks and direct-to navigation while removing Saved Views from
  the interface.
- Added persisted Routes and Tracks with semantic GPX import/export, route
  planning and progress, and separate timestamped Track recording.
- Added explicit nearby OpenStreetMap POI search through Overpass, with
  attribution, location disclosure, caching, and request/response limits.
- Added fresh-GPS Route starts, map-selected destinations, and drag-to-insert
  detour Waypoints; clarified that Routes are plans, Tracks are recorded
  history, and route legs are not automatically depth/hazard safe.
- Expanded Mark symbols with nautical pictograms for wrecks, anchorages,
  fishing, diving, surfing, moorings, marinas, fuel, reefs, lighthouses, and
  boat launches.
- Added Track split/simplify tools, Route-only GPX import/export, Mark-to-Route
  shortcuts, and offline POI search from user-loaded GeoJSON.
- Added import support for OpenCPN `navobj.xml` backups, including numbered
  backups, and export of supported navigation objects as OpenCPN-compatible XML.
- Added persistent, toggleable, read-only GPX layers with import and export,
  separate from editable navigation objects.
