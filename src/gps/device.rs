use super::Event;
use crate::geo::LonLat;
use crossbeam_channel::Sender;
use serialport::{DataBits, Parity, SerialPort, SerialPortType, StopBits};
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Shared two-way writer clone for NMEA output (G8).
pub type SharedWriter = Arc<Mutex<Option<Box<dyn SerialPort>>>>;

/// A serial port the user could pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortInfo {
    pub name: String,
    pub description: String,
}

pub fn list_ports() -> Vec<PortInfo> {
    let Ok(ports) = serialport::available_ports() else { return Vec::new() };
    let mut out: Vec<(u8, PortInfo)> = ports
        .into_iter()
        .map(|p| {
            // G1: list ALL serial ports, USB first (was USB-only).
            let (rank, description) = match &p.port_type {
                SerialPortType::UsbPort(u) => (0, u.product.clone().or_else(|| u.manufacturer.clone()).unwrap_or_else(|| "USB serial device".into())),
                SerialPortType::BluetoothPort => (1, "Bluetooth serial".into()),
                SerialPortType::PciPort => (2, "PCI / built-in serial".into()),
                SerialPortType::Unknown => (3, "serial device".into()),
            };
            (rank, PortInfo { name: p.port_name, description })
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    out.into_iter().map(|(_, info)| info).collect()
}

/// Baud rates NMEA 0183 receivers use, in order of likelihood.
pub const BAUD_CANDIDATES: &[u32] = &[4800, 9600, 38400, 19200, 115200, 57600, 1200, 2400, 14400, 28800]; // G2

fn open(port: &str, baud: u32) -> serialport::Result<Box<dyn SerialPort>> {
    serialport::new(port, baud)
        .data_bits(DataBits::Eight)
        .parity(Parity::None)
        .stop_bits(StopBits::One)
        .timeout(Duration::from_millis(500))
        .open()
}

/// Reads lines from the port, trying each baud until a valid sentence shows up.
pub fn spawn_serial(device: String, baud: Option<u32>, tx: Sender<Event>, stop: Arc<AtomicBool>, writer: SharedWriter) {
    std::thread::Builder::new()
        .name("gps-serial".into())
        .spawn(move || {
            let candidates: Vec<u32> = baud.map(|b| vec![b]).unwrap_or_else(|| BAUD_CANDIDATES.to_vec());
            let mut port = None;
            for b in &candidates {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let opened = match open(&device, *b) {
                    Ok(p) => p,
                    Err(e) => {
                        let _ = tx.send(Event::Error(format!("{device}: {e}")));
                        return;
                    }
                };
                if !(baud.is_some() || probe(opened, Duration::from_secs(3))) {
                    log::info!("gps: no NMEA on {device} @ {b}, trying next baud");
                    continue;
                }
                match open(&device, *b) {
                    Ok(p) => {
                        port = Some((*b, p));
                        break;
                    }
                    Err(e) => {
                        let _ = tx.send(Event::Error(format!("{device} @ {b}: {e}")));
                        return;
                    }
                }
            }
            let Some((baud, port)) = port else {
                let _ = tx.send(Event::Error(format!("{device}: no NMEA data at any baud rate")));
                return;
            };
            // G8: clone a writer so we can send NMEA out (two-way).
            if let Ok(cloned) = port.try_clone() {
                if let Ok(mut w) = writer.lock() {
                    *w = Some(cloned);
                }
            }
            let _ = tx.send(Event::Opened { device: device.clone(), baud });
            // Robust line reader (B3): a read *timeout* is NOT end-of-stream;
            // only EOF / a real error / `stop` ends the reader. The port is
            // closed when `port`/`reader` is dropped on return.
            let mut reader = BufReader::new(port);
            let mut line = String::new();
            while !stop.load(Ordering::Relaxed) {
                match reader.read_line(&mut line) {
                    Ok(0) => break, // EOF
                    Ok(_) => {
                        let _ = tx.send(Event::Sentence(line.trim_end_matches(['\r', '\n']).to_owned()));
                        line.clear();
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {
                        continue; // idle tick; not a disconnect
                    }
                    Err(_) => break,
                }
            }
            if let Ok(mut w) = writer.lock() {
                *w = None;
            }
            if !stop.load(Ordering::Relaxed) {
                let _ = tx.send(Event::Lost(format!("{device} disconnected")));
            }
        })
        .ok();
}

/// True when something that parses as NMEA arrives within `wait`.
fn probe(port: Box<dyn SerialPort>, wait: Duration) -> bool {
    let mut reader = BufReader::new(port);
    let deadline = std::time::Instant::now() + wait;
    let mut line = String::new();
    while std::time::Instant::now() < deadline {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                // B7: require a checksum-valid NMEA sentence, not a `$GP` substring.
                if nmea::parse_str(line.trim()).is_ok() {
                    return true;
                }
            }
            Err(_) => {}
        }
    }
    false
}

/// Listens for NMEA sentences sent as UDP datagrams (phone apps, network receivers).
pub fn spawn_udp(port: u16, tx: Sender<Event>, stop: Arc<AtomicBool>) {
    std::thread::Builder::new()
        .name("gps-udp".into())
        .spawn(move || {
            let socket = match std::net::UdpSocket::bind(("0.0.0.0", port)) {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(Event::Error(format!("UDP :{port}: {e}")));
                    return;
                }
            };
            let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
            let _ = tx.send(Event::UdpOpened(port));
            let mut buf = [0u8; 4096];
            let mut pending = String::new(); // B8: reassemble NMEA across datagrams
            // `socket` is dropped on return, unbinding the port (B3).
            while !stop.load(Ordering::Relaxed) {
                match socket.recv_from(&mut buf) {
                    Ok((n, _)) => {
                        pending.push_str(&String::from_utf8_lossy(&buf[..n]));
                        while let Some(nl) = pending.find('\n') {
                            let line: String = pending.drain(..=nl).collect::<String>().trim_end_matches(['\r', '\n']).to_owned();
                            if !line.is_empty() {
                                let _ = tx.send(Event::Sentence(line));
                            }
                        }
                        if pending.len() > 64 * 1024 {
                            pending.clear(); // no newline in 64 KiB; drop garbage
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => {
                        if !stop.load(Ordering::Relaxed) {
                            let _ = tx.send(Event::Error(format!("UDP :{port}: {e}")));
                        }
                        return;
                    }
                }
            }
        })
        .ok();
}

/// Generates a plausible passage off Castle Point at 1 Hz.
pub fn spawn_sim(tx: Sender<Event>, stop: Arc<AtomicBool>) {
    std::thread::Builder::new()
        .name("gps-sim".into())
        .spawn(move || {
            let mut pos = LonLat::new(176.20, -40.93);
            let mut cog = 38.0_f64;
            let mut kn = 6.2_f64;
            let mut t = 9 * 3600 + 27 * 60 + 51;
            let _ = tx.send(Event::SimStarted);
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(1000));
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                t += 1;
                cog += 2.0 * (t as f64 * 0.37).sin();
                kn += 0.3 * (t as f64 * 0.11).cos();
                let metres = kn * 0.514_444;
                pos.lat += (metres * cog.to_radians().cos()) / 111_320.0;
                pos.lon += (metres * cog.to_radians().sin()) / (111_320.0 * pos.lat.to_radians().cos());
                let _ = tx.send(Event::Sentence(gga(t, pos)));
                let _ = tx.send(Event::Sentence(rmc(t, pos, kn, cog)));
                let _ = tx.send(Event::Sentence(gsa()));
            }
        })
        .ok();
}

