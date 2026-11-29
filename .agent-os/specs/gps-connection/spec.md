# Spec: GPS connection — gaps & bugs inventory

**Project:** sas-planet-rs @ `8a45388`
**Scope:** `src/gps/` (`device.rs`, `mod.rs`, `nmea_parser.rs`, `fix.rs`), GPS wiring in `src/app/mod.rs` + `src/app/input.rs`, UI in `src/ui/gps_panel.rs` + `src/ui/menu.rs`, `GpsConfig` in `src/config.rs`, `nmea` 0.8 + `serialport` 4.10.
**Reference (original app/source):** `~/Websites/sas-planet-src/Src/GPS`, `~/Chart Software/SasPlanet_GDAYII`, nightly `vbuser/Downloads/SAS.Planet.Nightly.260420.10935-[sasplanet.geojamal.com]`.
**Method:** read every GPS source line; traced `app.gps_*` → `Command` → `Service::handle/apply`; read `nmea` 0.8 `parser.rs`/`parse.rs` + `serialport` 4.10 `SerialPortType`; ran `cargo test gps` (8 pass). **Not run on real hardware** — claims are from code, not a physical receiver.
**Plain-English goal:** list every gap/bug, with context, severity, evidence, repro, impact, suggested fix.

---

## What already works (verified in code)

- **USB-serial receiver.** `serialport::available_ports()`, USB filter, product/manufacturer label, sorted; **Auto** = first USB serial port; 8N1; 500 ms timeout; `Connect USB receiver`; `Ctrl+Alt+G`; Disconnect. (`device.rs:15-31`, `mod.rs:153-182`)
- **Baud auto-probe.** Tries 4800, 9600, 38400, 19200, 115200, 57600; ~3 s per rate; then reopens; explicit baud skips probing; baud picker. (`device.rs:33`, `device.rs:56-99`)
- **NMEA 0183.** `nmea::Nmea`; **checksum verified**; multi-talker `$GP/$GN/$GL/$GA`; bad-checksum dropped; reads position, altitude, SOG(kn→km/h), COG, satellites-used, HDOP, fix type, UTC time/date. GGA+RMC accumulate. (`nmea_parser.rs`, `nmea-0.8` `parse.rs` checksum)
- **NMEA over UDP.** `0.0.0.0:<port>`, `recv_from`, `lines()`, Listen/Stop. (`device.rs:134-163`)
- **Simulator.** `--gps-sim` / GPS▸Simulator; 1 Hz Castle Point; GGA/RMC/GSA; checksums. (`device.rs:166-231`)
- **NMEA logging.** raw lines → `~/.cache/sas-planet-logs/gps-YYYYMMDD.log`, per day. (`mod.rs:218-234`, `gps_log_dir`)
- **Track.** 20 000-pt ring; skips duplicate points; Clear track; Show track; Follow; Centered. (`fix.rs:80-101`, `app/input.rs:27-43`)
- **Robustness.** `generation` tagging drops late events from superseded connections. (`mod.rs:190-192`, `242-251`)
- **UI.** status dot; "no fix yet"; stale warning (5 s); last error; sentence count; Add placemark at GPS; Options; auto-connect; log. 8 GPS tests pass; clippy clean.

---

## Bugs (correctness) — investigated

### B1. Chosen device + baud are NOT applied on connect  · **HIGH** · *confirmed in code*
- **What:** every connect call passes `None`. You can pick a port + baud in **GPS Options**, it's saved, but connecting still uses **Auto (first USB serial)** + **probe**. Choice ignored unless you restart with auto-connect.
- **Evidence:**
  - `gps_panel.rs`: Connect USB → `app.gps_connect(None, None)`; Options **Apply** → saves `app.cfg.gps.device/baud`, `app.cfg.save()`, then `app.gps_connect(None, None)`.
  - `app/input.rs:133` Ctrl+Alt+G → `gps_connect(None, None)`. `menu.rs:216` → `gps_connect(None, None)`.
  - `app/mod.rs:462-466` `gps_connect(device,baud)` forwards `Command::ConnectSerial{device,baud}`.
  - `mod.rs:153-166` `device.or_else(list_ports first)`. `svc.cfg.device/baud` used **only** for `auto_connect`. `service()` `svc.cfg` is a **clone taken at `spawn`**; `app.cfg.save()` writes disk, never updates `svc`. No `Command::UpdateConfig`.
