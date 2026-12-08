# Tasks

- [x] 1. Reproduce the photographed menu hierarchy and SAS.Planet shortcuts.
- [x] 2. Render Maps and Layers as nested, ordered submenus and regroup built-in sources.
- [x] 3. Extend safe `.zmp` URL loading, enable the local map catalogue, and deduplicate sources.
- [x] 4. Add regression tests, update README, and run formatting, tests, and clippy.
- [x] 5. Match Pascal action labels and shortcuts for the photographed Operations/View menus.
- [x] 6. Add map hotkeys and a Map/Overlay layer choice to Selection Manager.
- [x] 7. Match the Selection Manager provider tabs while keeping unsupported operations clearly disabled.
- [x] 8. Make nested menus open on hover like SAS.Planet.
- [x] 9. Keep global satellite providers available and add Google Earth imagery/terrain entries.
- [x] 10. Audit Rust actions and Selection Manager providers against the Pascal handlers and record remaining parity gaps.
- [x] 11. Convert the current Pascal-style user workflows into a Rust/Linux user guide.
- [x] 12. Add persistent visibility controls and working actions for the Rust toolbar groups.
- [x] 13. Audit every menu dropdown and disable misleading actions while preserving working workflows.
- [x] 14. Implement distance/circle measurement tools and geographic grid/tile-boundary display.
- [x] 15. Import KML/GPX geometry without modifying existing MBTiles caches.
- [x] 16. Improve light and dark zoom-rail readability and slider contrast.
- [x] 17. Audit and pace Navionics and C-MAP/Aqua Maps requests, including 429 recovery.
- [x] 18. Reduce zoom-rail control sizing and center the vertical slider.
- [x] 19. Compact the zoom rail by one third and force the slider track to the rail center.
- [x] 20. Replace the left-aligned vertical slider paint area with a fixed centered interaction slot.
- [x] 21. Add map context-menu direct navigation and an editable GPS anchor watch alarm.
- [x] 22. Implement the Option B toolbar with split map, Favorites, Bookmarks, and GPS actions.
- [x] 23. Add themed map-source, Options, manager, GPS settings, and Sensors workflows.
- [x] 24. Replace unsupported toolbar glyphs with theme-aware vector icons.
- [x] 25. Cancel stale source requests and identify base-map versus layer errors.
- [x] 26. Clarify Saved Views, Marks, Tracks, and Routes; add coordinate-based map marks.
- [x] 27. Add scrolling to the expanded Map Sources list while keeping its footer controls visible.
- [x] 28. Move map navigation into Selection Manager as “Navigate Map” and remove duplicate Move/Rect/zoom toolbar controls.
- [x] 29. Add restrained semantic icon colors that remain legible in day and night themes.
- [x] 30. Keep the overview map above the status bar with a responsive bottom inset.
- [x] 31. Add an optional on-screen COG compass with a GPS toolbar toggle.
- [x] 32. Define the navigation-object vocabulary and create the navigation-objects specification.
- [x] 33. Distinguish searchable POIs from user-created Marks in the navigation-object model.
- [x] 34. Decide to remove Saved Views and support direct navigation from Marks.

## C-MAP Chart Explorer endpoint verification

- [x] Locate the installed five C-MAP `.zmp` profiles and record their current URL templates and Referer setting.
- [x] Review available C-MAP community reports and public terms relevant to tile caching and redistribution.
- [x] Compare the cached SeaFloor request with the working installed endpoint; retain `shaded_relief` pending a fresh-request comparison.
- [x] Add separate, two-connection CMT test profiles for the observed HRB and SeaFloor URL families without replacing the installed sources.
- [ ] Capture the live tile requests and headers for 4D, 4D Extra, BasicHBR, and SeaFloor; Basic is the active baseline.
- [x] Test the CMT profiles in SAS.Planet; keep both alongside the original profiles. User confirms the SeaFloor CMT profile renders depth and chart details over shaded-relief bathymetry.

## Navionics Garmin MCV endpoint experiment

- [x] Add a separate selectable `Navionics MCV (test)` source from the captured tile route and chart options, initially omitting its token.
- [x] Add a URL-construction test for the captured tile coordinates and token-free query.
- [x] Route MCV requests through the existing Navionics request throttle.
- [x] Replace the app icon's white/transparent exterior with its existing navy background color.
- [x] Record the follow-up Garmin viewer capture: the existing `tile*.navionics.com/viewer/api/v1/tile` route returned HTTP 200 with `image/png` and a four-hour cache; `layer=1`, `sa=true`, `ugc=false`. Authentication values were not recorded.
- [x] Test the token-free MCV request; HTTP 401 confirms the endpoint requires a token.
- [x] Read an optional MCV token from `SAS_PLANET_NAVIONICS_MCV_TOKEN` and redact it from request errors.
- [x] Update the MCV test host to the observed `mcv3` subdomain after a tokened tile returned HTTP 200; token value omitted.
- [ ] Verify a live MCV render using a fresh local token; do not commit or log the token.

## Aqua Maps and Global Terra diagnostics

- [x] Correct Aqua Maps zoom-offset coordinates: C-MAP receives the parent XYZ tile, and Global Terra receives the parent tile with a TMS row.
- [x] Add a regression test for the Aqua Maps coordinate conversion that produced an out-of-range Global Terra X value.
- [x] Add a separately selectable `Global Terra DEM RGB (test)` overlay using the stable `/dem` redirect endpoint and captured Origin/Referer; do not store its temporary signed redirect URL.
- [x] Pace Global Terra requests independently from C-MAP requests.
- [x] Confirm the legacy high-zoom `GetMyPNG.php` route still returns 404 with valid coordinates; keep the raw `/dem` source separate from the styled Aqua Maps branch.
- [x] Identify the current stable Planis vector-tile URL/signing path and its style metadata before adding PBF rendering.
  - The supplied Terra Map chart-viewer embeds `globalterramaps.com/MBViewerNew.html?layer=1`, which resolves to `/viewer/?layer=1`.
  - Terra Map's `styleTerra.json` uses `/pbf/terra`; its Aqua style uses `/pbf/aqua`. Both define XYZ Planis tiles at zooms 0–5 and TMS composite tiles at zooms 8–14.
  - A sampled `/pbf/terra` request redirected to a temporary DigitalOcean PBF object and returned HTTP 200; the signed redirect URL was not retained. The sampled high-zoom `/png` tile returned 404.
  - PBF tiles are still not renderable by the app's PNG/JPEG-only decoder; do not replace the failed raster URL with PBF until vector styling/rendering is implemented.