fn with_checksum(body: &str) -> String {
    let sum = body.bytes().fold(0u8, |a, b| a ^ b);
    format!("${body}*{sum:02X}")
}

/// `ddmm.mmmm` latitude / `dddmm.mmmm` longitude, as NMEA 0183 wants them.
fn coord(value: f64, hemi: (&str, &str), digits: usize) -> String {
    let deg = value.abs() as u32;
    let min = (value.abs() - f64::from(deg)) * 60.0;
    let h = if value < 0.0 { hemi.0 } else { hemi.1 };
    format!("{deg:0digits$}{min:07.4},{h}", digits = digits)
}

fn gga(t: usize, p: LonLat) -> String {
    let lat = coord(p.lat, ("S", "N"), 2);
    let lon = coord(p.lon, ("W", "E"), 3);
    with_checksum(&format!(
        "GPGGA,{:02}{:02}{:02}.000,{},{},1,11,0.8,12.4,M,22.5,M,,",
        t / 3600,
        (t % 3600) / 60,
        t % 60,
        lat,
        lon
    ))
}

fn rmc(t: usize, p: LonLat, kn: f64, cog: f64) -> String {
    let lat = coord(p.lat, ("S", "N"), 2);
    let lon = coord(p.lon, ("W", "E"), 3);
    with_checksum(&format!(
        "GPRMC,{:02}{:02}{:02}.000,A,{},{},{:.2},{:.2},291126,,,A",
        t / 3600,
        (t % 3600) / 60,
        t % 60,
        lat,
        lon,
        kn,
        cog
    ))
}

fn gsa() -> String {
    with_checksum("GPGSA,A,3,04,05,09,12,17,23,,,,,,,,2.4,1.3,2.7")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gps::nmea_parser::parse_line;
    use crate::gps::Fix;

    #[test]
    fn coordinate_format() {
        assert_eq!(coord(-40.93, ("S", "N"), 2), "4055.8000,S");
        assert_eq!(coord(176.2, ("W", "E"), 3), "17612.0000,E");
    }

    #[test]
    fn simulator_sentences_parse() {
        let mut fix = Fix::default();
        let gga = gga(9 * 3600 + 27 * 60 + 51, LonLat::new(176.2, -40.93));
        assert!(parse_line(&gga, &mut fix) >= crate::gps::nmea_parser::Update::Position);
        let rmc = rmc(9 * 3600 + 27 * 60 + 51, LonLat::new(176.2, -40.93), 6.2, 38.0);
        assert!(parse_line(&rmc, &mut fix) >= crate::gps::nmea_parser::Update::Motion);
        assert!((fix.lat + 40.93).abs() < 1e-5);
        assert!((fix.lon - 176.2).abs() < 1e-5);
    }
}