- **Repro:** plug 2 receivers → pick `/dev/ttyUSB1` + 9600 → Apply/Connect → app opens `/dev/ttyUSB0` at probed baud. Or set baud, still probed.
- **Impact:** device/baud UI does nothing on connect; contradicts README ("GPS device/baud"). Auto still works.
- **Fix:** `app.gps_connect` should pass `cfg.gps.device/baud`; add `Command::UpdateConfig(GpsConfig)`; on Apply update `svc.cfg`, not just disk. (Merge with B2.)

### B2. "Log NMEA sentences to file" is not applied live  · **MEDIUM** · *confirmed in code*
- **What:** toggling Log changes `app.cfg.gps.log`, but `Service::apply` reads **`svc.cfg.log`** (startup copy). Same root cause as B1.
- **Evidence:** `gps_panel.rs` `ui.checkbox(&mut app.cfg.gps.log, …)`; `mod.rs:203-205` `if self.cfg.log`. `svc.cfg` never refreshed. (`auto_connect`/`udp_port` likewise startup-only.)
- **Repro:** enable Log while connected → no log file/no logging until restart. Disable → keeps logging. Checkbox saved via `app.persist`, not `app.cfg.save()` here; `service` unaffected.
- **Impact:** NMEA logging silently doesn't do what UI says. Original SAS.Planet logs NMEA on demand.
- **Fix:** `Command::UpdateConfig` / setter on `Service`; Apply also `app.cfg.save()`. (Merge with B1.)

### B3. Disconnect does not reliably stop the reader / release the port  · **HIGH** · *confirmed in code; nuance corrected*
- **What:** `Disconnect` only `generation += 1`. Old events are dropped by `generation`, but nothing is cancelled. **UDP + simulator threads run forever**; **Stop** on UDP doesn't unbind; **Stop→Listen** on UDP can fail to re-bind; no `JoinHandle`/`AtomicBool`.
  - **Nuance (corrected after reading `serialport` 4.10):** serial is NOT "keeps reading + port stays open" as originally written. `spawn_serial` uses `for line in reader.lines() { … Err(_) => break }`, and `serialport`'s `read` returns `Err(TimedOut)` on a 500 ms idle timeout, so on Linux a real serial stream **breaks on the first idle tick**, sends `Lost`, drops the port — i.e. it can **stop early**, the opposite failure. And `probe()` correctly *ignores* `Err`, so the two paths disagree.
- **Evidence:** `mod.rs:178-182`. `device::spawn_serial` `reader.lines()` `Err=>break`. `serialport-4.10 posix/tty.rs read` + `posix/poll.rs wait_fd` → `io::ErrorKind::TimedOut`. `spawn_udp`/`spawn_sim` infinite loops. `probe` `Err(_)=>{}`. No cancel.
- **Repro:** UDP Listen→Stop→Listen same port → bind error; Simulator→Disconnect→thread still running; serial idle→`Lost`; no explicit disconnect cancel.
- **Impact:** flaky reconnect; leaked threads/sockets; serial can die on idle OR (without cancel) not stop.
- **Fix (implemented B3):** `Arc<AtomicBool>` cancel per reader; `Service::stop_active()`; stop old reader before new `ConnectSerial`/`ListenUdp`/`Simulate` and on `Disconnect`; **robust serial loop** — read timeout (`WouldBlock`/`TimedOut`) **continues**, only EOF/real error/`stop` breaks; drop port/socket to release; `Lost` only if not user-stopped; `generation` kept.

### B4. On disconnect/stale, last fix is kept and still used  · **MEDIUM** · *confirmed in code*
- **What:** `Event::Lost`/`Error` set status=Error but **don't clear `s.fix`**; `fix.valid` stays. Stale only shows a warning. `follow_gps`/`centered_gps` keep recentring on the last valid position; `Add placemark at position` uses last fix; `is_live()` isn't consulted for `fix`.
- **Evidence:** `mod.rs:208-216` `Event::Lost/Error` set `last_error`,`status`, no `fix=None`. `fix.rs is_live`. `app/input.rs:27-43` `gps_fix().filter(|f|f.valid)` no `is_live`. `gps_panel` add-placemark uses `state.fix`. `gps_panel` stale check only `ui.colored_label`.
- **Repro:** lose GPS → app keeps following last point silently; `is_stale` warns but doesn't gate.
- **Impact:** misleading navigation on a chartplotter; could drop a placemark at a stale point.
- **Fix:** clear `fix` or mark invalid on `Lost`; gate `follow_fix` + placemark on `is_live()`; expose `last_sentence`-based staleness; don't auto-centre when stale.

