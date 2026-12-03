# Settings and helm usability — reference ideas

## Status

Exploratory catalog only. These ideas are drawn from OpenCPN and QtVlm
configuration screenshots. They are not approved implementation requirements.
Review the remaining QtVlm references before deciding scope or priorities.

Reference project: [QtVlm](https://github.com/nohal/qtVlm).

## Product direction

Use other marine applications as sources of interaction ideas, not as a
checklist to reproduce. Prefer settings that improve SAS.Planet's existing map,
GPS, Marks, Routes, Tracks, and anchor-watch workflows. Keep controls
progressively disclosed and avoid settings for capabilities the app does not
yet provide.

## User-highlighted priority

The most compelling idea so far is a shared onboard workspace: a laptop at the
chart table acts as the hub, while a waterproof tablet on deck connects over
the boat's local network and sees the same available maps, navigation objects,
and live navigation state. This is a product priority for further discovery,
not yet an implementation commitment.

## Existing SAS.Planet settings and capabilities

The current Options dialog has General, Maps, GPS, and Interface tabs. Existing
preferences include zoom-to-cursor, lower-zoom fallback, status bar, overview
map, scale legend, compass visibility, night mode, map overlays and opacity,
GPS follow/centering, and toolbar visibility. GPS connection options are
available separately.

Avoid cataloging these existing controls as new features. Some may later benefit
from clearer grouping or more discoverable controls.

## Candidate ideas captured so far

### Display, units, and position formats — OpenCPN references

- Add global display preferences for distance, speed, depth, and temperature
  units; coordinate formatting; and UTC versus local time.
- Consider coordinate formats such as decimal degrees, degrees/minutes, and
  degrees/minutes/seconds, applied consistently to readouts and coordinate
  entry.
- Consider a coherent nautical versus metric distance/speed preset, while
  allowing depth and height units to remain independently selectable.
- Consider a date-order preference (day/month versus month/day) separately
  from the UTC/local time preference.
- Distinguish true from magnetic bearings only when a reliable magnetic
  variation source is available, and identify that source.
- Keep coordinates and measurements in canonical units internally; apply
  preferences only when displaying or entering values.
- Treat temperature-unit controls as useful only when SAS.Planet displays
  temperature data from a supported source.

### Localization and tabular export — QtVlm Units and Language reference

- Consider language selection and locale-aware number/date formatting as a
  future localization feature, not as a translation-only dropdown.
- If a tabular CSV export workflow is added, consider user-selectable decimal
  and field separators, UTF-8 BOM, and whether to include all columns.
- Do not add CSV-specific settings before there is a CSV export workflow.

### Navigation defaults — OpenCPN references

- Consider a default boat speed for ETA estimates.
- Consider configurable Route arrival radius, advance-on-arrival behavior, and
  whether an active Route should be restored at startup.
- Consider configurable quick-action behavior for adding a destination/Mark or
  creating and activating a Route, while preserving the distinction between
  Marks, Route Waypoints, and direct-to destinations.
- Consider optional completion feedback for lengthy Route operations, without
  adding disruptive sounds to routine edits.
- Consider defaults for Mark/Waypoint symbols and Mark visibility by zoom.
- Treat these as preferences for existing navigation workflows, not as a
  commitment to add AIS or autopilot behavior.

### Route fields and calculations — QtVlm Routes reference

- Consider user-defined Route/Waypoint fields only if a concrete use case
  emerges. Any calculated or accumulated field needs documented units,
  precision, and calculation semantics.
- Defer polar-file fields, rain-based route comparison, sail-change POIs, wind
  arrows at route points, and routing-optimization formulas; these depend on
  weather-routing or sailing-performance capabilities not currently present.

### Alerts — OpenCPN references

- Add an optional sound for the existing anchor-watch alarm, with a sound
  selector and test action.
- Retain the visible alarm and make audio optional; future alarm types should
  only be added when SAS.Planet supports the corresponding feature.

### Map and source organization — OpenCPN references

- Consider user-defined groups or presets for combinations of map sources and
  overlays. SAS.Planet already groups sources and supports overlays; saved
  combinations would be the new capability.
- Consider improving source-folder refresh and offline-chart organization if
  users need a clearer equivalent to chart-directory scanning and chart groups.
- Keep ENC/vector chart styling, tide datasets, and chart-catalog downloads
  capability-dependent; SAS.Planet currently focuses on raster map sources and
  tile downloads.

### Connectivity — OpenCPN references

- Consider advanced NMEA data priorities and filtering if users need to combine
  multiple GPS/sensor inputs.
- Keep connection controls scoped to supported input/output workflows; do not
  copy AIS or ship-network settings without those capabilities.

### Multi-device NMEA — QtVlm NMEA connections references

- Treat multiple independently configured input devices as a high-value
  candidate: serial and supported network sources should be enableable and
  diagnosable separately. The current SAS.Planet GPS configuration describes
  one serial device or one UDP port.
- If multiple sources are supported, allow choosing primary and fallback
  sources per data class (for example position, COG/SOG, heading, and depth),
  with a configurable stale-data timeout. Show which source supplied each
  value and make failover visible; do not silently combine conflicting readings.
- Consider raw NMEA inspection and timestamped local capture/replay for
  troubleshooting. Keep capture user-controlled and local.
- Keep input and output configuration separate. NMEA output over supported
  serial/network channels, sentence filtering, and active-Route waypoint
  transmission are future candidates, disabled by default and requiring
  explicit safety review. Do not imply autopilot control.
- Consider per-sensor smoothing or calibration only for supported readings.
  Keep smoothing presentation-only unless separately specified; never alter
  recorded GPS fixes or Track history.
- Defer direct NMEA 2000/CAN access and proprietary instrument bridges until
  hardware support and a concrete user need are established.

### Local companion clients — QtVlm Companion reference

- Use one onboard SAS.Planet station as the authoritative local hub, with
  tablets or phones connecting over the boat's Wi-Fi. Target a common workspace:
  clients should see the host's available maps, shared Marks/Routes/Tracks, and
  current GPS/instrument state without each device connecting to physical
  instruments.
- Clarify which data is live-streamed, which is stored/shared, and whether
  clients may edit shared navigation objects. A read-only first version is
  acceptable, but should not be described as full bidirectional synchronization.
- Keep this distinct from NMEA output: NMEA forwarding shares supported
  sentences, while a companion protocol can provide selected app-level values
  and screens/actions.
- QtVlm's Companion documentation describes a connected client that receives
  roughly 30 selected values and offers Chart, Anchor, Waypoint, and Race Start
  screens. It requires the host to be running with acquisition or simulation
  active and Companion output enabled; it is not evidence that every host
  setting, dataset, or application state is mirrored.
- For SAS.Planet, consider starting with read-only telemetry, active-Route
  progress, and anchor status. Show connection state, source/freshness, and
  stale/disconnected status. Add client-initiated actions only as a separately
  permissioned phase.
- Treat the hub as three separate services with separate rules: live sensor
  telemetry, user-owned navigation objects (Marks/Routes/Tracks), and map tiles.
  Start read-only; define ownership and conflict handling before allowing
  clients to edit shared navigation objects.
- SAS.Planet already downloads map tiles and stores per-source MBTiles caches.
  Consider serving cached/offline tiles to connected clients so a central
  station can provide map coverage to tablets. Live tile proxying and
  redistribution of cached tiles are separate decisions: verify each provider's
  terms, attribution, cache limits, and request pacing before enabling them.
- Make clear which map sources and areas are available offline. A connected
  client must not mistake a missing tile or disconnected host for current
  coverage.
- Require explicit local-network enablement and trusted-client pairing or
  authentication. Bind to an intended interface, avoid WAN exposure by
  default, and protect shared GPS/navigation data as well as any map service.
- Provide reconnect behavior and clear host-unavailable messaging; clients
  must not present stale values as live data.
- Before implementing a QtVlm-compatible client or protocol, inspect its source
  and verify framing, message schema/direction, session behavior, and supported
  client actions. Screenshots and the Companion guide establish product
  behavior, not implementation-level API compatibility.
- Reference: [QtVlm Companion documentation](https://download.meltemus.com/qtvlm/companion_documentation_en.pdf).

#### Static review of the installed QtVlm binary

The reviewed Linux ELF is `/home/curryman/Downloads/qtVlm/qtVlm`
(SHA-256 `e0e55a0802ab3a1ed76a10822a050db34ee224a279ff84055dfcbd9ef01d9414`,
GNU build ID `0a5a247061b2f23f4d19ebe055ecf234979ba6c7`). These are static
findings from symbols, strings, and disassembly—not source code or runtime
observations.

- Keep the Companion TCP/Bluetooth servers, the Data Exchanger, and NMEA device
  input/output as separate subsystems. The Companion TCP handler recognizes
  map start/pause/unpause/stop commands; its `changeMap(latitude, longitude,
  scale)` signal updates the host map view.
- The Companion map path is more than a view-change command: the `KndMap`
  image path in `boatReal::slot_updateFromNmea()` builds a JPEG image payload
  and emits `sendKndImage`. Signal wiring carries image bytes to the TCP and
  Bluetooth server send paths, which track map requests per client. This is
  evidence of rendered map-image updates, not raw cached-tile serving. The
  exact frame format, image dimensions/cadence, and freshness behavior remain
  unverified.
- The Data Exchanger is a separate typed file-transfer feature, not live
  telemetry or continuous workspace synchronization. Its UI/import paths name
  boats, POIs and POI archives, Routes, Pathways, barriers, GRIBs, Tracks,
  polars, instrument settings, and anchor data. Binary strings identify UDP and
  TCP on port 55555 and checks that refuse invalid or oversized payloads.
- QtVlm has distinct NMEA source and sender classes (including serial, TCP,
  UDP, GPSD, and file paths, plus CAN input), source registry/arbitration
  methods, and filtering. `NmeaWebSocket` remains a separate H5000/NMEA path,
  not the Companion server.
- The TCP and Bluetooth receive handlers recognize the Companion
  `#A,HWID*` message. Static disassembly shows the parsed client-provided value
  being stored in that socket's `ClientConnectionDetails` field used as the
  per-client key by `allowed()`, and used to look up/update the corresponding
  `CompanionTrial` record. This is an announced identifier, not proof of
  identity: validation, uniqueness, and any pairing ceremony were not
  established. The similarly named Companion trial seed is separate; its
  accessor reads/writes a persisted setting and is called while switching
  training situations.
- `TcpServer::sendByteArray()` calls `TcpServer::allowed()` before sending;
  `BluetoothServer` has the same check. The disassembly shows it consults a
  `CompanionTrial` record under that per-client key. An empty key bypasses the
  elapsed-time check; a missing non-empty key fails. For a matching record, a
  third value of `1` bypasses the elapsed-time cap; otherwise the check updates
  timestamp/elapsed-time values and allows while the accumulated value is at
  most 3,600,999 ms (approximately one hour). This is a Companion trial
  allowance, not a password or identity check.
- Neither reviewed inbound handler directly calls `allowed()`: TCP
  `messageReceived()` and Bluetooth `readSocket()` parse the client messages,
  including host-view/action commands. No separate password or pairing gate
  was identified in those paths, but this bounded static review cannot rule
  out checks elsewhere; inbound authorization remains unverified. Do not treat
  the client-announced HWID as trusted authentication. A focused Ghidra
  decompilation did not produce a saved checkpoint; these are reconstructed
  static findings from retained disassembly, not runtime observations.

### AIS target awareness — QtVlm AIS references (future capability only)

- If AIS input is added, consider filters for target classes/types, range,
  names, target trails and lost-target timeout, plus adjustable target-symbol
  scale. Keep AIS, ARPA, AtoN, weather stations, and SART categories distinct
  and show only categories the app actually supports.
- Consider configurable CPA/TCPA warning thresholds only with validated,
  current target data. Communicate that alerts are advisory and do not replace
  lookout or collision-avoidance judgment. Do not suppress alerts based on
  raster-map land appearance.
- Consider an MMSI watchlist with an explicit alert. Any action such as adding
  a Mark must be a separate, user-confirmed choice rather than a silent side
  effect.
- Treat broadcasting the user's position over the internet as a separate,
  sensitive opt-in with clear destination and data disclosure; never enable it
  by default.
- Defer AIS-specific reckoning, target extrapolation, ARPA/SART handling, and
  fleet management until the underlying data and behavior are implemented and
  safety-reviewed.

### Radar integration — QtVlm Radar reference (future capability only)

- SAS.Planet's current radar wishlist is simulator-first. Treat selecting
  hardware/network interfaces, antenna position and bearing alignment, and
  feeding heading/speed to a scanner as later hardware-integration ideas.
- Guard sectors and radar collision alarms may be useful only when a real or
  faithful simulated radar data source exists. Keep thresholds configurable
  and warnings advisory; do not imply collision avoidance.
- Radar relay or client control over a network is a separate, security-sensitive
  feature. Do not expose control/listener ports by default.

### Chart and tile display — QtVlm Charts references

- Consider indicating when the displayed map is using lower-zoom fallback or
  overzoom, and showing the source-tile zoom separately from viewport zoom.
  This builds on SAS.Planet's existing lower-zoom fallback and helps users
  understand source detail.
- Consider per-source cache budgets/location and clearer local-source
  rescan/rebuild controls if users need them. SAS.Planet already has
  per-source MBTiles caches and cache/source managers; prefer extending those
  rather than duplicating chart-folder workflows.
- Consider independently controlling opacity/order and visibility of supported
  local overlays. Do not imply that labels or features baked into raster tiles
  can be toggled independently.
- Vector-chart object filters, symbol/text sizing, sounding decluttering,
  safety contours, isolated-danger highlighting, and light sectors are
  capability-dependent. Only consider them with validated vector/depth data;
  never infer safe water from raster imagery.
- GSHHS coastline, borders, river and city labels are dataset-specific. Treat
  them as optional sourced overlays, not built-in data, unless SAS.Planet adds
  and documents a suitable data source.

### Licensed chart formats — QtVlm S-63 reference (future capability only)

- S-63 permit activation, license management, and protected chart catalogs do
  not apply to current raster-map workflows. Revisit only if licensed chart
  formats are supported.
- Any future licensing flow must protect permits/activation material and
  clearly distinguish licensed chart availability from ordinary MBTiles or
  cached map sources.

### Weather, tides, and currents — QtVlm GRIB/Harmonics references

- GRIB download management, time controls, weather overlays, particles, and
  wind/current rendering are future capabilities. If added, consider user
  choice of storage folder, cleanup/retention, selected variables, and clear
  model/time/source attribution.
- Harmonic tide/current datasets and weather stations may be valuable marine
  data sources, but require provenance, coverage, validity times, and offline
  behavior to be explicit. Do not imply forecast certainty.
- Keep wind/current arrows, particles, gradients, and station labels
  capability-dependent; only render them when the relevant data is available
  and fresh.
- Defer GRIB interpolation models, sail-specific routing, and automated
  extension of forecast ranges until their calculation semantics and sources
  are defined.

### Appearance and interaction — QtVlm General > Appearance reference

- Consider a system-wide UI scale and, if needed, separate map-label and
  compass sizing. QtVlm exposes font, label, status-bar, toolbar-icon, and
  compass sizes independently; SAS.Planet should start with fewer, broader
  controls to avoid a crowded settings panel.
- Retain high-contrast chart colors as a candidate for outdoor/helm readability.
  If users can customize key overlay colors, provide per-setting and global
  reset actions.
- Consider optional course-up map orientation when a suitable heading or COG
  source is available. Use a time/angle threshold or equivalent hysteresis to
  avoid jitter, and keep north-up as an available mode.
- Revisit quick dragging only for user-owned, editable Marks. External POI
  search results and read-only GPX layer objects must remain source-owned and
  non-editable.

### On-chart compass — QtVlm compass reference

- User preference: the QtVlm compass is preferred over SAS.Planet's current
  plain compass. Treat this as a preferred visual direction for a compass
  redesign, not merely an optional second compass.
- Consider a compact chart-mounted instrument with a high-contrast 360-degree
  bearing ring, degree ticks/labels, a central direction pointer, and a clear
  numeric readout. SAS.Planet already has compass functionality; this is a
  presentation redesign, not a new sensor capability.
- Label the displayed value accurately as COG or true heading, identify true
  versus magnetic reference when relevant, and make missing or stale readings
  explicit. Never present COG as vessel heading.
- Keep it glanceable and avoid obscuring important chart content. Consider
  simple size/visibility controls; do not reproduce controls from the reference
  image unless their behavior is understood and useful.

### Recording and navigation display — QtVlm Boat reference

- Consider a compact, configurable helm-status panel for existing GPS and
  active-Route metrics if users need them at a glance; do not reproduce the
  VLM/Tactics microboards or their sailing-specific data model.
- Consider configurable Track recording policy, such as accuracy/sampling,
  maximum retained length, autosave interval, and archival/retention behavior.
  Preserve explicit recording controls and avoid silently discarding history.
- Consider making own-vessel COG/heading predictor visibility and line length
  configurable; do not imply a true heading when only COG is available.
- Treat a compact sailing microboard, polar-based reckoning, laylines,
  TWA/CTW-based danger cones, and GRIB-driven calculations as capability-
  dependent; they require sailing-performance or weather data not currently
  represented by SAS.Planet.
- Preserve north-up by default if course-up is added. QtVlm's polar/layline
  orientation controls are not directly applicable to the current map.

### Instruments and sensor history — QtVlm Instruments reference

- If a helm-status panel is added, let users choose and arrange a small set of
  readouts from data SAS.Planet actually has, such as position, COG, SOG, active
  Route progress, and supported depth/heading readings. Clearly distinguish
  unavailable sensor values from zero or stale values.
- Consider basic panel layout controls such as size, placement, lock, and reset;
  keep the panel consistent with the app theme rather than introducing an
  unrelated instrument-only theme.
- Consider optional, local-only trend/history views for supported sensor data,
  with a selectable time window. Any outlier filtering must affect display
  only; it must not rewrite raw GPS fixes or recorded Tracks.
- Treat broad statistics collection as opt-in and explain what is retained.
  Do not imply or introduce remote telemetry from a setting modeled on this
  screen.
- Defer sailing-specific readouts, wind/polar distributions, GRIB pressure
  graphs, and instruments that require unsupported sensors or weather data.

### Network and support preferences — QtVlm Internet/Advanced references

- Consider optional system or user-configured HTTP proxy support if users need
  SAS.Planet to work through restricted or satellite network connections.
  Protect proxy credentials and keep provider-specific request policies intact.
- Do not copy QtVlm-specific email-server or Iridium GO controls without a
  corresponding SAS.Planet workflow.
- Consider an opt-in support bundle that previews and redacts logs/config
  before sharing. Never collect or transmit diagnostics silently.
- Consider remembering window/dialog placement and size, with a reset action,
  and optionally opening an exported file after success.
- Keep sound-backend selection, native-file-dialog workarounds, and
  GRIB/earth-model implementation switches out of normal settings unless a
  demonstrated compatibility or user need justifies them.

### Defer or exclude unless the product gains the capability

- OpenGL/render-backend switches: keep as diagnostics only if real platform
  compatibility problems justify them.
- SHOM buoy sizing, weather histograms, and histogram color themes: specific to
  QtVlm data/display features not currently present in SAS.Planet.
- AIS/SART alerts, MMSI management, radar, GRIB/weather, tide/current datasets,
  ENC symbology, and a general plugin catalog: capability-dependent ideas, not
  current settings requirements.
- Language/font-family customization: revisit with a localization or broader
  accessibility need; prioritize readable scaling and contrast first.

## Design constraints for future work

- Preserve current behavior by default and keep settings backward-compatible.
- Keep source-owned POIs and read-only GPX layers distinct from editable Marks.
- Do not imply magnetic accuracy, safe routing, or sensor availability without
  the required source data.
- Prefer a small set of understandable controls over copying every setting
  exposed by reference applications.
