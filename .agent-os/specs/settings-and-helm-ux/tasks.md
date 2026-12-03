# Tasks

## Reference review

- [x] Capture relevant OpenCPN settings concepts as exploratory candidates.
- [x] Capture QtVlm General > Appearance concepts and separate useful ideas
  from QtVlm-specific capabilities.
- [x] Capture QtVlm General > Units and Language concepts, including
  conditional CSV export settings.
- [x] Capture QtVlm Boat concepts and separate Track/vessel-display candidates
  from polar-, layline-, and GRIB-specific features.
- [x] Capture QtVlm Instruments concepts and scope readouts/history to
  available SAS.Planet data.
- [x] Capture the QtVlm on-chart compass as the user's preferred redesign
  direction for SAS.Planet's current compass.
- [x] Capture QtVlm NMEA connection concepts, especially independent devices,
  per-data source failover, and the input/output safety boundary.
- [x] Capture the local companion-client concept, including the distinction
  between telemetry, shared navigation objects, and cached map tiles.
- [x] Record the user's top priority so far: a laptop-hosted shared workspace
  for an on-deck device over the boat's local network.
- [x] Capture QtVlm AIS concepts as future-only, safety- and privacy-sensitive
  candidates.
- [x] Capture QtVlm Radar, Charts, and S-63 concepts and separate transferable
  map/cache ideas from hardware-, vector-chart-, and licensing-specific work.
- [x] Inspect the installed QtVlm binary enough to distinguish Companion,
  Data Exchanger, and NMEA paths; record the static evidence and limitations.
- [x] Verify that the Companion map path sends rendered JPEG image payloads;
  do not describe it as source-tile serving.
- [x] Resolve the Companion outbound `allowed()` check as a CompanionTrial
  elapsed-time allowance, not client authentication.
- [x] Trace per-client trial-key assignment from the Companion `#A,HWID*`
  message and distinguish it from the persisted trial-encoding seed.
- [ ] Verify whether inbound TCP/Bluetooth commands have authentication or
  pairing checks outside the reviewed receive handlers; do not infer absence
  from the bounded static review.
- [ ] Review remaining QtVlm screenshots and consolidate overlapping ideas.
- [ ] Prioritize candidates with the user before turning any into
  implementation requirements.