### B5. Checksum-valid NMEA we don't use is silently dropped  · **MEDIUM** · *confirmed in code + `nmea` source*
- **What:** `if parser.parse(line).is_err() { return Update::None; }`. `nmea::Nmea::parse` returns `Err(Unsupported)` for valid sentences it doesn't merge (HDT, GST, VHW, DPT, ZDA, GSV, MWV…) and `Err(DisabledSentence)`. We only ever need GGA/RMC, but **we lose everything else** and can't read fields it would populate.
- **Evidence:** `nmea_parser.rs:11-14`. `nmea-0.8 parser.rs:381-405` `ParseResult::Unsupported → Err`. `nmea` `parse_str` **does** verify checksum. `nmea` exposes `vdop`,`pdop`,`geoid_separation`,`fix_satellites_prns`,`satellites_scan`, `satellites_in_view`, etc.; we read a subset. `nmea` default `all-sentences`.
- **Impact:** can't surface HDOP/PDOP/VDOP, satellites-in-view, heading, geoid, water speed/depth; can't tell "unsupported" from "bad checksum". 
- **Fix:** use `nmea::parse_str` for checksum + `ParseResult`, or `Nmea::parse_for_fix`, ignore `Err(Unsupported)`, read extra fields. (See G4.)

### B6. `Update::None` sentences still count as activity  · **LOW-MEDIUM** · *confirmed in code*
- **What:** `apply` increments `s.sentences`, sets `s.last_sentence=now`, and logs **for every `Event::Sentence`**, even if `parse_line` returns `Update::None`. `spawn_serial` forwards **every** read line (incl. garbage/empty). Stale check uses `last_sentence`, not "last valid fix".
- **Evidence:** `mod.rs:194-207`. `device::spawn_serial` sends `Event::Sentence(l)` for all lines. `fix.rs is_stale`.
- **Impact:** "Sentences" counts noise; "No sentences for 5 s" won't trigger while a noisy/unsupported stream keeps `last_sentence` fresh even with **no fix**. `Update::Position`-only-on-change is separate.
- **Fix:** count "sentences" vs "valid NMEA" separately; set `last_fix_time` only when `update != None`; stale on last valid fix.

### B7. Baud probe accepts non-NMEA  · **LOW** · *confirmed in code*
- **What:** `probe()` returns true if a line **contains** `$GP/$GN/$GL/$GA`, no checksum/field check.
- **Evidence:** `device.rs:101-119`.
- **Impact:** picks a baud on garbage that happens to contain `$GP…`; then no fix.
- **Fix:** require `nmea::parse_str(...).is_ok()` or `Update != None`.

### B8. UDP doesn't reassemble split NMEA  · **LOW-MEDIUM** · *confirmed in code*
- **What:** each `recv_from` datagram is split on `lines()` independently; a sentence split across two UDP packets, or two sentences in one, partial fragments are forwarded → `nmea` drops.
- **Evidence:** `device.rs:150-158`.
- **Impact:** flaky UDP feeds (phone apps often chunk).
- **Fix:** keep a `String` buffer; append; emit only on `\n`/`\r\n` boundaries.

---

## Gaps (missing functionality) — investigated

### G1. Discovery is USB-only; no free-text device  · **MEDIUM**
- `list_ports()` filters `SerialPortType::UsbPort`. `serialport` also has `PciPort`, `BluetoothPort`, `Unknown`. `/dev/ttyS*`, `/dev/rfcomm*`, pseudo-terminals, non-USB serial **not listed**. UI ComboBox can't type a path; `Auto`=first USB. (`device.rs:19`.) Original SAS.Planet lists COM ports generally + VSAGPS. Only workaround: edit `config.toml` `gps.device`. **Fix:** list all `SerialPortInfo`, group USB first; add free-text device; allow `gps_device` manual.
  - (Answers directly: **it listens on USB ports — yes — but not on plain serial / Bluetooth.**)

