# Tasks — GPS connection gaps & bugs

Investigation complete; see `spec.md`. Not yet implemented. Concise plain English.

## Bugs
- [x] B1 Apply chosen USB device + baud on connect (`app.gps_connect` pass cfg, not None); `resolve_connect` + test
- [x] B2 Apply "Log NMEA" live (+ `Command::UpdateConfig`, like original `NMEAlog`/`SetLowLevelLog`)
- [x] B3 `Arc<AtomicBool>` cancel + `Service::stop_active()`; stop old before reconnect; `Disconnect` stops + closes; **robust serial read (timeout != EOF)**; `Lost` not on user-stop
- [x] B4 clear `fix` on Lost/Error/Disconnect; gate `follow_fix` on `gps_live` + not-stale; gate Add-placemark on `is_live`
- [x] B5 don't drop checksum-valid unsupported NMEA (`Err(Unsupported)`); bad checksum/malformed still rejected
- [x] B6 separate `sentences`/`valid_sentences`; stale on last valid fix; `last_raw`+`last_valid` shown
- [ ] B7 Baud probe requires checksum-valid NMEA, not `$GP` substring
- [ ] B8 UDP reassemble split datagrams on newline boundaries

## Gaps
- [ ] G1 List all serial ports (Pci/Bluetooth/Unknown), USB first; free-text device; not USB-only
- [ ] G2 More baud rates + free entry (not just 4800…115200)
- [ ] G3 Richer `Update` enum (Fix/Motion/Position)
- [~] G4 partial: VDOP/PDOP + geoid + (satellites) exposed; satellites-in-view+SNR/heading/mag-variation/water-speed/depth/GST/RTK/mode still open
- [x] G5 `Command::UpdateConfig(GpsConfig)`; `app.gps_apply_config()`; (service still clones once at spawn, then updates live)
- [x] G6 invalidate on loss [B4] + `last_valid` staleness; `Fix.received` folded into `GpsState.last_valid`
- [ ] G7 Trail filtering (min distance/time)
- [ ] G8 NMEA output / two-way
- [ ] G9 NMEA log only valid sentences + rotation
- [ ] G10 Surface proprietary/unknown sentences / raw stream view

## Infra
- [ ] Re-run `cargo test`, `cargo clippy --all-targets`, add tests per bug (esp. B1–B4, B8)
- [ ] Keep files <500 lines; commit per change; update this tasks.md

Suggested order in `spec.md`. 
