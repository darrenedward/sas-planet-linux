pub mod device;
pub mod fix;
pub mod nmea_parser;

use crate::config::GpsConfig;
use anyhow::Result;
use crossbeam_channel::{unbounded, Receiver, Sender};
use fix::{GpsState};
pub use fix::{format_distance, Fix, Status};
use nmea_parser::{parse_line, Update};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Messages from a reader thread, tagged with the reader's generation so
/// events from a superseded connection are ignored.
#[derive(Debug, Clone)]
pub struct Tagged {
    pub generation: u64,
    pub event: Event,
}

#[derive(Debug, Clone)]
pub enum Event {
    Sentence(String),
    Opened { device: String, baud: u32 },
    UdpOpened(u16),
    SimStarted,
    Lost(String),
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// `None` device picks the first USB serial port; `None` baud probes.
    ConnectSerial { device: Option<String>, baud: Option<u32> },
    ListenUdp(u16),
    Simulate,
    Disconnect,
    ClearTrail,
    /// Send a raw NMEA/command line to a serial receiver (G8 two-way).
    SendNmea(String),
    /// Push updated GPS options (device, baud, UDP, auto-connect, log) to the
    /// running service; `log` takes effect immediately (B2).
    UpdateConfig(crate::config::GpsConfig),
}

pub type Shared = Arc<Mutex<GpsState>>;

/// What the UI reads each frame, copied out under the lock.
#[derive(Clone, Debug)]
pub struct GpsSnapshot {
    pub status: Status,
    pub fix: Option<Fix>,
    pub trail_len: usize,
    pub sentences: u64,
    pub valid_sentences: u64,
    pub last_sentence: Option<Instant>,
    pub last_valid: Option<Instant>,
    pub last_position: Option<Instant>,
    pub last_error: Option<String>,
    /// G10: most recent raw line seen, valid or not.
    pub last_raw: Option<String>,
}

impl GpsSnapshot {
    pub fn is_stale(&self, timeout: std::time::Duration) -> bool {
        match self.last_valid { // B6: stale on last *valid* fix, not last raw line
            Some(t) => t.elapsed() > timeout,
            None => self.status.is_live(),
        }
    }
}

impl GpsState {
    pub fn snapshot(&self) -> GpsSnapshot {
        GpsSnapshot {
            status: self.status.clone(),
            fix: self.fix.clone(),
            trail_len: self.trail.len(),
            sentences: self.sentences,
            valid_sentences: self.valid_sentences,
            last_sentence: self.last_sentence,
            last_valid: self.last_valid,
            last_position: self.last_position,
            last_error: self.last_error.clone(),
            last_raw: self.last_raw.clone(),
        }
    }
}

pub struct GpsHandle {
    pub state: Shared,
    pub tx: Sender<Command>,
}

impl GpsHandle {
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }

    pub fn with_state<R>(&self, f: impl FnOnce(&GpsState) -> R) -> Option<R> {
        self.state.lock().ok().map(|s| f(&s))
    }
}

/// Starts the GPS service thread.
pub fn spawn(cfg: &GpsConfig, log_dir: &Path) -> Result<GpsHandle> {
    let state: Shared = Arc::new(Mutex::new(GpsState::default()));
    let (tx, cmd_rx) = unbounded::<Command>();
    let (evt_tx, evt_rx) = unbounded::<Tagged>();
    let st = state.clone();
    let cfg = cfg.clone();
    let log_dir = log_dir.to_path_buf();
    std::thread::Builder::new()
        .name("gps-service".into())
        .spawn(move || service(cmd_rx, evt_tx, evt_rx, st, cfg, log_dir))?;
    Ok(GpsHandle { state, tx })
}

struct Service {
    state: Shared,
    evt_tx: Sender<Tagged>,
    cfg: GpsConfig,
    generation: u64,
    logger: Option<std::fs::File>,
    log_dir: PathBuf,
    /// Cancellation flag for the currently running reader thread (B3).
    active_stop: Option<Arc<AtomicBool>>,
    writer: device::SharedWriter,
}

fn service(cmd_rx: Receiver<Command>, evt_tx: Sender<Tagged>, evt_rx: Receiver<Tagged>, state: Shared, cfg: GpsConfig, log_dir: PathBuf) {
    let mut svc = Service { state, evt_tx, cfg, generation: 0, logger: None, log_dir, active_stop: None, writer: Arc::new(Mutex::new(None)) };
    if svc.cfg.auto_connect {
        let cmd = if let Some(port) = svc.cfg.udp_port {
            Command::ListenUdp(port)
        } else {
            Command::ConnectSerial { device: svc.cfg.device.clone(), baud: svc.cfg.baud }
        };
        svc.handle(cmd);
    }
    loop {
        crossbeam_channel::select! {
            recv(cmd_rx) -> cmd => match cmd {
                Err(_) => break,
                Ok(c) => svc.handle(c),
            },
            recv(evt_rx) -> evt => match evt {
                Ok(t) => svc.apply(t),
                Err(_) => break,
            },
        }
    }
}

impl Service {
    fn set_status(&self, status: Status) {
        if let Ok(mut s) = self.state.lock() {
            s.status = status;
        }
    }

    fn tagged_tx(&self) -> Sender<Tagged> {
        self.evt_tx.clone()
    }

    fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::ConnectSerial { device, baud } => {
                self.stop_active();
                self.generation += 1;
                let Some(device) = device.or_else(|| device::list_ports().into_iter().next().map(|p| p.name)) else {
                    self.set_status(Status::Error("no USB serial device found".into()));
                    return;
                };
                self.set_status(Status::Connecting(device.clone()));
                let gen = self.generation;
                let tx = self.tagged_tx();
                let stop = Arc::new(AtomicBool::new(false));
                self.active_stop = Some(stop.clone());
                device::spawn_serial(device, baud, wrap(gen, tx), stop, self.writer.clone());
            }
            Command::ListenUdp(port) => {
                self.stop_active();
                self.generation += 1;
                let gen = self.generation;
                let tx = self.tagged_tx();
                let stop = Arc::new(AtomicBool::new(false));
                self.active_stop = Some(stop.clone());
                device::spawn_udp(port, wrap(gen, tx), stop);
            }
            Command::Simulate => {
                self.stop_active();
                self.generation += 1;
                let gen = self.generation;
                let tx = self.tagged_tx();
                let stop = Arc::new(AtomicBool::new(false));
                self.active_stop = Some(stop.clone());
                device::spawn_sim(wrap(gen, tx), stop);
            }
            Command::Disconnect => {
                self.stop_active();
                self.generation += 1;
                self.set_status(Status::Disconnected);
                if let Ok(mut s) = self.state.lock() {
                    s.fix = None; // B4
                    s.last_sentence = None;
                    s.last_valid = None;
                    s.last_position = None;
                }
            }
            Command::ClearTrail => {
                if let Ok(mut s) = self.state.lock() {
                    s.clear_trail();
                }
            }
            Command::SendNmea(line) => {
                if let Ok(mut guard) = self.writer.lock() {
                    if let Some(w) = guard.as_mut() {
                        let _ = w.write_all(line.as_bytes());
                        let _ = w.write_all(b"\r\n");
                        let _ = w.flush();
                    }
                }
            }
            Command::UpdateConfig(cfg) => {
                self.cfg = cfg;
            }
        }
    }

    /// Stop any running reader thread and release its port/socket (B3).
    fn stop_active(&mut self) {
        if let Some(stop) = self.active_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        if let Ok(mut w) = self.writer.lock() {
            *w = None;
        }
    }

    fn apply(&mut self, tagged: Tagged) {
        if tagged.generation != self.generation {
            return;
        }
        match tagged.event {
            Event::Sentence(line) => {
                let now = Instant::now();
                let Ok(mut s) = self.state.lock() else { return };
                s.sentences += 1; // raw count (B6)
                s.last_sentence = Some(now);
                s.last_raw = Some(line.clone()); // G10
                let mut fix = s.fix.clone().unwrap_or_default();
                let update = parse_line(&line, &mut fix);
                if update == Update::Position {
                    s.push_trail(fix.position());
                    s.last_position = Some(now);
                }
                if update != Update::None {
                    s.valid_sentences += 1; // B6: checksum-valid + useful
                    s.last_valid = Some(now);
                    s.fix = Some(fix);
                }
                drop(s);
                if self.cfg.log && update != Update::None { // B9: log only valid NMEA
                    self.log_line(&line);
                }
            }
            Event::Opened { device, baud } => self.set_status(Status::Connected { device, baud }),
            Event::UdpOpened(port) => self.set_status(Status::Udp(port)),
            Event::SimStarted => self.set_status(Status::Simulating),
            Event::Lost(msg) | Event::Error(msg) => {
                log::warn!("gps: {msg}");
                if let Ok(mut s) = self.state.lock() {
                    s.last_error = Some(msg.clone());
                    s.status = Status::Error(msg);
                    s.fix = None; // B4: don't keep a stale fix
                    s.last_position = None;
                }
            }
        }
    }

    fn log_line(&mut self, line: &str) {
        if self.logger.is_none() {
            if std::fs::create_dir_all(&self.log_dir).is_err() {
                return;
            }
            let stamp = chrono_date();
            let path = self.log_dir.join(format!("gps-{stamp}.log"));
            self.logger = OpenOptions::new().create(true).append(true).open(path).ok();
        }
        // G9 rotation: cap size; keep one rotated copy.
        const MAX_BYTES: u64 = 5 * 1024 * 1024;
        let too_big = self.logger.as_ref().and_then(|f| f.metadata().ok()).map(|m| m.len()).unwrap_or(0) >= MAX_BYTES;
        if too_big {
            let stamp = chrono_date();
            let cur = self.log_dir.join(format!("gps-{stamp}.log"));
            let rot = self.log_dir.join(format!("gps-{stamp}.log.1"));
            drop(self.logger.take());
            let _ = std::fs::rename(&cur, &rot);
            self.logger = OpenOptions::new().create(true).append(true).open(cur).ok();
        }
        if let Some(f) = self.logger.as_mut() {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Reader threads get a plain `Sender<Event>`; this forwards with the tag.
fn wrap(generation: u64, tx: Sender<Tagged>) -> Sender<Event> {
    let (inner, rx) = unbounded::<Event>();
    std::thread::spawn(move || {
        for event in rx {
            if tx.send(Tagged { generation, event }).is_err() {
                break;
            }
        }
    });
    inner
}

fn chrono_date() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let days = secs / 86_400;
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}{m:02}{d:02}")
}

/// Howard Hinnant's days-to-civil algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_000), (2022, 1, 8));
    }

    #[test]
    fn fix_round_trip_through_state() {
        let mut s = GpsState::default();
        let mut fix = Fix::default();
        let body = "GPGGA,092751.000,4054.2626,S,17613.1968,E,1,9,0.9,14.3,M,22.5,M,,";
        let sum = body.bytes().fold(0u8, |a, b| a ^ b);
        assert!(parse_line(&format!("${body}*{sum:02X}"), &mut fix) >= Update::Position);
        s.push_trail(fix.position());
        s.fix = Some(fix);
        assert_eq!(s.trail.len(), 1);
        assert!(s.fix.clone().unwrap().valid);
    }
}