### G2. Baud list incomplete  · **LOW**
- probe list `[4800,9600,38400,19200,115200,57600]`; UI `[4800,9600,19200,38400,57600,115200]`. No 1200/2400/14400/28800. (`device.rs:33`, `gps_panel`.) Original allows arbitrary. **Fix:** add rates + free entry. 

### G3. `Update::Position` only on lat/lon change  · **LOW**
- `Update::Position` (→trail) only if lat/lon differs; `Update::Motion` for speed/course; no separate `Update::Fix`. `fix.valid`/`fix_type`/alt/sat/time updates return `None`. Stationary receivers still get fix updates but no trail point (fine) — but callers can't tell. (`nmea_parser.rs`.) **Fix:** richer `Update`. 

### G4. Not all NMEA data is exposed  · **MEDIUM**
- `Fix` has lon/lat, alt, sog, cog, satellites(used), hdop, time, date, fix_type, valid. Missing despite `nmea` providing: **VDOP/PDOP**, **geoid separation**, **fix satellite PRNs**, **satellites-in-view** (`GSV`, SNR, elevation, azimuth), **magnetic variation**, **heading** (HDT), **water speed/depth** (VHW/DPT), **GST error stats**, **ZDA time**, **RTK/fix quality detail**, **RMC mode flag**. Original `u_GPSSatellitesInView`/`u_GPSSatelliteInfo`. (See B5.)

### G5. No `UpdateConfig`; service snapshot  · **HIGH** (= B1/B2)
- `GpsConfig` (`device`,`baud`,`udp_port`,`auto_connect`,`log`) cloned once. **Fix:** `Command::UpdateConfig`. 

### G6. `fix` never invalidated on loss; no `received` timestamp on `Fix`  · **MEDIUM** (= B4)
- `Fix` has `time/date` strings, not an `Instant`. `GpsState.last_sentence`. **Fix:** add `Fix.received`, clear/invalidate on `Lost`. 

### G7. Trail has no filtering  · **LOW**
- only duplicate-skip + 20 000 bound; no min-distance/time/speed. Original `u_GPSTrackRecorder`. 

### G8. No NMEA output / no two-way  · **LOW**
- listen-only. 

### G9. NMEA logging logs everything incl. garbage; no size/rotation besides daily file  · **LOW**
- `log_line` every `Event::Sentence`. 

### G10. Proprietary / unknown sentences dropped; no raw stream view  · **LOW**
- `nmea` `Err` → ignored; no `TXT` surfaced. 

---

## Original SAS.Planet comparison (context)
Original `Src/GPS` has `u_GPSModuleByVSAGPS` (VSAGPS lib, richer + Windows COM autodetect), `i_GPSModuleByCOM(+Settings/Config)`, `u_GPSSatellitesInView` + `u_GPSSatelliteInfo`, `u_GPSTrackRecorder`, `u_GPSRecorder`, `u_GPSPositionFactory`, GPS module config. sas-planet-rs reimplements a smaller subset (no VSAGPS, no satellites-in-view model, no separate track recorder). `u_GPSConfig` `log`. Known pre-existing note: README + earlier work re Navionics key flow is unrelated to GPS.

---

## Priority order (recommended)
1. **B3** stop reader/unbind port on Disconnect; reconnect stops old first. 
2. **B1 + G5** apply device/baud; `Command::UpdateConfig`. 
3. **B2** live NMEA-log flag (with B1/G5). 
4. **B4 + G6** invalidate/stale-gate fix; clear on `Lost`. 
5. **G1 + G2** list all serial + Bluetooth + free-text + baud. 
6. **B5 + G4** expose more NMEA; `Err(Unsupported)` not drop. 
7. **B6** last-valid-fix staleness; separate sentence counts. 
8. **B8** UDP reassembly. **B7** checksum probe. 
9. Lows G3/G7/G8/G9/G10.

## Non-goals / honest limits
- Could not test a physical USB receiver here; findings are code-level. `nmea` behavior cited from `nmea-0.8` source. Original comparison reads Delphi source, not the Windows binary.
